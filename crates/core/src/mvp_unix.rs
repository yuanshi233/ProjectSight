//! Minimal Linux ext4 capability I/O for the development preview.
//!
//! Root paths are resolved one component at a time so a selected root may sit
//! on a separate local mount; descendants are opened with `openat2` and
//! `RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS | RESOLVE_NO_MAGICLINKS |
//! RESOLVE_NO_XDEV`. Ordinary path traversal is never used.

use crate::ScanError;
use crate::scan::{DirectoryObjectId, check_cancelled};
use std::{
    ffi::{CStr, CString, OsStr, OsString},
    io,
    mem::size_of,
    os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Component, Path},
    sync::atomic::AtomicBool,
};

const OPEN_RESOLVE: u64 = libc::RESOLVE_BENEATH
    | libc::RESOLVE_NO_MAGICLINKS
    | libc::RESOLVE_NO_SYMLINKS
    | libc::RESOLVE_NO_XDEV;
const ROOT_RESOLVE: u64 =
    libc::RESOLVE_BENEATH | libc::RESOLVE_NO_MAGICLINKS | libc::RESOLVE_NO_SYMLINKS;

pub(crate) struct Directory {
    fd: OwnedFd,
}

pub(crate) struct File {
    fd: OwnedFd,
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

fn error(code: &str, path: &Path, detail: impl std::fmt::Display) -> ScanError {
    ScanError::new(code, path.to_string_lossy(), detail.to_string())
}

fn path_error(errno: i32, path: &Path, root_context: bool, directory: bool) -> ScanError {
    let code = match errno {
        libc::ENOENT => "root_missing",
        libc::ENOTDIR => {
            if directory {
                "root_not_directory"
            } else {
                "not_regular_file"
            }
        }
        libc::ELOOP => {
            if root_context {
                "root_is_link"
            } else {
                "reparse_point"
            }
        }
        libc::EXDEV => "cross_mount",
        libc::ENOSYS | libc::E2BIG => "unsupported_platform",
        libc::EACCES | libc::EPERM if root_context => "root_unavailable",
        libc::EACCES | libc::EPERM => "permission_denied",
        _ => {
            if root_context {
                "root_unavailable"
            } else {
                "open_failed"
            }
        }
    };
    error(
        code,
        path,
        format!(
            "restricted open failed (errno {errno}: {})",
            io::Error::from_raw_os_error(errno)
        ),
    )
}

fn component(name: &OsStr, path: &Path) -> Result<CString, ScanError> {
    let bytes = name.as_bytes();
    if bytes.is_empty()
        || matches!(bytes, b"." | b"..")
        || bytes.contains(&b'/')
        || bytes.contains(&0)
    {
        return Err(error(
            "invalid_path_component",
            path,
            "component contains a traversal, separator, or NUL",
        ));
    }
    CString::new(bytes)
        .map_err(|_| error("invalid_path_component", path, "component contains a NUL"))
}

fn open_root_directory(path: &Path) -> Result<OwnedFd, ScanError> {
    // SAFETY: the literal path is NUL-terminated and no output pointers are supplied.
    let fd = unsafe {
        libc::open(
            c"/".as_ptr(),
            libc::O_RDONLY | libc::O_CLOEXEC | libc::O_DIRECTORY,
        )
    };
    if fd < 0 {
        // SAFETY: called immediately after the failed open call.
        let errno = unsafe { *libc::__errno_location() };
        return Err(path_error(errno, path, true, true));
    }
    // SAFETY: open returned a new owned descriptor.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn openat2(
    parent: RawFd,
    name: &CString,
    flags: i32,
    path: &Path,
    root_context: bool,
    directory: bool,
    resolve: u64,
) -> Result<OwnedFd, ScanError> {
    // SAFETY: open_how is a plain data structure whose zero value is valid.
    let mut how = unsafe { std::mem::zeroed::<libc::open_how>() };
    how.flags = (flags | libc::O_CLOEXEC | libc::O_NOFOLLOW) as u64;
    how.resolve = resolve;
    // SAFETY: all pointers refer to live values for this syscall; the kernel
    // reads only `size_of::<open_how>()` bytes from `how`.
    let result = unsafe {
        libc::syscall(
            libc::SYS_openat2,
            parent as libc::c_long,
            name.as_ptr(),
            &how as *const libc::open_how,
            size_of::<libc::open_how>() as libc::c_long,
        )
    };
    if result < 0 {
        // SAFETY: called immediately after the failed syscall.
        let errno = unsafe { *libc::__errno_location() };
        return Err(path_error(errno, path, root_context, directory));
    }
    let raw = RawFd::try_from(result).map_err(|_| {
        error(
            "open_failed",
            path,
            "openat2 returned an invalid descriptor",
        )
    })?;
    // SAFETY: openat2 returned a new owned descriptor.
    Ok(unsafe { OwnedFd::from_raw_fd(raw) })
}

fn object_id_from_stat(stat: &libc::stat) -> DirectoryObjectId {
    (stat.st_dev as u64, u128::from(stat.st_ino).to_le_bytes())
}

fn identity_from_stat(stat: &libc::stat, path: &Path) -> Result<Identity, ScanError> {
    if stat.st_size < 0 {
        return Err(error(
            "identity_failed",
            path,
            "negative object size reported by fstat",
        ));
    }
    let change_time = i128::from(stat.st_ctime) * 1_000_000_000 + i128::from(stat.st_ctime_nsec);
    let last_write_time =
        i128::from(stat.st_mtime) * 1_000_000_000 + i128::from(stat.st_mtime_nsec);
    Ok(Identity {
        volume_serial_number: stat.st_dev as u64,
        file_id: u128::from(stat.st_ino).to_le_bytes(),
        length: stat.st_size as u64,
        links: u32::try_from(stat.st_nlink).unwrap_or(u32::MAX),
        change_time: i64::try_from(change_time)
            .map_err(|_| error("identity_failed", path, "change time overflow"))?,
        last_write_time: i64::try_from(last_write_time)
            .map_err(|_| error("identity_failed", path, "write time overflow"))?,
    })
}

fn fstat_fd(fd: RawFd, path: &Path) -> Result<libc::stat, ScanError> {
    let mut stat = std::mem::MaybeUninit::<libc::stat>::zeroed();
    // SAFETY: fd is live and `stat` points to writable storage of the exact type.
    let result = unsafe { libc::fstat(fd, stat.as_mut_ptr()) };
    if result != 0 {
        // SAFETY: called immediately after the failed fstat.
        let errno = unsafe { *libc::__errno_location() };
        return Err(error(
            "identity_failed",
            path,
            format!("fstat failed: {}", io::Error::from_raw_os_error(errno)),
        ));
    }
    // SAFETY: fstat initialized the structure after returning success.
    Ok(unsafe { stat.assume_init() })
}

fn ensure_ext4(fd: RawFd, path: &Path) -> Result<(), ScanError> {
    let mut stat = std::mem::MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: fd is a live directory handle and `stat` is writable exact storage.
    let result = unsafe { libc::fstatfs(fd, stat.as_mut_ptr()) };
    if result != 0 {
        // SAFETY: called immediately after the failed fstatfs.
        let errno = unsafe { *libc::__errno_location() };
        return Err(error(
            "unsupported_filesystem",
            path,
            format!(
                "filesystem type unavailable: {}",
                io::Error::from_raw_os_error(errno)
            ),
        ));
    }
    // SAFETY: fstatfs initialized the structure after returning success.
    let stat = unsafe { stat.assume_init() };
    if stat.f_type as libc::c_long != libc::EXT4_SUPER_MAGIC {
        return Err(error(
            "unsupported_filesystem",
            path,
            "the preview Linux backend requires local ext4",
        ));
    }
    Ok(())
}

fn open_root_chain(
    path: &Path,
    cancelled: Option<&AtomicBool>,
) -> Result<(OwnedFd, Vec<DirectoryObjectId>), ScanError> {
    check_cancelled(cancelled)?;
    if !path.is_absolute() {
        return Err(error(
            "root_unavailable",
            path,
            "an absolute local path is required",
        ));
    }
    let mut components = path.components();
    if !matches!(components.next(), Some(Component::RootDir)) {
        return Err(error(
            "root_unavailable",
            path,
            "an absolute local path is required",
        ));
    }
    let mut current = open_root_directory(path)?;
    let mut chain = vec![object_id_from_stat(&fstat_fd(current.as_raw_fd(), path)?)];
    for component_path in components {
        check_cancelled(cancelled)?;
        let name = match component_path {
            Component::Normal(name) => component(name, path)?,
            Component::CurDir => continue,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(error(
                    "invalid_path",
                    path,
                    "unsupported root path component",
                ));
            }
        };
        let mut classified_stat = std::mem::MaybeUninit::<libc::stat>::zeroed();
        // SAFETY: current is a live directory descriptor and classified_stat is writable.
        let classified = unsafe {
            libc::fstatat(
                current.as_raw_fd(),
                name.as_ptr(),
                classified_stat.as_mut_ptr(),
                libc::AT_SYMLINK_NOFOLLOW | libc::AT_NO_AUTOMOUNT,
            )
        };
        if classified != 0 {
            // SAFETY: called immediately after the failed fstatat.
            let errno = unsafe { *libc::__errno_location() };
            return Err(path_error(errno, path, true, true));
        }
        // SAFETY: fstatat initialized the structure after returning success.
        let classified_stat = unsafe { classified_stat.assume_init() };
        match classified_stat.st_mode & libc::S_IFMT {
            libc::S_IFLNK => {
                return Err(error(
                    "root_is_link",
                    path,
                    "symbolic link rejected while resolving the root",
                ));
            }
            libc::S_IFDIR => {}
            _ => {
                return Err(error(
                    "root_not_directory",
                    path,
                    "root component is not a directory",
                ));
            }
        }
        let next = openat2(
            current.as_raw_fd(),
            &name,
            libc::O_RDONLY | libc::O_DIRECTORY,
            path,
            true,
            true,
            ROOT_RESOLVE,
        )?;
        let stat = fstat_fd(next.as_raw_fd(), path)?;
        if stat.st_mode & libc::S_IFMT != libc::S_IFDIR {
            return Err(error("root_not_directory", path, "root is not a directory"));
        }
        chain.push(object_id_from_stat(&stat));
        current = next;
    }
    ensure_ext4(current.as_raw_fd(), path)?;
    check_cancelled(cancelled)?;
    Ok((current, chain))
}

fn open_child(
    parent: &Directory,
    name: &OsStr,
    path: &Path,
    flags: i32,
    directory: bool,
) -> Result<OwnedFd, ScanError> {
    openat2(
        parent.fd.as_raw_fd(),
        &component(name, path)?,
        flags,
        path,
        false,
        directory,
        OPEN_RESOLVE,
    )
}

impl Directory {
    pub(crate) fn open_root(
        path: &Path,
        cancelled: Option<&AtomicBool>,
    ) -> Result<Self, ScanError> {
        let (fd, _) = open_root_chain(path, cancelled)?;
        Ok(Self { fd })
    }

    pub(crate) fn open_preview_root(
        path: &Path,
        app_data: &Path,
        cancelled: Option<&AtomicBool>,
        selected_id: Option<DirectoryObjectId>,
    ) -> Result<(Self, DirectoryObjectId), ScanError> {
        let (project, project_chain) = open_root_chain(path, cancelled).map_err(|error| {
            if error.code == "scan_cancelled" {
                error
            } else {
                ScanError::new(
                    error.code,
                    ".",
                    "could not verify the selected project directory",
                )
            }
        })?;
        let project_id = *project_chain.last().expect("root identity was collected");
        if selected_id.is_some_and(|expected| expected != project_id) {
            return Err(ScanError::new(
                "project_root_changed",
                ".",
                "the selected project directory has changed",
            ));
        }
        let (_, data_chain) = open_root_chain(app_data, cancelled).map_err(|error| {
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
        let data_id = *data_chain.last().expect("root identity was collected");
        check_cancelled(cancelled)?;
        if project_chain.contains(&data_id) || data_chain.contains(&project_id) {
            return Err(ScanError::new(
                "project_overlaps_app_data",
                ".",
                "project and application data directories overlap",
            ));
        }
        Ok((Self { fd: project }, project_id))
    }

    pub(crate) fn open_directory(&self, name: &OsStr, path: &Path) -> Result<Self, ScanError> {
        let fd = open_child(self, name, path, libc::O_RDONLY | libc::O_DIRECTORY, true)?;
        let stat = fstat_fd(fd.as_raw_fd(), path)?;
        if stat.st_mode & libc::S_IFMT != libc::S_IFDIR {
            return Err(error(
                "root_not_directory",
                path,
                "child is not a directory",
            ));
        }
        Ok(Self { fd })
    }

    pub(crate) fn open_file(&self, name: &OsStr, path: &Path) -> Result<File, ScanError> {
        let fd = open_child(self, name, path, libc::O_RDONLY | libc::O_NONBLOCK, false)?;
        let stat = fstat_fd(fd.as_raw_fd(), path)?;
        if stat.st_mode & libc::S_IFMT != libc::S_IFREG {
            return Err(error(
                "not_regular_file",
                path,
                "special and directory objects are rejected",
            ));
        }
        Ok(File { fd })
    }

    pub(crate) fn identity(&self) -> Result<Identity, ScanError> {
        let path = Path::new("<directory>");
        let stat = fstat_fd(self.fd.as_raw_fd(), path)?;
        if stat.st_mode & libc::S_IFMT != libc::S_IFDIR {
            return Err(error(
                "identity_failed",
                path,
                "directory descriptor no longer refers to a directory",
            ));
        }
        identity_from_stat(&stat, path)
    }

    pub(crate) fn object_id(&self, path: &Path) -> Result<DirectoryObjectId, ScanError> {
        let stat = fstat_fd(self.fd.as_raw_fd(), path)?;
        if stat.st_mode & libc::S_IFMT != libc::S_IFDIR {
            return Err(error(
                "identity_failed",
                path,
                "directory descriptor no longer refers to a directory",
            ));
        }
        Ok(object_id_from_stat(&stat))
    }

    pub(crate) fn visit_entries(
        &self,
        cancelled: Option<&AtomicBool>,
        mut visitor: impl FnMut(DirectoryEntry) -> Result<(), ScanError>,
    ) -> Result<(), ScanError> {
        let path = Path::new("<directory>");
        // SAFETY: fcntl duplicates an existing directory descriptor.
        let duplicate = unsafe { libc::fcntl(self.fd.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 0) };
        if duplicate < 0 {
            // SAFETY: called immediately after the failed fcntl.
            let errno = unsafe { *libc::__errno_location() };
            return Err(error(
                "directory_read_failed",
                path,
                format!("fcntl failed: {}", io::Error::from_raw_os_error(errno)),
            ));
        }
        // SAFETY: duplicate is a newly duplicated directory fd owned by fdopendir after success.
        let stream = unsafe { libc::fdopendir(duplicate) };
        if stream.is_null() {
            // SAFETY: called immediately after the failed fdopendir.
            let errno = unsafe { *libc::__errno_location() };
            // SAFETY: fdopendir did not take ownership on failure.
            unsafe {
                libc::close(duplicate);
            }
            return Err(error(
                "directory_read_failed",
                path,
                format!("fdopendir failed: {}", io::Error::from_raw_os_error(errno)),
            ));
        }
        // SAFETY: stream is a live directory stream.
        unsafe {
            libc::rewinddir(stream);
        }
        let result = (|| {
            loop {
                check_cancelled(cancelled)?;
                // SAFETY: stream is live and this thread owns it.
                unsafe {
                    *libc::__errno_location() = 0;
                    let entry = libc::readdir(stream);
                    if entry.is_null() {
                        let errno = *libc::__errno_location();
                        if errno == 0 {
                            return Ok(());
                        }
                        return Err(error(
                            "directory_read_failed",
                            path,
                            format!("readdir failed: {}", io::Error::from_raw_os_error(errno)),
                        ));
                    }
                    let name = CStr::from_ptr((*entry).d_name.as_ptr()).to_bytes().to_vec();
                    if name == b"." || name == b".." {
                        continue;
                    }
                    let name = OsString::from_vec(name);
                    let c_name = component(&name, path)?;
                    let mut stat = std::mem::MaybeUninit::<libc::stat>::zeroed();
                    let status = libc::fstatat(
                        self.fd.as_raw_fd(),
                        c_name.as_ptr(),
                        stat.as_mut_ptr(),
                        libc::AT_SYMLINK_NOFOLLOW | libc::AT_NO_AUTOMOUNT,
                    );
                    if status != 0 {
                        let errno = *libc::__errno_location();
                        if errno == libc::ENOENT {
                            continue;
                        }
                        return Err(error(
                            "directory_read_failed",
                            path,
                            format!("fstatat failed: {}", io::Error::from_raw_os_error(errno)),
                        ));
                    }
                    let stat = stat.assume_init();
                    let kind = stat.st_mode & libc::S_IFMT;
                    visitor(DirectoryEntry {
                        name,
                        is_directory: kind == libc::S_IFDIR,
                        is_reparse_point: kind == libc::S_IFLNK,
                    })?;
                }
            }
        })();
        // SAFETY: stream is live and owned by this function.
        unsafe {
            libc::closedir(stream);
        }
        result
    }
}

impl File {
    pub(crate) fn identity(&self, path: &Path) -> Result<Identity, ScanError> {
        let stat = fstat_fd(self.fd.as_raw_fd(), path)?;
        if stat.st_mode & libc::S_IFMT != libc::S_IFREG {
            return Err(error(
                "identity_failed",
                path,
                "descriptor no longer refers to a regular file",
            ));
        }
        identity_from_stat(&stat, path)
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
            // SAFETY: fd is live/readable and buffer is writable for `request` bytes.
            let count =
                unsafe { libc::read(self.fd.as_raw_fd(), buffer.as_mut_ptr().cast(), request) };
            if count < 0 {
                // SAFETY: called immediately after the failed read.
                let errno = unsafe { *libc::__errno_location() };
                if errno == libc::EINTR {
                    continue;
                }
                return Err(error(
                    "read_failed",
                    path,
                    format!("read failed: {}", io::Error::from_raw_os_error(errno)),
                ));
            }
            if count == 0 {
                return Err(error(
                    "source_changed",
                    path,
                    "file ended before its observed length",
                ));
            }
            let count = count as usize;
            if count > request {
                return Err(error(
                    "read_failed",
                    path,
                    "read size exceeded the requested buffer",
                ));
            }
            result.extend_from_slice(&buffer[..count]);
        }
        check_cancelled(cancelled)?;
        Ok(result)
    }
}

#[cfg(test)]
pub(crate) fn test_temp_root(label: &str) -> std::path::PathBuf {
    fn is_ext4(path: &Path) -> bool {
        let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        let mut stat = std::mem::MaybeUninit::<libc::statfs>::zeroed();
        // SAFETY: path is NUL-terminated and stat is writable exact storage.
        let result = unsafe { libc::statfs(path.as_ptr(), stat.as_mut_ptr()) };
        if result != 0 {
            return false;
        }
        // SAFETY: statfs initialized the structure after returning success.
        let stat = unsafe { stat.assume_init() };
        stat.f_type as u32 == libc::EXT4_SUPER_MAGIC as u32
    }

    let mut candidates = vec![std::env::temp_dir()];
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(std::path::PathBuf::from(home));
    }
    let base = candidates
        .into_iter()
        .find(|candidate| is_ext4(candidate))
        .expect("Linux tests require an ext4 temp directory or HOME");
    static NEXT_TEST_ROOT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sequence = NEXT_TEST_ROOT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = base.join(format!(
        "projectsight-unix-{label}-{}-{nonce}-{sequence}",
        std::process::id(),
    ));
    std::fs::create_dir(&root).unwrap();
    root
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(label: &str) -> Self {
            Self(test_temp_root(label))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn opens_and_reads_through_restricted_directory_handles() {
        let scratch = Scratch::new("open");
        fs::write(scratch.0.join("hello.txt"), b"hello\n").unwrap();
        fs::create_dir(scratch.0.join("nested")).unwrap();
        symlink("hello.txt", scratch.0.join("link")).unwrap();
        let directory = Directory::open_root(&scratch.0, None).unwrap();
        let mut names = Vec::new();
        let mut link_was_reparse = false;
        directory
            .visit_entries(None, |entry| {
                if entry.name == "link" {
                    link_was_reparse = entry.is_reparse_point;
                }
                names.push(entry.name);
                Ok(())
            })
            .unwrap();
        names.sort();
        assert_eq!(
            names,
            [
                OsString::from("hello.txt"),
                OsString::from("link"),
                OsString::from("nested")
            ]
        );
        assert!(link_was_reparse);
        let file = directory
            .open_file(OsStr::new("hello.txt"), &scratch.0.join("hello.txt"))
            .unwrap();
        let before = file.identity(&scratch.0).unwrap();
        assert_eq!(before.links, 1);
        assert_eq!(
            file.read_to_end(before.length, &scratch.0, None).unwrap(),
            b"hello\n"
        );
        assert_eq!(file.identity(&scratch.0).unwrap(), before);
    }

    #[test]
    fn rejects_symlink_roots_and_hard_link_ambiguity() {
        let scratch = Scratch::new("reject");
        fs::write(scratch.0.join("target.txt"), b"same").unwrap();
        let link = scratch.0.join("linked-root");
        symlink("target.txt", &link).unwrap();
        assert_eq!(
            Directory::open_root(&link, None).err().unwrap().code,
            "root_is_link"
        );
        fs::hard_link(scratch.0.join("target.txt"), scratch.0.join("alias.txt")).unwrap();
        let directory = Directory::open_root(&scratch.0, None).unwrap();
        let file = directory
            .open_file(OsStr::new("target.txt"), &scratch.0.join("target.txt"))
            .unwrap();
        assert_eq!(file.identity(&scratch.0).unwrap().links, 2);
    }

    #[test]
    fn preview_roots_reject_overlap_and_accept_separate_directories() {
        let scratch = Scratch::new("preview");
        let project = scratch.0.join("project");
        let app_data = scratch.0.join("app-data");
        fs::create_dir(&project).unwrap();
        fs::create_dir(&app_data).unwrap();
        let (_, id) = Directory::open_preview_root(&project, &app_data, None, None).unwrap();
        assert!(Directory::open_preview_root(&project, &app_data, None, Some(id)).is_ok());
        assert_eq!(
            Directory::open_preview_root(&scratch.0, &app_data, None, None)
                .err()
                .unwrap()
                .code,
            "project_overlaps_app_data"
        );
    }

    #[test]
    fn read_rejects_a_changed_observed_length() {
        let scratch = Scratch::new("length");
        fs::write(scratch.0.join("short.txt"), b"abc").unwrap();
        let directory = Directory::open_root(&scratch.0, None).unwrap();
        let file = directory
            .open_file(OsStr::new("short.txt"), &scratch.0.join("short.txt"))
            .unwrap();
        assert_eq!(
            file.read_to_end(4, &scratch.0, None).unwrap_err().code,
            "source_changed"
        );
    }
}
