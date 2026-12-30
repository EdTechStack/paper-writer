//! Paper Writer Tauri host.

pub mod app_icon;
pub mod browser_helper;
pub mod caption;
pub mod cli;
pub mod commands;
pub mod crash;
pub mod devinput;
pub mod edit_keys;
pub mod events;
pub mod graphics;
pub mod keyboard_layout;
pub mod logging;
pub mod menu;
pub mod migrate_legacy;
pub mod notify;
pub mod probe;
pub mod schemes;
pub mod services;
pub mod single_instance;
pub mod smoke;
pub mod smoke_latex;
pub mod smoke_write;
pub mod snapshot;
pub mod state;
pub mod window;

use tauri::Manager;
use tauri_specta::{collect_commands, collect_events};

use crate::cli::Cli;
use crate::state::AppState;

/// Single registry of every command and event. `export-bindings` (`cargo bindings`) uses it to
/// write `ui/src/ipc/bindings.ts`; `run()` uses it for the invoke handler.
pub fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        // Byte counts (u64) are far below 2^53; plain JS numbers are fine.
        .dangerously_cast_bigints_to_number()
        .disable_serde_phases()
        .commands(collect_commands![
            commands::app::app_bootstrap,
            commands::app::graphics_status,
            commands::app::app_restart,
            // Issue 7
            commands::about::app_about,
            commands::about::app_acknowledgements,
            commands::about::help_bug_report_url,
            commands::about::help_page_url,
            commands::about::about_window_open,
            commands::about::acknowledgements_window_open,
            commands::updater::updater_status,
            commands::updater::updater_check,
            commands::updater::updater_restart,
            commands::app::app_bootstrap_cache,
            commands::app::app_ready,
            commands::app::app_interactive,
            commands::app::caption_place,
            caption::caption_layout,
            caption::caption_double_click,
            caption::caption_window_state,
            caption::caption_window_menu,
            caption::caption_window_surface,
            commands::app::edit_press_key,
            commands::app::dev_screen_ready,
            commands::app::dev_log,
            commands::app::dev_native_drag,
            commands::app::dev_e2e_result,
            commands::app::dev_key,
            commands::app::dev_typing_report,
            commands::app::dev_probe_stats,
            commands::app::dev_probe_autosave,
            snapshot::dev_a11y_target,
            snapshot::dev_a11y_report,
            // Issue 5: performance scripts + Perf HUD (dev only)
            commands::perf::dev_perf_config,
            commands::perf::dev_perf_stats,
            commands::perf::dev_perf_report,
            commands::settings::settings_get,
            // Issue 5: crash reports + repairs ("Show log", repair banner)
            crash::crash_pending,
            crash::crash_dismiss,
            crash::crash_report_ui,
            crash::crash_open_logs,
            commands::recovery::recovery_repairs,
            commands::recovery::recovery_dismiss_repair,
            commands::recovery::recovery_reveal,
            commands::settings::settings_update,
            commands::settings::profile_get,
            commands::settings::profile_update,
            commands::shortcuts::shortcuts_get,
            commands::shortcuts::shortcuts_set,
            commands::shortcuts::menu_set_shortcuts,
            commands::shortcuts::menu_set_project_open,
            keyboard_layout::keyboard_layout,
            commands::project_settings::project_settings_get,
            commands::project_settings::project_settings_update,
            commands::projects::projects_list,
            commands::projects::projects_create,
            commands::projects::projects_open,
            commands::projects::projects_locate,
            commands::projects::projects_archive,
            commands::projects::projects_set_status,
            commands::projects::projects_remove,
            commands::projects::projects_reveal_in_finder,
            commands::projects::projects_import_folder,
            // Issue 11: New Project (flow)
            commands::new_project::new_project_kinds,
            commands::new_project::new_project_default_engine,
            commands::new_project::new_project_folder,
            commands::new_project::new_project_preview,
            commands::new_project::new_project_preview_close,
            commands::fonts::fonts_list,
            commands::components::components_status,
            commands::components::components_plan,
            commands::components::components_install,
            commands::components::components_cancel,
            commands::components::components_remove,
            commands::templates::templates_list,
            commands::templates::templates_match_university,
            commands::templates::templates_import,
            commands::templates::templates_reveal_folder,
            // Issue 12: reusable blocks
            commands::blocks::blocks_list,
            commands::blocks::blocks_text_markers,
            commands::blocks::blocks_check,
            commands::blocks::blocks_save,
            commands::blocks::blocks_delete,
            commands::blocks::blocks_undo_delete,
            commands::blocks::blocks_import,
            commands::blocks::blocks_reveal,
            commands::blocks::blocks_render,
            commands::github::github_account,
            commands::github::github_sign_in,
            commands::github::github_cancel_sign_in,
            commands::github::github_sign_out,
            commands::github::github_retry_keyring,
            commands::github::github_check_name,
            commands::github::github_create_repo,
            commands::github::github_wait_repo_access,
            commands::github::github_cancel_wait,
            commands::github::github_list_repos,
            commands::github::github_access_url,
            commands::github::github_open_url,
            commands::palette::palette_search,
            // Issue 2: writing
            commands::write::write_open,
            commands::write::write_close,
            commands::write::write_ui_state_set,
            commands::write::doc_list_files,
            commands::write::doc_open,
            commands::write::doc_edit,
            commands::write::doc_save,
            commands::write::doc_close,
            commands::write::doc_resolve_conflict,
            commands::write::doc_create_file,
            commands::write::doc_add_figure,
            commands::engine::engine_compile,
            commands::engine::engine_viewport,
            commands::engine::engine_jump_from_click,
            commands::engine::engine_jump_from_cursor,
            commands::engine::engine_complete,
            commands::engine::engine_tooltip,
            commands::engine::engine_definition,
            commands::engine::engine_document_info,
            commands::engine::engine_restart,
            commands::engine::engine_use_system_fonts,
            commands::engine::engine_fonts,
            commands::engine::engine_versions,
            commands::engine::engine_pin_version,
            commands::engine::engine_page_text,
            commands::outline::outline_get,
            commands::outline::outline_create_chapter,
            commands::outline::outline_rename_chapter,
            commands::outline::outline_set_target,
            commands::outline::outline_set_done,
            commands::outline::outline_move,
            commands::outline::outline_delete_chapter,
            commands::outline::spell_check,
            commands::outline::spell_suggest,
            commands::outline::spell_add_word,
            commands::outline::spell_ignore_word,
            commands::outline::spell_status,
            commands::frontmatter::frontmatter_get,
            commands::frontmatter::frontmatter_set_field,
            commands::frontmatter::frontmatter_set_front_matter,
            commands::frontmatter::frontmatter_set_typography,
            commands::frontmatter::frontmatter_set_logo,
            commands::frontmatter::frontmatter_template_options,
            commands::frontmatter::frontmatter_switch_template,
            commands::frontmatter::frontmatter_set_compiler,
            commands::latex::latex_status,
            commands::latex::latex_use_system,
            commands::latex::latex_set_auto_install,
            commands::latex::latex_remove,
            commands::latex::latex_reveal_log,
            commands::latex::latex_install_package,
            commands::adopt::adopt_detect,
            commands::adopt::adopt_apply,
            commands::overleaf::overleaf_import_zip,
            commands::overleaf::overleaf_clone,
            commands::overleaf::overleaf_token_saved,
            commands::overleaf::overleaf_token_state,
            commands::overleaf::overleaf_unlock_token,
            commands::overleaf::overleaf_forget_token,
            commands::overleaf::overleaf_discard,
            commands::export::export_overview,
            commands::export::export_run,
            commands::export::export_set_default_preset,
            commands::export::export_reveal,
            commands::export::export_open,
            commands::export::export_reexport_version,
            // Issue 2b
            commands::files::files_tree,
            commands::files::files_create,
            commands::files::files_rename,
            commands::files::files_trash,
            commands::files::files_reveal,
            commands::files::files_quick_look,
            commands::files::files_open_default,
            commands::files::files_import,
            commands::files::bib_entries,
            commands::files::preview_window_open,
            commands::files::preview_window_close,
            commands::files::preview_window_is_open,
            commands::files::preview_window_state_get,
            commands::files::preview_window_state_set,
            commands::files::ui_hints_seen,
            commands::files::ui_hint_mark_seen,
            // Issue 3 (contracts; see docs/plan/03-agent-brief.md)
            commands::write::doc_replace_text,
            commands::library::library_list,
            commands::library::library_paper,
            commands::library::library_update_paper,
            commands::library::library_check_citekey,
            commands::library::library_rename_citekey,
            commands::library::library_remove,
            commands::library::library_undo_remove,
            commands::library::library_set_collections,
            commands::library::library_collections,
            commands::library::library_collection_create,
            commands::library::library_collection_update,
            commands::library::library_collection_delete,
            commands::library::library_export_bibtex,
            commands::library::library_add_to_project,
            commands::library::library_add_to_project_key,
            commands::library::library_merge,
            commands::library::library_printed_pages,
            commands::library::library_download_pdf,
            commands::library::library_download_missing,
            commands::library::library_choose_pdf,
            commands::library::library_dismiss_version_notice,
            commands::library::reading_queue,
            commands::library::reading_reorder,
            commands::library::reading_set_state,
            commands::library::reading_progress,
            commands::library::highlights_list,
            commands::library::highlight_create,
            commands::library::highlight_update,
            commands::library::highlight_delete,
            commands::library::highlight_restore,
            commands::library::paper_note_update,
            commands::library::cite_candidates,
            commands::research_settings::pdf_cache_info,
            commands::research_settings::pdf_cache_clear,
            commands::research_settings::library_rebuild_index,
            commands::citations::citations_styles,
            commands::citations::citations_picker,
            commands::citations::citations_context,
            commands::citations::citations_set_style,
            commands::citations::citations_undo_style,
            commands::citations::citations_check_style_file,
            commands::citations::citations_add_style_file,
            commands::citations::citations_hint,
            commands::citations::citations_list,
            commands::citations::citations_detail,
            commands::citations::citations_fix,
            commands::citations::citations_entry_get,
            commands::citations::citations_entry_save,
            commands::reader::reader_open,
            commands::reader::reader_text_layer,
            commands::reader::reader_find,
            commands::reader::reader_section_at,
            commands::import::import_paths,
            commands::import::import_paste,
            commands::import::import_lookup,
            commands::import::import_add,
            commands::import::import_scan,
            commands::import::import_detect_zotero,
            commands::import::import_run,
            commands::import::import_retry,
            commands::import::import_cancel,
            // Issue 14
            commands::browser::browser_connections,
            commands::browser::browser_connect,
            commands::browser::browser_disconnect,
            commands::browser::browser_copy_address,
            commands::browser::browser_show_folder,
            commands::browser::browser_try,
            commands::notes::notes_list,
            commands::notes::note_get,
            commands::notes::note_create,
            commands::notes::note_save,
            commands::notes::note_update,
            commands::notes::note_delete,
            commands::notes::note_restore,
            commands::notes::note_move,
            commands::notes::note_export,
            commands::notes::note_titles,
            commands::notes::note_relink,
            commands::notes::notes_window_open,
            commands::notes::notes_window_close,
            commands::notes::notes_window_is_open,
            // Issue 4: diffmark
            commands::diff::diff_files,
            commands::diff::diff_stats,
            commands::diff::diff_render,
            commands::diff::diff_source,
            // Issue 4: sync (GitHub backup, sync; see docs/plan/04-agent-brief.md)
            commands::sync::backup_status,
            commands::sync::backup_now,
            commands::sync::sync_settings,
            commands::sync::sync_set_backup,
            commands::sync::sync_connect,
            commands::sync::sync_disconnect,
            commands::sync::sync_github_projects,
            commands::sync::sync_open_remote,
            commands::sync::sync_conflicts,
            commands::sync::sync_conflict_detail,
            commands::sync::sync_resolve,
            commands::sync::sync_reveal_git_folder,
            // Issue 4: history (slice `vcs`)
            commands::history::history_list,
            commands::history::history_entry,
            commands::history::history_milestone_preview,
            commands::history::history_save_milestone,
            commands::history::history_restore_preview,
            commands::history::history_restore,
            commands::history::history_undo_restore,
            commands::history::history_latest_version,
            commands::history::history_changed_files,
            commands::history::history_file_text,
            commands::history::history_compare_files,
            commands::history::history_notes_compare,
            commands::history::history_papers_compare,
        ])
        .events(collect_events![
            events::ProjectsChanged,
            commands::updater::UpdaterChanged,
            events::MenuAction,
            commands::shortcuts::ShortcutsChanged,
            events::CaptionEvent,
            caption::CaptionLayout,
            caption::CompositedChanged,
            events::FsChanged,
            events::VcsStatus,
            events::ComponentsChanged,
            events::BlocksChanged,
            commands::engine::CompileEvent,
            commands::engine::ProjectWarningsEvent,
            commands::engine::EngineStatusEvent,
            commands::engine::PackageProgressEvent,
            commands::outline::OutlineChanged,
            events::DocExternal,
            events::DocPatched,
            events::DocSaved,
            commands::export::ExportProgress,
            commands::export::ExportFinished,
            commands::files::PreviewWindowEvent,
            commands::files::CursorSyncEvent,
            commands::files::QuoteCopiedEvent,
            commands::files::RevealSourceEvent,
            // Issue 3
            events::LibraryChanged,
            events::ImportProgressEvent,
            commands::notes::NotesChanged,
            commands::notes::NotesWindowEvent,
            commands::notes::OpenPaperRequest,
            // Issue 4
            commands::sync::BackupStatusEvent,
            commands::history::HistoryChanged,
            // Issue 14
            commands::browser::BrowserChanged,
            commands::browser::BrowserShowPaper,
        ])
}

pub const BINDINGS_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/ipc/bindings.ts");

/// Messages between the browser extension and the helper.
pub const EXTENSION_PROTOCOL_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../extension/src/protocol.ts");

pub fn export_bindings() -> Result<(), String> {
    specta_typescript::Typescript::default()
        .header("// GENERATED by `cargo bindings`. Do not edit.\n")
        .export_to(EXTENSION_PROTOCOL_PATH, &browser::extension_types(), specta_serde::Format)
        .map_err(|e| e.to_string())?;
    specta_builder()
        .export(
            specta_typescript::Typescript::default().header("// GENERATED by `cargo bindings`. Do not edit.\n"),
            BINDINGS_PATH,
        )
        .map_err(|e| e.to_string())
}

/// Tauri context. In dev, `TW_DEV_PORT` overrides the Vite port so several
/// worktrees can run side by side (see `scripts/dev.sh`).
fn context() -> tauri::Context<tauri::Wry> {
    #[allow(unused_mut)]
    let mut ctx = tauri::generate_context!();
    #[cfg(debug_assertions)]
    if let Ok(port) = std::env::var("TW_DEV_PORT")
        && let Ok(url) = format!("http://localhost:{port}").parse()
    {
        ctx.config_mut().build.dev_url = Some(url);
    }
    ctx
}

/// Everything before the window exists: data dirs, logging, store, demo seed,
/// onboarding flag, registry path check. Shared by the app and the smoke flow.
pub fn prepare(mut cli: Cli) -> Result<(AppState, Option<tracing_appender::non_blocking::WorkerGuard>), String> {
    let started = std::time::Instant::now();
    let span = tracing::info_span!("startup", demo = cli.demo, screen = ?cli.screen);
    let _entered = span.enter();
    if cli.smoke {
        // The smoke flow never touches real user data.
        cli.demo = true;
    }
    probe::enable(cli.perf_script.is_some() || cli.screen.as_deref().is_some_and(|s| s.starts_with("typing-perf")));
    let paths = if cli.demo { tw_core::Paths::demo() } else { tw_core::Paths::system() };
    // One-time pre-rename migration, before the new data folder exists, the store
    // opens or any webview is created. Demo/`--screen` worlds never migrate.
    let migration = (!cli.demo).then(|| migrate_legacy::run(&paths));
    if cli.demo && cli.fresh {
        let _ = std::fs::remove_dir_all(paths.data.parent().unwrap_or(&paths.data));
    }
    paths.ensure().map_err(|e| format!("create app data dirs: {e}"))?;
    let (settings_for_filter, dropped_settings) = tw_core::settings::read_settings(&paths.settings());
    let filter = settings_for_filter.log_filter;
    let log_guard = logging::init(&paths, &filter);
    for message in &dropped_settings {
        tracing::warn!(target: "settings", "{message}");
    }
    crash::install(&paths, cli.demo);
    match migration {
        Some(Ok(o)) if !o.already_migrated => tracing::info!(
            folder = o.folder_moved,
            keychain = o.keychain_moved,
            webkit = o.webkit_copied,
            "migrated data from the old product name"
        ),
        Some(Err(e)) => tracing::warn!("legacy migration failed: {e}"),
        _ => {}
    }
    tracing::info!(demo = cli.demo, screen = ?cli.screen, "starting {}", tw_core::product::NAME);

    let store = store::Store::open(&paths.db()).map_err(|e| format!("open {}: {e}", paths.db().display()))?;
    tracing::info!(ms = started.elapsed().as_millis() as u64, "startup: data dirs + store");
    if cli.demo {
        tw_demo::seed_if_needed(&paths, &store).map_err(|e| format!("seed demo world: {e}"))?;
        if let Some(code) = cli.screen.as_deref() {
            tw_demo::states_recovery::apply(&paths, code).map_err(|e| format!("demo recovery state: {e}"))?;
        }
        // 05D's deep link needs a real conflict state; every other screen starts clean.
        let state_file = tw_demo::masters_thesis_root(&paths).join(".thesis/sync.json");
        if cli.screen.as_deref() == Some("05D") {
            tw_demo::history::seed_sync_conflict(&paths).map_err(|e| format!("demo sync conflict: {e}"))?;
        } else {
            let _ = std::fs::remove_file(state_file);
        }
        tw_demo::apply_onboarding_flag(&paths, cli.onboarding).map_err(|e| format!("demo onboarding flag: {e}"))?;
        // Shell-area states (00L crash banner, 00M missing folder) must be real
        // before the registry verifies project paths just below.
        tw_demo::states_shell::apply(&paths, cli.screen.as_deref()).map_err(|e| format!("demo shell state: {e}"))?;
        // 6b UI states: XeLaTeX export sheet, imported LaTeX template (cleared otherwise).
        tw_demo::scenarios_6b::apply(&paths, cli.screen.as_deref()).map_err(|e| format!("demo 6b state: {e}"))?;
        // Issue 12: block menu states (empty / damaged / LaTeX blocks) and the
        // one-page certificate project (blank for 19C/19A-none, fields for
        // 19B*, 19D, 19E and the unfilled-fields scenario).
        tw_demo::blocks::apply_screen(&paths, cli.screen.as_deref()).map_err(|e| format!("demo block state: {e}"))?;
        tw_demo::blocks::apply_certificate_state(&paths, &store, cli.screen.as_deref(), cli.scenario.as_deref())
            .map_err(|e| format!("demo certificate project: {e}"))?;
        // Issue 14 browser states (21C–21G): registrations and seen marks under the demo root.
        tw_demo::states_browser::apply(&paths, cli.screen.as_deref())
            .map_err(|e| format!("demo browser state: {e}"))?;
        if let Some(scenario) = cli.scenario.as_deref() {
            services::write::apply_demo_scenario(&paths, scenario).map_err(|e| format!("demo scenario: {e}"))?;
        }
    }
    match store.verify_project_paths() {
        Ok(0) => {}
        Ok(n) => tracing::info!(changed = n, "registry: project folders moved or restored"),
        Err(e) => tracing::warn!("registry path check failed: {e}"),
    }
    tracing::info!(ms = started.elapsed().as_millis() as u64, "startup: demo + registry ready");
    let mut state = AppState::new(cli, paths, store).map_err(|e| e.to_string())?;
    services::unfilled::register();
    // Snapshot determinism: the demo components exist before the UI can open a
    // project, so the preview/status bar never show the pre-install state.
    commands::components::install_demo_before_window(&state);
    if state.cli.snapshot.is_some() {
        // Paper first pages are shown in the reading inspector; rendering them
        // from the thumbnail scheme deadlocks the WebKit snapshot.
        crate::services::reader::prewarm_demo_thumbnails(&state);
    }
    // `app_ready` reports ms since launch, including store open and demo seeding.
    state.started = started;
    Ok((state, log_guard))
}

pub fn run() {
    let cli = Cli::parse();
    if !cli.demo && !cli.smoke && !single_instance::claim() {
        return;
    }
    let (state, _log_guard) = match prepare(cli) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{} failed to start: {e}", tw_core::product::NAME);
            std::process::exit(1);
        }
    };
    if state.cli.smoke {
        let code = match smoke::run(&state) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("smoke: FAIL {e}");
                1
            }
        };
        drop(state);
        std::process::exit(code);
    }

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        ms = state.started.elapsed().as_millis() as u64,
        "startup: state ready"
    );
    // Linux WebKitGTK: pick the graphics environment before any webview exists.
    graphics::apply_startup(&state);
    graphics::tune_text_rendering();
    let builder = specta_builder();

    let host = tauri::Builder::default();
    // Elsewhere the page draws the app menu (`ui/src/shell/AppMenu.tsx`).
    #[cfg(target_os = "macos")]
    let host = host.menu(menu::build).on_menu_event(|app, e| menu::on_event(app, e.id().as_ref()));
    let host = host.plugin(tauri_plugin_opener::init());
    #[cfg(target_os = "linux")]
    let host = host.plugin(tauri_plugin_clipboard_manager::init());
    host.plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state)
        .invoke_handler(builder.invoke_handler())
        .register_asynchronous_uri_scheme_protocol("twthumb", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            if app.state::<AppState>().cli.screen.is_some() {
                // `--screen`: answer inline (cache only, thumbnails prewarmed); a
                // cross-thread response deadlocks `takeSnapshot` while an image
                // (01D/01S reading) is still loading.
                responder.respond(schemes::twthumb(&app.state::<AppState>(), req));
                return;
            }
            // Live app: a cache miss renders the first page with PDFium, off the
            // main thread (rendering inside the scheme task would block WebKit).
            tauri::async_runtime::spawn_blocking(move || {
                let state = app.state::<AppState>();
                responder.respond(schemes::twthumb(&state, req));
            });
        })
        .register_asynchronous_uri_scheme_protocol("twfile", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            // Disk reads off the main thread (large PDFs).
            tauri::async_runtime::spawn_blocking(move || {
                let state = app.state::<AppState>();
                responder.respond(schemes::twfile(&state, req));
            });
        })
        .register_asynchronous_uri_scheme_protocol("twpdf", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            // PDFium renders on its owner thread; never block the main thread.
            tauri::async_runtime::spawn_blocking(move || {
                let state = app.state::<AppState>();
                responder.respond(schemes::twpdf(&state, req));
            });
        })
        .register_asynchronous_uri_scheme_protocol("twpreview", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                let state = app.state::<AppState>();
                responder.respond(schemes::twpreview(&state, req).await);
            });
        })
        .setup(move |app| {
            // The webview is up with the AppImage's library paths; helpers and
            // external launchers (`xdg-open`, browser, TeX, git) must not get them.
            #[cfg(target_os = "linux")]
            {
                // GTK reads these once, when first needed; a file dialog needs them later.
                let _ = gtk::gio::SettingsSchemaSource::default();
                let _ = gtk::gdk_pixbuf::Pixbuf::formats();
                tw_core::process::scrub_appimage_env();
            }
            tracing::info!(
                ms = app.state::<AppState>().started.elapsed().as_millis() as u64,
                "startup: tauri setup (window + webview created)"
            );
            // The window (and its WKWebView) exists now; the menu is built by the
            // builder above (4 ms).
            builder.mount_events(app);
            #[cfg(target_os = "linux")]
            single_instance::linux::opened(app.handle());
            app_icon::apply(app.handle(), app.state::<AppState>().settings().general.app_icon);
            app.state::<AppState>().set_notifier(std::sync::Arc::new(notify::TauriNotifier(app.handle().clone())));
            // Issue 7: first update check 3 s after launch, then daily (demo: quiet).
            app.state::<AppState>().updater.spawn_scheduler(app.handle().clone());
            // Manifest refresh, missing thumbnails and the bootstrap-cache refresh
            // run after the first paint (`app_ready`), so startup stays short.
            if let Some(w) = app.get_webview_window("main") {
                window::setup_main(&w);
                if let Some(out) = app.state::<AppState>().cli.snapshot.clone() {
                    snapshot::size_like_design(&w);
                    snapshot::arm_timeout(app.handle(), out);
                }
            }
            Ok(())
        })
        .build(context())
        .expect("error while building Paper Writer")
        .run(|app, event| {
            // Quit: write every unsaved buffer (the crash journal covers the rest).
            if let tauri::RunEvent::Exit = event {
                #[cfg(target_os = "linux")]
                single_instance::linux::closing();
                let state = app.state::<AppState>();
                // Clean quit: the next launch shows no "quit unexpectedly" banner,
                // and a fast close before first paint is not a graphics failure.
                crash::mark_clean_exit(&state.paths);
                graphics::clean_exit(&state.paths, state.started.elapsed());
                tauri::async_runtime::block_on(state.write.flush_all());
                tauri::async_runtime::block_on(state.diff.shutdown());
                // Issue 4: everything unsaved in history becomes an autosave, then
                // push what is waiting (5 s budget). Frozen demo screens must not
                // mutate the seeded history between snapshots.
                if state.frozen_now().is_none() {
                    services::vcs::on_quit_blocking(&state.vcs, std::time::Duration::from_secs(3));
                    services::sync::on_quit_blocking(&state.sync, std::time::Duration::from_secs(5));
                }
                state.updater.install_on_exit(app);
            }
        });
}
