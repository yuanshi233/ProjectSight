fn main() {
    println!("cargo:rerun-if-changed=../dist");
    let commands = &[
        "choose_preview_project",
        "start_preview_scan",
        "cancel_preview_scan",
        "list_preview_history",
        "load_preview_report",
        "export_preview_report",
    ];
    let manifest = tauri_build::AppManifest::new().commands(commands);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("build desktop command permissions");
}
