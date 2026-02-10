use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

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

#[tauri::command]
async fn reset_dsm_url(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_store::StoreExt;

    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    store.delete("nas_url");
    store.save().map_err(|e| e.to_string())?;

    if let Some(dsm_window) = app.get_webview_window("dsm") {
        dsm_window.close().map_err(|e| e.to_string())?;
    }

    if let Some(main_window) = app.get_webview_window("main") {
        main_window.show().map_err(|e| e.to_string())?;
        main_window.set_focus().map_err(|e| e.to_string())?;
    } else {
        WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::App("index.html".into()))
            .title("Synology DSM Setup")
            .inner_size(600.0, 400.0)
            .center()
            .build()
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            load_dsm,
            close_active_dsm_window,
            reset_dsm_url
        ])
        .setup(|app| {
            use tauri_plugin_store::StoreExt;

            let reset_item =
                MenuItemBuilder::with_id("reset_url", "Change NAS Address...").build(app)?;

            let app_menu = SubmenuBuilder::new(app, "Synology DSM")
                .item(&reset_item)
                .separator()
                .quit()
                .build()?;

            let close_window_item = MenuItemBuilder::with_id("close_window", "Close Window")
                .accelerator("CmdOrCtrl+W")
                .build(app)?;

            let window_menu = SubmenuBuilder::new(app, "Window")
                .item(&close_window_item)
                .build()?;

            // Without adding an explicit edit menu copy/paste doesn't work, annoyingly breaking
            // the ability to paste in a DSM url
            let edit_menu = SubmenuBuilder::new(app, "Edit")
                .cut()
                .copy()
                .paste()
                .separator()
                .select_all()
                .build()?;

            let menu = MenuBuilder::new(app)
                .item(&app_menu)
                .item(&edit_menu)
                .item(&window_menu)
                .build()?;

            app.set_menu(menu)?;

            let app_handle = app.handle().clone();
            app.on_menu_event(move |app, event| {
                match event.id().as_ref() {
                    "reset_url" => {
                        let app_clone = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(e) = reset_dsm_url(app_clone).await {
                                eprintln!("[ERROR] Failed to reset URL: {}", e);
                            }
                        });
                    }
                    "close_window" => {
                        if let Some(window) = app.get_webview_window("dsm") {
                            tauri::async_runtime::spawn(async move {
                                if let Err(e) = close_active_dsm_window(window).await {
                                    eprintln!("[ERROR] Failed to close DSM window: {}", e);
                                }
                            });
                        }
                    }
                    // Predefined items handled by tauri
                    _ => {}
                }
            });

            // Check if NAS URL is already saved
            let store = app.store("settings.json")?;

            if let Some(url) = store
                .get("nas_url")
                .and_then(|v| v.as_str().map(|s| s.to_string()))
            {
                // URL exists, load DSM directly
                let app_handle = app.handle().clone();

                tauri::async_runtime::spawn(async move {
                    if let Err(e) = load_dsm(app_handle, url).await {
                        eprintln!("[ERROR] Failed to load DSM: {}", e);
                    }
                });
            } else {
                // No URL saved, show the setup window
                if let Some(window) = app.get_webview_window("main") {
                    window.show()?;
                }
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
