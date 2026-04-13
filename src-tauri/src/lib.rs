use log::{debug, error, info, warn};
use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

/// Monkey-patch browser console methods & add global error handlers to
/// bridge to rust for logging
const CONSOLE_BRIDGE_SCRIPT: &str = r#"
(function() {
    var levels = { log: 'info', info: 'info', debug: 'debug', warn: 'warn', error: 'error' };
    Object.keys(levels).forEach(function(method) {
        var original = console[method].bind(console);
        var rustLevel = levels[method];
        console[method] = function() {
            original.apply(console, arguments);
            var parts = [];
            for (var i = 0; i < arguments.length; i++) {
                try {
                    parts.push(typeof arguments[i] === 'string' ? arguments[i] : JSON.stringify(arguments[i]));
                } catch (_) {
                    parts.push(String(arguments[i]));
                }
            }
            try {
                window.__TAURI__.core.invoke('log_from_webview', { level: rustLevel, message: parts.join(' ') });
            } catch (_) {}
        };
    });

    window.addEventListener('error', function(e) {
        try {
            window.__TAURI__.core.invoke('log_from_webview', {
                level: 'error',
                message: 'Uncaught ' + e.message + ' at ' + (e.filename || '?') + ':' + (e.lineno || '?')
            });
        } catch (_) {}
    });

    window.addEventListener('unhandledrejection', function(e) {
        try {
            window.__TAURI__.core.invoke('log_from_webview', {
                level: 'error',
                message: 'Unhandled rejection: ' + (e.reason || e)
            });
        } catch (_) {}
    });
})();
"#;

#[tauri::command]
fn log_from_webview(level: String, message: String) {
    match level.as_str() {
        "debug" => debug!("[WebView] {}", message),
        "warn" => warn!("[WebView] {}", message),
        "error" => error!("[WebView] {}", message),
        _ => info!("[WebView] {}", message),
    }
}

#[tauri::command]
async fn load_dsm(app: tauri::AppHandle, url: String) -> Result<(), String> {
    info!("load_dsm called with URL: {}", url);

    // Check if we can reach the url before loading
    info!("Checking url: {}", url);
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(false)
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let response = client.head(&url).send().await.map_err(|e| {
        let msg = if e.is_connect() {
            format!("Connection failed: {}", e)
        } else if e.is_timeout() {
            format!("Connection timed out after 10s: {}", e)
        } else {
            format!("Request failed: {}", e)
        };
        error!("Pre-flight check failed for {}: {}", url, msg);
        msg
    })?;

    // Close existing DSM window if it exists
    if let Some(window) = app.get_webview_window("dsm") {
        debug!("Closing existing DSM window");
        window.close().map_err(|e| e.to_string())?;
    }

    // Create new webview window for DSM
    info!("Creating DSM webview window");
    let _window = WebviewWindowBuilder::new(
        &app,
        "dsm",
        WebviewUrl::External(url.parse().map_err(|e| format!("Invalid URL: {}", e))?),
    )
    .title("Synology DSM")
    .inner_size(1280.0, 900.0)
    .initialization_script(CONSOLE_BRIDGE_SCRIPT)
    .on_navigation(|url| {
        info!("DSM navigating to: {}", url);
        true
    })
    .on_page_load(|_window, payload| {
        use tauri::webview::PageLoadEvent;
        match payload.event() {
            PageLoadEvent::Started => info!("DSM page load started: {}", payload.url()),
            PageLoadEvent::Finished => info!("DSM page load finished: {}", payload.url()),
        }
    })
    .build()
    .map_err(|e| e.to_string())?;

    if let Some(window) = app.get_webview_window("main") {
        debug!("Closing main window");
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

    info!("reset_dsm_url called");

    let store = app.store("settings.json").map_err(|e| e.to_string())?;
    store.delete("nas_url");
    store.save().map_err(|e| e.to_string())?;

    if let Some(dsm_window) = app.get_webview_window("dsm") {
        debug!("Closing DSM window");
        dsm_window.close().map_err(|e| e.to_string())?;
    }

    if let Some(main_window) = app.get_webview_window("main") {
        debug!("Showing existing main window");
        main_window.show().map_err(|e| e.to_string())?;
        main_window.set_focus().map_err(|e| e.to_string())?;
    } else {
        info!("Creating new main window");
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
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir { file_name: None }),
                ])
                .level(log::LevelFilter::Debug)
                .timezone_strategy(TimezoneStrategy::UseLocal)
                .max_file_size(5_000_000)
                .rotation_strategy(RotationStrategy::KeepOne)
                .build(),
        )
        .plugin(tauri_plugin_store::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            load_dsm,
            close_active_dsm_window,
            reset_dsm_url,
            log_from_webview
        ])
        .setup(|app| {
            use tauri_plugin_store::StoreExt;

            info!("Application setup starting");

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

            app.on_menu_event(move |app, event| {
                match event.id().as_ref() {
                    "reset_url" => {
                        debug!("Menu: reset_url triggered");
                        let app_clone = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(e) = reset_dsm_url(app_clone).await {
                                error!("Failed to reset URL: {}", e);
                            }
                        });
                    }
                    "close_window" => {
                        debug!("Menu: close_window triggered");
                        if let Some(window) = app.get_webview_window("dsm") {
                            tauri::async_runtime::spawn(async move {
                                if let Err(e) = close_active_dsm_window(window).await {
                                    error!("Failed to close DSM window: {}", e);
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
                info!("Stored NAS URL found, loading DSM directly");
                let app_handle = app.handle().clone();

                tauri::async_runtime::spawn(async move {
                    if let Err(e) = load_dsm(app_handle, url).await {
                        error!("Failed to load DSM: {}", e);
                    }
                });
            } else {
                info!("No stored NAS URL, showing setup window");
                // No URL saved, show the setup window
                if let Some(window) = app.get_webview_window("main") {
                    window.show()?;
                }
            }

            info!("Application setup complete");
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| {
            use tauri::{RunEvent, WindowEvent};
            match event {
                RunEvent::Ready => info!("Application ready"),
                RunEvent::ExitRequested { .. } => info!("Exit requested"),
                RunEvent::WindowEvent { label, event, .. } => {
                    if label == "dsm" {
                        if let WindowEvent::Destroyed = event {
                            warn!("DSM window destroyed");
                        }
                    }
                }
                _ => {}
            }
        });
}
