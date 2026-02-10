use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

#[tauri::command]
async fn load_dsm(app: tauri::AppHandle, url: String) -> Result<(), String> {
    // Close existing DSM window if it exists
    if let Some(window) = app.get_webview_window("dsm") {
        window.close().map_err(|e| e.to_string())?;
    }

    // Create new webview window for DSM
    WebviewWindowBuilder::new(
        &app,
        "dsm",
        WebviewUrl::External(url.parse().map_err(|e| format!("Invalid URL: {}", e))?),
    )
    .title("Synology DSM")
    .inner_size(1280.0, 900.0)
    .build()
    .map_err(|e| e.to_string())?;

    // Close the setup window
    if let Some(window) = app.get_webview_window("main") {
        window.close().map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .invoke_handler(tauri::generate_handler![load_dsm])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
