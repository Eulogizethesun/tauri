use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

pub use openharmony_ability_derive;
pub use tauri_runtime::OHOSWindowKind;

/// OHOS entry-point attribute -- re-export of
/// [`tauri_macros::ohos_entry_point`](../tauri_macros/attr.ohos_entry_point.html)
/// (issue Eulogizethesun/tauri#242).
///
/// Expands to the same glue as [`crate::mobile_entry_point`]; exists so the
/// two-line form names the actual platform model on every device form (the
/// Ability/NAPI entry is required on the 2in1 desktop form too, where
/// `cfg(mobile)` is false). See the macro docs for the full contract:
///
/// ```rust,ignore
/// #[cfg_attr(mobile, tauri::mobile_entry_point)]
/// #[cfg_attr(target_env = "ohos", tauri::ohos::entry_point)]
/// pub fn run() { /* ... */ }
/// ```
pub use tauri_macros::ohos_entry_point as entry_point;

/// Explicit re-export of the `openharmony-ability` types used by tauri and its macros.
///
/// Converged from a blanket `pub use openharmony_ability;` to an explicit list
/// so the coupling surface is visible and auditable.
pub mod openharmony_ability {
  pub use ::openharmony_ability::version;
  pub use ::openharmony_ability::OpenHarmonyApp;
}

/// N-API main-thread `Env` captured from `tauri_init_plugins`. The
/// `openharmony-ability` env helper was removed in #150; tauri records the
/// `Env` its NAPI entry receives so synchronous bridge paths on the main
/// thread (`process::restart`) can reconstruct it via [`main_thread_env`].
/// The run-command TSFN callback receives its own `ctx.env` and never reads
/// this slot.
///
/// Stored as the raw N-API pointer (non-owning): it is only valid on the
/// main thread while that `Env` scope is alive. A null pointer means
/// `tauri_init_plugins` has not run yet.
static MAIN_THREAD_ENV: std::sync::atomic::AtomicPtr<std::ffi::c_void> =
  std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

/// Records the N-API main-thread `Env` for later synchronous bridge calls.
/// Must be called on the N-API main thread, from `tauri_init_plugins`.
pub fn set_main_thread_env(env: &::openharmony_ability::napi_ohos::Env) {
  MAIN_THREAD_ENV.store(
    env.raw() as *mut std::ffi::c_void,
    std::sync::atomic::Ordering::Release,
  );
}

/// Returns the recorded N-API main-thread `Env`, if `tauri_init_plugins`
/// has run on the main thread.
///
/// The returned handle borrows the raw main-thread `Env`; it must only be
/// used on the N-API main thread.
pub fn main_thread_env() -> Option<::openharmony_ability::napi_ohos::Env> {
  let raw = MAIN_THREAD_ENV.load(std::sync::atomic::Ordering::Acquire);
  if raw.is_null() {
    None
  } else {
    Some(::openharmony_ability::napi_ohos::Env::from_raw(
      raw as *mut _,
    ))
  }
}

pub static APP: Mutex<Option<openharmony_ability::OpenHarmonyApp>> = Mutex::new(None);

pub static BASE_PATH: OnceLock<Option<String>> = OnceLock::new();

pub static MODULE_NAME: OnceLock<Option<String>> = OnceLock::new();

/// HAP module name from the ability init context (`currentHapModuleInfo.name`,
/// e.g. `entry_desktop`). Distinct from [`MODULE_NAME`], which carries the
/// `.so` library name (e.g. `api_lib`).
pub static HAP_MODULE_NAME: OnceLock<Option<String>> = OnceLock::new();

pub static PLUGIN_MANAGER: Mutex<Option<napi_ohos::bindgen_prelude::ObjectRef>> = Mutex::new(None);

pub struct PluginRegistration {
  pub name: String,
  pub identifier: String,
  pub class_name: String,
  pub config: serde_json::Value,
}

pub static PLUGINS_TO_REGISTER: Mutex<Vec<PluginRegistration>> = Mutex::new(Vec::new());

#[derive(Debug, Clone)]
pub struct RunCommandArgs {
  pub id: i32,
  pub plugin_name: String,
  pub command: String,
  pub payload: String,
}

pub type RunCommandTsfn =
  napi_ohos::threadsafe_function::ThreadsafeFunction<(), (), (), napi_ohos::Status, false>;

pub static RUN_COMMAND_TSFN: Mutex<Option<Arc<RunCommandTsfn>>> = Mutex::new(None);

/// TSFNs replaced by a later `tauri_init_plugins` call. Kept alive for the
/// process lifetime: dropping a TSFN references the N-API Env of the Ability
/// runtime that created it, which may already be torn down.
static RETIRED_RUN_COMMAND_TSFNS: Mutex<Vec<Arc<RunCommandTsfn>>> = Mutex::new(Vec::new());

/// Installs a fresh run-command TSFN and retains any previous one for the
/// process lifetime instead of dropping it.
pub(crate) fn install_run_command_tsfn(tsfn: Arc<RunCommandTsfn>) {
  let previous = RUN_COMMAND_TSFN
    .lock()
    .unwrap_or_else(|e| e.into_inner())
    .replace(tsfn);
  if let Some(previous) = previous {
    RETIRED_RUN_COMMAND_TSFNS
      .lock()
      .unwrap_or_else(|e| e.into_inner())
      .push(previous);
  }
}

pub static RUN_COMMAND_QUEUE: Mutex<VecDeque<RunCommandArgs>> = Mutex::new(VecDeque::new());

/// Initializes the OHOS runtime singletons from the global [`APP`] instance
/// and returns the app handle.
///
/// Called once by `Builder::build` before the runtime is created. Panics when
/// the app instance is missing: the entry-point macro must run first to
/// install it (see the panic message for the correct attribute on OHOS).
pub fn init() -> openharmony_ability::OpenHarmonyApp {
  let ohos_app = APP.lock().unwrap().clone().expect(
    "OpenHarmony app instance not initialized -- the entry-point macro must run before Builder::build. Use #[cfg_attr(target_env = \"ohos\", tauri::ohos::entry_point)] (all device forms): on the 2in1/desktop form cfg(mobile) is always false, so a lone #[cfg_attr(mobile, tauri::mobile_entry_point)] never expands",
  );
  BASE_PATH.set(ohos_app.base_path()).ok();
  MODULE_NAME.set(ohos_app.module_name()).ok();
  HAP_MODULE_NAME.set(ohos_app.hap_module_name()).ok();
  #[cfg(feature = "tray-icon")]
  {
    tray_icon::set_ohos_app(ohos_app.clone());
  }
  // Initialize vibrancy WindowClient (no feature gate — window-vibrancy is always a dep).
  window_vibrancy::set_ohos_app(&ohos_app);
  // Initialize runtime-wry's OHOS bridge plugins for window/webview/url
  // operations (gated like tray-icon above: tauri-runtime-wry is an optional
  // dep behind the `wry` feature; consumers building tauri with
  // default-features=false and no `wry` feature must still compile on OHOS).
  #[cfg(feature = "wry")]
  tauri_runtime_wry::set_ohos_app(&ohos_app);
  // Register the Rust-side app-control bridge plugin (id="ohos.app-control").
  // tao's exit chain (ControlFlow::Exit → LoopDestroyed → terminate →
  // ProcessManager.exit) and process::restart (ApplicationContext.restartApp)
  // both call it through the MainThreadSync bridge; without this Rust-side
  // declaration the ArkTS configurePlugins flow never installs it and every
  // terminate/restart fails with "Bridge plugin 'ohos.app-control' is not
  // installed for '<module>'" (found during issue #100 device verification).
  if let Err(e) =
    ohos_app.register_plugin(openharmony_ability_plugin_app_control::AppControlBridgePlugin::new())
  {
    log::error!("[tauri] failed to register AppControlBridgePlugin: {e}");
  }
  ohos_app
}

pub fn dispatch_run_command(args: RunCommandArgs) {
  RUN_COMMAND_QUEUE
    .lock()
    .unwrap_or_else(|e| e.into_inner())
    .push_back(args);

  // Release the slot lock before invoking the TSFN: the call hands work to the
  // JS thread and must not hold a lock the callback path could re-enter.
  let tsfn = RUN_COMMAND_TSFN
    .lock()
    .unwrap_or_else(|e| e.into_inner())
    .clone();
  if let Some(tsfn) = tsfn {
    tsfn.call(
      (),
      napi_ohos::threadsafe_function::ThreadsafeFunctionCallMode::NonBlocking,
    );
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn base_path_and_module_name_accessors() {
    let _ = BASE_PATH.get();
    let _ = MODULE_NAME.get();
  }
}
