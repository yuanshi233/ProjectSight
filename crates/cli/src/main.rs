use clap::Command;
use projectsight_core::linked_sqlite_version;

fn main() {
    let version = env!("CARGO_PKG_VERSION");
    Command::new("projectsight")
        .about("Local-first project intelligence and code audit")
        .version(version)
        .long_version(format!("{version}\nSQLite {}", linked_sqlite_version()))
        .arg_required_else_help(true)
        .get_matches();
}
