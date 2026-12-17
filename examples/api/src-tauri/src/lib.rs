// Copyright 2019-2024 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

//! Comprehensive example app exercising the Tauri API surface.

mod cmd;
#[cfg(desktop)]
mod menu_plugin;
mod probe_apis;
#[cfg(desktop)]
mod tray;

use cmd::EventTracker;
use cmd::{DownloadTestMode, DownloadTestState};

#[cfg(target_env = "ohos")]
mod ohos_log {
  pub fn init() {
    // Initialize hilog crate for OHOS logging
    hilog::Builder::new()
      .set_tag("tauritest")
      .filter_level(log::LevelFilter::Trace)
      .init();
  }
}

use serde::Serialize;
#[cfg(not(target_env = "ohos"))]
use tauri::ipc::Channel;
#[allow(unused)]
use tauri::RunEvent;
use tauri::{
  webview::{PageLoadEvent, WebviewWindowBuilder},
  App, Emitter, Listener, Manager, Runtime, WebviewUrl,
};
// Used by the desktop-only global menu-event handler below.
#[cfg(all(desktop, not(test)))]
use tauri::EventTarget;
#[cfg(not(target_env = "ohos"))]
use tauri_plugin_sample::{PingRequest, SampleExt};

#[derive(Clone, Serialize)]
struct Reply {
  data: String,
}

#[cfg(target_os = "macos")]
/// Wrapper around the app-level menu held behind a mutex.
pub struct AppMenu<R: Runtime>(pub std::sync::Mutex<Option<tauri::menu::Menu<R>>>);

/// Wrapper around the desktop popup menu used by the example app.
#[cfg(all(desktop, not(test)))]
pub struct PopupMenu<R: Runtime>(tauri::menu::Menu<R>);

// Two-line entry-point form (issue Eulogizethesun/tauri#242): the OHOS
// Ability/NAPI entry is required on the 2in1 desktop form too, where
// cfg(mobile) is false -- a lone cfg_attr(mobile, mobile_entry_point) would
// silently produce no entry there.
/// Builds the example app runtime and runs it on the current thread.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[cfg_attr(target_env = "ohos", tauri::ohos::entry_point)]
pub fn run() {
  run_app(tauri::Builder::default(), |_app| {})
}

/// App-level "confirm before exit" switch (product feature on top of the
/// #103 pre-close interception). When enabled, implicit closes (window X /
/// taskbar) are prevented and the page receives a `confirm-exit-requested`
/// event to show its "确认退出？" dialog; explicit exits (process.exit /
/// app.exit, code == Some) pass through untouched. Toggled from the
/// Welcome page via the `set_exit_confirmation` command.
#[cfg(target_env = "ohos")]
pub(crate) static EXIT_CONFIRM_MODE: std::sync::atomic::AtomicBool =
  std::sync::atomic::AtomicBool::new(false);

/// App-level print-state forwarder state: the sender lives for the process
/// and its receiver thread is started once in `setup`.
#[cfg(target_env = "ohos")]
struct OhosPrintStateSender(
  std::sync::Mutex<
    std::sync::mpsc::Sender<openharmony_ability_plugin_webview::WebviewPrintStateEvent>,
  >,
);

/// Binds the current WebView bridge session to the app-level print-state
/// forwarder. The binding is session-scoped: the plugin clears the callback
/// when that Ability is destroyed, so this is called again on `Resumed` to
/// bind a replacement session (replacing the handler on the current session
/// keeps repeated Resume calls idempotent).
#[cfg(target_env = "ohos")]
fn bind_ohos_print_state_handler(
  sender: &std::sync::mpsc::Sender<openharmony_ability_plugin_webview::WebviewPrintStateEvent>,
) {
  let ohos_app = match tauri::ohos::APP
    .lock()
    .ok()
    .and_then(|guard| guard.as_ref().cloned())
  {
    Some(ohos_app) => ohos_app,
    None => {
      log::warn!("[api] print-state handler not bound: OHOS app unavailable");
      return;
    }
  };
  let client = match openharmony_ability_plugin_webview::WebviewClient::new(&ohos_app) {
    Ok(client) => client,
    Err(e) => {
      log::warn!("[api] print-state handler not bound: WebView session unavailable: {e}");
      return;
    }
  };
  let sender = sender.clone();
  if let Err(e) = client.set_print_state_handler(move |event| {
    let _ = sender.send(event);
  }) {
    log::warn!("[api] failed to bind print-state handler: {e}");
  }
}

fn init_sentry() -> sentry::ClientInitGuard {
  sentry::init((
    option_env!("SENTRY_DSN").unwrap_or(""),
    sentry::ClientOptions {
      release: sentry::release_name!(),
      debug: true, // Intentional for example app — enables verbose sentry logs for debugging
      ..Default::default()
    },
  ))
}

/// Runs the provided builder with the shared setup used by the example
/// app pages.
pub fn run_app<R: Runtime, F: FnOnce(&App<R>) + Send + 'static>(
  builder: tauri::Builder<R>,
  setup: F,
) {
  let _sentry_guard = init_sentry();

  // Chain OHOS panic hook with sentry's: write panic.log then call sentry's hook
  #[cfg(target_env = "ohos")]
  {
    let sentry_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
      let msg = format!("PANIC: {info}\n");
      let _ = std::fs::write("/data/storage/el2/base/cache/panic.log", &msg);
      eprintln!("{msg}");
      sentry_hook(info);
    }));
  }

  // sentry is auxiliary — init may return None with empty DSN, that's OK
  let sentry_client = sentry::Hub::current().client();

  // Minidump guard must live for the full app lifetime (captures native crashes)
  #[cfg(all(not(target_os = "ios"), not(target_env = "ohos")))]
  let _minidump_guard = sentry_client
    .as_ref()
    .map(|c| tauri_plugin_sentry::minidump::init(c));

  let mut builder = builder;

  // OHOS fault-injection bridge plugin (coverage builds). openharmony-ability
  // #145 moved the registry out of the ability crate into a standalone plugin
  // crate, so the host must declare it explicitly; it has to happen before
  // `Builder::build` -> `tauri::ohos::init()`, whose registry snapshot the
  // ArkTS `configurePlugins` handshake reads.
  #[cfg(all(target_env = "ohos", feature = "fault-injection"))]
  match tauri::ohos::APP.lock() {
    Ok(guard) => match guard.as_ref() {
      Some(ohos_app) => {
        if let Err(e) = ohos_app
          .register_plugin(openharmony_ability_plugin_fault_injection::FaultInjectionBridgePlugin)
        {
          log::error!("[api] failed to register FaultInjectionBridgePlugin: {e}");
        }
      }
      None => log::error!("[api] OpenHarmonyApp not initialized; fault injection unavailable"),
    },
    Err(e) => log::error!("[api] APP mutex poisoned: {e}"),
  }

  #[cfg(not(target_env = "ohos"))]
  {
    builder = builder
      .plugin(tauri_plugin_sample::init())
      .plugin(tauri_plugin_notification::init())
      .plugin(tauri_plugin_dialog::init())
      .plugin(tauri_plugin_http::init())
      .plugin(tauri_plugin_clipboard_manager::init())
      .plugin(tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        None,
      ))
      .plugin(tauri_plugin_deep_link::init())
      .plugin(tauri_plugin_persisted_scope::init())
      .plugin(tauri_plugin_window_state::Builder::default().build());
    if let Some(ref client) = sentry_client {
      builder = builder.plugin(tauri_plugin_sentry::init(client));
    }
  }

  // Register single-instance FIRST for early callback availability
  #[cfg(target_env = "ohos")]
  {
    builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
      log::info!(
        "[single-instance] callback fired! args={:?}, cwd={:?}",
        args,
        cwd
      );
      if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_focus();
      }
    }));
  }

  // deep-link: line 105 registers it for non-OHOS; OHOS registers it in its own
  // block below. The two are in complementary cfg blocks (not(OHOS) vs OHOS) — NOT
  // duplicates; only one runs per platform.
  #[cfg(target_env = "ohos")]
  {
    builder = builder.plugin(tauri_plugin_deep_link::init());
  }

  #[cfg(target_env = "ohos")]
  {
    builder = builder
      .plugin(
        tauri_plugin_log::Builder::default()
          .level(log::LevelFilter::Trace)
          .clear_targets()
          .target(tauri_plugin_log::Target::new(
            tauri_plugin_log::TargetKind::Stdout,
          ))
          .skip_logger()
          .build(),
      )
      .plugin(tauri_plugin_fs::init())
      .plugin(tauri_plugin_os::init())
      .plugin(tauri_plugin_http::init())
      .plugin(tauri_plugin_shell::init())
      .plugin(tauri_plugin_process::init())
      .plugin(tauri_plugin_updater::Builder::new().build())
      .plugin(tauri_plugin_dialog::init())
      .plugin(tauri_plugin_clipboard_manager::init())
      .plugin(tauri_plugin_notification::init())
      // MacosLauncher::LaunchAgent is ignored on OHOS (macOS-specific parameter)
      .plugin(tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        None,
      ))
      .plugin(tauri_plugin_global_shortcut::Builder::new().build())
      .plugin(tauri_plugin_persisted_scope::init())
      .plugin(tauri_plugin_window_state::Builder::default().build())
      .plugin(tauri_plugin_store::Builder::new().build())
      .plugin(tauri_plugin_sql::Builder::new().build())
      .plugin(tauri_plugin_websocket::init())
      .plugin(tauri_plugin_cli::init())
      .plugin(tauri_plugin_upload::init())
      .plugin(tauri_plugin_localhost::Builder::new(3005).build())
      .plugin(tauri_plugin_opener::init())
      .plugin(tauri_plugin_positioner::init())
      // mobile-native plugins adapted to OHOS (mobile.rs run_mobile_plugin bridge)
      .plugin(tauri_plugin_haptics::init())
      .plugin(tauri_plugin_geolocation::init())
      .plugin(tauri_plugin_biometric::init())
      .plugin(tauri_plugin_nfc::init())
      .plugin(tauri_plugin_barcode_scanner::init())
      // OHOS-only: Huawei one-tap account login
      .plugin(tauri_plugin_huawei_account::init())
      // OHOS-only: minimal accessibility API (font scale / screen reader state + event)
      .plugin(tauri_plugin_accessibility::init())
      // OHOS-only: in-app webview screenshot + color picking
      .plugin(tauri_plugin_screenshot::init())
      // OHOS-only: passive app-continuation restore queries
      .plugin(tauri_plugin_continuation::init());
  }

  #[cfg(target_env = "ohos")]
  if let Some(ref client) = sentry_client {
    builder = builder.plugin(tauri_plugin_sentry::init(client));
  }

  #[cfg(target_env = "ohos")]
  {
    ohos_log::init();
    log::info!("OHOS log initialized via hilog + tauri_plugin_log(skip_logger)");
  };

  // LLVM coverage: set profraw output path early (before any coverage data
  // flush). Only active when built with `-Cinstrument-coverage` + cov-dump
  // feature. The app process is spawned by the Ability Manager and does not
  // inherit hdc shell env vars, so LLVM_PROFILE_FILE must be set in-process.
  #[cfg(all(target_env = "ohos", feature = "cov-dump"))]
  {
    // IMMEDIATE marker + log to verify this cfg block is reached.
    log::info!("[cov-dump] cfg block entered");
    let _ = std::fs::write(
      "/data/storage/el2/base/cache/cov-immediate.txt",
      "reached\n",
    );

    extern "C" {
      fn __llvm_profile_set_filename(path: *const std::os::raw::c_char);
      fn __llvm_profile_write_file() -> std::os::raw::c_int;
      fn __llvm_profile_initialize(instrumented: std::os::raw::c_int, sync: std::os::raw::c_int);
    }
    // Spawn a delayed thread to avoid hilog congestion during startup.
    // Also tries marker writes at increasing delays to ensure the cache
    // directory exists.
    std::thread::spawn(|| {
      // Wait 3s for hilog to settle and cache dir to be created.
      std::thread::sleep(std::time::Duration::from_secs(3));

      // Write marker files to verify this code path is reached.
      let r1 = std::fs::write(
        "/data/storage/el2/base/cache/cov-marker.txt",
        "cov-dump reached\n",
      );
      log::info!("[cov-dump] marker write r1={:?}", r1);

      let r2 = std::fs::write(
        "/data/app/el2/100/base/com.tauri.api/cache/cov-marker.txt",
        "cov-dump reached\n",
      );
      log::info!("[cov-dump] marker write r2={:?}", r2);

      let path = b"/data/storage/el2/base/cache/cov-app-%m-%p.profraw\0";
      unsafe {
        __llvm_profile_initialize(1, 0);
        __llvm_profile_set_filename(path.as_ptr() as *const std::os::raw::c_char);
        let rc = __llvm_profile_write_file();
        log::info!("[cov-dump] initial flush rc={}", rc);
      }

      // Periodic flush every 20s.
      loop {
        std::thread::sleep(std::time::Duration::from_secs(20));
        unsafe {
          let rc = __llvm_profile_write_file();
          log::info!("[cov-dump] periodic flush rc={}", rc);
        }
      }
    });
  }

  builder = builder
    // Test append_invoke_initialization_script
    .append_invoke_initialization_script(r#"
      window.__TAURI_TEST_INIT_SCRIPT_RAN = true;
      window.__TAURI_INTERNALS__.__TEST_INVOKE_INIT_SCRIPT__ = 'executed';
    "#)
    // 1. Test custom URI scheme protocol (sync)
    // #186 (fix-variant M1): response headers exercise the new write path --
    // ACAO + Expose-Headers make the cross-origin fetch provable from JS, and
    // the echo header is the JS-visible receipt that headers set by the Rust
    // protocol handler reach the page through wry->wire->setResponseHeader.
    .register_uri_scheme_protocol("myapp", |_ctx, request| {
      log::info!("Custom scheme request: {:?}", request.uri());

      // Return HTML that posts message to parent
      let path = request.uri().path().to_string();
      let body = format!(r#"
        <!DOCTYPE html>
        <html>
        <body>
          <script>
            window.parent.postMessage({{
              status: 'ok',
              path: '{}',
              protocol: 'myapp'
            }}, '*');
          </script>
        </body>
        </html>
      "#, path).into_bytes();

      tauri::http::Response::builder()
        .header("Content-Type", "text/html")
        .header("Access-Control-Allow-Origin", "*")
        .header("Access-Control-Expose-Headers", "X-Tauri-Scheme-Echo")
        .header("X-Tauri-Scheme-Echo", "p3-m1-response-header")
        .status(200)
        .body(body)
        .unwrap()
    })
    // 2. Test custom URI scheme protocol (async)
    .register_asynchronous_uri_scheme_protocol("myapp-async", |_ctx, request, responder| {
      log::info!("Async scheme request: {:?}", request.uri());

      // Spawn a thread to simulate async work
      std::thread::spawn(move || {
        // Simulate some async work
        std::thread::sleep(std::time::Duration::from_millis(50));

        // Return HTML that posts message to parent
        let path = request.uri().path().to_string();
        let body = format!(r#"
          <!DOCTYPE html>
          <html>
          <body>
            <script>
              window.parent.postMessage({{
                status: 'ok',
                path: '{}',
                protocol: 'myapp-async',
                async: true
              }}, '*');
            </script>
          </body>
          </html>
        "#, path).into_bytes();

        responder.respond(
          tauri::http::Response::builder()
            .header("Content-Type", "text/html")
            .status(200)
            .body(body)
            .unwrap()
        );
      });
    })
    .setup(move |app| {
      #[cfg(all(desktop, not(test)))]
      {
        let handle = app.handle();
        log::info!("[setup] before create_tray");
        tray::create_tray(handle)?;
        log::info!("[setup] after create_tray, before menu_plugin::init");
        handle.plugin(menu_plugin::init())?;
        log::info!("[setup] after menu_plugin::init");
      }

      // OHOS: forward print-job terminal states (succeed/fail/cancel/block) to the
      // frontend as "ohos-print-state" events. The channel and receiver thread are
      // app-level and start once; the handler is bound to the current WebView
      // session here and rebound on RunEvent::Resumed after an Ability rebuild
      // (the plugin clears the old session's callback on AbilityDestroyed). recv
      // runs on a worker thread only — never on the NAPI main thread (deadlock
      // precedent).
      #[cfg(target_env = "ohos")]
      {
        let app_handle = app.handle().clone();
        let (sender, receiver) =
          std::sync::mpsc::channel::<openharmony_ability_plugin_webview::WebviewPrintStateEvent>();
        std::thread::spawn(move || {
          while let Ok(event) = receiver.recv() {
            let payload = serde_json::json!({
              "id": event.id,
              "state": event.state,
              "error": event.error,
            });
            let _ = app_handle.emit("ohos-print-state", payload);
          }
        });
        app.manage(OhosPrintStateSender(std::sync::Mutex::new(sender.clone())));
        bind_ohos_print_state_handler(&sender);
      }

      // OHOS device-verification hook for issues #100/#101 (app.exit /
      // process.restart — both too destructive for the auto suite). A one-shot
      // `danger-mode` file in the app cache, written via hdc before launch,
      // schedules the action at +90s (after the autotest suite has finished).
      // The file is consumed on read, so normal launches never trigger.
      //   echo -n exit    > cache/danger-mode  → app.exit(0)
      //   echo -n restart > cache/danger-mode  → app.request_restart()
      #[cfg(target_env = "ohos")]
      {
        const DANGER_MODE_PATH: &str = "/data/storage/el2/base/cache/danger-mode";
        let mode = std::fs::read_to_string(DANGER_MODE_PATH)
          .map(|s| s.trim().to_string())
          .unwrap_or_default();
        if !mode.is_empty() {
          let _ = std::fs::remove_file(DANGER_MODE_PATH);
          log::info!("[danger-mode] '{mode}' scheduled at +90s");
          let app_handle = app.handle().clone();
          std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(90));
            match mode.as_str() {
              "exit" => {
                log::info!("[danger-mode] firing app.exit(0)");
                app_handle.exit(0);
              }
              "restart" => {
                log::info!("[danger-mode] firing app.request_restart()");
                app_handle.request_restart();
              }
              unknown => log::warn!("[danger-mode] unknown mode '{unknown}'"),
            }
          });
        }
      }

      // OHOS: Stronghold secret-management plugin. Registered here (not in the
      // builder chain above) because Builder::with_argon2 needs the app handle
      // to resolve the persisted salt file; the plugin's own doc example uses
      // this setup-time registration shape. The kdf feature (default) provides
      // the argon2 key derivation — initialize pays ≈0.7s per load on device.
      #[cfg(target_env = "ohos")]
      {
        let salt_path = app
          .path()
          .app_data_dir()
          .expect("app data dir unavailable for stronghold salt")
          .join("stronghold-salt.txt");
        app.handle().plugin(
          tauri_plugin_stronghold::Builder::with_argon2(&salt_path).build(),
        )?;
      }

      #[cfg(target_os = "macos")]
      app.manage(AppMenu::<R>(Default::default()));

      // Manage event tracker for testing
      app.manage(EventTracker::default());
      #[cfg(target_env = "ohos")]
      app.manage(cmd::NewWindowDenyState::default());
      app.manage(DownloadTestState::new());

      #[cfg(all(desktop, not(test)))]
      {
        app.on_menu_event(|app, event| {
          let id = event.id().as_ref();
          log::info!("[on_menu_event global] id={}", id);
          let _ = app.emit_to(
            EventTarget::webview_window("main"),
            "menu-event",
            format!("global:{}", id),
          );
          let tracker = app.state::<EventTracker>();
          tracker.menu_events.lock().unwrap().push(id.to_string());
        });
      }

      #[cfg(all(desktop, not(test)))]
      app.manage(PopupMenu(
        tauri::menu::MenuBuilder::new(app)
          .check("check", "Tauri is awesome!")
          .text("text", "Do something")
          .copy()
          .build()?,
      ));

      let app_handle_nav = app.handle().clone();
      let app_handle_title = app.handle().clone();
      let app_handle_download = app.handle().clone();

      // `mut` is consumed by the desktop-only re-assignment below; under
      // cfg(test) that block is compiled out and the mut is unused.
      #[allow(unused_mut)]
      let mut window_builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .initialization_script("document.addEventListener('DOMContentLoaded', () => { document.title = '✅ INIT SCRIPT WORKED!'; });")
        .on_document_title_changed(move |_window, title| {
          log::info!("document title changed: {title}");
          let _ = app_handle_title.emit("document-title-changed", &title);
        })
        // 2. Test navigation intercept (shouldOverrideUrlLoading)
        .on_navigation(move |url| {
          log::info!("Navigation intercepted: {url}");
          let _ = app_handle_nav.emit("navigation-intercepted", url.to_string());
          true
        })
        // 3. Test web resource request intercept (onLoadIntercept)
        .on_web_resource_request(|request, response| {
          log::info!("Resource request: {:?}", request.uri());
          // Add a custom header to test
          response.headers_mut().insert("X-Tauri-Test", tauri::http::HeaderValue::from_static("intercepted"));
        })
        // 4. Test download intercept (mode-aware for manual test scenarios)
        .on_download(move |_webview, event| {
          log::info!("[DownloadTest] on_download event received");
          let state = app_handle_download.state::<DownloadTestState>();
          let mode = state.mode.lock().unwrap().clone();
          log::info!("[DownloadTest] Current mode: {:?}", mode);

          match event {
            tauri::webview::DownloadEvent::Requested { url, destination } => {
              log::info!("[DownloadTest] Requested: url={}, dest={:?}", url, destination);

              match mode {
                DownloadTestMode::Default => {
                  let _ = app_handle_download.emit("download-requested", url.to_string());
                }
                DownloadTestMode::CustomDir => {
                  let custom_dir = std::path::PathBuf::from("/data/storage/el2/base/cache/downloads");
                  let url_str = url.to_string();
                  let filename = url_str.rsplit('/').next().unwrap_or("download.bin");
                  *destination = custom_dir.join(filename);
                  log::info!("[DownloadTest] CustomDir: redirected to {:?}", destination);
                  let _ = app_handle_download.emit("download-requested", serde_json::json!({
                    "url": url.to_string(),
                    "destination": destination.to_string_lossy(),
                    "mode": "CustomDir"
                  }));
                }
                DownloadTestMode::ConfirmAllow => {
                  log::info!("[DownloadTest] ConfirmAllow: simulating user confirmed download");
                  let _ = app_handle_download.emit("download-requested", serde_json::json!({
                    "url": url.to_string(),
                    "destination": destination.to_string_lossy(),
                    "mode": "ConfirmAllow",
                    "confirmed": true
                  }));
                }
                DownloadTestMode::BlockFileType => {
                  let dangerous_exts = ["exe", "bat", "cmd", "sh", "apk"];
                  let url_str = url.to_string();
                  let ext = url_str.rsplit('.').next().unwrap_or("").to_lowercase();
                  let blocked = dangerous_exts.contains(&ext.as_str());
                  log::info!("[DownloadTest] BlockFileType: ext={}, blocked={}", ext, blocked);
                  let _ = app_handle_download.emit("download-requested", serde_json::json!({
                    "url": url.to_string(),
                    "ext": ext,
                    "blocked": blocked,
                    "mode": "BlockFileType"
                  }));
                  if blocked {
                    return false;
                  }
                }
                DownloadTestMode::ProgressTracking => {
                  log::info!("[DownloadTest] ProgressTracking: download started");
                  let _ = app_handle_download.emit("download-requested", serde_json::json!({
                    "url": url.to_string(),
                    "destination": destination.to_string_lossy(),
                    "mode": "ProgressTracking",
                    "startedAt": chrono::Utc::now().to_rfc3339()
                  }));
                }
                DownloadTestMode::AuditLog => {
                  let audit_entry = serde_json::json!({
                    "timestamp": chrono::Utc::now().to_rfc3339(),
                    "url": url.to_string(),
                    "destination": destination.to_string_lossy(),
                    "mode": "AuditLog",
                    "action": "download_requested"
                  });
                  log::info!("[DownloadTest] AUDIT LOG: {}", audit_entry);
                  let _ = app_handle_download.emit("download-requested", audit_entry);
                }
                DownloadTestMode::AutoRename => {
                  if destination.exists() {
                    let stem = destination.file_stem().unwrap_or_default().to_string_lossy();
                    let ext = destination.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
                    let parent = destination.parent().unwrap_or(std::path::Path::new("."));
                    let mut counter = 1i32;
                    loop {
                      let new_name = format!("{} ({}){}", stem, counter, ext);
                      let new_path = parent.join(&new_name);
                      if !new_path.exists() {
                        log::info!("[DownloadTest] AutoRename: {:?} → {:?}", destination, new_path);
                        *destination = new_path;
                        break;
                      }
                      counter += 1i32;
                    }
                  }
                  let _ = app_handle_download.emit("download-requested", serde_json::json!({
                    "url": url.to_string(),
                    "destination": destination.to_string_lossy(),
                    "mode": "AutoRename"
                  }));
                }
                DownloadTestMode::CancelAll => {
                  log::info!("[DownloadTest] CancelAll: cancelling download for {}", url);
                  let _ = app_handle_download.emit("download-requested", serde_json::json!({
                    "url": url.to_string(),
                    "mode": "CancelAll",
                    "cancelled": true
                  }));
                  return false;
                }
              }
            }
            tauri::webview::DownloadEvent::Finished { url, path, success } => {
              log::info!("[DownloadTest] Finished: url={}, success={}, path={:?}", url, success, path);
              let _ = app_handle_download.emit("download-finished", serde_json::json!({
                "url": url.to_string(),
                "path": path.as_ref().map(|p| p.to_string_lossy().to_string()),
                "success": success,
                "mode": format!("{:?}", mode)
              }));
            }
            _ => {
              log::info!("[DownloadTest] Other download event");
            }
          }
          true
        });

      #[cfg(all(desktop, not(test)))]
      {
        let app_ = app.handle().clone();
        let created_window_count = std::sync::atomic::AtomicUsize::new(0);

        window_builder = window_builder
          .title("Tauri API Validation")
          .inner_size(1000., 800.)
          .min_inner_size(600., 400.)
          .menu(tauri::menu::Menu::default(app.handle())?)
          .on_new_window(move |url, features| {
            log::info!("new window requested: {url:?} {features:?}");

            let number = created_window_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

            #[cfg(not(target_env = "ohos"))]
            {
              let builder = WebviewWindowBuilder::new(
                &app_,
                format!("new-{number}"),
                tauri::WebviewUrl::External("about:blank".parse().unwrap()),
              )
              .window_features(features)
              .on_document_title_changed(|window, title| {
                window.set_title(&title).unwrap();
              })
              .title(url.as_str());

              let window = builder.build().unwrap();
              tauri::webview::NewWindowResponse::Create { window }
            }

            #[cfg(target_env = "ohos")]
            {
              use tauri::Emitter;
              // Record the URL for test verification
              let deny_state = app_.state::<cmd::NewWindowDenyState>();
              *deny_state.last_url.lock().unwrap() = Some(url.to_string());
              let should_deny = deny_state.deny.load(std::sync::atomic::Ordering::SeqCst);

              // Emit event for frontend test verification
              let _ = app_.emit("new-window-requested", url.to_string());

              if should_deny {
                log::debug!("[OHOS] on_new_window: DENY for URL: {}", url);
                tauri::webview::NewWindowResponse::Deny
              } else {
                let should_create = deny_state.create.load(std::sync::atomic::Ordering::SeqCst);
                if should_create {
                  // Create mode: build a SEPARATE SubWindow OS sub-window that loads
                  // the target URL. wry maps Create => false, so the bridge calls
                  // setWebController(null) (non-blocking cancel of ArkWeb's own
                  // popup) while the SubWindow window is the actual popup. build() is
                  // non-blocking on the UI thread (createOSWindow discards its
                  // returned Promise; webview create is runtime.spawn'd), so this
                  // ArkWeb onWindowNew callback returns synchronously — no deadlock.
                  log::info!("[OHOS DBG] on_new_window: CREATE real OS window for URL: {}", url);
                  let builder = WebviewWindowBuilder::new(
                    &app_,
                    format!("new-{number}"),
                    tauri::WebviewUrl::External(url.clone()),
                  )
                  .title(url.as_str())
                  // Size + offset the SubWindow sub-window so it appears as a distinct
                  // floating popup, not a full-screen window covering the main
                  // window (createOSWindow defaults to the display size when no
                  // inner_size is set). Logical px; at DPR=2 this yields ~900x700
                  // physical pixels — a medium popup. Position offset so the main
                  // window stays visible.
                  .inner_size(450.0, 350.0)
                  .position(60.0, 45.0)
                  .ohos_window_kind(tauri::ohos::OHOSWindowKind::SubWindow);
                  log::info!("[OHOS DBG] builder configured, calling build()...");
                  match builder.build() {
                    Ok(window) => {
                      log::info!("[OHOS DBG] build() succeeded, window created");
                      tauri::webview::NewWindowResponse::Create { window }
                    }
                    Err(e) => {
                      log::error!("[OHOS DBG] on_new_window: CREATE failed, falling back to Allow: {}", e);
                      tauri::webview::NewWindowResponse::Allow
                    }
                  }
                } else {
                  // Allow mode: do NOT build a SubWindow window. Return Allow so the
                  // bridge layer (DefaultWebview.ets:handleWindowNew) opens an in-page
                  // dialog (NewWindowDialog.ets) with the target URL, a ✕ close
                  // button, and an embedded Web component. wry maps Allow => true.
                  log::info!("[OHOS DBG] on_new_window: ALLOW (in-page dialog) for URL: {}", url);
                  tauri::webview::NewWindowResponse::Allow
                }
              }
            }
          });
      }

      let webview = window_builder.build()?;

      // Set window background to white to avoid black top bar on OHOS
      let _ = webview.set_background_color(Some(tauri::window::Color(255, 255, 255, 255)));

      // Setup window event tracking
      let app_handle = app.handle().clone();
      webview.on_window_event(move |event| {
        // Include the event kind: the close-chain probe (probe-close-1215.py)
        // greps for `on_window_event: CloseRequested` / `: Destroyed` to prove
        // the listener received each event, not just that the hook fired.
        log::info!("on_window_event: {:?}", event);
        let tracker = app_handle.state::<EventTracker>();
        tracker.window_events.lock().unwrap().push(format!("{:?}", event));
      });

      #[cfg(debug_assertions)]
      webview.open_devtools();

      // Test eval functionality
      log::info!("Testing eval functionality...");
      webview.eval("document.title = '✅ Rust eval works!'")?;
      webview.eval_with_callback("document.title", |title| {
        log::info!("Window title from JS: {}", title);
      })?;

      #[cfg(not(target_env = "ohos"))]
      {
        let value = Some("test".to_string());
        let response = app.sample().ping(PingRequest {
          value: value.clone(),
          on_event: Channel::new(|event| {
            log::info!("got channel event: {event:?}");
            Ok(())
          }),
        });
        log::info!("got response: {:?}", response);
        // when #[cfg(desktop)], Rust will detect pattern as irrefutable
        #[allow(irrefutable_let_patterns)]
        if let Ok(res) = response {
          assert_eq!(res.value, value);
        }
      }

      #[cfg(target_env = "ohos")]
      {
        log::info!("OHOS platform initialized successfully"); // No logger initialized on OHOS yet
      }

      // Auto-test fixtures; both OHOS device forms run the suite, so the
      // gate is any(desktop, target_env = "ohos") — iOS/Android stay without
      // the fixture, matching the upstream desktop-only gate (review R42).
      #[cfg(any(desktop, target_env = "ohos"))]
      std::thread::spawn(|| {
        let server = match tiny_http::Server::http("localhost:3003") {
          Ok(s) => s,
          Err(e) => {
            log::error!("Failed to bind echo server on port 3003: {e}");
            return;
          }
        };
        loop {
          if let Ok(mut request) = server.recv() {
            let mut body = Vec::new();
            let _ = request.as_reader().read_to_end(&mut body);

            // Route: /status/{code} overrides the status; /json serves a
            // fixed JSON payload; everything else echoes the request body.
            // /json exists so the plugin-http JSON-parse auto test does not
            // depend on an external endpoint (jsonplaceholder route observed
            // flaky from the test network: 50% packet loss blew the 5s test
            // cap). External HTTPS stays covered by the rustls-tls test.
            let path = request.url().to_string();
            let (status, payload): (u16, Vec<u8>) = if path == "/json" {
              (
                200,
                br#"{"userId":1,"id":1,"title":"delectus aut autem","completed":false}"#
                  .to_vec(),
              )
            } else if let Some(code_str) = path.strip_prefix("/status/") {
              (
                code_str.parse::<u16>().unwrap_or(200),
                std::mem::take(&mut body),
              )
            } else {
              (200, std::mem::take(&mut body))
            };

            let payload_len = payload.len();
            let response = tiny_http::Response::new(
              tiny_http::StatusCode(status),
              request.headers().to_vec(),
              std::io::Cursor::new(payload),
              Some(payload_len),
              None,
            );
            let _ = request.respond(response);
          }
        }
      });

      // WebSocket echo fixture for plugin-websocket tests (port 3004).
      // Echoes Text/Binary frames back to the sender. tungstenite 0.24 builds
      // for the OHOS target (no TLS deps in default features); same
      // any(desktop, target_env = "ohos") gate as the HTTP echo server above
      // (port 3003).
      #[cfg(any(desktop, target_env = "ohos"))]
      std::thread::spawn(|| {
        let listener = match std::net::TcpListener::bind("localhost:3004") {
          Ok(l) => l,
          Err(e) => {
            log::error!("Failed to bind ws echo server on port 3004: {e}");
            return;
          }
        };
        for stream in listener.incoming().flatten() {
          std::thread::spawn(move || {
            let mut ws_stream = match tungstenite::accept(stream) {
              Ok(ws) => ws,
              Err(e) => {
                log::error!("ws echo handshake failed: {e}");
                return;
              }
            };
            while let Ok(msg) = ws_stream.read() {
              use tungstenite::Message;
              if matches!(msg, Message::Close(_)) {
                break;
              }
              if matches!(msg, Message::Text(_) | Message::Binary(_))
                && ws_stream.send(msg).is_err()
              {
                break;
              }
            }
          });
        }
      });

      setup(app);

      Ok(())
    })
    .on_page_load(|webview, payload| {
      let app_handle = webview.app_handle().clone();
      let url = payload.url().to_string();
      match payload.event() {
        PageLoadEvent::Started => {
          log::info!("Page Begin: {}", url);
          let _ = app_handle.emit("page-load-started", &url);
        }
        PageLoadEvent::Finished => {
          log::info!("Page End: {}", url);
          let _ = app_handle.emit("page-load-finished", &url);
        }
      }

      if payload.event() == PageLoadEvent::Finished {
        let webview_ = webview.clone();
        webview.listen("js-event", move |event| {
          log::info!("got js-event with message '{:?}'", event.payload());
          let reply = Reply {
            data: "something else".to_string(),
          };

          let _ = webview_
            .emit("rust-event", Some(reply));
        });
      }
    });

  #[allow(unused_mut)]
  let mut app = builder
    .invoke_handler(tauri::generate_handler![
      cmd::log_operation,
      cmd::perform_request,
      cmd::echo,
      cmd::spam,
      cmd::clear_test_report,
      cmd::append_test_result,
      cmd::console_log,
      probe_apis::probe_app_monitors,
      #[cfg(target_env = "ohos")]
      probe_apis::probe_display_refresh_rate,
      #[cfg(desktop)]
      probe_apis::probe_app_menu_set_remove,
      #[cfg(desktop)]
      probe_apis::probe_window_menu_set_remove,
      probe_apis::probe_webview_reparent,
      cmd::flush_console_log,
      cmd::clear_console_log,
      cmd::test_eval,
      cmd::test_local_storage,
      cmd::test_eval_with_callback,
      cmd::test_navigate,
      cmd::test_reload,
      cmd::cookie_test,
      cmd::cookie_manual_test,
      cmd::cookie_test_main_thread_set,
      cmd::cookie_test_main_thread_read,
      cmd::get_webview_url,
      cmd::navigate_webview_hash,
      cmd::create_incognito_webview,
      cmd::incognito_cookie_set,
      cmd::incognito_cookie_isolation,
      cmd::set_title_on,
      cmd::tracked_reject_probe,
      #[cfg(any(debug_assertions, feature = "devtools"))]
      cmd::devtools_test,
      #[cfg(any(debug_assertions, feature = "devtools"))]
      cmd::devtools_open_only,
      #[cfg(any(debug_assertions, feature = "devtools"))]
      cmd::devtools_close_only,
      #[cfg(desktop)]
      cmd::set_bounds_test,
      cmd::test_persisted_scope,
      cmd::clear_persisted_scope,
      cmd::clear_window_state,
      #[cfg(target_env = "ohos")]
      cmd::create_ohos_test_webview,
      cmd::create_isolated_window,
      cmd::dummy_command,
      cmd::create_window_with_custom_ua,
      cmd::create_window_no_throttle,
      cmd::create_transparent_window,
      #[cfg(desktop)]
      cmd::create_borderless_window,
      #[cfg(desktop)]
      cmd::create_decorated_window,
      cmd::set_ime_position_test,
      cmd::get_ime_position_result,
      #[cfg(desktop)]
      cmd::create_transparent_borderless_window,
      #[cfg(target_env = "ohos")]
      cmd::create_ui_ability_window,
      #[cfg(target_env = "ohos")]
      cmd::create_ui_ability_window_racy_attrs,
      #[cfg(target_env = "ohos")]
      cmd::create_float_window_racy_attrs,
      #[cfg(target_env = "ohos")]
      cmd::get_current_window_id,
      #[cfg(target_env = "ohos")]
      cmd::get_device_form,
      #[cfg(target_env = "ohos")]
      cmd::create_ui_ability_windows_x3,
      #[cfg(target_env = "ohos")]
      cmd::create_transparent_ui_ability_window,
      #[cfg(target_env = "ohos")]
      cmd::transparent_test_start,
      cmd::close_all_test_windows,
      cmd::count_webview_windows,
      cmd::create_counter,
      cmd::increment_counter,
      cmd::get_counter_value,
      cmd::emit_test_event,
      cmd::setup_app_listener,
      cmd::test_async_spawn,
      cmd::get_tracked_window_events,
      cmd::get_tracked_menu_events,
      cmd::get_tracked_run_events,
      cmd::clear_tracked_events,
      cmd::track_webview_viewport_probe,
      cmd::get_tracked_webview_viewport_probes,
      cmd::track_storage_isolation_probe,
      cmd::get_tracked_storage_isolation_reports,
      #[cfg(target_env = "ohos")]
      cmd::set_deny_new_window,
      #[cfg(target_env = "ohos")]
      cmd::set_create_new_window,
      #[cfg(target_env = "ohos")]
      cmd::desktop_features_test,
      #[cfg(target_env = "ohos")]
      cmd::get_last_new_window_url,
      #[cfg(target_env = "ohos")]
      cmd::get_ohos_version_info,
      cmd::set_content_protection,
      cmd::test_web_page_snapshot,
      #[cfg(target_env = "ohos")]
      cmd::test_create_pdf,
      cmd::set_download_test_mode,
      #[cfg(target_env = "ohos")]
      cmd::set_exit_confirmation,
      #[cfg(all(desktop, not(test)))]
      tray::simulate_tray_click,
      #[cfg(debug_assertions)]
      cmd::sentry_test_panic,
      cmd::sentry_test_breadcrumb,
      #[cfg(all(target_env = "ohos", feature = "cov-dump"))]
      cmd::dump_coverage,
      #[cfg(all(target_env = "ohos", feature = "fault-injection"))]
      cmd::fault_injection_set_rule,
      #[cfg(all(target_env = "ohos", feature = "fault-injection"))]
      cmd::fault_injection_clear,
    ])
    .build(tauri::tauri_build_context!())
    .expect("error while building tauri application");

  #[cfg(target_os = "macos")]
  app.set_activation_policy(tauri::ActivationPolicy::Regular);

  #[cfg(target_os = "ios")]
  let mut counter = 0;
  app.run(move |_app_handle, event| {
    // Track all RunEvent variants for testing (tracker may not be ready on early events)
    if let Some(tracker) = _app_handle.try_state::<EventTracker>() {
      let event_name = match &event {
        RunEvent::Ready => {
          log::info!("[RunEvent] Ready");
          "Ready"
        }
        RunEvent::Resumed => {
          log::info!("[RunEvent] Resumed");
          "Resumed"
        }
        RunEvent::MainEventsCleared => {
          use std::sync::atomic::{AtomicBool, Ordering};
          static LOGGED: AtomicBool = AtomicBool::new(false);
          if !LOGGED.swap(true, Ordering::Relaxed) {
            log::info!("[RunEvent] MainEventsCleared");
          }
          // tao-ohos emits MainEventsCleared after EVERY dispatched event
          // (issue #84 wrapper), not once per loop iteration like desktop
          // tao, so on a long-lived instance this arm fires at the loop's
          // wake rate (tens per second idle, more under load). run_events
          // is deliberately never cleared ("Ready fires only once"), so an
          // ungated push grew the vector to 6.2M strings over a 4-hour
          // idle session (2026-11-12 device round) — every
          // get_tracked_run_events then cloned ~120MB and held the mutex
          // long enough to stall the run callback and time out the
          // RunEvent/zombie families. Tests only assert PRESENCE of
          // MainEventsCleared (#67), so push once ever — same gate shape
          // as LOGGED above. Disclosed trade-off: an assertion of "a NEW
          // MainEventsCleared fired after my action" is no longer
          // expressible via this tracker.
          static PUSHED: AtomicBool = AtomicBool::new(false);
          if !PUSHED.swap(true, Ordering::Relaxed) {
            "MainEventsCleared"
          } else {
            ""
          }
        }
        RunEvent::ExitRequested {
          code, api: _api, ..
        } => {
          log::info!("[RunEvent] ExitRequested, code={:?}", code);
          // App-level confirm-on-exit — only for implicit exits (code is
          // None, e.g. system close / all-windows-closed). Explicit exit
          // requests (app.exit / request_restart, code is Some) are let
          // through, same convention as the desktop guard below. NOTE: since
          // issue #103 wired the PC/2in1 pre-close interception
          // (onPrepareToTerminateAsync) to this dispatch, prevent_exit() here
          // GENUINELY cancels system-initiated closes — gated behind
          // EXIT_CONFIRM_MODE (set_exit_confirmation command, TestRunner
          // button) so the demo stays closable by default.
          #[cfg(target_env = "ohos")]
          if code.is_none() && EXIT_CONFIRM_MODE.load(std::sync::atomic::Ordering::SeqCst) {
            log::info!("[RunEvent] ExitRequested: confirm mode — preventing + asking page");
            _api.prevent_exit();
            if let Err(e) = _app_handle.emit("confirm-exit-requested", ()) {
              log::error!("[RunEvent] confirm-exit-requested emit failed: {e}");
            }
          }
          if code.is_some() {
            "ExitRequested(code)"
          } else {
            "ExitRequested"
          }
        }
        RunEvent::Exit => {
          log::info!("[RunEvent] Exit");
          "Exit"
        }
        RunEvent::WindowEvent { label, event, .. } => match event {
          tauri::WindowEvent::CloseRequested { .. } => {
            log::info!("[RunEvent] WindowEvent::CloseRequested, label={}", label);
            "WindowEvent::CloseRequested"
          }
          tauri::WindowEvent::Destroyed => {
            log::info!("[RunEvent] WindowEvent::Destroyed, label={}", label);
            "WindowEvent::Destroyed"
          }
          _ => "",
        },
        #[cfg(any(
          target_os = "macos",
          target_os = "ios",
          target_os = "android",
          target_env = "ohos"
        ))]
        RunEvent::Opened { urls } => {
          log::info!("[RunEvent] Opened, urls={:?}", urls);
          "Opened"
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => "Reopen",
        _ => "",
      };
      if !event_name.is_empty() {
        tracker
          .run_events
          .lock()
          .unwrap()
          .push(event_name.to_string());
      }
    }

    #[cfg(not(test))]
    match &event {
      // Keep the event loop running even if all windows are closed
      // This allow us to catch tray icon events when there is no window
      // if we manually requested an exit (code is Some(_)) we will let it go through
      //
      // OHOS is excluded: since issue Eulogizethesun/tauri#103 wired the
      // pre-close interception, a prevent_exit() here has become EFFECTIVE on
      // OHOS desktop (it used to fire into unstoppable teardown) — keeping
      // this unconditional guard would make the demo permanently unclosable
      // via the window close button. On OHOS the prevent path is the
      // EXIT_CONFIRM_MODE toggle in the ExitRequested arm above
      // (set_exit_confirmation command, TestRunner button) instead. The guard's scenario
      // (zero windows + live tray loop) cannot occur on OHOS anyway — the
      // main window's close is the app-level close, which the probe cancels
      // as a whole.
      #[cfg(target_env = "ohos")]
      RunEvent::Resumed => {
        if let Some(state) = _app_handle.try_state::<OhosPrintStateSender>() {
          let sender = state
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
          bind_ohos_print_state_handler(&sender);
        }
      }
      #[cfg(all(desktop, not(target_env = "ohos")))]
      RunEvent::ExitRequested { api, code, .. } if code.is_none() => {
        api.prevent_exit();
      }
      #[cfg(desktop)]
      RunEvent::WindowEvent {
        event: tauri::WindowEvent::CloseRequested { api, .. },
        label,
        ..
      } => {
        log::info!("CloseRequested for window: {}", label);
        #[cfg(target_env = "ohos")]
        {
          // OHOS: only call prevent_close() for specific test windows and keep them open
          if label.starts_with("test-prevent-close") {
            log::info!("[OHOS] calling prevent_close() for test window: {}", label);
            api.prevent_close();
            // Do not call destroy() - this is a test window, keep it open
          }
          // Other windows: let the default close path run. on_close_requested
          // (wry) will call on_window_close, whose OHOS branch calls
          // destroy_window to actually destroy the OS window. No prevent_close,
          // no manual destroy_window here — the framework handles it uniformly.
        }
        #[cfg(not(target_env = "ohos"))]
        {
          log::info!("closing window...");
          api.prevent_close();
          _app_handle
            .get_webview_window(label)
            .unwrap()
            .destroy()
            .unwrap();
        }
      }
      #[cfg(target_os = "ios")]
      RunEvent::SceneRequested { .. } => {
        counter += 1;
        WebviewWindowBuilder::new(
          _app_handle,
          format!("main-from-scene-{counter}"),
          WebviewUrl::default(),
        )
        .build()
        .unwrap();
      }
      #[cfg(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_env = "ohos"
      ))]
      RunEvent::Opened { urls } => {
        log::info!("opened urls: {:?}", urls);
      }
      _ => (),
    }
  });
}

#[cfg(test)]
mod tests {
  use tauri::Manager;

  #[test]
  fn run_app() {
    super::run_app(tauri::test::mock_builder(), |app| {
      let window = app.get_webview_window("main").unwrap();
      std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(1));
        window.close().unwrap();
      });
    })
  }
}
