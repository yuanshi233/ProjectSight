#![forbid(unsafe_code)]

mod preview;

use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, webview::NewWindowResponse};

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            preview::choose_preview_project,
            preview::start_preview_scan,
            preview::start_preview_duplicate_analysis,
            preview::cancel_preview_scan,
            preview::list_preview_history,
            preview::load_preview_report,
            preview::compare_preview_reports,
            preview::export_preview_report
        ])
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            if cfg!(windows) && projectsight_core::store::prepare_desktop_data_dir(&data_dir).is_err() {
                // Tauri also uses this directory for the WebView profile.
                const MESSAGE: &str = "无法准备 ProjectSight 应用数据目录。请检查本地 NTFS 应用数据目录的状态和权限后重试。";
                rfd::MessageDialog::new()
                    .set_title("ProjectSight")
                    .set_level(rfd::MessageLevel::Error)
                    .set_description(MESSAGE)
                    .show();
                return Err(std::io::Error::other(MESSAGE).into());
            }
            if !cfg!(windows) {
                std::fs::create_dir_all(&data_dir)?;
            }
            app.manage(preview::PreviewState::new(data_dir));
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("ProjectSight")
                .inner_size(1110.0, 760.0)
                .min_inner_size(700.0, 540.0)
                .devtools(false)
                .disable_drag_drop_handler()
                .on_navigation(|url| {
                    // WebView2 maps the embedded protocol to an HTTP origin; WebKit does not.
                    let entry = if cfg!(windows) {
                        "http://tauri.localhost/"
                    } else {
                        "tauri://localhost/"
                    };
                    url.as_str() == entry
                })
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .on_window_event(preview::on_window_event)
        .run(tauri::generate_context!())
}
