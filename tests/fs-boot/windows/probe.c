#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <winternl.h>
#include <stdio.h>
#include <string.h>
#include <wchar.h>

/* Public SDK ntstatus.h value; avoid the overlapping Win32 status macros. */
#define REPARSE_ENCOUNTERED ((NTSTATUS)0xC000050BL)

enum outcome { OPENED, BAD_NAME, REPARSE, CHANGED, ERROR_RESULT };

#define REQUIRE(condition) do { \
    if (!(condition)) { \
        fprintf(stderr, "FAIL line %d: %s (Win32=%lu)\n", \
                __LINE__, #condition, GetLastError()); \
        return 1; \
    } \
} while (0)

static NTSTATUS native_open(HANDLE parent, const wchar_t *name, ACCESS_MASK access,
                            HANDLE *handle)
{
    UNICODE_STRING object_name;
    OBJECT_ATTRIBUTES attributes;
    IO_STATUS_BLOCK iosb;
    RtlInitUnicodeString(&object_name, name);
    InitializeObjectAttributes(&attributes, &object_name,
                               OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE, parent, NULL);
    *handle = NULL;
    return NtCreateFile(handle, access | SYNCHRONIZE, &attributes, &iosb, NULL, 0,
                        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                        FILE_OPEN, FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT,
                        NULL, 0);
}

/* Fixture-only ASCII components; this is not a Windows path normalization API. */
static BOOL component(const wchar_t *name)
{
    const size_t len = wcslen(name);
    if (len == 0 || len > 64 || name[len - 1] == L'.') return FALSE;
    for (const wchar_t *c = name; *c; ++c) {
        if (!((*c >= L'a' && *c <= L'z') || (*c >= L'A' && *c <= L'Z') ||
              (*c >= L'0' && *c <= L'9') || *c == L'-' || *c == L'_' || *c == L'.')) {
            return FALSE;
        }
    }
    return TRUE;
}

static enum outcome checked_open(HANDLE parent, const wchar_t *name, BOOL directory,
                                 HANDLE *result)
{
    *result = NULL;
    if (!component(name)) return BAD_NAME;

    HANDLE object;
    const NTSTATUS status = native_open(parent, name,
        FILE_READ_ATTRIBUTES | (directory ? FILE_TRAVERSE : FILE_READ_DATA), &object);
    if (status < 0) {
        printf("NtCreateFile NTSTATUS=0x%08lX\n", (ULONG)status);
        return status == REPARSE_ENCOUNTERED ? REPARSE : ERROR_RESULT;
    }

    /* OPEN_REPARSE_POINT can return the link itself. Only inspect its tag. */
    FILE_ATTRIBUTE_TAG_INFO tag;
    enum outcome outcome = ERROR_RESULT;
    if (!GetFileInformationByHandleEx(object, FileAttributeTagInfo, &tag, sizeof tag)) {
        fprintf(stderr, "FileAttributeTagInfo Win32=%lu\n", GetLastError());
    } else if ((tag.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0) {
        printf("rejected reparse object: tag=0x%08lX\n", tag.ReparseTag);
        outcome = REPARSE;
    } else if (GetFileType(object) == FILE_TYPE_DISK &&
               ((tag.FileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0) == directory) {
        *result = object;
        return OPENED;
    }
    CloseHandle(object);
    return outcome;
}

static BOOL identity(HANDLE handle, FILE_ID_INFO *id)
{
    return GetFileInformationByHandleEx(handle, FileIdInfo, id, sizeof *id);
}

static enum outcome read_checked(HANDLE parent, const wchar_t *name,
                                 const FILE_ID_INFO *expected_id)
{
    HANDLE file;
    enum outcome outcome = checked_open(parent, name, FALSE, &file);
    if (outcome != OPENED) return outcome;

    FILE_ID_INFO actual;
    char bytes[32];
    DWORD count;
    if (!identity(file, &actual)) {
        outcome = ERROR_RESULT;
    } else if (expected_id && (actual.VolumeSerialNumber != expected_id->VolumeSerialNumber ||
               memcmp(&actual.FileId, &expected_id->FileId, sizeof actual.FileId) != 0)) {
        printf("replacement file ID differs; rejected before ReadFile\n");
        outcome = CHANGED;
    } else if (!ReadFile(file, bytes, sizeof bytes, &count, NULL) ||
               count != 7 || memcmp(bytes, "fixture", 7) != 0) {
        outcome = ERROR_RESULT;
    } else {
        printf("ReadFile returned %lu expected bytes\n", count);
    }
    CloseHandle(file);
    return outcome;
}

static BOOL create_new_fixture(const wchar_t *path)
{
    HANDLE file = CreateFileW(path, GENERIC_WRITE, 0, NULL, CREATE_NEW,
                              FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE) return FALSE;
    DWORD written;
    const BOOL ok = WriteFile(file, "fixture", 7, &written, NULL) && written == 7;
    CloseHandle(file);
    return ok;
}

int main(void)
{
    /* run.ps1 sets the working directory to its newly created fixture. */
    wchar_t path[MAX_PATH], nt_path[MAX_PATH * 2];
    const DWORD length = GetCurrentDirectoryW(ARRAYSIZE(path), path);
    REQUIRE(length > 8 && length < ARRAYSIZE(path) && path[1] == L':' && path[2] == L'\\' &&
            wcscmp(path + length - 8, L"\\fixture") == 0);
    const wchar_t drive[] = {path[0], L':', L'\0'};
    const wchar_t drive_root[] = {path[0], L':', L'\\', L'\0'};
    /* Resolve only the DOS drive mapping; no ordinary path open or fallback.
       OBJ_DONT_REPARSE also rejects the DOS drive's Object Manager link. */
    REQUIRE(GetDriveTypeW(drive_root) == DRIVE_FIXED);
    REQUIRE(QueryDosDeviceW(drive, nt_path, ARRAYSIZE(nt_path)) != 0);
    const wchar_t device_prefix[] = L"\\Device\\HarddiskVolume";
    const size_t prefix_length = ARRAYSIZE(device_prefix) - 1;
    REQUIRE(wcsncmp(nt_path, device_prefix, prefix_length) == 0 &&
            nt_path[prefix_length] != L'\0' &&
            wcsspn(nt_path + prefix_length, L"0123456789") == wcslen(nt_path + prefix_length));
    REQUIRE(wcscat_s(nt_path, ARRAYSIZE(nt_path), path + 2) == 0);

    HANDLE anchor, root, inner, object;
    const NTSTATUS initial = native_open(NULL, nt_path, FILE_TRAVERSE | FILE_READ_ATTRIBUTES,
                                         &anchor);
    printf("fixture anchor NTSTATUS=0x%08lX; pid=%lu\n", (ULONG)initial, GetCurrentProcessId());
    REQUIRE(initial >= 0);
    FILE_ATTRIBUTE_TAG_INFO tag;
    wchar_t filesystem[16];
    REQUIRE(GetFileInformationByHandleEx(anchor, FileAttributeTagInfo, &tag, sizeof tag) &&
            (tag.FileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0 &&
            (tag.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) == 0);
    REQUIRE(GetVolumeInformationByHandleW(anchor, NULL, 0, NULL, NULL, NULL, filesystem,
                                         ARRAYSIZE(filesystem)) && wcscmp(filesystem, L"NTFS") == 0);

    REQUIRE(checked_open(anchor, L"root", TRUE, &root) == OPENED);
    REQUIRE(checked_open(root, L"inner", TRUE, &inner) == OPENED);
    REQUIRE(read_checked(inner, L"normal.txt", NULL) == OPENED);
    puts("normal: read via the checked handle");

    const wchar_t *bad[] = {L"..", L"../outside/sentinel.txt", L"\\outside",
                            L"D:\\outside", L"normal.txt:stream"};
    for (size_t i = 0; i < ARRAYSIZE(bad); ++i) {
        REQUIRE(checked_open(root, bad[i], FALSE, &object) == BAD_NAME && !object);
    }
    puts("lexical boundary: rejected before NtCreateFile");

    REQUIRE(checked_open(anchor, L"root-alias", TRUE, &object) == REPARSE && !object);
    puts("junction: proposed root rejected");
    REQUIRE(checked_open(root, L"hop", TRUE, &object) == REPARSE && !object);
    puts("junction: in-root component rejected");

    /* Fixed synthetic paths independently exercise OBJ_DONT_REPARSE while
       resolving an intermediate component (not the checked traversal API). */
    const NTSTATUS ancestor = native_open(anchor, L"ancestor-alias\\sub", FILE_READ_ATTRIBUTES,
                                          &object);
    printf("junction ancestor NTSTATUS=0x%08lX\n", (ULONG)ancestor);
    if (ancestor >= 0) CloseHandle(object);
    REQUIRE(ancestor == REPARSE_ENCOUNTERED);
    const NTSTATUS hop = native_open(root, L"hop\\sentinel.txt", FILE_READ_DATA, &object);
    printf("junction to synthetic sentinel NTSTATUS=0x%08lX\n", (ULONG)hop);
    if (hop >= 0) CloseHandle(object);
    REQUIRE(hop == REPARSE_ENCOUNTERED);

    if (CreateSymbolicLinkW(L"root\\file-link.txt", L"..\\outside\\sentinel.txt",
                            SYMBOLIC_LINK_FLAG_ALLOW_UNPRIVILEGED_CREATE)) {
        REQUIRE(read_checked(root, L"file-link.txt", NULL) == REPARSE);
        puts("file symlink: rejected before ReadFile");
        REQUIRE(CreateSymbolicLinkW(L"root\\dir-link", L"..\\outside",
                SYMBOLIC_LINK_FLAG_DIRECTORY | SYMBOLIC_LINK_FLAG_ALLOW_UNPRIVILEGED_CREATE));
        REQUIRE(checked_open(root, L"dir-link", TRUE, &object) == REPARSE && !object);
        puts("directory symlink: rejected");
    } else {
        const DWORD error = GetLastError();
        printf("file/directory symlink NOT TESTED: CreateSymbolicLinkW Win32=%lu\n", error);
        REQUIRE(error == ERROR_PRIVILEGE_NOT_HELD || error == ERROR_ACCESS_DENIED);
    }

    REQUIRE(create_new_fixture(L"root\\inner\\mutable.txt"));
    REQUIRE(create_new_fixture(L"root\\inner\\replacement.txt"));
    HANDLE before;
    FILE_ID_INFO old_id;
    REQUIRE(checked_open(inner, L"mutable.txt", FALSE, &before) == OPENED &&
            identity(before, &old_id));
    REQUIRE(read_checked(inner, L"mutable.txt", &old_id) == OPENED);
    /* Single-threaded barrier: replace the name after observing its identity,
       while the old handle is held so NTFS cannot reuse that object's ID. */
    REQUIRE(MoveFileW(L"root\\inner\\mutable.txt", L"root\\inner\\retired.txt"));
    REQUIRE(MoveFileW(L"root\\inner\\replacement.txt", L"root\\inner\\mutable.txt"));
    REQUIRE(read_checked(inner, L"mutable.txt", &old_id) == CHANGED);
    CloseHandle(before);
    CloseHandle(inner);
    CloseHandle(root);
    CloseHandle(anchor);
    puts("development smoke complete; not FS-BOOT acceptance evidence");
    return 0;
}
