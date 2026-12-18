//! Rusty Books — an offline-first personal e-book library and reader.

pub mod commands;
pub mod covers;
pub mod db;
pub mod error;
pub mod formats;
pub mod import;
pub mod models;
pub mod protocol;
pub mod state;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("rbook", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || responder.respond(protocol::handle(&app, &request)));
        })
        .setup(|app| {
            #[allow(unused_mut)]
            let mut data_dir = app.path().app_data_dir()?;
            // Debug builds only: isolated data dir + startup import for automated testing.
            #[cfg(debug_assertions)]
            if let Ok(d) = std::env::var("RB_DEV_DATA_DIR") {
                data_dir = std::path::PathBuf::from(d);
            }
            std::fs::create_dir_all(&data_dir)?;
            let state = state::AppState::new(data_dir)?;
            app.manage(state);
            #[cfg(debug_assertions)]
            if let Ok(p) = std::env::var("RB_DEV_IMPORT") {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    use tauri::Emitter;
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    let st = handle.state::<state::AppState>();
                    if let (Ok(conn), Ok(storage)) = (db::open(&st.db_path), st.storage()) {
                        import::run(&conn, &[p], &storage, &st.covers_dir, |pr| {
                            let _ = handle.emit("import-progress", pr);
                        });
                    }
                    let _ = handle.emit("library-changed", ());
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // While the window is in the background, ask WebView2 to trim its caches and memory.
            if let tauri::WindowEvent::Focused(focused) = event {
                if let Some(w) = window.app_handle().get_webview_window(window.label()) {
                    set_memory_target(&w, !*focused);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_library,
            commands::get_book,
            commands::get_settings,
            commands::set_setting,
            commands::import_paths,
            commands::supported_extensions,
            commands::update_metadata,
            commands::set_status,
            commands::set_favorite,
            commands::remove_books,
            commands::set_book_cover_from_file,
            commands::remove_book_cover,
            commands::apply_pdf_enrichment,
            commands::reveal_book,
            commands::create_collection,
            commands::update_collection,
            commands::delete_collection,
            commands::add_to_collection,
            commands::remove_from_collection,
            commands::reorder_collection,
            commands::set_series_number,
            commands::set_collection_cover_from_file,
            commands::remove_collection_cover,
            commands::open_book,
            commands::get_chapter,
            commands::save_progress,
            commands::list_bookmarks,
            commands::add_bookmark,
            commands::delete_bookmark,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Rusty Books");
}

#[cfg(windows)]
fn set_memory_target(w: &tauri::WebviewWindow, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;
    let _ = w.with_webview(move |pv| unsafe {
        let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
        // Older WebView2 runtimes lack ICoreWebView2_19; then this is simply skipped.
        if let Ok(core) = pv.controller().CoreWebView2() {
            if let Ok(c19) = core.cast::<ICoreWebView2_19>() {
                let _ = c19.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

#[cfg(not(windows))]
fn set_memory_target(_w: &tauri::WebviewWindow, _low: bool) {}
