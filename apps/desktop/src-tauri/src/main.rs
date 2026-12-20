#![forbid(unsafe_code)]

use tauri::{WebviewUrl, WebviewWindowBuilder, webview::NewWindowResponse};

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("ProjectSight — T01 工程骨架")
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
        .run(tauri::generate_context!())
}
