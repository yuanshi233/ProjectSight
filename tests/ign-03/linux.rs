// Test-only Linux x86_64 GNU backend for an owned, quiescent /var/tmp fixture.
use std::ffi::{CString, c_int, c_long};
use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const O_DIRECTORY: u64 = 0o200000;
const O_PATH: u64 = 0o10000000;
const O_CLOEXEC: u64 = 0o2000000;
const O_NOCTTY: u64 = 0o400;
const O_NONBLOCK: u64 = 0o4000;
const RESOLVE_NO_XDEV: u64 = 0x01;
const RESOLVE_NO_SYMLINKS: u64 = 0x04; // Also rejects magic links.
const RESOLVE_BENEATH: u64 = 0x08;
const SYS_OPENAT2: c_long = 437;
const ELOOP: i32 = 40;
const CHANGED: &str = "fixture identity or metadata changed before reading";
const EXT_SUPER_MAGIC: c_long = 0xef53;
const LIMIT: usize = 64 * 1024;

#[repr(C)]
struct OpenHow {
    flags: u64,
    mode: u64,
    resolve: u64,
}

// Linux x86_64 GNU sys/vfs.h struct statfs: 15 eight-byte slots (including fsid_t).
#[repr(C)]
struct StatFs {
    fs_type: c_long,
    rest: [c_long; 14],
}

unsafe extern "C" {
    fn syscall(number: c_long, ...) -> c_long;
    fn fstatfs(fd: c_int, output: *mut StatFs) -> c_int;
}

fn beneath(parent: &File, path: &str, flags: u64) -> io::Result<File> {
    // Only the short ASCII fixture names created by this test are supported.
    if path.split('/').any(|part| {
        part.is_empty()
            || matches!(part, "." | "..")
            || part.len() > 64
            || !part
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || b".-_".contains(&ch))
    }) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid fixture component",
        ));
    }
    let path = CString::new(path).expect("validated ASCII path");
    let how = OpenHow {
        flags: flags | O_CLOEXEC,
        mode: 0,
        resolve: RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS | RESOLVE_NO_XDEV,
    };
    // SAFETY: stable x86_64 Linux ABI; both pointers live during the syscall.
    let fd = unsafe {
        syscall(
            SYS_OPENAT2,
            parent.as_raw_fd(),
            path.as_ptr(),
            &raw const how,
            size_of::<OpenHow>(),
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful openat2 returns a new, owned fd.
    Ok(unsafe { File::from_raw_fd(fd as c_int) })
}

fn fixture_base() -> io::Result<File> {
    let slash = File::open("/")?; // Process namespace anchor, never a rules content open.
    let base = beneath(&slash, "var/tmp", O_PATH | O_DIRECTORY)?;
    let meta = base.metadata()?;
    if meta.uid() != 0 || meta.mode() & 0o1000 == 0 {
        return Err(io::Error::other(
            "fixture requires root-owned sticky /var/tmp",
        ));
    }
    let mut stat = StatFs {
        fs_type: 0,
        rest: [0; 14],
    };
    // SAFETY: x86_64 GNU statfs layout above; output storage is writable.
    if unsafe { fstatfs(base.as_raw_fd(), &raw mut stat) } != 0 {
        return Err(io::Error::last_os_error());
    }
    if stat.fs_type != EXT_SUPER_MAGIC {
        return Err(io::Error::other(
            "fixture requires an ext filesystem on the root mount",
        ));
    }
    Ok(base)
}

fn stamp(file: &File) -> io::Result<Metadata> {
    let stat = file.metadata()?;
    if !stat.is_file() || stat.nlink() != 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "fixture is not a single-link regular file",
        ));
    }
    Ok(stat)
}

fn unchanged(a: &Metadata, b: &Metadata) -> bool {
    (
        a.dev(),
        a.ino(),
        a.len(),
        a.mtime(),
        a.mtime_nsec(),
        a.ctime(),
        a.ctime_nsec(),
    ) == (
        b.dev(),
        b.ino(),
        b.len(),
        b.mtime(),
        b.mtime_nsec(),
        b.ctime(),
        b.ctime_nsec(),
    )
}

struct Root(File);

impl Root {
    fn open(parent: &File, name: &str) -> io::Result<Self> {
        beneath(parent, name, O_PATH | O_DIRECTORY).map(Self)
    }

    fn inspect(&self, path: &str) -> io::Result<Inspected> {
        let handle = beneath(&self.0, path, O_PATH)?;
        let stat = stamp(&handle)?;
        Ok(Inspected {
            _handle: handle,
            stat,
        })
    }

    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        self.read_checked(path, self.inspect(path)?)
    }

    fn read_checked(&self, path: &str, expected: Inspected) -> io::Result<Vec<u8>> {
        let current = self.inspect(path)?;
        if !unchanged(&expected.stat, &current.stat) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CHANGED));
        }
        // The private fixture is quiescent after its deliberate synchronous mutations.
        // Reopening by name is NOT a general reader for concurrent untrusted object swaps.
        let file = beneath(&self.0, path, O_NONBLOCK | O_NOCTTY)?;
        let before = stamp(&file)?;
        if !unchanged(&current.stat, &before) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, CHANGED));
        }
        let mut bytes = Vec::new();
        (&file).take((LIMIT + 1) as u64).read_to_end(&mut bytes)?;
        if bytes.len() > LIMIT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "fixture exceeds byte limit",
            ));
        }
        if bytes.len() as u64 != before.len() || !unchanged(&before, &stamp(&file)?) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "fixture changed during reading",
            ));
        }
        Ok(bytes)
    }
}

struct Inspected {
    _handle: File, // Pins the inspected inode through the subsequent open/identity check.
    stat: Metadata,
}

const RULES: &str = "rules/.gitignore";

pub(super) struct Fixture {
    dir: PathBuf,
    root: Root,
}

impl Fixture {
    pub(super) fn new() -> io::Result<Self> {
        static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
        let base = fixture_base()?;
        let name = format!(
            "projectsight-ign03-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        );
        let dir = Path::new("/var/tmp").join(&name);
        // Setup only: a fresh private directory under the already validated sticky parent.
        // Never open a pre-existing name for fixture writes.
        DirBuilder::new().mode(0o700).create(&dir)?;
        let root = Root::open(&base, &name);
        let fixture = match root {
            Ok(root) => Self { dir, root },
            Err(error) => {
                let _ = fs::remove_dir(dir);
                return Err(error);
            }
        };
        fs::create_dir(fixture.rules_dir())?;
        Ok(fixture)
    }

    pub(super) fn rules_dir(&self) -> PathBuf {
        self.dir.join("rules")
    }

    pub(super) fn path(&self) -> PathBuf {
        self.dir.join(RULES)
    }

    pub(super) fn read_rules(&self, input: &[u8]) -> io::Result<Vec<u8>> {
        write_fixture(&self.path(), input)?;
        self.root.read(RULES)
    }
}

fn write_fixture(path: &Path, bytes: &[u8]) -> io::Result<()> {
    OpenOptions::new()
        .mode(0o600)
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(bytes)
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // Remove known leaves only. Link entries are unlinked, never followed.
        for name in [RULES, "rules/retired", "rules/link", "rules/hard", "hop"] {
            let _ = fs::remove_file(self.dir.join(name));
        }
        let _ = fs::remove_dir(self.rules_dir());
        let _ = fs::remove_dir(&self.dir);
    }
}

pub(super) fn boundary_observations() -> io::Result<()> {
    let fixture = Fixture::new()?;
    let outside = Fixture::new()?; // Sibling, never the target of content open/read by this test.
    assert_eq!(fixture.read_rules(b"/ok\n")?, b"/ok\n");
    write_fixture(&outside.path(), b"synthetic outside sibling")?;

    let escaped = format!(
        "../{}/{RULES}",
        outside.dir.file_name().unwrap().to_string_lossy()
    );
    assert_eq!(
        fixture.root.read(&escaped).unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );
    assert_eq!(
        fixture
            .root
            .read(outside.path().to_str().unwrap())
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidInput
    );

    symlink(outside.path(), fixture.rules_dir().join("link"))?;
    symlink(&outside.dir, fixture.dir.join("hop"))?;
    for path in ["rules/link", "hop/rules/.gitignore"] {
        assert_eq!(
            fixture.root.read(path).unwrap_err().raw_os_error(),
            Some(ELOOP)
        );
    }
    let name = fixture.dir.file_name().unwrap().to_str().unwrap();
    let base = fixture_base()?;
    for path in [format!("{name}/hop"), format!("{name}/hop/rules")] {
        match Root::open(&base, &path) {
            Err(error) => assert_eq!(error.raw_os_error(), Some(ELOOP)),
            Ok(_) => panic!("accepted a linked root or ancestor"),
        }
    }
    let hard = fixture.rules_dir().join("hard");
    fs::hard_link(fixture.path(), &hard)?;
    assert_eq!(
        fixture.root.read("rules/hard").unwrap_err().to_string(),
        "fixture is not a single-link regular file"
    );
    fs::remove_file(hard)?;
    println!(
        "IGN03 confined positive_read=4 absolute=InvalidInput parent=InvalidInput file_link=ELOOP dir_link=ELOOP root_link=ELOOP ancestor_link=ELOOP hard_link=InvalidData"
    );

    // Synchronous, same length and content; the old inode remains pinned by `inspected`.
    let inspected = fixture.root.inspect(RULES)?;
    fs::rename(fixture.path(), fixture.rules_dir().join("retired"))?;
    write_fixture(&fixture.path(), b"/ok\n")?;
    let error = fixture.root.read_checked(RULES, inspected).unwrap_err();
    assert_eq!(error.to_string(), CHANGED);
    assert_eq!(fixture.root.read(RULES)?, b"/ok\n"); // New identity alone is readable.
    println!("IGN03 confined equal_replacement=InvalidData before_read fresh_identity=read");
    Ok(())
}

pub(super) fn byte_limit_observations() -> io::Result<()> {
    let exact = vec![b'\n'; LIMIT];
    assert_eq!(Fixture::new()?.read_rules(&exact)?, exact);
    let error = Fixture::new()?
        .read_rules(&vec![b'\n'; LIMIT + 1])
        .unwrap_err();
    assert_eq!(error.to_string(), "fixture exceeds byte limit");
    println!("IGN03 bounded exact_bytes={LIMIT} oversize=InvalidData");
    Ok(())
}
