use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_projectsight"))
        .args(args)
        .output()
        .expect("run the headless ProjectSight binary")
}

#[test]
fn help_flags_write_usage_to_stdout() {
    for args in [&["-h"][..], &["--help"], &["--help", "--version"]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        let stdout = String::from_utf8(output.stdout).expect("UTF-8 help");
        assert!(stdout.contains("Usage: projectsight"), "{stdout}");
        assert!(stdout.contains("--version"), "{stdout}");
        assert!(!stdout.contains("SQLite "), "{stdout}");
    }
}

#[test]
fn version_flags_report_build_and_linkage() {
    let expected = format!("projectsight {}", env!("CARGO_PKG_VERSION"));
    let sqlite = projectsight_core::linked_sqlite_version().expect("query bundled SQLite");
    for (args, long) in [
        (&["-V"][..], false),
        (&["-V", "--version"][..], false),
        (&["--version"][..], true),
        (&["--version", "-V"][..], true),
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        let stdout = String::from_utf8(output.stdout).expect("UTF-8 version");
        let mut lines = stdout.lines();
        assert_eq!(lines.next(), Some(expected.as_str()));
        if long {
            let sqlite_line = format!("SQLite {sqlite}");
            assert_eq!(lines.next(), Some(sqlite_line.as_str()));
        }
        assert_eq!(lines.next(), None, "{stdout}");
    }
}

#[test]
fn rejects_unimplemented_commands() {
    for args in [&["scan", "."][..], &["scan", "--version"]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).expect("UTF-8 diagnostic");
        assert!(stderr.contains("scan"), "{stderr}");
        assert!(stderr.contains("--help"), "{stderr}");
    }
}
