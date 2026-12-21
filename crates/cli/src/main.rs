use std::{
    env,
    ffi::OsStr,
    path::{Component, Path, PathBuf},
    process::ExitCode,
};

use clap::{Arg, ArgMatches, Command, error::ErrorKind, value_parser};
use projectsight_core::{ScanOptions, ScanReport, linked_sqlite_version, report, scan};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn cli() -> Command {
    let limits = [
        ("max-files", "Maximum number of files to visit"),
        ("max-bytes", "Maximum total size of visited files in bytes"),
        (
            "max-file-bytes",
            "Maximum size of an individual file in bytes",
        ),
        (
            "max-text-bytes",
            "Maximum bytes read from an individual text file",
        ),
        ("max-findings", "Maximum number of findings to retain"),
        (
            "max-line-length",
            "Maximum line length before reporting a finding",
        ),
        ("max-depth", "Maximum directory depth below the scan root"),
    ];
    let mut scan_command = Command::new("scan")
        .about("Scan a local directory without modifying it")
        .arg(
            Arg::new("path")
                .value_name("PATH")
                .required(true)
                .value_parser(value_parser!(PathBuf)),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .help("Write the JSON report to stdout")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            Arg::new("output")
                .long("output")
                .value_name("FILE")
                .help("Write the JSON report to FILE instead of stdout")
                .value_parser(value_parser!(PathBuf)),
        );
    let mut analyze_command = Command::new("analyze")
        .about("Scan a local directory and verify exact duplicate text files")
        .arg(
            Arg::new("path")
                .value_name("PATH")
                .required(true)
                .value_parser(value_parser!(PathBuf)),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .help("Write the JSON analysis to stdout")
                .conflicts_with("format")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            Arg::new("format")
                .long("format")
                .value_name("FORMAT")
                .help("Select text or json output")
                .value_parser(["text", "json"]),
        )
        .arg(
            Arg::new("output")
                .long("output")
                .value_name("FILE")
                .help("Write the JSON analysis to FILE instead of stdout")
                .value_parser(value_parser!(PathBuf)),
        );
    for (name, help) in limits {
        let parser: fn(&str) -> Result<usize, std::num::ParseIntError> = str::parse;
        scan_command = scan_command.arg(
            Arg::new(name)
                .long(name)
                .value_name("N")
                .help(help)
                .value_parser(parser),
        );
        analyze_command = analyze_command.arg(
            Arg::new(name)
                .long(name)
                .value_name("N")
                .help(help)
                .value_parser(parser),
        );
    }

    Command::new("projectsight")
        .about("Local-first project intelligence and code audit")
        .version(VERSION)
        .arg_required_else_help(true)
        .subcommand(scan_command)
        .subcommand(analyze_command)
}

fn option(matches: &ArgMatches, name: &str, default: usize) -> usize {
    matches.get_one::<usize>(name).copied().unwrap_or(default)
}

fn absolute(path: &Path) -> Result<PathBuf, std::io::Error> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir()?.join(path)
    };
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "parent traversal ('..') is not allowed in command paths",
        ));
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => unreachable!("checked above"),
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                normalized.push(component.as_os_str());
            }
        }
    }
    Ok(normalized)
}

fn print_summary(report: &ScanReport, operation: &str) {
    let summary = &report.summary;
    println!("ProjectSight {} {operation}", report.tool_version);
    println!(
        "Status: {}",
        if summary.complete {
            "complete"
        } else {
            "incomplete"
        }
    );
    println!("Directories: {}", summary.directories);
    println!(
        "Files: {} ({} text, {} binary, {} unreadable)",
        summary.files, summary.text_files, summary.binary_files, summary.unreadable_files
    );
    println!("Bytes: {}", summary.bytes);
    println!("Physical lines: {}", summary.physical_lines);
    println!("Skipped entries: {}", summary.skipped_entries);
    println!("Findings: {}", summary.findings);
    for finding in &report.findings {
        println!(
            "{}:{}: {} [{}] {}",
            finding.path, finding.line, finding.severity, finding.rule_id, finding.message
        );
    }
    println!("Errors: {}", summary.errors);
    for error in &report.errors {
        eprintln!("error: {error}");
    }
    for limitation in &report.limitations {
        eprintln!("warning: {limitation}");
    }
}

fn command_paths(matches: &ArgMatches) -> Result<(PathBuf, Option<PathBuf>), std::io::Error> {
    let root = absolute(
        matches
            .get_one::<PathBuf>("path")
            .expect("required by Clap"),
    )?;
    let output = matches
        .get_one::<PathBuf>("output")
        .map(|path| absolute(path))
        .transpose()?;
    Ok((root, output))
}

fn scan_options(matches: &ArgMatches) -> ScanOptions {
    let defaults = ScanOptions::default();
    ScanOptions {
        max_files: option(matches, "max-files", defaults.max_files),
        max_bytes: option(
            matches,
            "max-bytes",
            usize::try_from(defaults.max_bytes).unwrap_or(usize::MAX),
        ) as u64,
        max_file_bytes: option(
            matches,
            "max-file-bytes",
            usize::try_from(defaults.max_file_bytes).unwrap_or(usize::MAX),
        ) as u64,
        max_text_bytes: option(
            matches,
            "max-text-bytes",
            usize::try_from(defaults.max_text_bytes).unwrap_or(usize::MAX),
        ) as u64,
        max_findings: option(matches, "max-findings", defaults.max_findings),
        max_line_length: option(matches, "max-line-length", defaults.max_line_length),
        max_depth: option(matches, "max-depth", defaults.max_depth),
    }
}

fn run_scan(matches: &ArgMatches) -> ExitCode {
    let (root, output) = match command_paths(matches) {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("error: cannot make a command path absolute: {error}");
            return ExitCode::from(2);
        }
    };
    let options = scan_options(matches);

    let report = match scan::scan_directory_with_output(&root, &options, output.as_deref()) {
        Ok(report) => report,
        Err(error) if error.is_input_error() || error.code == "invalid_path" => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(3);
        }
    };

    if let Some(path) = output {
        if let Err(error) = report::write_report(&path, &report) {
            eprintln!("error: {error}");
            return ExitCode::from(3);
        }
        if !matches.get_flag("json") {
            eprintln!("Report written to {}", path.display());
        }
    } else if matches.get_flag("json") {
        match report::to_json_pretty(&report) {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("error: {error}");
                return ExitCode::from(3);
            }
        }
    } else {
        print_summary(&report, "scan");
    }

    if report.has_errors() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn print_duplicate_summary(analysis: &projectsight_core::scan::DuplicateAnalysisReport) {
    print_summary(&analysis.report, "analyze");
    println!("Duplicate groups: {}", analysis.report.duplicates.len());
    println!(
        "Logical duplicate bytes: {}",
        analysis.logical_duplicate_bytes
    );
    for group in &analysis.report.duplicates {
        println!(
            "Duplicate group: {} bytes, {} members, SHA-256 {}",
            group.size,
            group.members.len(),
            group.sha256_hex()
        );
        for member in &group.members {
            println!("  {member}");
        }
    }
}

fn run_analyze(matches: &ArgMatches) -> ExitCode {
    let (root, output) = match command_paths(matches) {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("error: cannot make a command path absolute: {error}");
            return ExitCode::from(2);
        }
    };
    let options = scan_options(matches);
    let analysis =
        match scan::analyze_exact_duplicates_with_output(&root, &options, output.as_deref()) {
            Ok(analysis) => analysis,
            Err(error) if error.is_input_error() || error.code == "invalid_path" => {
                eprintln!("error: {error}");
                return ExitCode::from(2);
            }
            Err(error) => {
                eprintln!("error: {error}");
                return ExitCode::from(3);
            }
        };
    let json = matches.get_flag("json")
        || matches
            .get_one::<String>("format")
            .is_some_and(|format| format == "json");
    if let Some(path) = output {
        if let Err(error) = report::write_json_new(&path, &analysis) {
            eprintln!("error: {error}");
            return ExitCode::from(3);
        }
        if !json {
            eprintln!("Analysis written to {}", path.display());
        }
    } else if json {
        match report::to_json_pretty_value(&analysis) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("error: {error}");
                return ExitCode::from(3);
            }
        }
    } else {
        print_duplicate_summary(&analysis);
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let parsed = cli().try_get_matches();

    match parsed {
        Err(error)
            if error.kind() == ErrorKind::DisplayVersion
                && env::args_os().nth(1).as_deref() == Some(OsStr::new("--version")) =>
        {
            match linked_sqlite_version() {
                Ok(sqlite) => {
                    println!("{error}SQLite {sqlite}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("error: {error}");
                    ExitCode::from(3)
                }
            }
        }
        Err(error) => error.exit(),
        Ok(matches) => match matches.subcommand() {
            Some(("scan", matches)) => run_scan(matches),
            Some(("analyze", matches)) => run_analyze(matches),
            _ => unreachable!("Clap rejects unsupported command lines"),
        },
    }
}
