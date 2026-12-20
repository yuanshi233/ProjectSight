//! T01 IGN-03: real Linux fixture handles, bounded read, then in-memory matcher.

#[cfg(not(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_env = "gnu",
    target_pointer_width = "64"
)))]
#[test]
#[ignore = "NOT TESTED: restricted IGN-03 fixture requires Linux x86_64 GNU; no fallback"]
fn ign03_restricted_fixture_unavailable() {
    panic!("restricted IGN-03 fixture unavailable; do not count this platform as tested");
}

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_env = "gnu",
    target_pointer_width = "64"
))]
#[path = "../../../tests/ign-03/linux.rs"]
mod linux;

#[cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_env = "gnu",
    target_pointer_width = "64"
))]
mod native {
    use std::hint::black_box;
    use std::io::{self, Write};
    use std::path::Path;
    use std::time::Instant;

    use super::linux::{self, Fixture};
    use ignore::gitignore::{Gitignore, GitignoreBuilder};

    const BOM: &[u8] = b"\xef\xbb\xbf";
    const BENCH_RULES: usize = 512;

    #[test]
    fn confined_read_rejects_boundary_and_identity_changes() -> io::Result<()> {
        linux::boundary_observations()
    }

    #[test]
    fn confined_read_enforces_exact_byte_limit() -> io::Result<()> {
        linux::byte_limit_observations()
    }

    fn compile(root: &Path, source: &Path, bytes: &[u8]) -> io::Result<Gitignore> {
        let text = std::str::from_utf8(bytes.strip_prefix(BOM).unwrap_or(bytes))
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let mut builder = GitignoreBuilder::new(root);
        builder.case_insensitive(false).map_err(io::Error::other)?;
        for (index, line) in text.lines().enumerate() {
            builder
                .add_line(Some(source.to_owned()), line)
                .map_err(|error| {
                    io::Error::other(format!("add_line line={}: {error}", index + 1))
                })?;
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
            let matcher = compile(&fixture.rules_dir(), &fixture.path(), &bytes)?;
            let first = matcher.matched(fixture.rules_dir().join("子目录/首条.txt"), false);
            let wrong_depth =
                matcher.matched(fixture.rules_dir().join("nested/子目录/首条.txt"), false);
            let wrong_case = matcher.matched(fixture.rules_dir().join("子目录/首条.TXT"), false);
            let ordinary = matcher.matched(fixture.rules_dir().join("子目录/drop.tmp"), false);
            let conflict = matcher.matched(fixture.rules_dir().join("子目录/keep.tmp"), false);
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
        let matcher = compile(&control.rules_dir(), &control.path(), &good)?;
        assert!(
            matcher
                .matched(control.rules_dir().join("前缀.txt"), false)
                .is_ignore()
        );

        let fixture = Fixture::new()?;
        let input = [prefix, b"{unterminated\n"].concat();
        let bytes = fixture.read_rules(&input)?;
        assert_eq!(bytes, input);
        let error =
            compile(&fixture.rules_dir(), &fixture.path(), &bytes).expect_err("no partial matcher");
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
                    fixture
                        .rules_dir()
                        .join(".generated/bucket-0511/deep/产物-0511.tmp"),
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
        let root = fixture.rules_dir();
        let source = fixture.path();
        // First compile in a fresh process, then five repeats; read, match and drop are untimed.
        for sample in 0..=5 {
            let start = Instant::now();
            let matcher = compile(&root, &source, &bytes)?;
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
            let matcher = compile(&fixture.rules_dir(), &fixture.path(), &bytes)?;
            check_bench_match(&fixture, &matcher);
            Some(matcher)
        } else {
            None
        };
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
}
