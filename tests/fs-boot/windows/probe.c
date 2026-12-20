#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <winternl.h>
#include <locale.h>
#include <stdio.h>
#include <string.h>
#include <wchar.h>

/* Public SDK ntstatus.h value; avoid the overlapping Win32 status macros. */
#define REPARSE_ENCOUNTERED ((NTSTATUS)0xC000050BL)

enum outcome { OPENED, BAD_NAME, REPARSE, CHANGED, ERROR_RESULT };

enum mode { PREPARE, IDENTIFY, POSITIVE, NEGATIVE, JUNCTION_SMOKE };
#define SENTINEL L"sentinel.txt"
#define OUTSIDE_FILE L"outside\\sub\\" SENTINEL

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

/* Only fixed literals may bypass component validation in the kernel-path cases. */
static enum outcome open_path(HANDLE parent, const wchar_t *name, BOOL directory,
                              HANDLE *result)
{
    *result = NULL;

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

static enum outcome checked_open(HANDLE parent, const wchar_t *name, BOOL directory,
                                 HANDLE *result)
{
    *result = NULL;
    return component(name) ? open_path(parent, name, directory, result) : BAD_NAME;
}

static BOOL identity(HANDLE handle, FILE_ID_INFO *id)
{
    return GetFileInformationByHandleEx(handle, FileIdInfo, id, sizeof *id);
}

static enum outcome read_fixture(HANDLE parent, const wchar_t *name,
                                 const FILE_ID_INFO *expected_id, BOOL kernel_path)
{
    HANDLE file;
    enum outcome outcome = kernel_path ? open_path(parent, name, FALSE, &file)
                                       : checked_open(parent, name, FALSE, &file);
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

static BOOL install_replacement_link(HANDLE inner, const wchar_t *fixture)
{
    HANDLE link;
    if (native_open(inner, L"replacement-link.txt", DELETE | FILE_READ_ATTRIBUTES, &link) < 0) {
        return FALSE;
    }
    FILE_ATTRIBUTE_TAG_INFO tag;
    wchar_t to[MAX_PATH];
    const int length = swprintf_s(to, ARRAYSIZE(to), L"%ls\\root\\inner\\mutable.txt", fixture);
    const DWORD size = (DWORD)(sizeof(FILE_RENAME_INFO) + sizeof to);
    FILE_RENAME_INFO *rename = HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, size);
    BOOL ok = FALSE;
    if (length > 0 && rename && GetFileInformationByHandleEx(link, FileAttributeTagInfo, &tag, sizeof tag) &&
        tag.ReparseTag == IO_REPARSE_TAG_SYMLINK) {
        rename->FileNameLength = (DWORD)length * (DWORD)sizeof *to;
        memcpy(rename->FileName, to, rename->FileNameLength + sizeof *to);
        ok = SetFileInformationByHandle(link, FileRenameInfo, rename, size);
    }
    if (rename) HeapFree(GetProcessHeap(), 0, rename);
    CloseHandle(link);
    return ok;
}

static const struct { const wchar_t *link, *target; DWORD flags; } links[] = {
    { L"root\\file-link.txt", OUTSIDE_FILE, 0 },
    { L"root-sym", L"outside\\sub", SYMBOLIC_LINK_FLAG_DIRECTORY },
    { L"ancestor-sym", L"outside", SYMBOLIC_LINK_FLAG_DIRECTORY },
    { L"root\\dir-link", L"outside\\sub", SYMBOLIC_LINK_FLAG_DIRECTORY },
    { L"root\\inner\\replacement-link.txt", OUTSIDE_FILE, 0 }
};

static int prepare_symlinks(const wchar_t *fixture)
{
    for (size_t i = 0; i < ARRAYSIZE(links); ++i) {
        wchar_t target[MAX_PATH];
        REQUIRE(swprintf_s(target, ARRAYSIZE(target), L"%ls\\%ls", fixture, links[i].target) > 0);
        if (!CreateSymbolicLinkW(links[i].link, target,
                links[i].flags | SYMBOLIC_LINK_FLAG_ALLOW_UNPRIVILEGED_CREATE)) {
            const DWORD error = GetLastError();
            fprintf(stderr, "symlink creation index=%zu Win32=%lu\n", i, error);
            return i == 0 && (error == ERROR_PRIVILEGE_NOT_HELD || error == ERROR_ACCESS_DENIED)
                   ? 2 : 1;
        }
        printf("symlink: %ls -> %ls\n", links[i].link, target);
    }
    return 0;
}

static int identify_sentinel(HANDLE anchor)
{
    HANDLE file;
    REQUIRE(open_path(anchor, OUTSIDE_FILE, FALSE, &file) == OPENED);
    FILE_ID_INFO id;
    BY_HANDLE_FILE_INFORMATION info;
    REQUIRE(identity(file, &id) && GetFileInformationByHandle(file, &info) && info.nNumberOfLinks == 1);
    printf("sentinel: volume=%016llX file-id=", (unsigned long long)id.VolumeSerialNumber);
    for (size_t i = 0; i < sizeof id.FileId.Identifier; ++i) printf("%02X", (unsigned)id.FileId.Identifier[i]);
    puts(" hardlinks=1");
    const DWORD formats[] = { VOLUME_NAME_DOS, VOLUME_NAME_GUID, VOLUME_NAME_NT };
    for (size_t i = 0; i < ARRAYSIZE(formats); ++i) {
        wchar_t name[MAX_PATH * 2];
        DWORD length = GetFinalPathNameByHandleW(file, name, ARRAYSIZE(name), formats[i]);
        REQUIRE(length > 0 && length < ARRAYSIZE(name));
        REQUIRE(printf("sentinel-path: %ls\n", name) > 0);
    }
    CloseHandle(file);
    return 0;
}

static void case_start(const char *name)
{
    FILETIME time;
    SYSTEMTIME utc;
    GetSystemTimePreciseAsFileTime(&time);
    if (FileTimeToSystemTime(&time, &utc)) {
        printf("case %s at %04u-%02u-%02uT%02u:%02u:%02u.%03uZ\n", name,
               utc.wYear, utc.wMonth, utc.wDay, utc.wHour, utc.wMinute, utc.wSecond, utc.wMilliseconds);
    }
}

static int positive(HANDLE anchor)
{
    HANDLE outside, sub;
    REQUIRE(checked_open(anchor, L"outside", TRUE, &outside) == OPENED);
    REQUIRE(checked_open(outside, L"sub", TRUE, &sub) == OPENED);
    case_start("positive-checked");
    REQUIRE(read_fixture(sub, SENTINEL, NULL, FALSE) == OPENED);
    case_start("positive-kernel-path");
    REQUIRE(read_fixture(anchor, OUTSIDE_FILE, NULL, TRUE) == OPENED);
    CloseHandle(sub);
    CloseHandle(outside);
    return 0;
}

int main(int argc, char **argv)
{
    const char *modes[] = { "--prepare", "--identify", "--positive", "--negative", "--junction-smoke" };
    REQUIRE(argc == 2);
    size_t mode = 0;
    while (mode < ARRAYSIZE(modes) && strcmp(argv[1], modes[mode]) != 0) ++mode;
    REQUIRE(mode < ARRAYSIZE(modes));
    REQUIRE(setlocale(LC_ALL, ".UTF8") != NULL);
    setvbuf(stdout, NULL, _IONBF, 0);
    /* run.ps1 sets the working directory to its newly created fixture. */
    wchar_t path[MAX_PATH], nt_path[MAX_PATH * 2];
    const DWORD length = GetCurrentDirectoryW(ARRAYSIZE(path), path);
    const size_t suffix_length = 6 + 32 + 8; /* \.tmp\<run GUID>\fixture */
    REQUIRE(length > suffix_length && length < ARRAYSIZE(path) && path[1] == L':' && path[2] == L'\\');
    const wchar_t *suffix = path + length - suffix_length;
    REQUIRE(wcsncmp(suffix, L"\\.tmp\\", 6) == 0 &&
            wcsspn(suffix + 6, L"0123456789abcdef") == 32 &&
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

    printf("phase=%s pid=%lu tid=%lu\n", modes[mode], GetCurrentProcessId(), GetCurrentThreadId());
    HANDLE anchor;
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

    if (mode == PREPARE || mode == IDENTIFY || mode == POSITIVE) {
        const int result = mode == PREPARE ? prepare_symlinks(path)
                          : mode == IDENTIFY ? identify_sentinel(anchor) : positive(anchor);
        CloseHandle(anchor);
        return result;
    }

    HANDLE root, inner, object;
    case_start("normal");
    REQUIRE(checked_open(anchor, L"root", TRUE, &root) == OPENED);
    REQUIRE(checked_open(root, L"inner", TRUE, &inner) == OPENED);
    REQUIRE(read_fixture(inner, L"normal.txt", NULL, FALSE) == OPENED);
    puts("normal: read via the checked handle");

    case_start("lexical");
    const wchar_t *bad[] = {L"..", L"../outside/sub/sentinel.txt", L"\\outside",
                            L"D:\\outside", L"normal.txt:stream"};
    for (size_t i = 0; i < ARRAYSIZE(bad); ++i) {
        REQUIRE(checked_open(root, bad[i], FALSE, &object) == BAD_NAME && !object);
    }
    puts("lexical boundary: rejected before NtCreateFile");

    case_start("junction-root");
    REQUIRE(checked_open(anchor, L"root-alias", TRUE, &object) == REPARSE && !object);
    REQUIRE(read_fixture(anchor, L"root-alias\\" SENTINEL, NULL, TRUE) == REPARSE);
    case_start("junction-ancestor");
    REQUIRE(open_path(anchor, L"ancestor-alias\\sub", TRUE, &object) == REPARSE && !object);
    REQUIRE(read_fixture(anchor, L"ancestor-alias\\sub\\" SENTINEL, NULL, TRUE) == REPARSE);
    case_start("junction-in-root");
    REQUIRE(checked_open(root, L"hop", TRUE, &object) == REPARSE && !object);
    REQUIRE(read_fixture(root, L"hop\\" SENTINEL, NULL, TRUE) == REPARSE);

    if (mode == NEGATIVE) {
        case_start("symlink-root");
        REQUIRE(checked_open(anchor, L"root-sym", TRUE, &object) == REPARSE && !object);
        REQUIRE(read_fixture(anchor, L"root-sym\\" SENTINEL, NULL, TRUE) == REPARSE);
        case_start("symlink-ancestor");
        REQUIRE(open_path(anchor, L"ancestor-sym\\sub", TRUE, &object) == REPARSE && !object);
        REQUIRE(read_fixture(anchor, L"ancestor-sym\\sub\\" SENTINEL, NULL, TRUE) == REPARSE);
        case_start("symlink-in-root");
        REQUIRE(checked_open(root, L"dir-link", TRUE, &object) == REPARSE && !object);
        REQUIRE(read_fixture(root, L"dir-link\\" SENTINEL, NULL, TRUE) == REPARSE);
        case_start("symlink-file");
        REQUIRE(read_fixture(root, L"file-link.txt", NULL, FALSE) == REPARSE);
    }

    case_start("identity-regular");
    REQUIRE(create_new_fixture(L"root\\inner\\mutable.txt"));
    REQUIRE(create_new_fixture(L"root\\inner\\replacement.txt"));
    HANDLE before;
    FILE_ID_INFO old_id;
    REQUIRE(checked_open(inner, L"mutable.txt", FALSE, &before) == OPENED &&
            identity(before, &old_id));
    REQUIRE(read_fixture(inner, L"mutable.txt", &old_id, FALSE) == OPENED);
    /* Single-threaded barrier: replace the name after observing its identity,
       while the old handle is held so NTFS cannot reuse that object's ID. */
    case_start("identity-regular-barrier");
    REQUIRE(MoveFileW(L"root\\inner\\mutable.txt", L"root\\inner\\retired.txt"));
    REQUIRE(MoveFileW(L"root\\inner\\replacement.txt", L"root\\inner\\mutable.txt"));
    REQUIRE(read_fixture(inner, L"mutable.txt", &old_id, FALSE) == CHANGED);
    if (mode == NEGATIVE) {
        case_start("identity-link-barrier");
        REQUIRE(MoveFileW(L"root\\inner\\mutable.txt", L"root\\inner\\replacement.txt"));
        REQUIRE(install_replacement_link(inner, path));
        REQUIRE(read_fixture(inner, L"mutable.txt", &old_id, FALSE) == REPARSE);
    }
    CloseHandle(before);
    CloseHandle(inner);
    CloseHandle(root);
    CloseHandle(anchor);
    puts("in-process assertions complete; not independent FS-BOOT evidence");
    return 0;
}
