#if !defined(__linux__)
#error "This fixture probe requires Linux"
#else
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <linux/openat2.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

static int beneath(int dir, const char *path, unsigned long flags, unsigned mode)
{
    const struct open_how how = {
        .flags = flags | O_CLOEXEC,
        .mode = mode,
        .resolve = RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS | RESOLVE_NO_XDEV,
    };
    return (int)syscall(SYS_openat2, dir, path, &how, sizeof(how));
}

// Fixture names only, not a general path or Unicode policy.
static int component(const char *name)
{
    const size_t len = strspn(name, "abcdefghijklmnopqrstuvwxyz0123456789-");
    return len > 0 && len <= 32 && name[len] == '\0';
}

static int dir_at(int parent, const char *name)
{
    if (!component(name)) {
        errno = EINVAL;
        return -1;
    }
    return beneath(parent, name, O_PATH | O_DIRECTORY, 0);
}

static int must(int rc, const char *op)
{
    if (rc < 0) {
        perror(op);
        exit(EXIT_FAILURE);
    }
    return rc;
}

static int root_at(int anchor, const char *parent_name, const char *root_name)
{
    const int parent = dir_at(anchor, parent_name);
    if (parent < 0)
        return -1;
    const int root = dir_at(parent, root_name);
    const int err = root < 0 ? errno : 0;
    close(parent);
    if (err)
        errno = err;
    return root;
}

struct inspected {
    int parent, leaf; // Holding both descriptors prevents inode reuse in the comparison.
    struct stat dir_id, file_id;
};

static void release(const struct inspected *s)
{
    if (s->leaf >= 0)
        close(s->leaf);
    close(s->parent);
}

static int regular(const struct stat *st)
{
    if (!S_ISREG(st->st_mode))
        return EPERM;
    return st->st_nlink == 1 ? 0 : EMLINK;
}

static int inspect(int root, const char *sub, const char *name, struct inspected *s)
{
    if (!component(name))
        return EINVAL;
    s->parent = dir_at(root, sub);
    if (s->parent < 0)
        return errno;
    // O_PATH does not activate a FIFO or a device; classify before any content open.
    s->leaf = beneath(s->parent, name, O_PATH, 0);
    int err;
    if (s->leaf < 0 || fstat(s->parent, &s->dir_id) < 0 || fstat(s->leaf, &s->file_id) < 0)
        err = errno;
    else
        err = regular(&s->file_id);
    if (err)
        release(s);
    return err;
}

static int same(const struct stat *a, const struct stat *b)
{
    return a->st_dev == b->st_dev && a->st_ino == b->st_ino;
}

static int read_checked(int root, const char *sub, const char *name,
                        const struct inspected *before, const char *expected)
{
    struct inspected now;
    int err = inspect(root, sub, name, &now);
    if (err)
        return err;
    if (!same(&before->dir_id, &now.dir_id) || !same(&before->file_id, &now.file_id)) {
        release(&now);
        return ESTALE;
    }

    // Only run with these private, quiescent fixtures after the synchronous mutation.
    // Reopening by name is NOT safe against arbitrary concurrent type/identity swaps.
    char path[66]; // Two validated components, '/' and NUL.
    snprintf(path, sizeof(path), "%s/%s", sub, name);
    const int fd = beneath(root, path, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_NOCTTY, 0);
    struct stat opened;
    if (fd < 0 || fstat(fd, &opened) < 0)
        err = errno;
    else if ((err = regular(&opened)) == 0) {
        if (!same(&now.file_id, &opened)) {
            err = ESTALE;
        } else {
            char buf[32];
            const ssize_t n = read(fd, buf, sizeof(buf));
            const size_t len = strlen(expected);
            err = n < 0 ? errno : ((size_t)n == len && !memcmp(buf, expected, len) ? 0 : EIO);
        }
    }
    if (fd >= 0)
        close(fd);
    release(&now);
    return err;
}

static int probe(int root, const char *sub, const char *name, const char *expected)
{
    struct inspected before;
    int err = inspect(root, sub, name, &before);
    if (!err) {
        err = read_checked(root, sub, name, &before, expected);
        release(&before);
    }
    return err;
}

static void expect(const char *test, int result, int wanted)
{
    if (result != wanted) {
        fprintf(stderr, "%s: expected %d, got %d (%s)\n", test, wanted, result, strerror(result));
        exit(EXIT_FAILURE);
    }
    printf("%s: observed %d%s\n", test, result, result == 0 ? " (success)" : " (rejected)");
}

static int root_error(int fd)
{
    if (fd < 0)
        return errno;
    close(fd);
    return 0;
}

static int make_dir(int parent, const char *name)
{
    must(mkdirat(parent, name, 0700), name);
    return must(dir_at(parent, name), name);
}

static void make_file(int dir, const char *name, const char *bytes)
{
    const int fd = must(beneath(dir, name, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, 0600), name);
    if (write(fd, bytes, strlen(bytes)) != (ssize_t)strlen(bytes)) {
        fputs("short fixture write\n", stderr);
        exit(EXIT_FAILURE);
    }
    must(close(fd), "close fixture");
}

int main(void)
{
    char fixture[] = "fixtures.XXXXXX";
    if (!mkdtemp(fixture))
        must(-1, "mkdtemp");
    const int anchor = must(beneath(AT_FDCWD, fixture, O_PATH | O_DIRECTORY, 0), "fixture anchor/openat2");
    const int parent = make_dir(anchor, "parent");
    const int control = make_dir(anchor, "control");
    const int control_root = make_dir(control, "root");
    const int control_sub = make_dir(control_root, "sub");
    make_file(control_sub, "data", "authorized sentinel\n");
    close(control_sub);
    close(control_root);
    close(control);
    const int init_root = make_dir(parent, "root");
    const int sub = make_dir(init_root, "sub");
    make_file(sub, "data", "in-root data\n");
    make_file(sub, "shared", "hard-link fixture\n");
    must(linkat(sub, "shared", sub, "hard", 0), "make hard link");
    must(mkfifoat(sub, "fifo", 0600), "make FIFO");
    close(make_dir(sub, "directory"));
    must(symlinkat("../control/root", parent, "root-link"), "make root symlink");
    must(symlinkat("control", anchor, "parent-link"), "make ancestor symlink");
    must(symlinkat("../../control/root/sub", init_root, "sub-link"), "make directory symlink");
    must(symlinkat("../../../control/root/sub/data", sub, "file-link"), "make file symlink");
    close(init_root);
    close(parent);

    printf("fixture=%s pid=%jd\n", fixture, (intmax_t)getpid());
    const int authorized = must(root_at(anchor, "control", "root"), "authorize sentinel root");
    expect("positive-sentinel", probe(authorized, "sub", "data", "authorized sentinel\n"), 0);
    close(authorized);
    const int root = must(root_at(anchor, "parent", "root"), "authorize test root");
    expect("positive-in-root", probe(root, "sub", "data", "in-root data\n"), 0);
    expect("absolute", probe(root, "/", "data", ""), EINVAL);
    expect("parent-hop", probe(root, "..", "data", ""), EINVAL);
    expect("invalid-byte", probe(root, "sub", "\xff", ""), EINVAL);
    expect("root-symlink", root_error(root_at(anchor, "parent", "root-link")), ELOOP);
    expect("root-ancestor-symlink", root_error(root_at(anchor, "parent-link", "root")), ELOOP);
    expect("in-root-directory-symlink", probe(root, "sub-link", "data", ""), ELOOP);
    expect("in-root-file-symlink", probe(root, "sub", "file-link", ""), ELOOP);
    expect("hard-link", probe(root, "sub", "hard", ""), EMLINK);
    expect("fifo", probe(root, "sub", "fifo", ""), EPERM);
    expect("directory-as-file", probe(root, "sub", "directory", ""), EPERM);

    struct inspected before;
    make_file(sub, "replacement", "replacement\n");
    expect("target-inspect", inspect(root, "sub", "data", &before), 0);
    // Synchronous barrier: capture identities, complete both renames, then attempt access.
    must(renameat(sub, "data", sub, "parked"), "park target");
    must(renameat(sub, "replacement", sub, "data"), "replace target");
    expect("target-identity-change", read_checked(root, "sub", "data", &before, "replacement\n"), ESTALE);
    release(&before);

    expect("target-link-inspect", inspect(root, "sub", "data", &before), 0);
    must(renameat(sub, "data", sub, "replacement"), "park replacement");
    must(symlinkat("../../../control/root/sub/data", sub, "data"), "replace target with symlink");
    expect("target-symlink-replacement", read_checked(root, "sub", "data", &before,
                                                      "authorized sentinel\n"), ELOOP);
    release(&before);
    must(unlinkat(sub, "data", 0), "remove replacement symlink");
    must(renameat(sub, "replacement", sub, "data"), "restore regular target");

    const int alternate = make_dir(root, "alternate");
    expect("parent-inspect", inspect(root, "sub", "data", &before), 0);
    must(renameat(root, "sub", root, "parked-sub"), "park parent");
    // Move the same target inode so this case isolates the parent's identity check.
    must(renameat(sub, "data", alternate, "data"), "preserve target in replacement parent");
    must(renameat(root, "alternate", root, "sub"), "replace parent");
    expect("parent-identity-change", read_checked(root, "sub", "data", &before, "replacement\n"), ESTALE);
    release(&before);
    close(alternate);
    close(sub);
    close(root);
    close(anchor);
    return EXIT_SUCCESS;
}
#endif
