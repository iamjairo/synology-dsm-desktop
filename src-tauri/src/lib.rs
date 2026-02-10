use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

#[tauri::command]
async fn load_dsm(app: tauri::AppHandle, url: String) -> Result<(), String> {
    // Close existing DSM window if it exists
    if let Some(window) = app.get_webview_window("dsm") {
        window.close().map_err(|e| e.to_string())?;
    }

    // Create new webview window for DSM
    let window = WebviewWindowBuilder::new(
        &app,
        "dsm",
        WebviewUrl::External(url.parse().map_err(|e| format!("Invalid URL: {}", e))?),
    )
    .title("Synology DSM")
    .inner_size(1280.0, 900.0)
    .build()
    .map_err(|e| e.to_string())?;

    let app_handle = app.clone();
    let window_label = window.label().to_string();

    // I can't figure out how to do per-window shortcuts, so having to fall back to
    // regist
    window.on_window_event(move |event| {
        use tauri::WindowEvent;

        #[cfg(target_os = "macos")]
        let shortcut = "Cmd+W";
        #[cfg(not(target_os = "macos"))]
        let shortcut = "Ctrl+W";

        match event {
            WindowEvent::Focused(focused) => {
                if *focused {
                    let label_clone = window_label.clone();
                    if let Err(e) = app_handle.global_shortcut().on_shortcut(shortcut, move |app: &AppHandle, _shortcut, event| {
                        use tauri_plugin_global_shortcut::ShortcutState;
                        if event.state != ShortcutState::Released {
                            return;
                        }

                        if let Some(window) = app.get_webview_window(&label_clone) {
                            if let Err(e) = tauri::async_runtime::block_on(async {
                                close_active_dsm_window(window).await
                            }) {
                                eprintln!("[ERROR] Failed to close DSM window: {}", e);
                            }
                        }
                    }) {
                        eprintln!("[ERROR] Failed to register shortcut: {}", e);
                    }
                } else {
                    if let Err(e) = app_handle.global_shortcut().unregister(shortcut) {
                        eprintln!("[ERROR] Failed to unregister shortcut: {}", e);
                    }
                }
            }
            _ => {}
        }
    });

    // Close the setup window
    if let Some(window) = app.get_webview_window("main") {
        window.close().map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
async fn close_active_dsm_window(window: WebviewWindow) -> Result<(), String> {
    let script = r#"
        (async function() {
            try {
                if (window.SYNO && window.SYNO.SDS && window.SYNO.SDS.WindowMgr) {
                    const activeWindow = window.SYNO.SDS.WindowMgr.getActive();
                    if (activeWindow && activeWindow.close) {
                        await activeWindow.close();
                        return 'success';
                    }
                }
                return 'no_active_window';
            } catch (e) {
                console.error('[DEBUG] Error closing window:', e);
                return 'error: ' + e.message;
            }
        })();
    "#;

    window
        .eval(script)
        .map_err(|e| format!("Failed to execute script: {}", e))?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![load_dsm, close_active_dsm_window])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
