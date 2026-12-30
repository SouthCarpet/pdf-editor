#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use pdf_editor_lib::app_state::AppState;
use pdf_editor_lib::commands::signatures::signature_directory;
use pdf_editor_lib::commands::startup::{pdf_paths_from_args, OPEN_PATHS_EVENT};
use pdf_editor_lib::commands::timed_save::{clear_base_copies_at_exit, EXIT_CLEANUP_LIMIT};
use pdf_editor_lib::commands::workspace::WORK_FILES_LEFT_EVENT;
use pdf_editor_lib::persistence::db::{create_pool, run_migrations};
use pdf_editor_lib::services::fonts::system_fonts;
use pdf_editor_lib::specta_builder;
use pdf_editor_lib::util::{
    crash_logger::{install_panic_hook, install_unhandled_exception_filter, TraceRing},
    job_progress::{JobEvents, JOB_PROGRESS_EVENT},
    logging::init_logging,
    paths::{base_copies_dir, db_path, logs_dir},
};
use std::sync::{Arc, OnceLock};
use tauri::{Emitter, Manager};

#[tokio::main]
async fn main() {
    // The uninstaller runs `pdf-editor.exe --remove-user-data ...` after the
    // user said Yes (packaging/pdf-editor.iss). Handle it before logging or
    // the database create any folder, then exit.
    if let Some(code) = pdf_editor_lib::util::uninstall_data::run_from_args(std::env::args()) {
        std::process::exit(code);
    }

    // Resolve logs_dir once up-front. If it fails we still try to limp on
    // with a `logs/` fallback so the panic hook has somewhere to write.
    let logs = logs_dir().unwrap_or_else(|e| {
        eprintln!("WARN: failed to resolve logs dir: {e:#}; falling back to ./logs");
        std::path::PathBuf::from("logs")
    });

    // Delta P: the ring buffer must exist before init_logging so the
    // RingLayer can be installed alongside the file/stdout layers, and
    // before install_panic_hook so the panic hook captures the same ring.
    let ring = TraceRing::new();

    let _guard = match init_logging(&logs, "info", ring.clone()) {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("WARN: failed to init logs: {e:#}");
            None
        }
    };

    // Delta P: install crash hooks BEFORE Tauri builder. The panic hook
    // chains the previous hook (set by Rust's std machinery); the SEH
    // filter is a no-op on non-Windows.
    install_panic_hook(logs.clone(), ring.clone());
    install_unhandled_exception_filter(logs.clone());

    // Delta G: init the rayon thread pool process-wide, leaving one core for
    // the Tauri/UI thread. `build_global` can only succeed once per process,
    // so we ignore failure (e.g. a test harness that already initialized it).
    rayon::ThreadPoolBuilder::new()
        .num_threads(num_cpus::get().saturating_sub(1).max(1))
        .build_global()
        .ok();

    let pool = create_pool(&db_path().expect("resolve db path"))
        .await
        .expect("open sqlite pool");
    run_migrations(&pool).await.expect("run db migrations");
    // A work folder of a tool run that stays tells the user so. The state
    // exists before the app handle, so the handle arrives in `setup`.
    let app_handle: Arc<OnceLock<tauri::AppHandle>> = Arc::default();
    let handle_for_notice = app_handle.clone();
    let base_copy_pool = pool.clone();
    let mut exit_pool = Some(pool.clone());
    let state = AppState::new(pool)
        .with_leftover_notice(Arc::new(move || {
            if let Some(app) = handle_for_notice.get() {
                let _ = app.emit_to("main", WORK_FILES_LEFT_EVENT, ());
            }
        }))
        .with_job_events(to_job_list(app_handle.clone()));

    let builder = specta_builder();

    // In dev, regenerate the TS bindings on every launch so they stay in sync.
    #[cfg(debug_assertions)]
    {
        let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.ts");
        let _ = builder.export(specta_typescript::Typescript::default(), out);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            let paths = pdf_paths_from_args(args, std::path::Path::new(&cwd));
            if !paths.is_empty() {
                let _ = app.emit_to("main", OPEN_PATHS_EVENT, paths);
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .manage(state)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            let _ = app_handle.set(app.handle().clone());
            match signature_directory(app.handle()) {
                Ok(dir) => app.state::<AppState>().set_library(dir),
                Err(error) => tracing::warn!("no folder for the saved stamps: {error}"),
            }
            // Work files older than 24 hours are left from a crash. Only the
            // first instance gets here, so a second launch deletes nothing.
            tauri::async_runtime::spawn_blocking(
                pdf_editor_lib::commands::workspace::clear_work_dir,
            );
            tauri::async_runtime::spawn(pdf_editor_lib::commands::timed_save::clear_base_copies(
                base_copy_pool,
            ));
            tauri::async_runtime::spawn_blocking(
                pdf_editor_lib::commands::update::clear_old_installers,
            );
            tauri::async_runtime::spawn_blocking(
                pdf_editor_lib::commands::tessdata::clear_language_parts,
            );
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        // The exit event comes after the last window closes and after
        // `app.exit`. A second launch ends in the single-instance plugin,
        // before the run loop, so it never gets here.
        .run(move |_app, event| match event {
            // The window is there. The first read of the installed fonts
            // takes about a second, so it is done before a user opens a
            // font list. A failure shows when a list asks again.
            tauri::RunEvent::Ready => {
                tauri::async_runtime::spawn_blocking(|| {
                    if let Err(error) = system_fonts().current() {
                        tracing::warn!("could not read the installed fonts: {error:#}");
                    }
                });
            }
            tauri::RunEvent::Exit => {
                if let Ok(dir) = base_copies_dir() {
                    clear_base_copies_at_exit(&mut exit_pool, dir, EXIT_CLEANUP_LIMIT);
                }
            }
            _ => {}
        });

    drop(_guard);
}

/// Sends what the running jobs say to the window.
fn to_job_list(app_handle: Arc<OnceLock<tauri::AppHandle>>) -> JobEvents {
    Arc::new(move |event| {
        if let Some(app) = app_handle.get() {
            let _ = app.emit_to("main", JOB_PROGRESS_EVENT, event);
        }
    })
}
