//! T01 IGN-03 only (docs/GITIGNORE_SPEC.md): bounded fixture read, then in-memory compilation.
//! This test owns the fixture handle; it does not test production root confinement or traversal.

use std::fs::{self, OpenOptions};
use std::hint::black_box;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use ignore::gitignore::{Gitignore, GitignoreBuilder};

const BOM: &[u8] = b"\xef\xbb\xbf";
const READ_LIMIT: usize = 64 * 1024;
const BENCH_RULES: usize = 512;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> io::Result<Self> {
        static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "projectsight-ign03-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self) -> PathBuf {
        self.0.join(".gitignore")
    }

    fn read_rules(&self, input: &[u8]) -> io::Result<Vec<u8>> {
        // Only this newly created fixture handle is read; no reopen by path or library IO.
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(self.path())?;
        file.write_all(input)?;
        file.rewind()?;
        let mut bytes = Vec::new();
        file.take((READ_LIMIT + 1) as u64).read_to_end(&mut bytes)?;
        if bytes.len() > READ_LIMIT {
            return Err(io::Error::other("fixture exceeds byte limit"));
        }
        Ok(bytes)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // Best-effort cleanup of owned names only (never recursive).
        let _ = fs::remove_file(self.path());
        let _ = fs::remove_dir(&self.0);
    }
}

fn compile(root: &Path, source: &Path, bytes: &[u8]) -> io::Result<Gitignore> {
    let text = std::str::from_utf8(bytes.strip_prefix(BOM).unwrap_or(bytes))
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let mut builder = GitignoreBuilder::new(root);
    builder.case_insensitive(false).map_err(io::Error::other)?;
    for (index, line) in text.lines().enumerate() {
        builder
            .add_line(Some(source.to_owned()), line)
            .map_err(|error| io::Error::other(format!("add_line line={}: {error}", index + 1)))?;
    }
    builder.build().map_err(io::Error::other)
}

#[test]
fn bom_and_plain_match_first_rule_and_keep_last_rule() -> io::Result<()> {
    let rules = "/子目录/首条.txt\n*.tmp\n!keep.tmp\n".as_bytes();
    for bom in [false, true] {
        let input = if bom {
            [BOM, rules].concat()
        } else {
            rules.to_vec()
        };
        let fixture = Fixture::new()?;
        let bytes = fixture.read_rules(&input)?;
        assert_eq!(bytes, input);
        let matcher = compile(&fixture.0, &fixture.path(), &bytes)?;
        let first = matcher.matched(fixture.0.join("子目录/首条.txt"), false);
        let wrong_depth = matcher.matched(fixture.0.join("nested/子目录/首条.txt"), false);
        let wrong_case = matcher.matched(fixture.0.join("子目录/首条.TXT"), false);
        let ordinary = matcher.matched(fixture.0.join("子目录/drop.tmp"), false);
        let conflict = matcher.matched(fixture.0.join("子目录/keep.tmp"), false);
        assert!(first.is_ignore());
        assert!(wrong_depth.is_none());
        assert!(wrong_case.is_none());
        assert!(ordinary.is_ignore());
        assert!(conflict.is_whitelist());
        println!(
            "IGN03 bom={bom} bytes={bytes:02x?} first=Ignore wrong_depth=None wrong_case=None ordinary=Ignore conflict=Whitelist"
        );
    }
    Ok(())
}

#[test]
fn rejects_whole_file_after_a_valid_prefix() -> io::Result<()> {
    let prefix = "/前缀.txt\n".as_bytes();
    let control = Fixture::new()?;
    let good = control.read_rules(prefix)?;
    let matcher = compile(&control.0, &control.path(), &good)?;
    assert!(
        matcher
            .matched(control.0.join("前缀.txt"), false)
            .is_ignore()
    );

    let fixture = Fixture::new()?;
    let input = [prefix, b"{unterminated\n"].concat();
    let bytes = fixture.read_rules(&input)?;
    assert_eq!(bytes, input);
    let error = compile(&fixture.0, &fixture.path(), &bytes).expect_err("no partial matcher");
    assert!(error.to_string().starts_with("add_line line=2:"), "{error}");
    println!("IGN03 bytes={bytes:02x?} prefix_control=Ignore rejected={error} matcher=None");
    Ok(())
}

fn bench_input(fixture: &Fixture) -> io::Result<Vec<u8>> {
    let mut input = BOM.to_vec();
    for index in 0..BENCH_RULES {
        writeln!(
            input,
            "/.generated/bucket-{index:04}/**/产物-{index:04}.tmp"
        )?;
    }
    let bytes = fixture.read_rules(&input)?;
    println!("IGN03 fixture=v1 rules={BENCH_RULES} bytes={}", bytes.len());
    Ok(bytes)
}

fn check_bench_match(fixture: &Fixture, matcher: &Gitignore) {
    assert!(
        matcher
            .matched(
                fixture.0.join(".generated/bucket-0511/deep/产物-0511.tmp"),
                false
            )
            .is_ignore()
    );
}

#[test]
#[ignore = "use scripts/measure_ignore_boot.ps1"]
fn measure_compile_time() -> io::Result<()> {
    let fixture = Fixture::new()?;
    let bytes = bench_input(&fixture)?;
    let source = fixture.path();
    // First compile in a fresh process, then five repeats; read, match and drop are untimed.
    for sample in 0..=5 {
        let start = Instant::now();
        let matcher = compile(&fixture.0, &source, &bytes)?;
        let elapsed_ns = start.elapsed().as_nanos();
        check_bench_match(&fixture, &matcher);
        let phase = if sample == 0 { "first" } else { "repeat" };
        println!("IGN03 phase={phase} sample={sample} elapsed_ns={elapsed_ns}");
    }
    Ok(())
}

fn measure_rss(compile_fixture: bool) -> io::Result<()> {
    let fixture = Fixture::new()?;
    let bytes = bench_input(&fixture)?;
    let matcher = if compile_fixture {
        let matcher = compile(&fixture.0, &fixture.path(), &bytes)?;
        check_bench_match(&fixture, &matcher);
        Some(matcher)
    } else {
        None
    };
    // The Windows parent queries the high-water mark while this child is still alive.
    if cfg!(windows) && std::env::var_os("PROJECTSIGHT_IGNORE_BOOT_RSS_WAIT").is_some() {
        println!("IGN03_RSS_READY");
        io::stdout().flush()?;
        io::stdin().read_line(&mut String::new())?;
    }
    black_box((&bytes, &matcher));
    Ok(())
}

#[test]
#[ignore = "use scripts/measure_ignore_boot.ps1"]
fn measure_rss_baseline() -> io::Result<()> {
    measure_rss(false)
}

#[test]
#[ignore = "use scripts/measure_ignore_boot.ps1"]
fn measure_rss_compile() -> io::Result<()> {
    measure_rss(true)
}
