//! Minimal NTFS capability I/O for the Windows preview.
//!
//! Paths are never opened through Win32 path traversal. Each handle retains
//! the kernel's object identity; callers must compare it after reading.

use crate::ScanError;
use crate::scan::{DirectoryObjectId, check_cancelled};
use std::{
    ffi::{OsStr, OsString, c_void},
    mem::{offset_of, size_of},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Component, Path, Prefix},
    ptr,
    sync::atomic::AtomicBool,
};

type Handle = *mut c_void;

const FILE_READ_DATA: u32 = 0x0001;
const FILE_READ_ATTRIBUTES: u32 = 0x0080;
const FILE_TRAVERSE: u32 = 0x0020;
const SYNCHRONIZE: u32 = 0x0010_0000;
const FILE_SHARE_ALL: u32 = 7;
const FILE_OPEN: u32 = 1;
const FILE_OPEN_IF: u32 = 3;
const FILE_DIRECTORY_FILE: u32 = 1;
const FILE_SYNCHRONOUS_IO_NONALERT: u32 = 0x20;
const FILE_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const FILE_TYPE_DISK: u32 = 1;
// WinNT.h: OBJ_DONT_REPARSE = 0x00001000, OBJ_CASE_INSENSITIVE = 0x00000040.
const OBJ_CASE_INSENSITIVE: u32 = 0x0000_0040;
const OBJ_DONT_REPARSE: u32 = 0x0000_1000;
const STATUS_NO_MORE_FILES: i32 = 0x8000_0006u32 as i32;
const STATUS_REPARSE_ENCOUNTERED: i32 = 0xc000_050bu32 as i32;
const STATUS_NOT_A_DIRECTORY: i32 = 0xc000_0103u32 as i32;

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

#[repr(C)]
struct ObjectAttributes {
    length: u32,
    root_directory: Handle,
    object_name: *mut UnicodeString,
    attributes: u32,
    security_descriptor: *mut c_void,
    security_quality_of_service: *mut c_void,
}

#[repr(C)]
struct IoStatusBlock {
    status: i32,
    information: usize,
}

#[repr(C)]
struct AttributeTagInfo {
    attributes: u32,
    reparse_tag: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FileIdInfo {
    volume_serial_number: u64,
    file_id: [u8; 16],
}

#[repr(C)]
struct BasicInfo {
    creation_time: i64,
    last_access_time: i64,
    last_write_time: i64,
    change_time: i64,
    attributes: u32,
}

#[repr(C)]
struct StandardInfo {
    allocation_size: i64,
    end_of_file: i64,
    number_of_links: u32,
    delete_pending: u8,
    directory: u8,
}

#[repr(C)]
struct FullDirectoryInfo {
    next_entry_offset: u32,
    file_index: u32,
    creation_time: i64,
    last_access_time: i64,
    last_write_time: i64,
    change_time: i64,
    end_of_file: i64,
    allocation_size: i64,
    attributes: u32,
    file_name_length: u32,
    ea_size: u32,
    file_name: [u16; 1],
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtCreateFile(
        handle: *mut Handle,
        access: u32,
        attributes: *mut ObjectAttributes,
        io_status: *mut IoStatusBlock,
        allocation_size: *const i64,
        file_attributes: u32,
        share_access: u32,
        disposition: u32,
        options: u32,
        ea_buffer: *const c_void,
        ea_length: u32,
    ) -> i32;
    fn NtQueryDirectoryFile(
        handle: Handle,
        event: Handle,
        apc_routine: *const c_void,
        apc_context: *const c_void,
        io_status: *mut IoStatusBlock,
        information: *mut c_void,
        length: u32,
        class: u32,
        single_entry: u8,
        file_name: *const UnicodeString,
        restart_scan: u8,
    ) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CloseHandle(handle: Handle) -> i32;
    fn GetLastError() -> u32;
    fn GetFileType(handle: Handle) -> u32;
    fn GetFileInformationByHandleEx(
        handle: Handle,
        class: u32,
        information: *mut c_void,
        size: u32,
    ) -> i32;
    fn GetVolumeInformationByHandleW(
        handle: Handle,
        volume_name: *mut u16,
        volume_name_size: u32,
        volume_serial: *mut u32,
        maximum_component_length: *mut u32,
        flags: *mut u32,
        filesystem_name: *mut u16,
        filesystem_name_size: u32,
    ) -> i32;
    fn QueryDosDeviceW(device: *const u16, target: *mut u16, size: u32) -> u32;
    fn ReadFile(
        handle: Handle,
        buffer: *mut c_void,
        size: u32,
        read: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
}

pub(crate) struct Directory {
    handle: OwnedHandle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    volume_serial_number: u64,
    file_id: [u8; 16],
    pub(crate) length: u64,
    pub(crate) links: u32,
    pub(crate) change_time: i64,
    last_write_time: i64,
}

#[derive(Debug)]
pub(crate) struct DirectoryEntry {
    pub(crate) name: OsString,
    pub(crate) is_directory: bool,
    pub(crate) is_reparse_point: bool,
}

pub(crate) struct File {
    handle: OwnedHandle,
}

struct OwnedHandle(Handle);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: this object uniquely owns a valid kernel handle.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn error(code: &str, path: &Path, detail: impl std::fmt::Display) -> ScanError {
    ScanError::new(code, path.to_string_lossy(), detail.to_string())
}

fn wide_component(name: &OsStr) -> Result<Vec<u16>, ScanError> {
    let text = name.to_str().ok_or_else(|| {
        ScanError::new(
            "invalid_path",
            name.to_string_lossy(),
            "path is not valid Unicode",
        )
    })?;
    if text.is_empty()
        || matches!(text, "." | "..")
        || text.ends_with(['.', ' '])
        || text
            .chars()
            .any(|character| character.is_control() || matches!(character, '/' | '\\' | ':'))
    {
        return Err(ScanError::new(
            "invalid_path_component",
            text,
            "component contains a traversal, stream, separator, or aliasing character",
        ));
    }
    let wide: Vec<u16> = name.encode_wide().collect();
    if wide.contains(&0) || wide.len() > u16::MAX as usize / 2 {
        return Err(ScanError::new(
            "invalid_path",
            text,
            "invalid NT object name",
        ));
    }
    Ok(wide)
}

fn open_with_disposition(
    parent: Handle,
    name: &mut [u16],
    directory: bool,
    path: &Path,
    disposition: u32,
) -> Result<OwnedHandle, ScanError> {
    let byte_length = (name.len() * 2) as u16;
    let mut object_name = UnicodeString {
        length: byte_length,
        maximum_length: byte_length,
        buffer: name.as_mut_ptr(),
    };
    let mut attributes = ObjectAttributes {
        length: size_of::<ObjectAttributes>() as u32,
        root_directory: parent,
        object_name: &mut object_name,
        attributes: OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE,
        security_descriptor: ptr::null_mut(),
        security_quality_of_service: ptr::null_mut(),
    };
    let mut io_status = IoStatusBlock {
        status: 0,
        information: 0,
    };
    let mut handle = ptr::null_mut();
    // SAFETY: all pointers refer to live, correctly sized local values; the
    // name remains alive for this synchronous call and no output aliasing occurs.
    let status = unsafe {
        NtCreateFile(
            &mut handle,
            FILE_READ_ATTRIBUTES
                | if directory {
                    FILE_TRAVERSE | FILE_READ_DATA
                } else {
                    FILE_READ_DATA
                }
                | SYNCHRONIZE,
            &mut attributes,
            &mut io_status,
            ptr::null(),
            if disposition == FILE_OPEN_IF {
                FILE_ATTRIBUTE_NORMAL
            } else {
                0
            },
            FILE_SHARE_ALL,
            disposition,
            FILE_OPEN_REPARSE_POINT
                | FILE_SYNCHRONOUS_IO_NONALERT
                | if directory { FILE_DIRECTORY_FILE } else { 0 },
            ptr::null(),
            0,
        )
    };
    if status < 0 {
        let code = if status == STATUS_REPARSE_ENCOUNTERED {
            "reparse_point"
        } else if matches!(status as u32, 0xc000_0034 | 0xc000_003a) {
            "root_missing"
        } else if status == STATUS_NOT_A_DIRECTORY {
            "root_not_directory"
        } else {
            "open_failed"
        };
        return Err(error(
            code,
            path,
            format!("NtCreateFile NTSTATUS=0x{:08x}", status as u32),
        ));
    }
    let owned = OwnedHandle(handle);
    let mut tag = AttributeTagInfo {
        attributes: 0,
        reparse_tag: 0,
    };
    // SAFETY: the handle is live and tag has the exact SDK structure layout.
    let valid = unsafe {
        GetFileInformationByHandleEx(
            owned.0,
            9,
            (&mut tag as *mut AttributeTagInfo).cast(),
            size_of::<AttributeTagInfo>() as u32,
        ) != 0
            && GetFileType(owned.0) == FILE_TYPE_DISK
    };
    if !valid || tag.attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(error(
            "reparse_point",
            path,
            "reparse points and special objects are rejected",
        ));
    }
    if (tag.attributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory {
        return Err(error(
            if directory {
                "root_not_directory"
            } else {
                "not_regular_file"
            },
            path,
            "unexpected file object type",
        ));
    }
    Ok(owned)
}

fn open_native(
    parent: Handle,
    name: &mut [u16],
    directory: bool,
    path: &Path,
) -> Result<OwnedHandle, ScanError> {
    open_with_disposition(parent, name, directory, path, FILE_OPEN)
}

impl Directory {
    pub(crate) fn open_root(
        path: &Path,
        cancelled: Option<&AtomicBool>,
    ) -> Result<Self, ScanError> {
        Self::open_root_inner(path, cancelled, None)
    }

    pub(crate) fn open_preview_root(
        path: &Path,
        app_data: &Path,
        cancelled: Option<&AtomicBool>,
        selected_id: Option<DirectoryObjectId>,
    ) -> Result<(Self, DirectoryObjectId), ScanError> {
        let mut project_chain = Vec::new();
        let project =
            Self::open_root_inner(path, cancelled, Some(&mut project_chain)).map_err(|error| {
                hide_root_error(error, "could not verify the selected project directory")
            })?;
        let project_id = *project_chain.last().expect("root identity was collected");
        if selected_id.is_some_and(|expected| expected != project_id) {
            return Err(ScanError::new(
                "project_root_changed",
                ".",
                "the selected project directory has changed",
            ));
        }
        let mut data_chain = Vec::new();
        Self::open_root_inner(app_data, cancelled, Some(&mut data_chain)).map_err(|error| {
            if error.code == "scan_cancelled" {
                error
            } else {
                ScanError::new(
                    "app_data_unavailable",
                    ".",
                    "could not verify the application data directory",
                )
            }
        })?;
        let data_id = data_chain.last().expect("root identity was collected");
        check_cancelled(cancelled)?;
        if project_chain.contains(data_id) || data_chain.contains(&project_id) {
            return Err(ScanError::new(
                "project_overlaps_app_data",
                ".",
                "project and application data directories overlap",
            ));
        }
        Ok((project, project_id))
    }

    fn open_root_inner(
        path: &Path,
        cancelled: Option<&AtomicBool>,
        mut chain: Option<&mut Vec<DirectoryObjectId>>,
    ) -> Result<Self, ScanError> {
        check_cancelled(cancelled)?;
        let mut components = path.components();
        let disk = match components.next() {
            Some(Component::Prefix(prefix)) => match prefix.kind() {
                Prefix::Disk(letter) if letter.is_ascii_alphabetic() => letter as char,
                _ => {
                    return Err(error(
                        "root_unavailable",
                        path,
                        "only a local drive root is supported",
                    ));
                }
            },
            _ => {
                return Err(error(
                    "root_unavailable",
                    path,
                    "an absolute local drive path is required",
                ));
            }
        };
        if !matches!(components.next(), Some(Component::RootDir)) {
            return Err(error(
                "root_unavailable",
                path,
                "an absolute local drive path is required",
            ));
        }
        let components: Vec<_> = components.collect();
        let device: Vec<u16> = OsStr::new(&format!("{disk}:"))
            .encode_wide()
            .chain(Some(0))
            .collect();
        let mut target = [0u16; 1024];
        // SAFETY: device is NUL terminated and target is writable for its stated size.
        let length =
            unsafe { QueryDosDeviceW(device.as_ptr(), target.as_mut_ptr(), target.len() as u32) };
        if length == 0 {
            return Err(error("root_unavailable", path, "QueryDosDeviceW failed"));
        }
        let nt_device = String::from_utf16(&target[..length as usize])
            .map_err(|_| error("root_unavailable", path, "invalid NT device name"))?
            .trim_end_matches('\0')
            .to_owned();
        let mut native_path: Vec<u16> = OsStr::new(&(nt_device + "\\")).encode_wide().collect();
        let mut handle =
            open_native(ptr::null_mut(), &mut native_path, true, path).map_err(|error| {
                ScanError::new(
                    error.code,
                    error.path,
                    format!("NT volume: {}", error.message),
                )
            })?;
        for component in components {
            check_cancelled(cancelled)?;
            if let Some(chain) = chain.as_mut() {
                chain.push(directory_object_id(handle.0, path)?);
            }
            let Component::Normal(name) = component else {
                return Err(error("invalid_path", path, "unsupported root component"));
            };
            handle =
                open_native(handle.0, &mut wide_component(name)?, true, path).map_err(|error| {
                    ScanError::new(
                        error.code,
                        error.path,
                        format!("component {:?}: {}", name, error.message),
                    )
                })?;
        }
        check_cancelled(cancelled)?;
        handle = open_native(handle.0, &mut [], true, path).map_err(|error| {
            ScanError::new(
                error.code,
                error.path,
                format!("root reopen: {}", error.message),
            )
        })?;
        let mut filesystem = [0u16; 32];
        // SAFETY: filesystem is writable for the supplied length and all optional outputs are null.
        let ntfs = unsafe {
            GetVolumeInformationByHandleW(
                handle.0,
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                filesystem.as_mut_ptr(),
                filesystem.len() as u32,
            ) != 0
        };
        if !ntfs
            || filesystem
                .iter()
                .copied()
                .take_while(|&unit| unit != 0)
                .ne("NTFS".encode_utf16())
        {
            return Err(error(
                "unsupported_filesystem",
                path,
                "the preview requires NTFS",
            ));
        }
        if let Some(chain) = chain {
            chain.push(directory_object_id(handle.0, path)?);
        }
        Ok(Self { handle })
    }

    pub(crate) fn open_directory(&self, name: &OsStr, path: &Path) -> Result<Self, ScanError> {
        Ok(Self {
            handle: open_native(self.handle.0, &mut wide_component(name)?, true, path)?,
        })
    }

    pub(crate) fn open_or_create_directory(
        &self,
        name: &OsStr,
        path: &Path,
    ) -> Result<Self, ScanError> {
        Ok(Self {
            handle: open_with_disposition(
                self.handle.0,
                &mut wide_component(name)?,
                true,
                path,
                FILE_OPEN_IF,
            )?,
        })
    }

    pub(crate) fn open_file(&self, name: &OsStr, path: &Path) -> Result<File, ScanError> {
        Ok(File {
            handle: open_native(self.handle.0, &mut wide_component(name)?, false, path)?,
        })
    }

    pub(crate) fn identity(&self) -> Result<Identity, ScanError> {
        identity(self.handle.0, Path::new("<directory>"))
    }

    pub(crate) fn object_id(&self, path: &Path) -> Result<DirectoryObjectId, ScanError> {
        directory_object_id(self.handle.0, path)
    }

    pub(crate) fn visit_entries(
        &self,
        cancelled: Option<&AtomicBool>,
        mut visitor: impl FnMut(DirectoryEntry) -> Result<(), ScanError>,
    ) -> Result<(), ScanError> {
        let mut buffer = vec![0u8; 64 * 1024];
        let mut restart = 1u8;
        loop {
            check_cancelled(cancelled)?;
            let mut io_status = IoStatusBlock {
                status: 0,
                information: 0,
            };
            // SAFETY: the directory handle and output buffer remain live for this synchronous call.
            let status = unsafe {
                NtQueryDirectoryFile(
                    self.handle.0,
                    ptr::null_mut(),
                    ptr::null(),
                    ptr::null_mut(),
                    &mut io_status,
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                    2,
                    0,
                    ptr::null(),
                    restart,
                )
            };
            restart = 0;
            if status == STATUS_NO_MORE_FILES {
                return Ok(());
            }
            if status != 0 || io_status.information > buffer.len() {
                return Err(ScanError::new(
                    "directory_read_failed",
                    "<directory>",
                    format!("NtQueryDirectoryFile NTSTATUS=0x{:08x}", status as u32),
                ));
            }
            let mut offset = 0usize;
            loop {
                let name_start = offset
                    .checked_add(offset_of!(FullDirectoryInfo, file_name))
                    .ok_or_else(|| {
                        ScanError::new("directory_read_failed", "<directory>", "entry overflow")
                    })?;
                if name_start > io_status.information {
                    return Err(ScanError::new(
                        "directory_read_failed",
                        "<directory>",
                        "truncated directory entry",
                    ));
                }
                // Decode fixed fields without requiring padding after the final name.
                let read_u32 = |field| {
                    let start = offset + field;
                    let mut bytes = [0; 4];
                    bytes.copy_from_slice(&buffer[start..start + 4]);
                    u32::from_le_bytes(bytes)
                };
                let next_offset = read_u32(offset_of!(FullDirectoryInfo, next_entry_offset));
                let record_end = if next_offset == 0 {
                    io_status.information
                } else {
                    offset
                        .checked_add(next_offset as usize)
                        .filter(|next| *next >= name_start && *next < io_status.information)
                        .ok_or_else(|| {
                            ScanError::new(
                                "directory_read_failed",
                                "<directory>",
                                "invalid next directory entry offset",
                            )
                        })?
                };
                let name_bytes = read_u32(offset_of!(FullDirectoryInfo, file_name_length)) as usize;
                if name_bytes == 0
                    || !name_bytes.is_multiple_of(2)
                    || name_bytes > record_end - name_start
                {
                    return Err(ScanError::new(
                        "directory_read_failed",
                        "<directory>",
                        "invalid directory entry name",
                    ));
                }
                let wide_name: Vec<_> = buffer[name_start..name_start + name_bytes]
                    .chunks_exact(2)
                    .map(|unit| u16::from_le_bytes([unit[0], unit[1]]))
                    .collect();
                let name = OsString::from_wide(&wide_name);
                if name != "." && name != ".." {
                    check_cancelled(cancelled)?;
                    let attributes = read_u32(offset_of!(FullDirectoryInfo, attributes));
                    visitor(DirectoryEntry {
                        name,
                        is_directory: attributes & FILE_ATTRIBUTE_DIRECTORY != 0,
                        is_reparse_point: attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0,
                    })?;
                }
                if next_offset == 0 {
                    break;
                }
                offset = record_end;
            }
        }
    }
}

fn hide_root_error(error: ScanError, message: &str) -> ScanError {
    if error.code == "scan_cancelled" {
        error
    } else {
        ScanError::new(error.code, ".", message)
    }
}

fn directory_object_id(handle: Handle, path: &Path) -> Result<DirectoryObjectId, ScanError> {
    let mut id = FileIdInfo {
        volume_serial_number: 0,
        file_id: [0; 16],
    };
    // SAFETY: the live directory handle is queried with a writable SDK FileIdInfo.
    let valid = unsafe {
        GetFileInformationByHandleEx(
            handle,
            18,
            (&mut id as *mut FileIdInfo).cast(),
            size_of::<FileIdInfo>() as u32,
        ) != 0
    };
    if !valid {
        return Err(error(
            "identity_failed",
            path,
            "directory identity unavailable",
        ));
    }
    Ok((id.volume_serial_number, id.file_id))
}

fn identity(handle: Handle, path: &Path) -> Result<Identity, ScanError> {
    let mut id = FileIdInfo {
        volume_serial_number: 0,
        file_id: [0; 16],
    };
    let mut basic = BasicInfo {
        creation_time: 0,
        last_access_time: 0,
        last_write_time: 0,
        change_time: 0,
        attributes: 0,
    };
    let mut standard = StandardInfo {
        allocation_size: 0,
        end_of_file: 0,
        number_of_links: 0,
        delete_pending: 0,
        directory: 0,
    };
    // SAFETY: each output pointer uses the exact SDK type and class (FileIdInfo,
    // FileBasicInfo, FileStandardInfo) with a live disk-file handle.
    let valid = unsafe {
        GetFileInformationByHandleEx(
            handle,
            18,
            (&mut id as *mut FileIdInfo).cast(),
            size_of::<FileIdInfo>() as u32,
        ) != 0
            && GetFileInformationByHandleEx(
                handle,
                0,
                (&mut basic as *mut BasicInfo).cast(),
                size_of::<BasicInfo>() as u32,
            ) != 0
            && GetFileInformationByHandleEx(
                handle,
                1,
                (&mut standard as *mut StandardInfo).cast(),
                size_of::<StandardInfo>() as u32,
            ) != 0
    };
    if !valid {
        // SAFETY: GetLastError has no preconditions and is called before other Win32 calls.
        let detail = unsafe { GetLastError() };
        return Err(error(
            "identity_failed",
            path,
            format!("object identity unavailable (Win32={detail})"),
        ));
    }
    if standard.delete_pending != 0 || standard.end_of_file < 0 {
        return Err(error(
            "identity_failed",
            path,
            "object is pending deletion or has an invalid length",
        ));
    }
    Ok(Identity {
        volume_serial_number: id.volume_serial_number,
        file_id: id.file_id,
        length: standard.end_of_file as u64,
        links: standard.number_of_links,
        change_time: basic.change_time,
        last_write_time: basic.last_write_time,
    })
}

impl File {
    pub(crate) fn identity(&self, path: &Path) -> Result<Identity, ScanError> {
        identity(self.handle.0, path)
    }

    pub(crate) fn read_to_end(
        &self,
        expected_length: u64,
        path: &Path,
        cancelled: Option<&AtomicBool>,
    ) -> Result<Vec<u8>, ScanError> {
        check_cancelled(cancelled)?;
        if self.identity(path)?.length != expected_length {
            return Err(error(
                "source_changed",
                path,
                "file length changed before reading",
            ));
        }
        let length = usize::try_from(expected_length)
            .map_err(|_| error("resource_limit", path, "file limit exceeds address space"))?;
        let mut result = Vec::with_capacity(length.min(64 * 1024));
        let mut buffer = [0u8; 64 * 1024];
        while result.len() < length {
            check_cancelled(cancelled)?;
            let request = (length - result.len()).min(buffer.len());
            let mut count = 0u32;
            // SAFETY: the file is synchronous and readable; the buffer is writable for the stated size.
            let success = unsafe {
                ReadFile(
                    self.handle.0,
                    buffer.as_mut_ptr().cast(),
                    request as u32,
                    &mut count,
                    ptr::null_mut(),
                )
            };
            if success == 0 {
                // SAFETY: called immediately after the failed ReadFile.
                return Err(error(
                    "read_failed",
                    path,
                    format!("ReadFile Win32={}", unsafe { GetLastError() }),
                ));
            }
            if count == 0 {
                return Err(error(
                    "source_changed",
                    path,
                    "file ended before its observed length",
                ));
            }
            if count as usize > request {
                return Err(error(
                    "read_failed",
                    path,
                    "read size exceeded the requested buffer",
                ));
            }
            result.extend_from_slice(&buffer[..count as usize]);
        }
        check_cancelled(cancelled)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::fs;

    #[test]
    fn enumerates_multiple_native_batches_in_full() {
        let root = std::env::temp_dir().join(format!(
            "projectsight-mvp-windows-directory-{}",
            std::process::id()
        ));
        fs::create_dir(&root).expect("create test root");
        let expected: BTreeSet<_> = (0..256)
            .map(|index| format!("file-{index:03}-{}.txt", "a".repeat(150)))
            .map(OsString::from)
            .collect();
        for name in &expected {
            fs::write(root.join(name), []).expect("write fixture");
        }
        let directory = Directory::open_root(&root, None).expect("open NTFS root");
        let mut actual = BTreeSet::new();
        directory
            .visit_entries(None, |entry| {
                assert!(!entry.is_directory);
                assert!(!entry.is_reparse_point);
                assert!(actual.insert(entry.name));
                Ok(())
            })
            .expect("enumerate directory");
        drop(directory);
        fs::remove_dir_all(root).expect("clean test root");
        assert_eq!(actual, expected);
    }

    #[test]
    fn opens_and_reads_through_directory_handles() {
        let root =
            std::env::temp_dir().join(format!("projectsight-mvp-windows-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).expect("remove stale test root");
        }
        fs::create_dir(&root).expect("create test root");
        fs::write(root.join("hello.txt"), b"hello\r\nworld").expect("write fixture");
        fs::create_dir(root.join("nested")).expect("create nested fixture");
        let directory = Directory::open_root(&root, None).expect("open NTFS root");
        let mut entries = Vec::new();
        directory
            .visit_entries(None, |entry| {
                entries.push(entry.name);
                Ok(())
            })
            .expect("enumerate directory");
        assert!(entries.contains(&OsString::from("hello.txt")));
        assert!(entries.contains(&OsString::from("nested")));
        let file = directory
            .open_file(OsStr::new("hello.txt"), &root.join("hello.txt"))
            .expect("open file");
        let before = file.identity(&root).expect("identity before read");
        assert_eq!(before.length, 12);
        assert_eq!(
            file.read_to_end(12, &root, None).expect("read file"),
            b"hello\r\nworld"
        );
        assert_eq!(file.identity(&root).expect("identity after read"), before);
        assert!(file.read_to_end(11, &root, None).is_err());
        fs::remove_dir_all(root).expect("clean test root");
    }
}
