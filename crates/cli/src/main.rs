use std::{env, ffi::OsStr, process::ExitCode};

use clap::{Command, error::ErrorKind};
use projectsight_core::linked_sqlite_version;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    let parsed = Command::new("projectsight")
        .about("Local-first project intelligence and code audit")
        .version(VERSION)
        .arg_required_else_help(true)
        .try_get_matches();

    match parsed {
        // In this flag-only bootstrap, a leading --version is the long-form
        // request. Let Clap decide whether to display a version before probing.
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
        Ok(_) => ExitCode::SUCCESS,
    }
}
