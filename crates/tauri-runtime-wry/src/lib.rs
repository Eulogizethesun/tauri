// Copyright 2019-2024 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

//! The [`wry`] Tauri [`Runtime`].
//!
//! None of the exposed API of this crate is stable, and it may break semver
//! compatibility in the future. The major version only signifies the intended Tauri version.

#![doc(
  html_logo_url = "https://github.com/tauri-apps/tauri/raw/dev/.github/icon.png",
  html_favicon_url = "https://github.com/tauri-apps/tauri/raw/dev/.github/icon.png"
)]

use self::monitor::MonitorExt;
use http::Request;
#[cfg(target_os = "macos")]
use objc2::ClassType;
use raw_window_handle::{DisplayHandle, HasDisplayHandle, HasWindowHandle};

#[cfg(windows)]
use tauri_runtime::webview::ScrollBarStyle;
use tauri_runtime::{
  dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize, Position, Size},
  monitor::Monitor,
  webview::{DetachedWebview, DownloadEvent, PendingWebview, WebviewIpcHandler},
  window::{
    CursorIcon, DetachedWindow, DetachedWindowWebview, DragDropEvent, PendingWindow, RawWindow,
    WebviewEvent, WindowBuilder, WindowBuilderBase, WindowEvent, WindowId, WindowSizeConstraints,
  },
  Cookie, DeviceEventFilter, Error, EventLoopProxy, ExitRequestedEventAction, Icon,
  ProgressBarState, ProgressBarStatus, Result, RunEvent, Runtime, RuntimeHandle, RuntimeInitArgs,
  UserAttentionType, UserEvent, WebviewDispatch, WebviewEventId, WindowDispatch, WindowEventId,
};

#[cfg(target_vendor = "apple")]
use objc2::rc::Retained;
#[cfg(target_os = "android")]
use tao::platform::android::{WindowBuilderExtAndroid, WindowExtAndroid};
#[cfg(target_os = "macos")]
use tao::platform::macos::{EventLoopWindowTargetExtMacOS, WindowBuilderExtMacOS};
#[cfg(all(
  any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd"
  ),
  not(target_env = "ohos")
))]
use tao::platform::unix::{WindowBuilderExtUnix, WindowExtUnix};
#[cfg(windows)]
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
#[cfg(windows)]
use webview2_com::{ContainsFullScreenElementChangedEventHandler, FocusChangedEventHandler};
#[cfg(windows)]
use windows::Win32::Foundation::HWND;
#[cfg(target_os = "ios")]
use wry::WebViewBuilderExtIos;
#[cfg(target_os = "macos")]
use wry::WebViewBuilderExtMacos;
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;
#[cfg(target_vendor = "apple")]
use wry::{WebViewBuilderExtDarwin, WebViewExtDarwin};

use tao::{
  dpi::{
    LogicalPosition as TaoLogicalPosition, LogicalSize as TaoLogicalSize,
    PhysicalPosition as TaoPhysicalPosition, PhysicalSize as TaoPhysicalSize,
    Position as TaoPosition, Size as TaoSize,
  },
  event::{Event, StartCause, WindowEvent as TaoWindowEvent},
  event_loop::{
    ControlFlow, DeviceEventFilter as TaoDeviceEventFilter, EventLoop, EventLoopBuilder,
    EventLoopProxy as TaoEventLoopProxy, EventLoopWindowTarget,
  },
  monitor::MonitorHandle,
  window::{
    CursorIcon as TaoCursorIcon, Fullscreen, Icon as TaoWindowIcon,
    ProgressBarState as TaoProgressBarState, ProgressState as TaoProgressState, Theme as TaoTheme,
    UserAttentionType as TaoUserAttentionType,
  },
};
use tauri_utils::config::PreventOverflowConfig;
#[cfg(target_os = "macos")]
use tauri_utils::TitleBarStyle;
use tauri_utils::{
  config::{Color, WindowConfig},
  Theme,
};
use url::Url;
#[cfg(windows)]
use wry::ScrollBarStyle as WryScrollBarStyle;
use wry::{
  DragDropEvent as WryDragDropEvent, ProxyConfig, ProxyEndpoint, WebContext as WryWebContext,
  WebView, WebViewBuilder,
};

pub use tao;
pub use tao::window::{Window, WindowBuilder as TaoWindowBuilder, WindowId as TaoWindowId};
pub use wry;
pub use wry::webview_version;

#[cfg(target_env = "ohos")]
use wry::WebViewExtOhos;
#[cfg(windows)]
use wry::WebViewExtWindows;
#[cfg(target_os = "android")]
use wry::{
  prelude::{dispatch, find_class},
  WebViewBuilderExtAndroid, WebViewExtAndroid,
};
#[cfg(not(any(
  target_os = "windows",
  target_os = "macos",
  target_os = "ios",
  target_os = "android",
  target_env = "ohos",
)))]
use wry::{WebViewBuilderExtUnix, WebViewExtUnix};

#[cfg(target_os = "ios")]
pub use tao::platform::ios::{WindowBuilderExtIOS, WindowExtIOS};
#[cfg(target_os = "macos")]
pub use tao::platform::macos::{
  ActivationPolicy as TaoActivationPolicy, EventLoopExtMacOS, WindowExtMacOS,
};
#[cfg(target_env = "ohos")]
pub use tao::platform::ohos::{EventLoopBuilderExtOpenHarmony, WindowBuilderExtOpenHarmony};
#[cfg(target_os = "macos")]
use tauri_runtime::ActivationPolicy;
#[cfg(target_env = "ohos")]
pub use tauri_runtime::OHOSWindowKind;

/// OHOS: N-API main-thread `Env` captured by [`set_ohos_env`], mirroring
/// `crates/tauri/src/ohos.rs::main_thread_env`. Stored as the raw pointer
/// (non-owning, main-thread-only) so the close path can reconstruct the `Env`
/// for `AppControlExt::close_ability` without threading it through the event
/// loop context. A null pointer means `set_ohos_env` has not run yet.
#[cfg(target_env = "ohos")]
static OHOS_MAIN_THREAD_ENV: std::sync::atomic::AtomicPtr<std::ffi::c_void> =
  std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

/// OHOS: the `OpenHarmonyApp` handle captured by [`set_ohos_app`] so the close
/// path can call `AppControlExt::close_ability` (main-Ability `terminateSelf`
/// during a multi-UIAbility handoff, design D8/D9).
#[cfg(target_env = "ohos")]
static OHOS_APP: Mutex<Option<openharmony_ability::OpenHarmonyApp>> = Mutex::new(None);

/// Returns the recorded N-API main-thread `Env`, if [`set_ohos_env`] has run.
/// The handle borrows the raw main-thread `Env`; it must only be used on the
/// N-API main thread.
#[cfg(target_env = "ohos")]
fn ohos_main_thread_env() -> Option<openharmony_ability::napi_ohos::Env> {
  let raw = OHOS_MAIN_THREAD_ENV.load(Ordering::Acquire);
  if raw.is_null() {
    None
  } else {
    Some(openharmony_ability::napi_ohos::Env::from_raw(
      raw as *mut _,
    ))
  }
}

/// Publishes the N-API main-thread `Env` captured by the runtime's NAPI init
/// entry to wry and tao for their synchronous bridge calls. Must be called
/// before any webview build or exit-chain terminate can run.
#[cfg(target_env = "ohos")]
pub fn set_ohos_env(env: &openharmony_ability::napi_ohos::Env) {
  OHOS_MAIN_THREAD_ENV.store(env.raw() as *mut std::ffi::c_void, Ordering::Release);
  wry::set_ohos_env(env);
  tao::platform::ohos::set_ohos_main_thread_env(env);
}

/// Registers the Rust-side bridge plugins that tao/wry/tauri-plugin-opener
/// need on OHOS. Must be called once during app setup (`crate::ohos::init`)
/// — window and webview operations go through tao's per-window
/// `WindowClient`/bridge runtime, not through a global client here.
#[cfg(target_env = "ohos")]
pub fn set_ohos_app(app: &openharmony_ability::OpenHarmonyApp) {
  // Keep the app handle for the close path's `close-ability` call (design D8:
  // closing the main window with surviving UIAbility windows terminates only
  // the main Ability). Idempotent: a repeated init overwrites the clone.
  *OHOS_APP
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(app.clone());
  // Register the Rust-side WebView bridge plugin. `WebviewClient::create`
  // (called from wry's webview builder) is a bridge call routed through
  // `WebviewBridgePlugin`; the ArkTS counterpart (`WebviewPlugin`) is already
  // in EntryAbility's `bridgePlugins` list, but without registering the Rust
  // side here, `create` fails with "not installed for '<module>'". This mirrors
  // how tray-icon's `set_ohos_app` registers StatusBarBridgePlugin/MenuBridgePlugin.
  // openharmony-ability #145 turned the plugin into a stateful struct that owns
  // its native event routes, hence `new()` instead of the former unit value.
  if let Err(e) = app.register_plugin(wry::WebviewBridgePlugin::new()) {
    log::error!("[WRY] failed to register WebviewBridgePlugin: {}", e);
  }
  // Register the Rust-side Window bridge plugin (id="ohos.window"). tao's OHOS window ops
  // (restore_window / set_window_decorations / show_window / move_window_to / resize_window ...)
  // are routed through WindowBridgePlugin via WindowClient. The ArkTS counterpart (WindowPlugin)
  // is already in EntryAbility's bridgePlugins list, but without this Rust-side declaration
  // configurePlugins never installs it and every window op fails with
  // "Bridge plugin 'ohos.window' is not installed for '<module>'". Symmetric with the
  // WebviewBridgePlugin registration above and the demo's app.register_plugin(WindowBridgePlugin).
  if let Err(e) = app.register_plugin(openharmony_ability_plugin_window::WindowBridgePlugin) {
    log::error!("[WRY] failed to register WindowBridgePlugin: {}", e);
  }
  // Register the Rust-side URL bridge plugin (id="ohos.url"). tauri_plugin_opener's
  // open_url/open_path route through UrlBridgePlugin via UrlExt. The ArkTS counterpart
  // (UrlPlugin) is already in EntryAbility's bridgePlugins list, but without this Rust-side
  // declaration configurePlugins never installs it and every open call fails with
  // "Bridge plugin 'ohos.url' is not installed for '<module>'". Symmetric with the
  // Webview/WindowBridgePlugin registrations above.
  // Registered HERE (and not by the opener plugin's own initialize) because the
  // ArkTS EntryAbility installs its bridge plugins at ability startup, before
  // any Tauri plugin's initialize runs — the registry is only queried once at
  // EntryAbility construction, so a late registration would never take effect.
  if let Err(e) = app.register_plugin(openharmony_ability_plugin_url::UrlBridgePlugin) {
    log::error!("[WRY] failed to register UrlBridgePlugin: {}", e);
  }
  // Register the Rust-side Files bridge plugin (id="ohos.files"). tauri_plugin_opener's
  // reveal_item_in_dir routes through FilesBridgePlugin via FilesExt (openharmony-ability
  // #150 moved reveal-in-dir from UrlBridgePlugin to FilesBridgePlugin). The ArkTS
  // counterpart (FilesPlugin) is already in the host Ability's bridgePlugins list.
  if let Err(e) = app.register_plugin(openharmony_ability_plugin_files::FilesBridgePlugin) {
    log::error!("[WRY] failed to register FilesBridgePlugin: {}", e);
  }
  // NOTE: the Rust-side app-control bridge plugin (id="ohos.app-control") is
  // registered by tauri core (crates/tauri/src/ohos.rs::init), which covers
  // tao's exit chain and process::restart. It used to be registered here as
  // well; after the 2026-09-28 upstream merge both sites ran and the second
  // registration failed with "already registered" on every startup.
  // Hand the app handle to wry and register the synchronous webview bridge
  // (ohos.webview-sync) used by main-thread url() refresh. The ArkTS
  // counterpart (WebviewSyncPlugin) must be in the host Ability's
  // bridgePlugins list (generated EntryAbility.ets includes it). Cookie reads
  // use the native ArkWeb CookieManager directly.
  wry::set_ohos_app(app.clone());
}

/// Unified "not supported on OpenHarmony" error for window/webview operations
/// that have no OHOS implementation. Applied at the dispatcher layer (not tao)
/// because the runtime-wry message handlers intentionally discard tao Results
/// (`let _ = window.xxx()`), so a tao-level Err never reaches the caller.
#[cfg(target_env = "ohos")]
fn ohos_unsupported(op: &str) -> Error {
  Error::NotSupported(format!("{op} is not supported on OpenHarmony"))
}

/// Unified version-gate error: the operation exists on OHOS but only from the
/// given SDK API level. The current level is read dynamically so the message
/// never goes stale.
#[cfg(target_env = "ohos")]
fn ohos_requires_api(op: &str, min: i32) -> Error {
  let current = openharmony_ability::version::sdk_api_version();
  Error::NotSupported(format!(
    "{op} requires API level {min}+ on OpenHarmony (current: {current})"
  ))
}

use std::{
  cell::RefCell,
  collections::{
    hash_map::Entry::{Occupied, Vacant},
    BTreeMap, HashMap, HashSet,
  },
  fmt,
  ops::Deref,
  path::PathBuf,
  rc::Rc,
  sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    mpsc::{channel, Sender},
    Arc, Mutex, Weak,
  },
  thread::{current as current_thread, ThreadId},
  time::{Duration, Instant},
};

/// The identifier of a webview within the runtime.
pub type WebviewId = u32;
type IpcHandler = dyn Fn(Request<String>) + 'static;

#[cfg(not(debug_assertions))]
mod dialog;
mod monitor;
#[cfg(any(
  windows,
  target_os = "linux",
  target_os = "dragonfly",
  target_os = "freebsd",
  target_os = "netbsd",
  target_os = "openbsd"
))]
mod undecorated_resizing;
mod util;
mod webview;
mod window;

pub use webview::Webview;
use window::WindowExt as _;

/// A web context shared between webviews, holding the underlying wry context
/// and bookkeeping about which webviews reference it.
#[derive(Debug)]
pub struct WebContext {
  /// The underlying wry web context.
  pub inner: WryWebContext,
  /// The labels of the webviews referencing this context.
  pub referenced_by_webviews: HashSet<String>,
  // on Linux the custom protocols are associated with the context
  // and you cannot register a URI scheme more than once
  /// Custom protocols registered on this web context.
  pub registered_custom_protocols: HashSet<String>,
}

/// The store of web contexts keyed by their data directory.
pub type WebContextStore = Arc<Mutex<HashMap<Option<PathBuf>, WebContext>>>;
// window
/// The handler type for window events.
pub type WindowEventHandler = Box<dyn Fn(&WindowEvent) + Send>;
/// The listener map for window events.
pub type WindowEventListeners = Arc<Mutex<HashMap<WindowEventId, WindowEventHandler>>>;
/// The handler type for webview events.
pub type WebviewEventHandler = Box<dyn Fn(&WebviewEvent) + Send>;
/// The listener map for webview events.
pub type WebviewEventListeners = Arc<Mutex<HashMap<WebviewEventId, WebviewEventHandler>>>;

/// The mapping from tao window ids to runtime window ids, shared across threads.
#[derive(Debug, Clone, Default)]
pub struct WindowIdStore(Arc<Mutex<HashMap<TaoWindowId, WindowId>>>);

impl WindowIdStore {
  /// Associates a tao window id with the runtime window id.
  pub fn insert(&self, w: TaoWindowId, id: WindowId) {
    // On OHOS, WindowId carries the real OHOS window id (0=main, >0=SubWindow
    // sub-window), so keys are distinct per window. or_insert only guards
    // against an accidental double-insert of the same window.
    #[cfg(target_env = "ohos")]
    {
      self.0.lock().unwrap().entry(w).or_insert(id);
    }
    #[cfg(not(target_env = "ohos"))]
    {
      self.0.lock().unwrap().insert(w, id);
    }
  }

  /// Returns the runtime window id associated with the given tao window id.
  pub fn get(&self, w: &TaoWindowId) -> Option<WindowId> {
    self.0.lock().unwrap().get(w).copied()
  }
}

#[macro_export]
/// Sends the given user message to the main thread and waits for the
/// response channel.
macro_rules! getter {
  ($self: ident, $rx: expr, $message: expr) => {{
    $crate::send_user_message(&$self.context, $message)?;
    $rx
      .recv()
      .map_err(|_| $crate::Error::FailedToReceiveMessage)
  }};
}

macro_rules! window_getter {
  ($self: ident, $message: expr) => {{
    let (tx, rx) = channel();
    getter!($self, rx, Message::Window($self.window_id, $message(tx)))
  }};
}

macro_rules! event_loop_window_getter {
  ($self: ident, $message: expr) => {{
    let (tx, rx) = channel();
    getter!($self, rx, Message::EventLoopWindowTarget($message(tx)))
  }};
}

macro_rules! webview_getter {
  ($self: ident, $message: expr) => {{
    let (tx, rx) = channel();
    getter!(
      $self,
      rx,
      Message::Webview(
        *$self.window_id.lock().unwrap(),
        $self.webview_id,
        $message(tx)
      )
    )
  }};
}

pub(crate) fn send_user_message<T: UserEvent>(
  context: &Context<T>,
  message: Message<T>,
) -> Result<()> {
  if current_thread().id() == context.main_thread_id {
    handle_user_message(
      &context.main_thread.window_target,
      message,
      UserMessageContext {
        window_id_map: context.window_id_map.clone(),
        windows: context.main_thread.windows.clone(),
      },
    );
    Ok(())
  } else {
    context
      .proxy
      .send_event(message)
      .map_err(|_| Error::FailedToSendMessage)
  }
}

/// The runtime context shared between dispatchers, holding the window id
/// map, the event loop proxy and the plugin registry.
#[derive(Clone)]
pub struct Context<T: UserEvent> {
  /// The mapping from tao window ids to runtime window ids.
  pub window_id_map: WindowIdStore,
  main_thread_id: ThreadId,
  /// Event loop proxy used to send messages to the main thread from any thread.
  pub proxy: TaoEventLoopProxy<Message<T>>,
  main_thread: DispatcherMainThreadContext<T>,
  plugins: Arc<Mutex<Vec<Box<dyn Plugin<T> + Send>>>>,
  next_window_id: Arc<AtomicU32>,
  next_webview_id: Arc<AtomicU32>,
  next_window_event_id: Arc<AtomicU32>,
  next_webview_event_id: Arc<AtomicU32>,
  webview_runtime_installed: bool,
  /// OHOS: window id -> is_ui_ability_main, written by the event-loop side
  /// while the tao window is in hand (single write point inside
  /// `create_window`). The only reader is the user-thread
  /// `Context::create_window` constructor (via `ohos_is_ui_ability_main`):
  /// its tao window is created asynchronously on the event loop, and the OHOS
  /// reply-channel ordering (`sender.send(Ok)` after the handler ran)
  /// guarantees the entry exists once `recv()` returns. The event-loop-side
  /// constructor does not go through the map -- it captures the UIAbility-main
  /// flag straight from the tao window in hand. Entries are removed
  /// when the window leaves the store (`on_window_close_ohos`) or when the
  /// creation fails after the record (`create_window`'s Err path,
  /// `ohos_remove_main_window`, issue Eulogizethesun/tauri#247), so the map
  /// holds at most one entry per live window -- repeated create/destroy of a
  /// same-label window does not accumulate. Issue Eulogizethesun/tauri#238.
  #[cfg(target_env = "ohos")]
  ohos_main_window_registry: Arc<Mutex<HashMap<WindowId, bool>>>,
  /// OHOS: windows whose OS destruction was requested by this runtime and is
  /// still unconfirmed (design D2 in-flight guard). The close dispatcher
  /// registers a window here when it fires `inner.close()` and the destruction
  /// confirmation (the ArkTS notifyWindowClose loopback, or tao's Ok-resolve
  /// Destroyed re-emission) removes it when it runs the confirmation executor.
  /// A CloseRequested for an in-flight window is therefore the loopback of our
  /// own destroy request -- it must NOT be re-dispatched to the app (the app
  /// already answered once; a second dispatch would duplicate the event and
  /// its veto could not stop the in-flight destroy anyway). All mutations
  /// happen on the event-loop thread.
  #[cfg(target_env = "ohos")]
  ohos_pending_close: Arc<Mutex<HashSet<WindowId>>>,
  /// OHOS: close-ability in-flight attempts (design D8 CloseAbilityOnly path).
  /// Closing the main window while other UIAbility windows survive dispatches
  /// the `close-ability` bridge action (main Ability `terminateSelf`) and
  /// records the attempt here with an `attempt_id` + deadline. The attempt is
  /// taken by the system-destroy confirmation (`on_window_close_ohos`); a
  /// synchronous bridge failure removes it immediately and an async
  /// `terminateSelf` failure is handled by the deadline expiry (see
  /// [`ohos_clear_expired_close_ability_attempts`]), so a stale entry can
  /// never turn a later user close into a destruction loopback. All mutations
  /// happen on the event-loop thread.
  #[cfg(target_env = "ohos")]
  ohos_close_ability_pending: Arc<Mutex<HashMap<WindowId, OhosCloseAbilityAttempt>>>,
}

impl<T: UserEvent> Context<T> {
  /// Runs the closure with access to the main thread context when called
  /// from the main thread, or `None` from any other thread.
  pub fn run_threaded<R, F>(&self, f: F) -> R
  where
    F: FnOnce(Option<&DispatcherMainThreadContext<T>>) -> R,
  {
    f(if current_thread().id() == self.main_thread_id {
      Some(&self.main_thread)
    } else {
      None
    })
  }

  fn next_window_id(&self) -> WindowId {
    self.next_window_id.fetch_add(1, Ordering::Relaxed).into()
  }

  fn next_webview_id(&self) -> WebviewId {
    self.next_webview_id.fetch_add(1, Ordering::Relaxed)
  }

  fn next_window_event_id(&self) -> u32 {
    self.next_window_event_id.fetch_add(1, Ordering::Relaxed)
  }

  fn next_webview_event_id(&self) -> u32 {
    self.next_webview_event_id.fetch_add(1, Ordering::Relaxed)
  }

  /// OHOS: record a window's UIAbility-main status at creation time (issue
  /// Eulogizethesun/tauri#238). Called from `create_window` while the tao
  /// window is in hand -- before any creation reply is sent, so the
  /// user-thread dispatcher constructor (the registry's only reader) reads a
  /// populated entry.
  #[cfg(target_env = "ohos")]
  fn ohos_record_main_window(&self, window_id: WindowId, is_ui_ability_main: bool) {
    self
      .ohos_main_window_registry
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .insert(window_id, is_ui_ability_main);
  }

  /// OHOS: read a window's recorded UIAbility-main status. Unknown ids read
  /// as sub-windows (proceed with the dispatch; tao's own main-window gate
  /// stays the backstop for that degenerate case).
  #[cfg(target_env = "ohos")]
  fn ohos_is_ui_ability_main(&self, window_id: WindowId) -> bool {
    ohos_registry_is_main(&self.ohos_main_window_registry, &window_id)
  }

  /// OHOS: remove a window's registry entry (issue
  /// Eulogizethesun/tauri#247). Symmetric to [`Self::ohos_record_main_window`]:
  /// that fn writes the entry before any creation reply is sent, so a creation
  /// that fails after the record (`create_webview` erroring inside
  /// `create_window`) must drop it on the Err path -- the store-based cleaner
  /// (`on_window_close_ohos`) only runs for windows that entered the store.
  #[cfg(target_env = "ohos")]
  fn ohos_remove_main_window(&self, window_id: &WindowId) {
    ohos_registry_remove(&self.ohos_main_window_registry, window_id);
  }
}

impl<T: UserEvent> Context<T> {
  fn create_window<F: Fn(RawWindow) + Send + 'static>(
    &self,
    pending: PendingWindow<T, Wry<T>>,
    after_window_creation: Option<F>,
  ) -> Result<DetachedWindow<T, Wry<T>>> {
    let label = pending.label.clone();
    let context = self.clone();
    let window_id = self.next_window_id();
    let (webview_id, use_https_scheme) = pending
      .webview
      .as_ref()
      .map(|w| {
        (
          Some(context.next_webview_id()),
          w.webview_attributes.use_https_scheme,
        )
      })
      .unwrap_or((None, false));

    let handler: CreateWindowClosure<T> = Box::new(move |event_loop| {
      create_window(
        window_id,
        webview_id.unwrap_or_default(),
        event_loop,
        &context,
        pending,
        after_window_creation,
      )
    });

    // OHOS: wait for the creation outcome so a failed window creation
    // propagates as an Err to `WebviewWindowBuilder::build` (e.g. tao
    // rejecting an explicit SubWindow kind for the first window) instead of
    // resolving Ok and registering a label-only zombie window in the
    // manager. Main-thread callers are handled inline by
    // `send_user_message` (the reply is already queued when it returns);
    // other callers block exactly like the getter dispatchers do. Other
    // platforms keep the upstream fire-and-forget semantics.
    #[cfg(target_env = "ohos")]
    {
      let (sender, receiver) = channel();
      send_user_message(self, Message::CreateWindow(window_id, handler, sender))?;
      receiver.recv().map_err(|_| Error::CreateWindow)??;
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(self, Message::CreateWindow(window_id, handler))?;

    let dispatcher = WryWindowDispatcher {
      window_id,
      context: self.clone(),
      // The creation reply ordering guarantees the registry entry was written
      // by the event-loop side before `recv()` returned (issue
      // Eulogizethesun/tauri#238).
      #[cfg(target_env = "ohos")]
      is_ui_ability_main: self.ohos_is_ui_ability_main(window_id),
    };

    let detached_webview = webview_id.map(|id| {
      let webview = DetachedWebview {
        label: label.clone(),
        dispatcher: WryWebviewDispatcher {
          window_id: Arc::new(Mutex::new(window_id)),
          webview_id: id,
          context: self.clone(),
        },
      };
      DetachedWindowWebview {
        webview,
        use_https_scheme,
      }
    });

    Ok(DetachedWindow {
      id: window_id,
      label,
      dispatcher,
      webview: detached_webview,
    })
  }

  fn create_webview(
    &self,
    window_id: WindowId,
    pending: PendingWebview<T, Wry<T>>,
  ) -> Result<DetachedWebview<T, Wry<T>>> {
    let label = pending.label.clone();
    let context = self.clone();

    let webview_id = self.next_webview_id();

    let window_id_wrapper = Arc::new(Mutex::new(window_id));
    let window_id_wrapper_ = window_id_wrapper.clone();

    send_user_message(
      self,
      Message::CreateWebview(
        window_id,
        Box::new(move |window, options| {
          create_webview(
            WebviewKind::WindowChild,
            window,
            window_id_wrapper_,
            webview_id,
            &context,
            pending,
            options.focused_webview,
          )
        }),
      ),
    )?;

    let dispatcher = WryWebviewDispatcher {
      window_id: window_id_wrapper,
      webview_id,
      context: self.clone(),
    };

    Ok(DetachedWebview { label, dispatcher })
  }
}

#[cfg(feature = "tracing")]
#[derive(Debug, Clone, Default)]
pub struct ActiveTraceSpanStore(Rc<RefCell<Vec<ActiveTracingSpan>>>);

#[cfg(feature = "tracing")]
impl ActiveTraceSpanStore {
  pub fn remove_window_draw(&self) {
    self
      .0
      .borrow_mut()
      .retain(|t| !matches!(t, ActiveTracingSpan::WindowDraw { id: _, span: _ }));
  }
}

#[cfg(feature = "tracing")]
/// An entered tracing span kept alive while a window is being drawn.
#[derive(Debug)]
pub enum ActiveTracingSpan {
  WindowDraw {
    id: TaoWindowId,
    span: tracing::span::EnteredSpan,
  },
}

/// The store of windows created by this runtime, keyed by window id.
#[derive(Debug)]
pub struct WindowsStore(pub RefCell<BTreeMap<WindowId, WindowWrapper>>);

// SAFETY: we ensure this type is only used on the main thread.
#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl Send for WindowsStore {}

// SAFETY: we ensure this type is only used on the main thread.
#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl Sync for WindowsStore {}

/// OHOS-only, inert on other platforms: guards against duplicate
/// `ExitRequested` run events (the window-close and LoopDestroyed paths can
/// both fire). Compiled everywhere because it is threaded through structs
/// shared with non-OHOS code; adding a cfg would cost six more cfg sites.
///
/// `.0` is the dedup latch: an `ExitRequested` was dispatched and the exit is
/// in flight. `.1` marks the tentative case where `.0` was latched by an
/// accepted `PrepareToTerminate` probe whose close handshake
/// (`requestWindowClose(0)` -> `CloseRequested`) has not settled yet. A
/// window-level `prevent_close` veto on that handshake cancels the
/// termination, so `on_close_requested_ohos` reverts `.0` together with `.1`
/// (otherwise a later main-window close with surviving UIAbility windows
/// would see a stale `exit_in_flight` and exit the whole app instead of
/// `CloseAbilityOnly`). Every confirmed/terminal exit writer clears `.1`.
#[derive(Debug)]
pub struct ExitState(pub AtomicBool, pub AtomicBool);

impl ExitState {
  fn new(exit_state: bool) -> Self {
    Self(AtomicBool::new(exit_state), AtomicBool::new(false))
  }
}

/// The state owned by the main thread and accessed from dispatchers.
#[derive(Debug, Clone)]
pub struct DispatcherMainThreadContext<T: UserEvent> {
  /// The tao event loop window target used to create windows.
  pub window_target: EventLoopWindowTarget<Message<T>>,
  /// The shared web context store backing all webviews.
  pub web_context: WebContextStore,
  // changing this to an Rc will cause frequent app crashes.
  /// The windows created by this runtime, shared with the event loop.
  pub windows: Arc<WindowsStore>,
  /// Guards against duplicate `ExitRequested` run events.
  pub exit_state: Arc<ExitState>,
  #[cfg(feature = "tracing")]
  pub active_tracing_spans: ActiveTraceSpanStore,
}

// SAFETY: we ensure this type is only used on the main thread.
#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl<T: UserEvent> Send for DispatcherMainThreadContext<T> {}

// SAFETY: we ensure this type is only used on the main thread.
#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl<T: UserEvent> Sync for DispatcherMainThreadContext<T> {}

impl<T: UserEvent> fmt::Debug for Context<T> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("Context")
      .field("main_thread_id", &self.main_thread_id)
      .field("proxy", &self.proxy)
      .field("main_thread", &self.main_thread)
      .finish()
  }
}

/// Wrapper converting the runtime [`DeviceEventFilter`] into the tao one.
pub struct DeviceEventFilterWrapper(pub TaoDeviceEventFilter);

impl From<DeviceEventFilter> for DeviceEventFilterWrapper {
  fn from(item: DeviceEventFilter) -> Self {
    match item {
      DeviceEventFilter::Always => Self(TaoDeviceEventFilter::Always),
      DeviceEventFilter::Never => Self(TaoDeviceEventFilter::Never),
      DeviceEventFilter::Unfocused => Self(TaoDeviceEventFilter::Unfocused),
    }
  }
}

/// Wrapper converting a runtime [`Rect`](tauri_runtime::dpi::Rect) into the
/// wry one.
pub struct RectWrapper(pub wry::Rect);
impl From<tauri_runtime::dpi::Rect> for RectWrapper {
  fn from(value: tauri_runtime::dpi::Rect) -> Self {
    RectWrapper(wry::Rect {
      position: value.position,
      size: value.size,
    })
  }
}

/// Wrapper around a [`tao::window::Icon`] that can be created from an [`Icon`].
pub struct TaoIcon(pub TaoWindowIcon);

impl TryFrom<Icon<'_>> for TaoIcon {
  type Error = Error;
  fn try_from(icon: Icon<'_>) -> std::result::Result<Self, Self::Error> {
    TaoWindowIcon::from_rgba(icon.rgba.to_vec(), icon.width, icon.height)
      .map(Self)
      .map_err(|e| Error::InvalidIcon(Box::new(e)))
  }
}

/// Wrapper holding an optional runtime window event converted from tao.
pub struct WindowEventWrapper(pub Option<WindowEvent>);

impl WindowEventWrapper {
  fn map_from_tao(
    event: &TaoWindowEvent<'_>,
    #[allow(unused_variables)] window: &WindowWrapper,
  ) -> Self {
    let event = match event {
      TaoWindowEvent::Resized(size) => WindowEvent::Resized(PhysicalSizeWrapper(*size).into()),
      TaoWindowEvent::Moved(position) => {
        WindowEvent::Moved(PhysicalPositionWrapper(*position).into())
      }
      TaoWindowEvent::Destroyed => {
        // OHOS: the destruction-confirmation executor owns the single
        // user-facing Destroyed emission (design D2; idempotent on the store
        // removal). Dispatching the raw tao Destroyed here as well would
        // duplicate every confirmed destroy (regression R-1214: delta 2).
        #[cfg(target_env = "ohos")]
        {
          return Self(None);
        }
        #[cfg(not(target_env = "ohos"))]
        {
          WindowEvent::Destroyed
        }
      }
      TaoWindowEvent::ScaleFactorChanged {
        scale_factor,
        new_inner_size,
      } => WindowEvent::ScaleFactorChanged {
        scale_factor: *scale_factor,
        new_inner_size: PhysicalSizeWrapper(**new_inner_size).into(),
      },
      #[cfg(windows)]
      TaoWindowEvent::Focused(focused) if window.has_children.load(Ordering::Relaxed) => {
        // on multiwebview mode, if there's no focused webview, it means we're receiving a direct window focus change
        // (without receiving a webview focus, such as when clicking the taskbar app icon or using Alt + Tab)
        // in this case we must send the focus change event here
        const FOCUSED_WEBVIEW_MARKER: &str = "__tauriWindow?";
        let mut focused_webview = window.focused_webview.lock().unwrap();
        // when we focus a webview and the window was previously focused, we get a blur event here
        // so on blur we should only send events if the current focus is owned by the window
        if !*focused
          && focused_webview
            .as_deref()
            .is_some_and(|w| w != FOCUSED_WEBVIEW_MARKER)
        {
          return Self(None);
        }

        // reset focused_webview on blur, or set to a dummy value on focus
        // (to prevent double focus event when we click a webview after focusing a window)
        *focused_webview = (*focused).then(|| FOCUSED_WEBVIEW_MARKER.to_string());

        return Self(Some(WindowEvent::Focused(*focused)));
      }
      #[cfg(not(windows))]
      TaoWindowEvent::Focused(focused) => {
        return Self(Some(WindowEvent::Focused(*focused)));
      }
      // when not on multiwebview mode, we handle focus change events on the webview
      // (add_GotFocus and add_LostFocus)
      #[cfg(windows)]
      TaoWindowEvent::Focused(_) => return Self(None),
      TaoWindowEvent::ThemeChanged(theme) => WindowEvent::ThemeChanged(map_theme(theme)),
      _ => return Self(None),
    };
    Self(Some(event))
  }

  fn parse(window: &WindowWrapper, event: &TaoWindowEvent<'_>) -> Self {
    match event {
      // resized event from tao doesn't include a reliable size on macOS
      // because wry replaces the NSView
      TaoWindowEvent::Resized(_) => {
        if let Some(w) = &window.inner {
          let size = inner_size(
            w,
            &window.webviews,
            window.has_children.load(Ordering::Relaxed),
          );
          Self(Some(WindowEvent::Resized(PhysicalSizeWrapper(size).into())))
        } else {
          Self(None)
        }
      }
      e => Self::map_from_tao(e, window),
    }
  }
}

/// Maps a tao theme to the runtime theme, defaulting to light.
pub fn map_theme(theme: &TaoTheme) -> Theme {
  match theme {
    TaoTheme::Light => Theme::Light,
    TaoTheme::Dark => Theme::Dark,
    _ => Theme::Light,
  }
}

#[cfg(target_os = "macos")]
fn tao_activation_policy(activation_policy: ActivationPolicy) -> TaoActivationPolicy {
  match activation_policy {
    ActivationPolicy::Regular => TaoActivationPolicy::Regular,
    ActivationPolicy::Accessory => TaoActivationPolicy::Accessory,
    ActivationPolicy::Prohibited => TaoActivationPolicy::Prohibited,
    _ => unimplemented!(),
  }
}

/// Wrapper around a tao monitor handle that converts into a runtime `Monitor`.
pub struct MonitorHandleWrapper(pub MonitorHandle);

impl From<MonitorHandleWrapper> for Monitor {
  fn from(monitor: MonitorHandleWrapper) -> Monitor {
    Self {
      name: monitor.0.name(),
      position: PhysicalPositionWrapper(monitor.0.position()).into(),
      size: PhysicalSizeWrapper(monitor.0.size()).into(),
      work_area: monitor.0.work_area(),
      scale_factor: monitor.0.scale_factor(),
    }
  }
}

/// Wrapper converting a tao physical position into the runtime one.
pub struct PhysicalPositionWrapper<T>(pub TaoPhysicalPosition<T>);

impl<T> From<PhysicalPositionWrapper<T>> for PhysicalPosition<T> {
  fn from(position: PhysicalPositionWrapper<T>) -> Self {
    Self {
      x: position.0.x,
      y: position.0.y,
    }
  }
}

impl<T> From<PhysicalPosition<T>> for PhysicalPositionWrapper<T> {
  fn from(position: PhysicalPosition<T>) -> Self {
    Self(TaoPhysicalPosition {
      x: position.x,
      y: position.y,
    })
  }
}

struct LogicalPositionWrapper<T>(TaoLogicalPosition<T>);

impl<T> From<LogicalPosition<T>> for LogicalPositionWrapper<T> {
  fn from(position: LogicalPosition<T>) -> Self {
    Self(TaoLogicalPosition {
      x: position.x,
      y: position.y,
    })
  }
}

/// Wrapper converting a tao physical size into the runtime one.
pub struct PhysicalSizeWrapper<T>(pub TaoPhysicalSize<T>);

impl<T> From<PhysicalSizeWrapper<T>> for PhysicalSize<T> {
  fn from(size: PhysicalSizeWrapper<T>) -> Self {
    Self {
      width: size.0.width,
      height: size.0.height,
    }
  }
}

impl<T> From<PhysicalSize<T>> for PhysicalSizeWrapper<T> {
  fn from(size: PhysicalSize<T>) -> Self {
    Self(TaoPhysicalSize {
      width: size.width,
      height: size.height,
    })
  }
}

struct LogicalSizeWrapper<T>(TaoLogicalSize<T>);

impl<T> From<LogicalSize<T>> for LogicalSizeWrapper<T> {
  fn from(size: LogicalSize<T>) -> Self {
    Self(TaoLogicalSize {
      width: size.width,
      height: size.height,
    })
  }
}

/// Wrapper converting a runtime `Size` into the tao one.
pub struct SizeWrapper(pub TaoSize);

impl From<Size> for SizeWrapper {
  fn from(size: Size) -> Self {
    match size {
      Size::Logical(s) => Self(TaoSize::Logical(LogicalSizeWrapper::from(s).0)),
      Size::Physical(s) => Self(TaoSize::Physical(PhysicalSizeWrapper::from(s).0)),
    }
  }
}

/// Wrapper converting a runtime `Position` into the tao one.
pub struct PositionWrapper(pub TaoPosition);

impl From<Position> for PositionWrapper {
  fn from(position: Position) -> Self {
    match position {
      Position::Logical(s) => Self(TaoPosition::Logical(LogicalPositionWrapper::from(s).0)),
      Position::Physical(s) => Self(TaoPosition::Physical(PhysicalPositionWrapper::from(s).0)),
    }
  }
}

/// Wrapper converting a runtime `UserAttentionType` into the tao one.
#[derive(Debug, Clone)]
pub struct UserAttentionTypeWrapper(pub TaoUserAttentionType);

impl From<UserAttentionType> for UserAttentionTypeWrapper {
  fn from(request_type: UserAttentionType) -> Self {
    let o = match request_type {
      UserAttentionType::Critical => TaoUserAttentionType::Critical,
      UserAttentionType::Informational => TaoUserAttentionType::Informational,
    };
    Self(o)
  }
}

/// Wrapper converting a runtime `CursorIcon` into the tao one.
#[derive(Debug)]
pub struct CursorIconWrapper(pub TaoCursorIcon);

impl From<CursorIcon> for CursorIconWrapper {
  fn from(icon: CursorIcon) -> Self {
    use CursorIcon::*;
    let i = match icon {
      Default => TaoCursorIcon::Default,
      Crosshair => TaoCursorIcon::Crosshair,
      Hand => TaoCursorIcon::Hand,
      Arrow => TaoCursorIcon::Arrow,
      Move => TaoCursorIcon::Move,
      Text => TaoCursorIcon::Text,
      Wait => TaoCursorIcon::Wait,
      Help => TaoCursorIcon::Help,
      Progress => TaoCursorIcon::Progress,
      NotAllowed => TaoCursorIcon::NotAllowed,
      ContextMenu => TaoCursorIcon::ContextMenu,
      Cell => TaoCursorIcon::Cell,
      VerticalText => TaoCursorIcon::VerticalText,
      Alias => TaoCursorIcon::Alias,
      Copy => TaoCursorIcon::Copy,
      NoDrop => TaoCursorIcon::NoDrop,
      Grab => TaoCursorIcon::Grab,
      Grabbing => TaoCursorIcon::Grabbing,
      AllScroll => TaoCursorIcon::AllScroll,
      ZoomIn => TaoCursorIcon::ZoomIn,
      ZoomOut => TaoCursorIcon::ZoomOut,
      EResize => TaoCursorIcon::EResize,
      NResize => TaoCursorIcon::NResize,
      NeResize => TaoCursorIcon::NeResize,
      NwResize => TaoCursorIcon::NwResize,
      SResize => TaoCursorIcon::SResize,
      SeResize => TaoCursorIcon::SeResize,
      SwResize => TaoCursorIcon::SwResize,
      WResize => TaoCursorIcon::WResize,
      EwResize => TaoCursorIcon::EwResize,
      NsResize => TaoCursorIcon::NsResize,
      NeswResize => TaoCursorIcon::NeswResize,
      NwseResize => TaoCursorIcon::NwseResize,
      ColResize => TaoCursorIcon::ColResize,
      RowResize => TaoCursorIcon::RowResize,
      _ => TaoCursorIcon::Default,
    };
    Self(i)
  }
}

/// Wrapper converting a runtime progress state into the tao one.
pub struct ProgressStateWrapper(pub TaoProgressState);

impl From<ProgressBarStatus> for ProgressStateWrapper {
  fn from(status: ProgressBarStatus) -> Self {
    let state = match status {
      ProgressBarStatus::None => TaoProgressState::None,
      ProgressBarStatus::Normal => TaoProgressState::Normal,
      ProgressBarStatus::Indeterminate => TaoProgressState::Indeterminate,
      ProgressBarStatus::Paused => TaoProgressState::Paused,
      ProgressBarStatus::Error => TaoProgressState::Error,
    };
    Self(state)
  }
}

/// Wrapper converting a runtime `ProgressBarState` into the tao one.
pub struct ProgressBarStateWrapper(pub TaoProgressBarState);

impl From<ProgressBarState> for ProgressBarStateWrapper {
  fn from(progress_state: ProgressBarState) -> Self {
    Self(TaoProgressBarState {
      progress: progress_state.progress,
      state: progress_state
        .status
        .map(|state| ProgressStateWrapper::from(state).0),
      desktop_filename: progress_state.desktop_filename,
    })
  }
}

/// Builder that wraps a tao window builder and accumulates runtime options before creating the window.
#[derive(Clone, Default)]
pub struct WindowBuilderWrapper {
  inner: TaoWindowBuilder,
  center: bool,
  prevent_overflow: Option<Size>,
  #[cfg(target_os = "macos")]
  tabbing_identifier: Option<String>,
}

impl std::fmt::Debug for WindowBuilderWrapper {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let mut s = f.debug_struct("WindowBuilderWrapper");
    s.field("inner", &self.inner)
      .field("center", &self.center)
      .field("prevent_overflow", &self.prevent_overflow);
    #[cfg(target_os = "macos")]
    {
      s.field("tabbing_identifier", &self.tabbing_identifier);
    }
    s.finish()
  }
}

// SAFETY: this type is `Send` since `menu_items` are read only here
#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl Send for WindowBuilderWrapper {}

impl WindowBuilderBase for WindowBuilderWrapper {}
impl WindowBuilder for WindowBuilderWrapper {
  fn new() -> Self {
    #[allow(unused_mut)]
    let mut builder = Self::default().focused(true);

    #[cfg(target_os = "macos")]
    {
      // TODO: find a proper way to prevent webview being pushed out of the window.
      // Workaround for issue: https://github.com/tauri-apps/tauri/issues/10225
      // The window requires `NSFullSizeContentViewWindowMask` flag to prevent devtools
      // pushing the content view out of the window.
      // By setting the default style to `TitleBarStyle::Visible` should fix the issue for most of the users.
      builder = builder.title_bar_style(TitleBarStyle::Visible);
    }

    builder = builder.title("Tauri App");

    #[cfg(windows)]
    {
      builder = builder.window_classname("Tauri Window");
    }

    builder
  }

  fn with_config(config: &WindowConfig) -> Self {
    let mut window = WindowBuilderWrapper::new();

    #[cfg(target_os = "macos")]
    {
      window = window
        .hidden_title(config.hidden_title)
        .title_bar_style(config.title_bar_style);
      if let Some(identifier) = &config.tabbing_identifier {
        window = window.tabbing_identifier(identifier);
      }
      if let Some(position) = &config.traffic_light_position {
        window = window.traffic_light_position(tauri_runtime::dpi::LogicalPosition::new(
          position.x, position.y,
        ));
      }
    }

    #[cfg(any(not(target_os = "macos"), feature = "macos-private-api"))]
    {
      window = window.transparent(config.transparent);
    }
    #[cfg(all(
      target_os = "macos",
      not(feature = "macos-private-api"),
      debug_assertions
    ))]
    if config.transparent {
      eprintln!(
        "The window is set to be transparent but the `macos-private-api` is not enabled.
        This can be enabled via the `tauri.macOSPrivateApi` configuration property <https://v2.tauri.app/reference/config/#macosprivateapi>
      ");
    }

    #[cfg(all(
      any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
      ),
      not(target_env = "ohos")
    ))]
    {
      // Mouse event is disabled on Linux since sudden event bursts could block event loop.
      window.inner = window.inner.with_cursor_moved_event(false);
    }

    #[cfg(target_os = "android")]
    {
      if let Some(activity_name) = &config.activity_name {
        window.inner = window.inner.with_activity_name(activity_name.clone());
      }
      if let Some(activity_name) = &config.created_by_activity_name {
        window.inner = window
          .inner
          .with_created_by_activity_name(activity_name.clone());
      }
    }

    #[cfg(target_os = "ios")]
    {
      if let Some(scene_identifier) = &config.requested_by_scene_identifier {
        window.inner = window
          .inner
          .with_requesting_scene_identifier(scene_identifier.clone());
      }
    }

    // ignore size from config for mobile for backward compatibility
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    {
      window = window.inner_size(config.width, config.height);
    }

    window = window
      .title(config.title.to_string())
      .focused(config.focus)
      .focusable(config.focusable)
      .visible(config.visible)
      .resizable(config.resizable)
      .fullscreen(config.fullscreen)
      .decorations(config.decorations)
      .maximized(config.maximized)
      .always_on_bottom(config.always_on_bottom)
      .always_on_top(config.always_on_top)
      .visible_on_all_workspaces(config.visible_on_all_workspaces)
      .content_protected(config.content_protected)
      .skip_taskbar(config.skip_taskbar)
      .theme(config.theme)
      .closable(config.closable)
      .maximizable(config.maximizable)
      .minimizable(config.minimizable)
      .shadow(config.shadow);

    let mut constraints = WindowSizeConstraints::default();

    if let Some(min_width) = config.min_width {
      constraints.min_width = Some(tao::dpi::LogicalUnit::new(min_width).into());
    }
    if let Some(min_height) = config.min_height {
      constraints.min_height = Some(tao::dpi::LogicalUnit::new(min_height).into());
    }
    if let Some(max_width) = config.max_width {
      constraints.max_width = Some(tao::dpi::LogicalUnit::new(max_width).into());
    }
    if let Some(max_height) = config.max_height {
      constraints.max_height = Some(tao::dpi::LogicalUnit::new(max_height).into());
    }
    if let Some(color) = config.background_color {
      window = window.background_color(color);
    }
    window = window.inner_size_constraints(constraints);

    if let (Some(x), Some(y)) = (config.x, config.y) {
      window = window.position(x, y);
    }

    if config.center {
      window = window.center();
    }

    if let Some(window_classname) = &config.window_classname {
      window = window.window_classname(window_classname);
    }

    if let Some(prevent_overflow) = &config.prevent_overflow {
      window = match prevent_overflow {
        PreventOverflowConfig::Enable(true) => window.prevent_overflow(),
        PreventOverflowConfig::Margin(margin) => window
          .prevent_overflow_with_margin(TaoPhysicalSize::new(margin.width, margin.height).into()),
        _ => window,
      };
    }

    window
  }

  fn center(mut self) -> Self {
    self.center = true;
    self
  }

  fn position(mut self, x: f64, y: f64) -> Self {
    self.inner = self.inner.with_position(TaoLogicalPosition::new(x, y));
    self
  }

  fn inner_size(mut self, width: f64, height: f64) -> Self {
    self.inner = self
      .inner
      .with_inner_size(TaoLogicalSize::new(width, height));
    self
  }

  fn min_inner_size(mut self, min_width: f64, min_height: f64) -> Self {
    self.inner = self
      .inner
      .with_min_inner_size(TaoLogicalSize::new(min_width, min_height));
    self
  }

  fn max_inner_size(mut self, max_width: f64, max_height: f64) -> Self {
    self.inner = self
      .inner
      .with_max_inner_size(TaoLogicalSize::new(max_width, max_height));
    self
  }

  fn inner_size_constraints(mut self, constraints: WindowSizeConstraints) -> Self {
    self.inner.window.inner_size_constraints = tao::window::WindowSizeConstraints {
      min_width: constraints.min_width,
      min_height: constraints.min_height,
      max_width: constraints.max_width,
      max_height: constraints.max_height,
    };
    self
  }

  /// Prevent the window from overflowing the working area (e.g. monitor size - taskbar size) on creation
  ///
  /// ## Platform-specific
  ///
  /// - **iOS / Android:** Unsupported.
  fn prevent_overflow(mut self) -> Self {
    self
      .prevent_overflow
      .replace(PhysicalSize::new(0i32, 0i32).into());
    self
  }

  /// Prevent the window from overflowing the working area (e.g. monitor size - taskbar size)
  /// on creation with a margin
  ///
  /// ## Platform-specific
  ///
  /// - **iOS / Android:** Unsupported.
  fn prevent_overflow_with_margin(mut self, margin: Size) -> Self {
    self.prevent_overflow.replace(margin);
    self
  }

  fn resizable(mut self, resizable: bool) -> Self {
    self.inner = self.inner.with_resizable(resizable);
    self
  }

  fn maximizable(mut self, maximizable: bool) -> Self {
    self.inner = self.inner.with_maximizable(maximizable);
    self
  }

  fn minimizable(mut self, minimizable: bool) -> Self {
    self.inner = self.inner.with_minimizable(minimizable);
    self
  }

  fn closable(mut self, closable: bool) -> Self {
    self.inner = self.inner.with_closable(closable);
    self
  }

  fn title<S: Into<String>>(mut self, title: S) -> Self {
    self.inner = self.inner.with_title(title.into());
    self
  }

  fn fullscreen(mut self, fullscreen: bool) -> Self {
    self.inner = if fullscreen {
      self
        .inner
        .with_fullscreen(Some(Fullscreen::Borderless(None)))
    } else {
      self.inner.with_fullscreen(None)
    };
    self
  }

  fn focused(mut self, focused: bool) -> Self {
    self.inner = self.inner.with_focused(focused);
    self
  }

  fn focusable(mut self, focusable: bool) -> Self {
    self.inner = self.inner.with_focusable(focusable);
    self
  }

  fn maximized(mut self, maximized: bool) -> Self {
    self.inner = self.inner.with_maximized(maximized);
    self
  }

  fn visible(mut self, visible: bool) -> Self {
    self.inner = self.inner.with_visible(visible);
    self
  }

  #[cfg(any(not(target_os = "macos"), feature = "macos-private-api"))]
  fn transparent(mut self, transparent: bool) -> Self {
    self.inner = self.inner.with_transparent(transparent);
    self
  }

  fn decorations(mut self, decorations: bool) -> Self {
    self.inner = self.inner.with_decorations(decorations);
    self
  }

  fn always_on_bottom(mut self, always_on_bottom: bool) -> Self {
    self.inner = self.inner.with_always_on_bottom(always_on_bottom);
    self
  }

  fn always_on_top(mut self, always_on_top: bool) -> Self {
    self.inner = self.inner.with_always_on_top(always_on_top);
    self
  }

  fn visible_on_all_workspaces(mut self, visible_on_all_workspaces: bool) -> Self {
    self.inner = self
      .inner
      .with_visible_on_all_workspaces(visible_on_all_workspaces);
    self
  }

  fn content_protected(mut self, protected: bool) -> Self {
    self.inner = self.inner.with_content_protection(protected);
    self
  }

  fn shadow(#[allow(unused_mut)] mut self, _enable: bool) -> Self {
    #[cfg(windows)]
    {
      self.inner = self.inner.with_undecorated_shadow(_enable);
    }
    #[cfg(target_os = "macos")]
    {
      self.inner = self.inner.with_has_shadow(_enable);
    }
    self
  }

  #[cfg(windows)]
  fn owner(mut self, owner: HWND) -> Self {
    self.inner = self.inner.with_owner_window(owner.0 as _);
    self
  }

  #[cfg(windows)]
  fn parent(mut self, parent: HWND) -> Self {
    self.inner = self.inner.with_parent_window(parent.0 as _);
    self
  }

  #[cfg(target_os = "macos")]
  fn parent(mut self, parent: *mut std::ffi::c_void) -> Self {
    self.inner = self.inner.with_parent_window(parent);
    self
  }

  #[cfg(all(
    any(
      target_os = "linux",
      target_os = "dragonfly",
      target_os = "freebsd",
      target_os = "netbsd",
      target_os = "openbsd",
    ),
    not(target_env = "ohos")
  ))]
  fn transient_for(mut self, parent: &impl gtk::glib::IsA<gtk::Window>) -> Self {
    self.inner = self.inner.with_transient_for(parent);
    self
  }

  #[cfg(windows)]
  fn drag_and_drop(mut self, enabled: bool) -> Self {
    self.inner = self.inner.with_drag_and_drop(enabled);
    self
  }

  #[cfg(target_os = "macos")]
  fn title_bar_style(mut self, style: TitleBarStyle) -> Self {
    match style {
      TitleBarStyle::Visible => {
        self.inner = self.inner.with_titlebar_transparent(false);
        // Fixes rendering issue when resizing window with devtools open (https://github.com/tauri-apps/tauri/issues/3914)
        self.inner = self.inner.with_fullsize_content_view(true);
      }
      TitleBarStyle::Transparent => {
        self.inner = self.inner.with_titlebar_transparent(true);
        self.inner = self.inner.with_fullsize_content_view(false);
      }
      TitleBarStyle::Overlay => {
        self.inner = self.inner.with_titlebar_transparent(true);
        self.inner = self.inner.with_fullsize_content_view(true);
      }
      unknown => {
        #[cfg(feature = "tracing")]
        tracing::warn!("unknown title bar style applied: {unknown}");

        #[cfg(not(feature = "tracing"))]
        eprintln!("unknown title bar style applied: {unknown}");
      }
    }
    self
  }

  #[cfg(target_os = "macos")]
  fn traffic_light_position<P: Into<Position>>(mut self, position: P) -> Self {
    self.inner = self.inner.with_traffic_light_inset(position.into());
    self
  }

  #[cfg(target_os = "macos")]
  fn hidden_title(mut self, hidden: bool) -> Self {
    self.inner = self.inner.with_title_hidden(hidden);
    self
  }

  #[cfg(target_os = "macos")]
  fn tabbing_identifier(mut self, identifier: &str) -> Self {
    self.inner = self.inner.with_tabbing_identifier(identifier);
    self.tabbing_identifier.replace(identifier.into());
    self
  }

  fn icon(mut self, icon: Icon) -> Result<Self> {
    self.inner = self
      .inner
      .with_window_icon(Some(TaoIcon::try_from(icon)?.0));
    Ok(self)
  }

  fn background_color(mut self, color: Color) -> Self {
    self.inner = self.inner.with_background_color(color.into());
    self
  }

  #[cfg(any(
    windows,
    all(
      any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
      ),
      not(target_env = "ohos")
    )
  ))]
  fn skip_taskbar(mut self, skip: bool) -> Self {
    self.inner = self.inner.with_skip_taskbar(skip);
    self
  }

  #[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "android",
    target_env = "ohos"
  ))]
  fn skip_taskbar(self, _skip: bool) -> Self {
    self
  }

  fn theme(mut self, theme: Option<Theme>) -> Self {
    self.inner = self.inner.with_theme(if let Some(t) = theme {
      match t {
        Theme::Dark => Some(TaoTheme::Dark),
        _ => Some(TaoTheme::Light),
      }
    } else {
      None
    });

    self
  }

  fn has_icon(&self) -> bool {
    self.inner.window.window_icon.is_some()
  }

  fn get_theme(&self) -> Option<Theme> {
    self.inner.window.preferred_theme.map(|theme| match theme {
      TaoTheme::Dark => Theme::Dark,
      _ => Theme::Light,
    })
  }

  #[cfg(windows)]
  fn window_classname<S: Into<String>>(mut self, window_classname: S) -> Self {
    self.inner = self.inner.with_window_classname(window_classname);
    self
  }
  #[cfg(not(windows))]
  fn window_classname<S: Into<String>>(self, _window_classname: S) -> Self {
    self
  }

  #[cfg(target_os = "android")]
  fn activity_name<S: Into<String>>(mut self, class_name: S) -> Self {
    self.inner = self.inner.with_activity_name(class_name.into());
    self
  }

  #[cfg(target_os = "android")]
  fn created_by_activity_name<S: Into<String>>(mut self, class_name: S) -> Self {
    self.inner = self.inner.with_created_by_activity_name(class_name.into());
    self
  }

  #[cfg(target_os = "ios")]
  fn requested_by_scene_identifier<S: Into<String>>(mut self, identifier: S) -> Self {
    self.inner = self
      .inner
      .with_requesting_scene_identifier(identifier.into());
    self
  }

  #[cfg(target_env = "ohos")]
  fn ohos_window_kind(mut self, kind: tauri_runtime::OHOSWindowKind) -> Self {
    use tao::platform::ohos::WindowBuilderExtOpenHarmony;
    let tao_kind = match kind {
      tauri_runtime::OHOSWindowKind::UIAbility => tao::platform::ohos::OHOSWindowKind::UIAbility,
      tauri_runtime::OHOSWindowKind::SubWindow => tao::platform::ohos::OHOSWindowKind::SubWindow,
    };
    self.inner = self.inner.with_window_kind(tao_kind);
    self
  }
}

#[cfg(all(
  any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
  ),
  not(target_env = "ohos")
))]
pub struct GtkWindow(pub gtk::ApplicationWindow);
#[cfg(all(
  any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
  ),
  not(target_env = "ohos")
))]
#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl Send for GtkWindow {}

#[cfg(all(
  any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
  ),
  not(target_env = "ohos")
))]
pub struct GtkBox(pub gtk::Box);
#[cfg(all(
  any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
  ),
  not(target_env = "ohos")
))]
#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl Send for GtkBox {}

/// Wrapper making a `raw_window_handle::RawWindowHandle` safe to send across threads.
pub struct SendRawWindowHandle(pub raw_window_handle::RawWindowHandle);
unsafe impl Send for SendRawWindowHandle {}

/// Messages targeting the application itself rather than a window or webview.
pub enum ApplicationMessage {
  #[cfg(target_os = "macos")]
  Show,
  #[cfg(target_os = "macos")]
  Hide,
  #[cfg(any(target_os = "macos", target_os = "ios"))]
  FetchDataStoreIdentifiers(Box<dyn FnOnce(Vec<[u8; 16]>) + Send + 'static>),
  #[cfg(any(target_os = "macos", target_os = "ios"))]
  RemoveDataStore([u8; 16], Box<dyn FnOnce(Result<()>) + Send + 'static>),
}

/// Messages that can be sent to a window.
pub enum WindowMessage {
  /// Registers an event listener on the window.
  AddEventListener(WindowEventId, Box<dyn Fn(&WindowEvent) + Send>),
  // Getters
  /// Requests the window scale factor.
  ScaleFactor(Sender<f64>),
  /// Requests the position of the window's client area.
  InnerPosition(Sender<Result<PhysicalPosition<i32>>>),
  /// Requests the position of the window's outer frame.
  OuterPosition(Sender<Result<PhysicalPosition<i32>>>),
  /// Requests the size of the window's client area.
  InnerSize(Sender<PhysicalSize<u32>>),
  /// Requests the size of the window's outer frame.
  OuterSize(Sender<PhysicalSize<u32>>),
  /// Requests whether the window is fullscreen.
  IsFullscreen(Sender<bool>),
  /// Requests whether the window is minimized.
  IsMinimized(Sender<bool>),
  /// Requests whether the window is maximized.
  IsMaximized(Sender<bool>),
  /// Requests whether the window has keyboard focus.
  IsFocused(Sender<bool>),
  /// Requests whether the window has decorations.
  IsDecorated(Sender<bool>),
  /// Requests whether the window is resizable.
  IsResizable(Sender<bool>),
  /// Requests whether the window can be maximized.
  IsMaximizable(Sender<bool>),
  /// Requests whether the window can be minimized.
  IsMinimizable(Sender<bool>),
  /// Requests whether the window's close button is enabled.
  IsClosable(Sender<bool>),
  /// Requests whether the window is visible.
  IsVisible(Sender<bool>),
  /// Requests the window title.
  Title(Sender<String>),
  /// Requests the monitor the window is currently on.
  CurrentMonitor(Sender<Option<MonitorHandle>>),
  /// Requests the primary monitor.
  PrimaryMonitor(Sender<Option<MonitorHandle>>),
  /// Requests the monitor containing the given point.
  MonitorFromPoint(Sender<Option<MonitorHandle>>, (f64, f64)),
  /// Requests all monitors available to the window.
  AvailableMonitors(Sender<Vec<MonitorHandle>>),
  #[cfg(all(
    any(
      target_os = "linux",
      target_os = "dragonfly",
      target_os = "freebsd",
      target_os = "netbsd",
      target_os = "openbsd",
    ),
    not(target_env = "ohos")
  ))]
  GtkWindow(Sender<GtkWindow>),
  #[cfg(all(
    any(
      target_os = "linux",
      target_os = "dragonfly",
      target_os = "freebsd",
      target_os = "netbsd",
      target_os = "openbsd",
    ),
    not(target_env = "ohos")
  ))]
  GtkBox(Sender<GtkBox>),
  #[cfg(target_os = "android")]
  ActivityName(Sender<String>),
  #[cfg(target_os = "ios")]
  SceneIdentifier(Sender<String>),
  /// Requests the raw window handle of the window.
  RawWindowHandle(Sender<std::result::Result<SendRawWindowHandle, raw_window_handle::HandleError>>),
  /// Requests the current theme of the window.
  Theme(Sender<Theme>),
  /// Requests whether the window accepts input.
  IsEnabled(Sender<bool>),
  /// Requests whether the window is always on top.
  IsAlwaysOnTop(Sender<bool>),
  // Setters
  /// Centers the window on its monitor.
  Center,
  /// Requests the user's attention for the window.
  RequestUserAttention(Option<UserAttentionTypeWrapper>),
  /// Enables or disables input on the window.
  SetEnabled(bool),
  /// Sets whether the window is resizable.
  SetResizable(bool),
  /// Sets whether the window can be maximized.
  SetMaximizable(bool),
  /// Sets whether the window can be minimized.
  SetMinimizable(bool),
  /// Sets whether the window can be closed.
  SetClosable(bool),
  /// Sets the window title.
  SetTitle(String),
  /// Maximizes the window.
  Maximize,
  /// Restores a maximized window.
  Unmaximize,
  /// Minimizes the window.
  Minimize,
  /// Restores a minimized window.
  Unminimize,
  /// Shows the window.
  Show,
  /// Hides the window.
  Hide,
  /// Closes the window without destroying the webviews it hosts.
  Close,
  /// Destroys the window.
  Destroy,
  /// Sets whether the window has decorations.
  SetDecorations(bool),
  /// Sets whether the window has a drop shadow.
  SetShadow(bool),
  /// Sets whether the window is always at the bottom of the z-order.
  SetAlwaysOnBottom(bool),
  /// Sets whether the window is always on top.
  SetAlwaysOnTop(bool),
  /// Sets whether the window is visible on all workspaces.
  SetVisibleOnAllWorkspaces(bool),
  /// Sets whether the window content is protected from screen capture.
  SetContentProtected(bool),
  /// Sets the window size.
  SetSize(Size),
  /// Sets the minimum window size.
  SetMinSize(Option<Size>),
  /// Sets the maximum window size.
  SetMaxSize(Option<Size>),
  /// Sets the window size constraints.
  SetSizeConstraints(WindowSizeConstraints),
  /// Sets the window position.
  SetPosition(Position),
  /// Sets whether the window is fullscreen.
  SetFullscreen(bool),
  #[cfg(target_os = "macos")]
  SetSimpleFullscreen(bool),
  /// Focuses the window.
  SetFocus,
  /// Sets whether the window can be focused.
  SetFocusable(bool),
  /// Sets the window icon.
  SetIcon(TaoWindowIcon),
  /// Sets whether the window is hidden from the taskbar.
  SetSkipTaskbar(bool),
  /// Sets whether the cursor is confined to the window.
  SetCursorGrab(bool),
  /// Sets whether the cursor is visible over the window.
  SetCursorVisible(bool),
  /// Sets the cursor icon over the window.
  SetCursorIcon(CursorIcon),
  /// Sets the cursor position.
  SetCursorPosition(Position),
  /// Sets whether the window ignores cursor events.
  SetIgnoreCursorEvents(bool),
  /// Sets the badge count shown for the window.
  SetBadgeCount(Option<i64>, Option<String>),
  /// Sets the badge label shown for the window.
  SetBadgeLabel(Option<String>),
  /// Sets the overlay icon shown on the taskbar icon.
  SetOverlayIcon(Option<TaoIcon>),
  /// Sets the progress bar state shown on the taskbar icon.
  SetProgressBar(ProgressBarState),
  /// Sets the title bar style of the window.
  SetTitleBarStyle(tauri_utils::TitleBarStyle),
  /// Sets the traffic light position of the window.
  SetTrafficLightPosition(Position),
  /// Sets the window theme.
  SetTheme(Option<Theme>),
  /// Sets the window background color.
  SetBackgroundColor(Option<Color>),
  /// Starts dragging the window.
  DragWindow,
  /// Starts resizing the window in the given direction.
  ResizeDragWindow(tauri_runtime::ResizeDirection),
  /// Requests a redraw of the window.
  RequestRedraw,
  #[cfg(target_env = "ohos")]
  OhosWindowId(Sender<Option<i64>>),
}

/// A window event synthesized by the runtime rather than received from tao.
#[derive(Debug, Clone)]
pub enum SynthesizedWindowEvent {
  /// The window gained or lost focus.
  Focused(bool),
  /// A drag and drop operation happened over the window.
  DragDrop(DragDropEvent),
}

impl From<SynthesizedWindowEvent> for WindowEventWrapper {
  fn from(event: SynthesizedWindowEvent) -> Self {
    let event = match event {
      SynthesizedWindowEvent::Focused(focused) => WindowEvent::Focused(focused),
      SynthesizedWindowEvent::DragDrop(event) => WindowEvent::DragDrop(event),
    };
    Self(Some(event))
  }
}

/// Messages that can be sent to a webview.
pub enum WebviewMessage {
  /// Registers an event listener on the webview.
  AddEventListener(WebviewEventId, Box<dyn Fn(&WebviewEvent) + Send>),
  /// Evaluates JavaScript in the webview.
  #[cfg(not(all(feature = "tracing", not(target_os = "android"))))]
  EvaluateScript(String),
  #[cfg(all(feature = "tracing", not(target_os = "android")))]
  EvaluateScript(String, Sender<()>, tracing::Span),
  /// Evaluates JavaScript in the webview and invokes the callback with the result.
  #[cfg(not(all(feature = "tracing", not(target_os = "android"))))]
  EvaluateScriptWithCallback(String, Box<dyn Fn(String) + Send + 'static>),
  #[cfg(all(feature = "tracing", not(target_os = "android")))]
  EvaluateScriptWithCallback(
    String,
    Box<dyn Fn(String) + Send + 'static>,
    Sender<()>,
    tracing::Span,
  ),
  /// Requests the cookies stored for the given URL.
  CookiesForUrl(Url, Sender<Result<Vec<tauri_runtime::Cookie<'static>>>>),
  /// Requests all cookies of the webview profile.
  Cookies(Sender<Result<Vec<tauri_runtime::Cookie<'static>>>>),
  /// Stores a cookie in the webview profile.
  SetCookie(tauri_runtime::Cookie<'static>),
  /// Deletes a cookie from the webview profile.
  DeleteCookie(tauri_runtime::Cookie<'static>),
  /// Delivers a webview event to the listeners.
  WebviewEvent(WebviewEvent),
  /// Delivers a synthesized window event to the webview listeners.
  SynthesizedWindowEvent(SynthesizedWindowEvent),
  /// Navigates the webview to the given URL.
  Navigate(Url),
  /// Reloads the webview.
  Reload,
  /// Opens the print dialog for the webview.
  Print,
  /// Closes the webview page while keeping its window.
  Close,
  /// Shows the webview.
  Show,
  /// Hides the webview.
  Hide,
  /// Sets the webview position.
  SetPosition(Position),
  /// Sets the webview size.
  SetSize(Size),
  /// Sets the webview bounds.
  SetBounds(tauri_runtime::dpi::Rect),
  /// Focuses the webview.
  SetFocus,
  /// Moves the webview to another window.
  Reparent(WindowId, Sender<Result<()>>),
  /// Sets whether the webview resizes together with its window.
  SetAutoResize(bool),
  /// Sets the zoom level of the webview.
  SetZoom(f64),
  /// Sets the webview background color.
  SetBackgroundColor(Option<Color>),
  /// Clears all browsing data of the webview profile.
  ClearAllBrowsingData,
  #[cfg(target_env = "ohos")]
  CreatePdf(
    String,
    Option<tauri_runtime::PdfConfig>,
    Box<dyn Fn(bool) + Send + 'static>,
  ),
  // Getters
  /// Requests the current URL of the webview.
  Url(Sender<Result<String>>),
  /// Requests the current bounds of the webview.
  Bounds(Sender<Result<tauri_runtime::dpi::Rect>>),
  /// Requests the current position of the webview.
  Position(Sender<Result<PhysicalPosition<i32>>>),
  /// Requests the current size of the webview.
  Size(Sender<Result<PhysicalSize<u32>>>),
  /// Runs a closure with the platform webview handle.
  WithWebview(Box<dyn FnOnce(Webview) + Send>),
  // Devtools
  /// Opens the webview devtools.
  #[cfg(any(debug_assertions, feature = "devtools"))]
  OpenDevTools,
  /// Closes the webview devtools.
  #[cfg(any(debug_assertions, feature = "devtools"))]
  CloseDevTools,
  /// Requests whether the webview devtools are open.
  #[cfg(any(debug_assertions, feature = "devtools"))]
  IsDevToolsOpen(Sender<bool>),
}

/// Messages targeting the event loop itself.
pub enum EventLoopWindowTargetMessage {
  /// Requests the current cursor position.
  CursorPosition(Sender<Result<PhysicalPosition<f64>>>),
  /// Sets the theme of the event loop.
  SetTheme(Option<Theme>),
  /// Sets the theme of the event loop and hands it a receipt closure that the
  /// deferred OHOS `setColorMode` completion fires with the verdict (`true`
  /// applied / `false` failed, with the override rolled back). OHOS only: the
  /// tao event loop only accepts receipts on targets where the deferred
  /// `setColorMode` completion exists.
  #[cfg(target_env = "ohos")]
  SetThemeWithReceipt(Option<Theme>, Box<dyn FnOnce(bool) + Send + 'static>),
  /// Sets the filter applied to device events.
  SetDeviceEventFilter(DeviceEventFilter),
}

/// Closure that builds a window and returns the runtime window id.
pub type CreateWindowClosure<T> =
  Box<dyn FnOnce(&EventLoopWindowTarget<Message<T>>) -> Result<WindowWrapper> + Send>;

/// Closure that builds a webview and returns the runtime webview id.
pub type CreateWebviewClosure =
  Box<dyn FnOnce(&Window, CreateWebviewOptions) -> Result<WebviewWrapper> + Send>;

/// Options used when creating a webview through the event loop.
pub struct CreateWebviewOptions {
  /// The label of the webview that should receive focus.
  pub focused_webview: Arc<Mutex<Option<String>>>,
}

/// Messages processed by the tao event loop.
pub enum Message<T: 'static> {
  /// Runs a closure on the main thread.
  Task(Box<dyn FnOnce() + Send>),
  #[cfg(target_os = "macos")]
  SetActivationPolicy(ActivationPolicy),
  #[cfg(target_os = "macos")]
  SetDockVisibility(bool),
  /// Requests the event loop to exit with the given code.
  RequestExit(i32),
  /// A message targeting the application itself.
  Application(ApplicationMessage),
  /// A message targeting a window.
  Window(WindowId, WindowMessage),
  /// A message targeting a webview inside a window.
  Webview(WindowId, WebviewId, WebviewMessage),
  /// A message targeting the event loop itself.
  EventLoopWindowTarget(EventLoopWindowTargetMessage),
  /// Creates a webview inside the given window.
  CreateWebview(WindowId, CreateWebviewClosure),
  /// Creates a window from the given closure.
  CreateWindow(
    WindowId,
    CreateWindowClosure<T>,
    #[cfg(target_env = "ohos")] Sender<Result<()>>,
  ),
  /// Creates a window whose raw handle is used without being wrapped.
  CreateRawWindow(
    WindowId,
    Box<dyn FnOnce() -> (String, TaoWindowBuilder) + Send>,
    Sender<Result<Weak<Window>>>,
  ),
  /// A user event forwarded to the event loop.
  UserEvent(T),
}

impl<T: UserEvent> Clone for Message<T> {
  fn clone(&self) -> Self {
    match self {
      Self::UserEvent(t) => Self::UserEvent(t.clone()),
      _ => unimplemented!(),
    }
  }
}

/// The Tauri [`WebviewDispatch`] for [`Wry`].
#[derive(Debug, Clone)]
pub struct WryWebviewDispatcher<T: UserEvent> {
  window_id: Arc<Mutex<WindowId>>,
  webview_id: WebviewId,
  context: Context<T>,
}

impl<T: UserEvent> WebviewDispatch<T> for WryWebviewDispatcher<T> {
  type Runtime = Wry<T>;

  fn run_on_main_thread<F: FnOnce() + Send + 'static>(&self, f: F) -> Result<()> {
    send_user_message(&self.context, Message::Task(Box::new(f)))
  }

  fn on_webview_event<F: Fn(&WebviewEvent) + Send + 'static>(&self, f: F) -> WindowEventId {
    let id = self.context.next_webview_event_id();
    let _ = self.context.proxy.send_event(Message::Webview(
      *self.window_id.lock().unwrap(),
      self.webview_id,
      WebviewMessage::AddEventListener(id, Box::new(f)),
    ));
    id
  }

  fn with_webview<F: FnOnce(Box<dyn std::any::Any>) + Send + 'static>(&self, f: F) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::WithWebview(Box::new(move |webview| f(Box::new(webview)))),
      ),
    )
  }

  #[cfg(any(debug_assertions, feature = "devtools"))]
  fn open_devtools(&self) {
    let _ = send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::OpenDevTools,
      ),
    );
  }

  #[cfg(any(debug_assertions, feature = "devtools"))]
  fn close_devtools(&self) {
    let _ = send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::CloseDevTools,
      ),
    );
  }

  /// Gets the devtools window's current open state.
  #[cfg(any(debug_assertions, feature = "devtools"))]
  fn is_devtools_open(&self) -> Result<bool> {
    webview_getter!(self, WebviewMessage::IsDevToolsOpen)
  }

  // Getters

  fn url(&self) -> Result<String> {
    webview_getter!(self, WebviewMessage::Url)?
  }

  fn bounds(&self) -> Result<tauri_runtime::dpi::Rect> {
    webview_getter!(self, WebviewMessage::Bounds)?
  }

  fn position(&self) -> Result<PhysicalPosition<i32>> {
    webview_getter!(self, WebviewMessage::Position)?
  }

  fn size(&self) -> Result<PhysicalSize<u32>> {
    webview_getter!(self, WebviewMessage::Size)?
  }

  // Setters

  fn navigate(&self, url: Url) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::Navigate(url),
      ),
    )
  }

  fn reload(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::Reload,
      ),
    )
  }

  fn print(&self) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // ArkWeb WebviewController.createPdf backs this flow and is API 14+;
      // without the gate the chained ArkTS print fails on a missing temp PDF
      // with the real reason hidden.
      if openharmony_ability::version::sdk_api_version() < 14 {
        return Err(ohos_requires_api("print", 14));
      }
    }
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::Print,
      ),
    )
  }

  fn close(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::Close,
      ),
    )
  }

  fn set_bounds(&self, bounds: tauri_runtime::dpi::Rect) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::SetBounds(bounds),
      ),
    )
  }

  fn set_size(&self, size: Size) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::SetSize(size),
      ),
    )
  }

  fn set_position(&self, position: Position) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::SetPosition(position),
      ),
    )
  }

  fn set_focus(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::SetFocus,
      ),
    )
  }

  fn reparent(&self, window_id: WindowId) -> Result<()> {
    let mut current_window_id = self.window_id.lock().unwrap();
    let (tx, rx) = channel();
    send_user_message(
      &self.context,
      Message::Webview(
        *current_window_id,
        self.webview_id,
        WebviewMessage::Reparent(window_id, tx),
      ),
    )?;

    rx.recv().unwrap()?;

    *current_window_id = window_id;
    Ok(())
  }

  fn cookies_for_url(&self, url: Url) -> Result<Vec<Cookie<'static>>> {
    // Lock hygiene (design.md D1 fix-3, OHOS only): release the window_id guard
    // before rx.recv() — the original code held the Mutex across a blocking
    // channel receive, stalling other ops (set_position/set_focus/set_cookie)
    // on the same webview. On OHOS the receive can take long enough (bridge
    // round-trip through the main thread) for that to matter, so the guard is
    // dropped early there; other platforms keep the upstream behavior exactly.
    // Upstream holds the guard for the whole function on other platforms.
    #[cfg(not(target_env = "ohos"))]
    let _window_id_guard = self.window_id.lock().unwrap();
    #[cfg(target_env = "ohos")]
    let current_window_id = {
      let guard = self.window_id.lock().unwrap();
      *guard
    };
    #[cfg(not(target_env = "ohos"))]
    let current_window_id = *_window_id_guard;
    let (tx, rx) = channel();
    send_user_message(
      &self.context,
      Message::Webview(
        current_window_id,
        self.webview_id,
        WebviewMessage::CookiesForUrl(url, tx),
      ),
    )?;

    rx.recv().unwrap()
  }

  fn cookies(&self) -> Result<Vec<Cookie<'static>>> {
    webview_getter!(self, WebviewMessage::Cookies)?
  }

  fn set_cookie(&self, cookie: Cookie<'_>) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::SetCookie(cookie.into_owned()),
      ),
    )?;
    Ok(())
  }

  fn delete_cookie(&self, cookie: Cookie<'_>) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // ArkWeb has no single-cookie deletion API (wry's OHOS impl no-ops with a
      // warn). Surface the unified unsupported error instead of a silent Ok.
      let _ = cookie;
      return Err(ohos_unsupported("deleteCookie"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::DeleteCookie(cookie.into_owned()),
      ),
    )
  }

  fn set_auto_resize(&self, auto_resize: bool) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::SetAutoResize(auto_resize),
      ),
    )
  }

  #[cfg(all(feature = "tracing", not(target_os = "android")))]
  fn eval_script<S: Into<String>>(&self, script: S) -> Result<()> {
    // use a channel so the EvaluateScript task uses the current span as parent
    let (tx, rx) = channel();
    getter!(
      self,
      rx,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::EvaluateScript(script.into(), tx, tracing::Span::current()),
      )
    )
  }

  #[cfg(not(all(feature = "tracing", not(target_os = "android"))))]
  fn eval_script<S: Into<String>>(&self, script: S) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::EvaluateScript(script.into()),
      ),
    )
  }

  #[cfg(all(feature = "tracing", not(target_os = "android")))]
  fn eval_script_with_callback<S: Into<String>>(
    &self,
    script: S,
    callback: impl Fn(String) + Send + 'static,
  ) -> Result<()> {
    // use a channel so the EvaluateScript task uses the current span as parent
    let (tx, rx) = channel();
    getter!(
      self,
      rx,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::EvaluateScriptWithCallback(
          script.into(),
          Box::new(callback),
          tx,
          tracing::Span::current(),
        ),
      )
    )
  }

  #[cfg(not(all(feature = "tracing", not(target_os = "android"))))]
  fn eval_script_with_callback<S: Into<String>>(
    &self,
    script: S,
    callback: impl Fn(String) + Send + 'static,
  ) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::EvaluateScriptWithCallback(script.into(), Box::new(callback)),
      ),
    )
  }

  fn set_zoom(&self, scale_factor: f64) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::SetZoom(scale_factor),
      ),
    )
  }

  fn clear_all_browsing_data(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::ClearAllBrowsingData,
      ),
    )
  }

  #[cfg(target_env = "ohos")]
  fn create_pdf(
    &self,
    path: String,
    config: Option<tauri_runtime::PdfConfig>,
    callback: Box<dyn Fn(bool) + Send + 'static>,
  ) -> Result<()> {
    // ArkWeb createPdf is API 14+; without the gate the ArkTS typeof-detection
    // reports bare `false` through the callback with no reason.
    if openharmony_ability::version::sdk_api_version() < 14 {
      callback(false);
      return Err(ohos_requires_api("createPdf", 14));
    }
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::CreatePdf(path, config, callback),
      ),
    )
  }

  fn hide(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::Hide,
      ),
    )
  }

  fn show(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::Show,
      ),
    )
  }

  fn set_background_color(&self, color: Option<Color>) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Webview(
        *self.window_id.lock().unwrap(),
        self.webview_id,
        WebviewMessage::SetBackgroundColor(color),
      ),
    )
  }
}

/// The Tauri [`WindowDispatch`] for [`Wry`].
#[derive(Debug, Clone)]
pub struct WryWindowDispatcher<T: UserEvent> {
  window_id: WindowId,
  context: Context<T>,
  /// OHOS: captured at dispatcher construction (issue
  /// Eulogizethesun/tauri#238) -- true for UIAbility-container windows whose
  /// decoration buttons are OS-managed, gating main-window-only operations
  /// with an Err at this layer.
  #[cfg(target_env = "ohos")]
  is_ui_ability_main: bool,
}

// SAFETY: this is safe since the `Context` usage is guarded on `send_user_message`.
#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl<T: UserEvent> Sync for WryWindowDispatcher<T> {}

fn get_raw_window_handle<T: UserEvent>(
  dispatcher: &WryWindowDispatcher<T>,
) -> Result<std::result::Result<SendRawWindowHandle, raw_window_handle::HandleError>> {
  window_getter!(dispatcher, WindowMessage::RawWindowHandle)
}

impl<T: UserEvent> WindowDispatch<T> for WryWindowDispatcher<T> {
  type Runtime = Wry<T>;
  type WindowBuilder = WindowBuilderWrapper;

  fn run_on_main_thread<F: FnOnce() + Send + 'static>(&self, f: F) -> Result<()> {
    send_user_message(&self.context, Message::Task(Box::new(f)))
  }

  fn on_window_event<F: Fn(&WindowEvent) + Send + 'static>(&self, f: F) -> WindowEventId {
    let id = self.context.next_window_event_id();
    let _ = self.context.proxy.send_event(Message::Window(
      self.window_id,
      WindowMessage::AddEventListener(id, Box::new(f)),
    ));
    id
  }

  // Getters

  fn scale_factor(&self) -> Result<f64> {
    window_getter!(self, WindowMessage::ScaleFactor)
  }

  fn inner_position(&self) -> Result<PhysicalPosition<i32>> {
    window_getter!(self, WindowMessage::InnerPosition)?
  }

  fn outer_position(&self) -> Result<PhysicalPosition<i32>> {
    window_getter!(self, WindowMessage::OuterPosition)?
  }

  fn inner_size(&self) -> Result<PhysicalSize<u32>> {
    window_getter!(self, WindowMessage::InnerSize)
  }

  fn outer_size(&self) -> Result<PhysicalSize<u32>> {
    window_getter!(self, WindowMessage::OuterSize)
  }

  fn is_fullscreen(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsFullscreen)
  }

  fn is_minimized(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsMinimized)
  }

  fn is_maximized(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsMaximized)
  }

  fn is_focused(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsFocused)
  }

  /// Gets the window's current decoration state.
  fn is_decorated(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsDecorated)
  }

  /// Gets the window's current resizable state.
  fn is_resizable(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsResizable)
  }

  /// Gets the current native window's maximize button state
  fn is_maximizable(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsMaximizable)
  }

  /// Gets the current native window's minimize button state
  fn is_minimizable(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsMinimizable)
  }

  /// Gets the current native window's close button state
  fn is_closable(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsClosable)
  }

  fn is_visible(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsVisible)
  }

  fn title(&self) -> Result<String> {
    window_getter!(self, WindowMessage::Title)
  }

  fn current_monitor(&self) -> Result<Option<Monitor>> {
    Ok(window_getter!(self, WindowMessage::CurrentMonitor)?.map(|m| MonitorHandleWrapper(m).into()))
  }

  fn primary_monitor(&self) -> Result<Option<Monitor>> {
    Ok(window_getter!(self, WindowMessage::PrimaryMonitor)?.map(|m| MonitorHandleWrapper(m).into()))
  }

  fn monitor_from_point(&self, x: f64, y: f64) -> Result<Option<Monitor>> {
    let (tx, rx) = channel();

    let _ = send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::MonitorFromPoint(tx, (x, y))),
    );

    Ok(
      rx.recv()
        .map_err(|_| crate::Error::FailedToReceiveMessage)?
        .map(|m| MonitorHandleWrapper(m).into()),
    )
  }

  fn available_monitors(&self) -> Result<Vec<Monitor>> {
    Ok(
      window_getter!(self, WindowMessage::AvailableMonitors)?
        .into_iter()
        .map(|m| MonitorHandleWrapper(m).into())
        .collect(),
    )
  }

  fn theme(&self) -> Result<Theme> {
    window_getter!(self, WindowMessage::Theme)
  }

  fn is_enabled(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsEnabled)
  }

  fn is_always_on_top(&self) -> Result<bool> {
    window_getter!(self, WindowMessage::IsAlwaysOnTop)
  }

  #[cfg(all(
    any(
      target_os = "linux",
      target_os = "dragonfly",
      target_os = "freebsd",
      target_os = "netbsd",
      target_os = "openbsd",
    ),
    not(target_env = "ohos")
  ))]
  fn gtk_window(&self) -> Result<gtk::ApplicationWindow> {
    window_getter!(self, WindowMessage::GtkWindow).map(|w| w.0)
  }

  #[cfg(all(
    any(
      target_os = "linux",
      target_os = "dragonfly",
      target_os = "freebsd",
      target_os = "netbsd",
      target_os = "openbsd",
    ),
    not(target_env = "ohos")
  ))]
  fn default_vbox(&self) -> Result<gtk::Box> {
    window_getter!(self, WindowMessage::GtkBox).map(|w| w.0)
  }

  /// Returns the name of the Android activity associated with this window.
  #[cfg(target_os = "android")]
  fn activity_name(&self) -> Result<String> {
    window_getter!(self, WindowMessage::ActivityName)
  }

  /// Returns the identifier of the UIScene tied to this UIWindow.
  #[cfg(target_os = "ios")]
  fn scene_identifier(&self) -> Result<String> {
    window_getter!(self, WindowMessage::SceneIdentifier)
  }

  fn window_handle(
    &self,
  ) -> std::result::Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
    get_raw_window_handle(self)
      .map_err(|_| raw_window_handle::HandleError::Unavailable)
      .and_then(|r| r.map(|h| unsafe { raw_window_handle::WindowHandle::borrow_raw(h.0) }))
  }

  // Setters

  fn center(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::Center),
    )
  }

  fn request_user_attention(&self, request_type: Option<UserAttentionType>) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(
        self.window_id,
        WindowMessage::RequestUserAttention(request_type.map(Into::into)),
      ),
    )
  }

  // Creates a window by dispatching a message to the event loop.
  // Note that this must be called from a separate thread, otherwise the channel will introduce a deadlock.
  fn create_window<F: Fn(RawWindow) + Send + 'static>(
    &mut self,
    pending: PendingWindow<T, Self::Runtime>,
    after_window_creation: Option<F>,
  ) -> Result<DetachedWindow<T, Self::Runtime>> {
    self.context.create_window(pending, after_window_creation)
  }

  // Creates a webview by dispatching a message to the event loop.
  // Note that this must be called from a separate thread, otherwise the channel will introduce a deadlock.
  fn create_webview(
    &mut self,
    pending: PendingWebview<T, Self::Runtime>,
  ) -> Result<DetachedWebview<T, Self::Runtime>> {
    self.context.create_webview(self.window_id, pending)
  }

  fn set_resizable(&self, resizable: bool) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetResizable(resizable)),
    )
  }

  fn set_enabled(&self, enabled: bool) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // #225: OHOS has no window enabled/disabled API. tao has no
      // `set_enabled`; the main-thread arm calls the void WindowExt stub
      // (window/mod.rs:65), so pre-fix the message was dispatched and
      // no-op'd there (nothing errored, nothing discarded) -- fail at the
      // dispatcher so the caller sees it.
      let _ = enabled;
      return Err(ohos_unsupported("setEnabled"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetEnabled(enabled)),
    )
  }

  fn set_maximizable(&self, maximizable: bool) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // Issue Eulogizethesun/tauri#238: the UIAbility main window's three
      // decoration buttons are OS-managed (@ohos.window has no API for these
      // operation-level flags: per-button visibility via
      // setWindowTitleButtonVisible (API 14+) and style injection via
      // setDecorButtonStyle exist, but neither disables the operations) --
      // fail at the dispatcher so the caller sees the Err
      // (the message handlers discard tao Results; tao only log::errors).
      // Sub-windows dispatch normally: the flags drive their buttons.
      if self.is_ui_ability_main {
        let _ = maximizable;
        return Err(ohos_unsupported(
          "setting window buttons on the main window",
        ));
      }
    }
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetMaximizable(maximizable)),
    )
  }

  fn set_minimizable(&self, minimizable: bool) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // Issue Eulogizethesun/tauri#238 -- see set_maximizable.
      if self.is_ui_ability_main {
        let _ = minimizable;
        return Err(ohos_unsupported(
          "setting window buttons on the main window",
        ));
      }
    }
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetMinimizable(minimizable)),
    )
  }

  fn set_closable(&self, closable: bool) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // Issue Eulogizethesun/tauri#238 -- see set_maximizable.
      if self.is_ui_ability_main {
        let _ = closable;
        return Err(ohos_unsupported(
          "setting window buttons on the main window",
        ));
      }
    }
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetClosable(closable)),
    )
  }

  fn set_title<S: Into<String>>(&self, title: S) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetTitle(title.into())),
    )
  }

  fn maximize(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::Maximize),
    )
  }

  fn unmaximize(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::Unmaximize),
    )
  }

  fn minimize(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::Minimize),
    )
  }

  fn unminimize(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::Unminimize),
    )
  }

  fn show(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::Show),
    )
  }

  fn hide(&self) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // Issue Eulogizethesun/tauri#237 (+ #241 kind-split): per the
      // @ohos.window SDK d.ts, minimize() has dual semantics by caller type:
      // on a MAIN window it minimizes to the taskbar (not hide; restored from
      // the dock), while on sub-windows / floating windows it hides the
      // window (restorable via showWindow(), @since 9; minimize itself is
      // @since 11). So the main window
      // has no hide semantics at all (UIAbility-level hideAbility is out of
      // reach on PC/2in1 until the A1 entitlement) and fails at the
      // dispatcher -- the message handlers intentionally discard tao Results,
      // so this is the only layer the caller sees (same pattern as setEnabled
      // #225). Sub-windows fall through to tao, whose `set_visible(false)` is
      // THE hide primitive for them (tao T28-4 restores the kind-split); the
      // former blanket Err regressed every sub-window hide (issue
      // Eulogizethesun/tauri#241, aligned with the driver-generated
      // float.hide+show+center contract).
      if self.is_ui_ability_main {
        return Err(ohos_unsupported("hiding the main window"));
      }
    }
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::Hide),
    )
  }

  fn close(&self) -> Result<()> {
    // NOTE: close cannot use the `send_user_message` function because it accesses the event loop callback
    self
      .context
      .proxy
      .send_event(Message::Window(self.window_id, WindowMessage::Close))
      .map_err(|_| Error::FailedToSendMessage)
  }

  fn destroy(&self) -> Result<()> {
    // NOTE: destroy cannot use the `send_user_message` function because it accesses the event loop callback
    self
      .context
      .proxy
      .send_event(Message::Window(self.window_id, WindowMessage::Destroy))
      .map_err(|_| Error::FailedToSendMessage)
  }

  fn set_decorations(&self, decorations: bool) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetDecorations(decorations)),
    )
  }

  fn set_shadow(&self, enable: bool) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // OHOS windows have no shadow concept; unified unsupported error
      // (the ArkTS layer would silently ignore this op).
      let _ = enable;
      return Err(ohos_unsupported("setShadow"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetShadow(enable)),
    )
  }

  fn set_always_on_bottom(&self, always_on_bottom: bool) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // No OHOS API keeps a window below others; tao's OHOS impl is an empty
      // no-op, so surface the unified unsupported error instead.
      let _ = always_on_bottom;
      return Err(ohos_unsupported("setAlwaysOnBottom"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(
        self.window_id,
        WindowMessage::SetAlwaysOnBottom(always_on_bottom),
      ),
    )
  }

  fn set_always_on_top(&self, always_on_top: bool) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // setWindowTopmost is API 14+. Below that the ArkTS layer no-ops with a
      // hilog warn; surface the unified version error instead so callers know.
      let _ = always_on_top;
      if openharmony_ability::version::sdk_api_version() < 14 {
        return Err(ohos_requires_api("setAlwaysOnTop", 14));
      }
    }
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetAlwaysOnTop(always_on_top)),
    )
  }

  fn set_visible_on_all_workspaces(&self, visible_on_all_workspaces: bool) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // OHOS has no workspace concept; unified unsupported error.
      let _ = visible_on_all_workspaces;
      return Err(ohos_unsupported("setVisibleOnAllWorkspaces"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(
        self.window_id,
        WindowMessage::SetVisibleOnAllWorkspaces(visible_on_all_workspaces),
      ),
    )
  }

  fn set_content_protected(&self, protected: bool) -> Result<()> {
    // OHOS: dispatched like every other platform — tao implements
    // setContentProtection (bridge set_window_privacy_mode, API 15+, tao
    // window.rs set_content_protection; see also the WindowMessage dispatch
    // arm for SetContentProtected). An earlier gate returned
    // ohos_unsupported("setContentProtection") from this spot, which failed
    // the window.setContentProtection demo test (#115) on devices where the
    // operation works.
    //
    // Deliberate exception to this PR's "honest Err below the API level"
    // convention (print/createPdf/setAlwaysOnTop/setCursorGrab/
    // startResizeDragging all gate with ohos_requires_api): on API < 15 tao
    // logs a clear warning and no-ops instead, and this stays a silent Ok.
    // Two structural reasons: tao's public set_content_protection returns
    // `()` (an Err is not expressible at that layer without changing the
    // upstream signature), and upstream tao keeps the same silent no-op
    // contract on Linux for the identical operation — an OHOS-only Err gate
    // would make the two platforms disagree about a no-op.
    send_user_message(
      &self.context,
      Message::Window(
        self.window_id,
        WindowMessage::SetContentProtected(protected),
      ),
    )
  }

  fn set_size(&self, size: Size) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetSize(size)),
    )
  }

  fn set_min_size(&self, size: Option<Size>) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetMinSize(size)),
    )
  }

  fn set_max_size(&self, size: Option<Size>) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetMaxSize(size)),
    )
  }

  fn set_size_constraints(&self, constraints: WindowSizeConstraints) -> Result<()> {
    // OHOS: no gate here on purpose. The message handler below funnels into
    // tao's `set_inner_size_constraints`, which on OHOS shares the exact same
    // `apply_window_limits` → ArkTS `setWindowLimits` path as the builder-time
    // `with_inner_size_constraints` attributes (the constraints cache is the
    // single funnel). Gating the runtime entry while leaving the builder entry
    // open produced "works at creation, Errs afterwards" on the same window.
    send_user_message(
      &self.context,
      Message::Window(
        self.window_id,
        WindowMessage::SetSizeConstraints(constraints),
      ),
    )
  }

  fn set_position(&self, position: Position) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetPosition(position)),
    )
  }

  fn set_fullscreen(&self, fullscreen: bool) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetFullscreen(fullscreen)),
    )
  }

  #[cfg(target_os = "macos")]
  fn set_simple_fullscreen(&self, enable: bool) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetSimpleFullscreen(enable)),
    )
  }

  fn set_focus(&self) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetFocus),
    )
  }

  fn set_focusable(&self, focusable: bool) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetFocusable(focusable)),
    )
  }

  fn set_icon(&self, icon: Icon) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // OHOS windows cannot change their icon at runtime (set at install time);
      // tao's set_window_icon is a no-op. Note TaoIcon::try_from is skipped
      // entirely on this path.
      let _ = icon;
      return Err(ohos_unsupported("setIcon"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(
        self.window_id,
        WindowMessage::SetIcon(TaoIcon::try_from(icon)?.0),
      ),
    )
  }

  fn set_skip_taskbar(&self, skip: bool) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // OHOS windows are always represented in the recent-apps/task view;
      // there is no skip-taskbar API. Unified unsupported error.
      let _ = skip;
      return Err(ohos_unsupported("setSkipTaskbar"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetSkipTaskbar(skip)),
    )
  }

  fn set_cursor_grab(&self, grab: bool) -> crate::Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // OH_WindowManager_LockCursor NDK is API 22+ (tao keeps a defense-in-depth
      // gate). Surface the unified version error at the dispatcher so the
      // message reaches the caller — the message handler discards tao Results.
      let _ = grab;
      if openharmony_ability::version::sdk_api_version() < 22 {
        return Err(ohos_requires_api("setCursorGrab", 22));
      }
    }
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetCursorGrab(grab)),
    )
  }

  fn set_cursor_visible(&self, visible: bool) -> crate::Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetCursorVisible(visible)),
    )
  }

  fn set_cursor_icon(&self, icon: CursorIcon) -> crate::Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetCursorIcon(icon)),
    )
  }

  fn set_cursor_position<Pos: Into<Position>>(&self, position: Pos) -> crate::Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // OHOS has no API to move the system cursor; tao returns
      // Err(NotSupported) which the message handler would discard.
      let _ = position;
      return Err(ohos_unsupported("setCursorPosition"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(
        self.window_id,
        WindowMessage::SetCursorPosition(position.into()),
      ),
    )
  }

  fn set_ignore_cursor_events(&self, ignore: bool) -> crate::Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetIgnoreCursorEvents(ignore)),
    )
  }

  fn start_dragging(&self) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // OHOS startMoving must be called from inside a touch-down callback
      // (SubWindowPage title bar) -- it cannot work from a command context.
      // tao's drag_window is a documented no-op returning Ok.
      return Err(ohos_unsupported("startDragging"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::DragWindow),
    )
  }

  fn start_resize_dragging(&self, direction: tauri_runtime::ResizeDirection) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // OHOS enableDrag (API 20+) enables edge-drag resize but ignores the
      // direction — degraded-usable on API 20+ (kept as-is), while below API 20
      // the ArkTS side throws and tao's fire-and-forget swallows it, i.e. the
      // call has no effect at all — surface the unified version error there.
      let _ = direction;
      if openharmony_ability::version::sdk_api_version() < 20 {
        return Err(ohos_requires_api("startResizeDragging", 20));
      }
    }
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::ResizeDragWindow(direction)),
    )
  }

  fn set_badge_count(&self, count: Option<i64>, desktop_filename: Option<String>) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // App badges only exist on macOS dock / iOS / Linux docks; OHOS has no
      // equivalent. Unified unsupported error instead of a silent no-op.
      let _ = (count, desktop_filename);
      return Err(ohos_unsupported("setBadgeCount"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(
        self.window_id,
        WindowMessage::SetBadgeCount(count, desktop_filename),
      ),
    )
  }

  fn set_badge_label(&self, label: Option<String>) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // macOS dock-only feature; no OHOS equivalent.
      let _ = label;
      return Err(ohos_unsupported("setBadgeLabel"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetBadgeLabel(label)),
    )
  }

  fn set_overlay_icon(&self, icon: Option<Icon>) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // Windows taskbar-only feature; no OHOS equivalent.
      let _ = icon;
      return Err(ohos_unsupported("setOverlayIcon"));
    }
    #[cfg(not(target_env = "ohos"))]
    {
      let icon: Result<Option<TaoIcon>> =
        icon.map_or(Ok(None), |x| Ok(Some(TaoIcon::try_from(x)?)));

      send_user_message(
        &self.context,
        Message::Window(self.window_id, WindowMessage::SetOverlayIcon(icon?)),
      )
    }
  }

  fn set_progress_bar(&self, progress_state: ProgressBarState) -> Result<()> {
    #[cfg(target_env = "ohos")]
    {
      // Taskbar/dock progress indication; tao's OHOS impl is an empty no-op.
      let _ = progress_state;
      return Err(ohos_unsupported("setProgressBar"));
    }
    #[cfg(not(target_env = "ohos"))]
    send_user_message(
      &self.context,
      Message::Window(
        self.window_id,
        WindowMessage::SetProgressBar(progress_state),
      ),
    )
  }

  fn set_title_bar_style(&self, style: tauri_utils::TitleBarStyle) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetTitleBarStyle(style)),
    )
  }

  fn set_traffic_light_position(&self, position: Position) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(
        self.window_id,
        WindowMessage::SetTrafficLightPosition(position),
      ),
    )
  }

  fn set_theme(&self, theme: Option<Theme>) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetTheme(theme)),
    )
  }

  fn set_background_color(&self, color: Option<Color>) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Window(self.window_id, WindowMessage::SetBackgroundColor(color)),
    )
  }

  #[cfg(target_env = "ohos")]
  fn ohos_window_id(&self) -> Result<Option<i64>> {
    window_getter!(self, WindowMessage::OhosWindowId)
  }
}

/// A webview handle held by the main thread context.
#[derive(Clone)]
pub struct WebviewWrapper {
  label: String,
  id: WebviewId,
  inner: Rc<WebView>,
  context_store: WebContextStore,
  webview_event_listeners: WebviewEventListeners,
  // the key of the WebContext if it's not shared
  context_key: Option<PathBuf>,
  // OHOS auto-resize machinery: armed/parked rates + bounds-cache realness
  // (issue Eulogizethesun/tauri#244). Desktop only reads/writes `rates`.
  bounds: Arc<Mutex<WebviewAutoResizeState>>,
}

impl Deref for WebviewWrapper {
  type Target = WebView;

  #[inline(always)]
  fn deref(&self) -> &Self::Target {
    &self.inner
  }
}

impl Drop for WebviewWrapper {
  fn drop(&mut self) {
    if Rc::get_mut(&mut self.inner).is_some() {
      let mut context_store = self.context_store.lock().unwrap();

      if let Some(web_context) = context_store.get_mut(&self.context_key) {
        web_context.referenced_by_webviews.remove(&self.label);

        // https://github.com/tauri-apps/tauri/issues/14626
        // Because WebKit does not close its network process even when no webviews are running,
        // we need to ensure to re-use the existing process on Linux by keeping the WebContext
        // alive for the lifetime of the app.
        // WebKit on macOS handles this itself.
        #[cfg(not(any(
          target_os = "linux",
          target_os = "dragonfly",
          target_os = "freebsd",
          target_os = "netbsd",
          target_os = "openbsd"
        )))]
        if web_context.referenced_by_webviews.is_empty() {
          context_store.remove(&self.context_key);
        }
      }
    }
  }
}

/// A window and its webviews held by the main thread context.
pub struct WindowWrapper {
  label: String,
  inner: Option<Arc<Window>>,
  // whether this window has child webviews
  // or it's just a container for a single webview
  has_children: AtomicBool,
  webviews: Vec<WebviewWrapper>,
  window_event_listeners: WindowEventListeners,
  #[cfg(windows)]
  background_color: Option<tao::window::RGBA>,
  #[cfg(windows)]
  is_window_transparent: bool,
  #[cfg(windows)]
  surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
  focused_webview: Arc<Mutex<Option<String>>>,
}

impl WindowWrapper {
  /// Returns the label of the window.
  pub fn label(&self) -> &str {
    &self.label
  }
}

impl fmt::Debug for WindowWrapper {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("WindowWrapper")
      .field("label", &self.label)
      .field("inner", &self.inner)
      .finish()
  }
}

/// Event loop proxy that sends user events through the runtime message channel.
#[derive(Debug, Clone)]
pub struct EventProxy<T: UserEvent>(TaoEventLoopProxy<Message<T>>);

#[cfg(target_os = "ios")]
#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl<T: UserEvent> Sync for EventProxy<T> {}

impl<T: UserEvent> EventLoopProxy<T> for EventProxy<T> {
  fn send_event(&self, event: T) -> Result<()> {
    self
      .0
      .send_event(Message::UserEvent(event))
      .map_err(|_| Error::EventLoopClosed)
  }
}

/// Factory that builds a runtime plugin from the runtime context.
pub trait PluginBuilder<T: UserEvent> {
  /// The plugin type produced by this builder.
  type Plugin: Plugin<T>;
  /// Builds the plugin with the given runtime context.
  fn build(self, context: Context<T>) -> Self::Plugin;
}

/// Extension hook that observes runtime events on the main thread.
pub trait Plugin<T: UserEvent> {
  /// Called for each runtime event; returns `true` when the event was handled.
  fn on_event(
    &mut self,
    event: &Event<Message<T>>,
    event_loop: &EventLoopWindowTarget<Message<T>>,
    proxy: &TaoEventLoopProxy<Message<T>>,
    control_flow: &mut ControlFlow,
    context: EventLoopIterationContext<'_, T>,
    web_context: &WebContextStore,
  ) -> bool;
}

/// A Tauri [`Runtime`] wrapper around wry.
pub struct Wry<T: UserEvent> {
  context: Context<T>,
  event_loop: EventLoop<Message<T>>,
}

impl<T: UserEvent> fmt::Debug for Wry<T> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("Wry")
      .field("main_thread_id", &self.context.main_thread_id)
      .field("event_loop", &self.event_loop)
      .field("windows", &self.context.main_thread.windows)
      .field("web_context", &self.context.main_thread.web_context)
      .finish()
  }
}

/// A handle to the Wry runtime.
#[derive(Debug, Clone)]
pub struct WryHandle<T: UserEvent> {
  context: Context<T>,
}

// SAFETY: this is safe since the `Context` usage is guarded on `send_user_message`.
#[allow(clippy::non_send_fields_in_send_ty)]
unsafe impl<T: UserEvent> Sync for WryHandle<T> {}

impl<T: UserEvent> WryHandle<T> {
  /// Creates a new tao window using a callback, and returns its window id.
  pub fn create_tao_window<F: FnOnce() -> (String, TaoWindowBuilder) + Send + 'static>(
    &self,
    f: F,
  ) -> Result<Weak<Window>> {
    let id = self.context.next_window_id();
    let (tx, rx) = channel();
    send_user_message(&self.context, Message::CreateRawWindow(id, Box::new(f), tx))?;
    rx.recv().unwrap()
  }

  /// Gets the [`WebviewId'] associated with the given [`WindowId`].
  pub fn window_id(&self, window_id: TaoWindowId) -> WindowId {
    *self
      .context
      .window_id_map
      .0
      .lock()
      .unwrap()
      .get(&window_id)
      .unwrap()
  }

  /// Send a message to the event loop.
  pub fn send_event(&self, message: Message<T>) -> Result<()> {
    self
      .context
      .proxy
      .send_event(message)
      .map_err(|_| Error::FailedToSendMessage)?;
    Ok(())
  }

  /// Registers a runtime plugin.
  pub fn plugin<P: PluginBuilder<T> + 'static>(&mut self, plugin: P)
  where
    <P as PluginBuilder<T>>::Plugin: Send,
  {
    self
      .context
      .plugins
      .lock()
      .unwrap()
      .push(Box::new(plugin.build(self.context.clone())));
  }
}

impl<T: UserEvent> RuntimeHandle<T> for WryHandle<T> {
  type Runtime = Wry<T>;

  fn create_proxy(&self) -> EventProxy<T> {
    EventProxy(self.context.proxy.clone())
  }

  #[cfg(target_os = "macos")]
  fn set_activation_policy(&self, activation_policy: ActivationPolicy) -> Result<()> {
    send_user_message(
      &self.context,
      Message::SetActivationPolicy(activation_policy),
    )
  }

  #[cfg(target_os = "macos")]
  fn set_dock_visibility(&self, visible: bool) -> Result<()> {
    send_user_message(&self.context, Message::SetDockVisibility(visible))
  }

  fn request_exit(&self, code: i32) -> Result<()> {
    // NOTE: request_exit cannot use the `send_user_message` function because it accesses the event loop callback
    self
      .context
      .proxy
      .send_event(Message::RequestExit(code))
      .map_err(|_| Error::FailedToSendMessage)
  }

  // Creates a window by dispatching a message to the event loop.
  // Note that this must be called from a separate thread, otherwise the channel will introduce a deadlock.
  fn create_window<F: Fn(RawWindow) + Send + 'static>(
    &self,
    pending: PendingWindow<T, Self::Runtime>,
    after_window_creation: Option<F>,
  ) -> Result<DetachedWindow<T, Self::Runtime>> {
    self.context.create_window(pending, after_window_creation)
  }

  // Creates a webview by dispatching a message to the event loop.
  // Note that this must be called from a separate thread, otherwise the channel will introduce a deadlock.
  fn create_webview(
    &self,
    window_id: WindowId,
    pending: PendingWebview<T, Self::Runtime>,
  ) -> Result<DetachedWebview<T, Self::Runtime>> {
    self.context.create_webview(window_id, pending)
  }

  fn run_on_main_thread<F: FnOnce() + Send + 'static>(&self, f: F) -> Result<()> {
    send_user_message(&self.context, Message::Task(Box::new(f)))
  }

  fn display_handle(
    &self,
  ) -> std::result::Result<DisplayHandle<'_>, raw_window_handle::HandleError> {
    self.context.main_thread.window_target.display_handle()
  }

  fn primary_monitor(&self) -> Option<Monitor> {
    self
      .context
      .main_thread
      .window_target
      .primary_monitor()
      .map(|m| MonitorHandleWrapper(m).into())
  }

  fn monitor_from_point(&self, x: f64, y: f64) -> Option<Monitor> {
    self
      .context
      .main_thread
      .window_target
      .monitor_from_point(x, y)
      .map(|m| MonitorHandleWrapper(m).into())
  }

  fn available_monitors(&self) -> Vec<Monitor> {
    self
      .context
      .main_thread
      .window_target
      .available_monitors()
      .map(|m| MonitorHandleWrapper(m).into())
      .collect()
  }

  fn cursor_position(&self) -> Result<PhysicalPosition<f64>> {
    event_loop_window_getter!(self, EventLoopWindowTargetMessage::CursorPosition)?
      .map(PhysicalPositionWrapper)
      .map(Into::into)
      .map_err(|_| Error::FailedToGetCursorPosition)
  }

  fn set_theme(&self, theme: Option<Theme>) {
    let _ = send_user_message(
      &self.context,
      Message::EventLoopWindowTarget(EventLoopWindowTargetMessage::SetTheme(theme)),
    );
  }

  /// OHOS only: routes the theme change plus its receipt to the event loop,
  /// which submits the color-mode request through
  /// `AppControlClient::set_color_mode` (request-id correlated). The receipt
  /// fires from the bridge executor task that received the deferred ArkTS
  /// `setColorMode` completion, not from an event-loop drain. The bare
  /// `Box<dyn FnOnce(bool) + Send + 'static>` unifies with tao's
  /// `ThemeReceipt` alias at the facade call.
  #[cfg(target_env = "ohos")]
  fn set_theme_with_receipt(
    &self,
    theme: Option<Theme>,
    receipt: Box<dyn FnOnce(bool) + Send + 'static>,
  ) -> tauri_runtime::Result<()> {
    send_user_message(
      &self.context,
      Message::EventLoopWindowTarget(EventLoopWindowTargetMessage::SetThemeWithReceipt(
        theme, receipt,
      )),
    )
  }

  #[cfg(target_os = "macos")]
  fn show(&self) -> tauri_runtime::Result<()> {
    send_user_message(
      &self.context,
      Message::Application(ApplicationMessage::Show),
    )
  }

  #[cfg(target_os = "macos")]
  fn hide(&self) -> tauri_runtime::Result<()> {
    send_user_message(
      &self.context,
      Message::Application(ApplicationMessage::Hide),
    )
  }

  fn set_device_event_filter(&self, filter: DeviceEventFilter) {
    let _ = send_user_message(
      &self.context,
      Message::EventLoopWindowTarget(EventLoopWindowTargetMessage::SetDeviceEventFilter(filter)),
    );
  }

  #[cfg(target_os = "android")]
  fn find_class<'a>(
    &self,
    env: &mut jni::JNIEnv<'a>,
    activity: &jni::objects::JObject<'_>,
    name: impl Into<String>,
  ) -> std::result::Result<jni::objects::JClass<'a>, jni::errors::Error> {
    find_class(env, activity, name.into())
  }

  #[cfg(target_os = "android")]
  fn run_on_android_context<F>(&self, f: F)
  where
    F: FnOnce(&mut jni::JNIEnv, &jni::objects::JObject, &jni::objects::JObject) + Send + 'static,
  {
    dispatch(f)
  }

  #[cfg(any(target_os = "macos", target_os = "ios"))]
  fn fetch_data_store_identifiers<F: FnOnce(Vec<[u8; 16]>) + Send + 'static>(
    &self,
    cb: F,
  ) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Application(ApplicationMessage::FetchDataStoreIdentifiers(Box::new(cb))),
    )
  }

  #[cfg(any(target_os = "macos", target_os = "ios"))]
  fn remove_data_store<F: FnOnce(Result<()>) + Send + 'static>(
    &self,
    uuid: [u8; 16],
    cb: F,
  ) -> Result<()> {
    send_user_message(
      &self.context,
      Message::Application(ApplicationMessage::RemoveDataStore(uuid, Box::new(cb))),
    )
  }
}

impl<T: UserEvent> Wry<T> {
  fn init_with_builder(
    mut event_loop_builder: EventLoopBuilder<Message<T>>,
    #[allow(unused_variables)] args: RuntimeInitArgs,
  ) -> Result<Self> {
    #[cfg(windows)]
    if let Some(hook) = args.msg_hook {
      use tao::platform::windows::EventLoopBuilderExtWindows;
      event_loop_builder.with_msg_hook(hook);
    }

    #[cfg(target_env = "ohos")]
    {
      event_loop_builder.with_openharmony_app(args.app);
    }

    #[cfg(all(
      any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
      ),
      not(target_env = "ohos")
    ))]
    if let Some(app_id) = args.app_id {
      use tao::platform::unix::EventLoopBuilderExtUnix;
      event_loop_builder.with_app_id(app_id);
    }
    Self::init(event_loop_builder.build())
  }

  fn init(event_loop: EventLoop<Message<T>>) -> Result<Self> {
    let main_thread_id = current_thread().id();
    let web_context = WebContextStore::default();

    let windows = Arc::new(WindowsStore(RefCell::new(BTreeMap::default())));
    let exit_state = Arc::new(ExitState::new(false));
    let window_id_map = WindowIdStore::default();

    let context = Context {
      window_id_map,
      main_thread_id,
      proxy: event_loop.create_proxy(),
      main_thread: DispatcherMainThreadContext {
        window_target: event_loop.deref().clone(),
        web_context,
        windows,
        exit_state,
        #[cfg(feature = "tracing")]
        active_tracing_spans: Default::default(),
      },
      plugins: Default::default(),
      next_window_id: Default::default(),
      next_webview_id: Default::default(),
      next_window_event_id: Default::default(),
      next_webview_event_id: Default::default(),
      webview_runtime_installed: wry::webview_version().is_ok(),
      #[cfg(target_env = "ohos")]
      ohos_main_window_registry: Default::default(),
      #[cfg(target_env = "ohos")]
      ohos_pending_close: Default::default(),
      #[cfg(target_env = "ohos")]
      ohos_close_ability_pending: Default::default(),
    };

    Ok(Self {
      context,
      event_loop,
    })
  }
}

impl<T: UserEvent> Runtime<T> for Wry<T> {
  type WindowDispatcher = WryWindowDispatcher<T>;
  type WebviewDispatcher = WryWebviewDispatcher<T>;
  type Handle = WryHandle<T>;

  type EventLoopProxy = EventProxy<T>;

  fn new(args: RuntimeInitArgs) -> Result<Self> {
    Self::init_with_builder(EventLoopBuilder::<Message<T>>::with_user_event(), args)
  }
  #[cfg(all(
    any(
      target_os = "linux",
      target_os = "dragonfly",
      target_os = "freebsd",
      target_os = "netbsd",
      target_os = "openbsd",
    ),
    not(target_env = "ohos")
  ))]
  fn new_any_thread(args: RuntimeInitArgs) -> Result<Self> {
    use tao::platform::unix::EventLoopBuilderExtUnix;
    let mut event_loop_builder = EventLoopBuilder::<Message<T>>::with_user_event();
    event_loop_builder.with_any_thread(true);
    Self::init_with_builder(event_loop_builder, args)
  }

  #[cfg(windows)]
  fn new_any_thread(args: RuntimeInitArgs) -> Result<Self> {
    use tao::platform::windows::EventLoopBuilderExtWindows;
    let mut event_loop_builder = EventLoopBuilder::<Message<T>>::with_user_event();
    event_loop_builder.with_any_thread(true);
    Self::init_with_builder(event_loop_builder, args)
  }

  fn create_proxy(&self) -> EventProxy<T> {
    EventProxy(self.event_loop.create_proxy())
  }

  fn handle(&self) -> Self::Handle {
    WryHandle {
      context: self.context.clone(),
    }
  }

  fn create_window<F: Fn(RawWindow) + Send + 'static>(
    &self,
    pending: PendingWindow<T, Self>,
    after_window_creation: Option<F>,
  ) -> Result<DetachedWindow<T, Self>> {
    let label = pending.label.clone();
    let window_id = self.context.next_window_id();
    let (webview_id, use_https_scheme) = pending
      .webview
      .as_ref()
      .map(|w| {
        (
          Some(self.context.next_webview_id()),
          w.webview_attributes.use_https_scheme,
        )
      })
      .unwrap_or((None, false));

    let window = create_window(
      window_id,
      webview_id.unwrap_or_default(),
      &self.event_loop,
      &self.context,
      pending,
      after_window_creation,
    )?;

    let dispatcher = WryWindowDispatcher {
      window_id,
      context: self.context.clone(),
      // The tao window is in hand on this (event-loop) path: capture the
      // UIAbility-main flag straight from it rather than via the registry
      // (issue Eulogizethesun/tauri#238). The registry read stays for the
      // user-thread constructor, whose tao window is created asynchronously.
      #[cfg(target_env = "ohos")]
      is_ui_ability_main: window
        .inner
        .as_ref()
        .map(|w| {
          use tao::platform::ohos::{OHOSWindowKind, WindowExtOpenHarmony};
          w.window_kind() == OHOSWindowKind::UIAbility
        })
        .unwrap_or(false),
    };

    self
      .context
      .main_thread
      .windows
      .0
      .borrow_mut()
      .insert(window_id, window);

    let detached_webview = webview_id.map(|id| {
      let webview = DetachedWebview {
        label: label.clone(),
        dispatcher: WryWebviewDispatcher {
          window_id: Arc::new(Mutex::new(window_id)),
          webview_id: id,
          context: self.context.clone(),
        },
      };
      DetachedWindowWebview {
        webview,
        use_https_scheme,
      }
    });

    Ok(DetachedWindow {
      id: window_id,
      label,
      dispatcher,
      webview: detached_webview,
    })
  }

  fn create_webview(
    &self,
    window_id: WindowId,
    pending: PendingWebview<T, Self>,
  ) -> Result<DetachedWebview<T, Self>> {
    let label = pending.label.clone();

    let window = self
      .context
      .main_thread
      .windows
      .0
      .borrow()
      .get(&window_id)
      .map(|w| (w.inner.clone(), w.focused_webview.clone()));
    if let Some((Some(window), focused_webview)) = window {
      let window_id_wrapper = Arc::new(Mutex::new(window_id));

      let webview_id = self.context.next_webview_id();

      let webview = create_webview(
        WebviewKind::WindowChild,
        &window,
        window_id_wrapper.clone(),
        webview_id,
        &self.context,
        pending,
        focused_webview,
      )?;

      #[allow(unknown_lints, clippy::manual_inspect)]
      self
        .context
        .main_thread
        .windows
        .0
        .borrow_mut()
        .get_mut(&window_id)
        .map(|w| {
          w.webviews.push(webview);
          w.has_children.store(true, Ordering::Relaxed);
          w
        });

      let dispatcher = WryWebviewDispatcher {
        window_id: window_id_wrapper,
        webview_id,
        context: self.context.clone(),
      };

      Ok(DetachedWebview { label, dispatcher })
    } else {
      Err(Error::WindowNotFound)
    }
  }

  fn primary_monitor(&self) -> Option<Monitor> {
    self
      .context
      .main_thread
      .window_target
      .primary_monitor()
      .map(|m| MonitorHandleWrapper(m).into())
  }

  fn monitor_from_point(&self, x: f64, y: f64) -> Option<Monitor> {
    self
      .context
      .main_thread
      .window_target
      .monitor_from_point(x, y)
      .map(|m| MonitorHandleWrapper(m).into())
  }

  fn available_monitors(&self) -> Vec<Monitor> {
    self
      .context
      .main_thread
      .window_target
      .available_monitors()
      .map(|m| MonitorHandleWrapper(m).into())
      .collect()
  }

  fn cursor_position(&self) -> Result<PhysicalPosition<f64>> {
    self
      .context
      .main_thread
      .window_target
      .cursor_position()
      .map(PhysicalPositionWrapper)
      .map(Into::into)
      .map_err(|_| Error::FailedToGetCursorPosition)
  }

  fn set_theme(&self, theme: Option<Theme>) {
    self.event_loop.set_theme(to_tao_theme(theme));
  }

  #[cfg(target_os = "macos")]
  fn set_activation_policy(&mut self, activation_policy: ActivationPolicy) {
    self
      .event_loop
      .set_activation_policy(tao_activation_policy(activation_policy));
  }

  #[cfg(target_os = "macos")]
  fn set_dock_visibility(&mut self, visible: bool) {
    self.event_loop.set_dock_visibility(visible);
  }

  #[cfg(target_os = "macos")]
  fn show(&self) {
    self.event_loop.show_application();
  }

  #[cfg(target_os = "macos")]
  fn hide(&self) {
    self.event_loop.hide_application();
  }

  fn set_device_event_filter(&mut self, filter: DeviceEventFilter) {
    self
      .event_loop
      .set_device_event_filter(DeviceEventFilterWrapper::from(filter).0);
  }

  #[cfg(all(desktop, not(target_env = "ohos")))]
  fn run_iteration<F: FnMut(RunEvent<T>) + 'static>(&mut self, mut callback: F) {
    use tao::platform::run_return::EventLoopExtRunReturn;
    let windows = self.context.main_thread.windows.clone();
    let exit_state = self.context.main_thread.exit_state.clone();
    let window_id_map = self.context.window_id_map.clone();
    let web_context = &self.context.main_thread.web_context;
    let plugins = self.context.plugins.clone();

    #[cfg(feature = "tracing")]
    let active_tracing_spans = self.context.main_thread.active_tracing_spans.clone();

    let proxy = self.event_loop.create_proxy();

    self
      .event_loop
      .run_return(|event, event_loop, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::MainEventsCleared = &event {
          *control_flow = ControlFlow::Exit;
        }

        for p in plugins.lock().unwrap().iter_mut() {
          let prevent_default = p.on_event(
            &event,
            event_loop,
            &proxy,
            control_flow,
            EventLoopIterationContext {
              callback: &mut callback,
              window_id_map: window_id_map.clone(),
              windows: windows.clone(),
              exit_state: exit_state.clone(),
              #[cfg(feature = "tracing")]
              active_tracing_spans: active_tracing_spans.clone(),
            },
            web_context,
          );
          if prevent_default {
            return;
          }
        }

        handle_event_loop(
          event,
          event_loop,
          control_flow,
          EventLoopIterationContext {
            callback: &mut callback,
            windows: windows.clone(),
            window_id_map: window_id_map.clone(),
            exit_state: exit_state.clone(),
            #[cfg(feature = "tracing")]
            active_tracing_spans: active_tracing_spans.clone(),
          },
        );
      });
  }

  fn run<F: FnMut(RunEvent<T>) + 'static>(self, callback: F) {
    let event_handler = make_event_handler(&self, callback);

    self.event_loop.run(event_handler)
  }

  // OHOS desktop device form (cfg(desktop) is true there): the loop is
  // callback-driven — the main thread must be returned to ArkTS — and tao
  // excludes OHOS from `EventLoopExtRunReturn` (tao issue #84), so a "pump one
  // iteration and return" primitive cannot exist. Fail loudly instead of the
  // old behavior of silently registering handlers and returning.
  #[cfg(all(desktop, target_env = "ohos"))]
  fn run_iteration<F: FnMut(RunEvent<T>) + 'static>(&mut self, _callback: F) {
    unimplemented!("run_iteration is not supported on OpenHarmony");
  }

  #[cfg(not(any(target_os = "ios", target_env = "ohos")))]
  fn run_return<F: FnMut(RunEvent<T>) + 'static>(mut self, callback: F) -> i32 {
    use tao::platform::run_return::EventLoopExtRunReturn;

    let event_handler = make_event_handler(&self, callback);

    self.event_loop.run_return(event_handler)
  }

  // OHOS behaves like iOS here: tao excludes it from `EventLoopExtRunReturn`
  // because the platform is callback-driven (the main thread must be returned
  // to ArkTS), so `run_return` cannot honor "return control flow on
  // ControlFlow::Exit" — alias to `run` instead (tao issue #84).
  #[cfg(any(target_os = "ios", target_env = "ohos"))]
  fn run_return<F: FnMut(RunEvent<T>) + 'static>(self, callback: F) -> i32 {
    self.run(callback);
    0
  }
}

fn make_event_handler<T, F>(
  runtime: &Wry<T>,
  mut callback: F,
) -> impl FnMut(Event<'_, Message<T>>, &EventLoopWindowTarget<Message<T>>, &mut ControlFlow)
where
  T: UserEvent,
  F: FnMut(RunEvent<T>) + 'static,
{
  let windows = runtime.context.main_thread.windows.clone();
  let exit_state = runtime.context.main_thread.exit_state.clone();
  let window_id_map = runtime.context.window_id_map.clone();
  let web_context = runtime.context.main_thread.web_context.clone();
  let plugins = runtime.context.plugins.clone();

  #[cfg(feature = "tracing")]
  let active_tracing_spans = runtime.context.main_thread.active_tracing_spans.clone();
  let proxy = runtime.event_loop.create_proxy();

  // OHOS: the close path drops the window's UIAbility-main registry entry
  // (issue Eulogizethesun/tauri#241); thread the shared map through the
  // iteration context. The pending-close set (design D2 in-flight guard)
  // rides along.
  #[cfg(target_env = "ohos")]
  let ohos_main_window_registry = runtime.context.ohos_main_window_registry.clone();
  #[cfg(target_env = "ohos")]
  let ohos_pending_close = runtime.context.ohos_pending_close.clone();
  #[cfg(target_env = "ohos")]
  let ohos_close_ability_pending = runtime.context.ohos_close_ability_pending.clone();

  move |event, event_loop, control_flow| {
    // OHOS (issue Eulogizethesun/tauri#255): a failed destroy dispatch
    // surfaces WITHOUT a confirmation -- tao accounts the OHOS window id in
    // its destroy-failure twin queue and wakes the loop (no event on the
    // event lane, design D3). Drain it here, before any event dispatch, so
    // the stale in-flight close guard is already gone when the next USER
    // CloseRequested is routed (the guard would otherwise misread it as the
    // destruction loopback: no app-facing dispatch, accounting removed for a
    // still-alive window).
    #[cfg(target_env = "ohos")]
    ohos_clear_failed_destroy_guards(&windows, &ohos_pending_close);
    // OHOS (design D8): expire close-ability attempts whose system destroy
    // loopback never arrived (async terminateSelf failure) before any event
    // dispatch, so the stale pending close marker cannot misroute the next
    // user close.
    #[cfg(target_env = "ohos")]
    ohos_clear_expired_close_ability_attempts(&ohos_pending_close, &ohos_close_ability_pending);
    for p in plugins.lock().unwrap().iter_mut() {
      let prevent_default = p.on_event(
        &event,
        event_loop,
        &proxy,
        control_flow,
        EventLoopIterationContext {
          callback: &mut callback,
          window_id_map: window_id_map.clone(),
          windows: windows.clone(),
          exit_state: exit_state.clone(),
          #[cfg(target_env = "ohos")]
          ohos_main_window_registry: ohos_main_window_registry.clone(),
          #[cfg(target_env = "ohos")]
          ohos_pending_close: ohos_pending_close.clone(),
          #[cfg(target_env = "ohos")]
          ohos_close_ability_pending: ohos_close_ability_pending.clone(),
          #[cfg(feature = "tracing")]
          active_tracing_spans: active_tracing_spans.clone(),
        },
        &web_context,
      );
      if prevent_default {
        return;
      }
    }
    handle_event_loop(
      event,
      event_loop,
      control_flow,
      EventLoopIterationContext {
        callback: &mut callback,
        window_id_map: window_id_map.clone(),
        windows: windows.clone(),
        exit_state: exit_state.clone(),
        #[cfg(target_env = "ohos")]
        ohos_main_window_registry: ohos_main_window_registry.clone(),
        #[cfg(target_env = "ohos")]
        ohos_pending_close: ohos_pending_close.clone(),
        #[cfg(target_env = "ohos")]
        ohos_close_ability_pending: ohos_close_ability_pending.clone(),
        #[cfg(feature = "tracing")]
        active_tracing_spans: active_tracing_spans.clone(),
      },
    );
  }
}

/// Context passed to the plugins on each event loop iteration.
pub struct EventLoopIterationContext<'a, T: UserEvent> {
  /// The user callback invoked with each runtime event.
  pub callback: &'a mut (dyn FnMut(RunEvent<T>) + 'static),
  /// The mapping from tao window ids to runtime window ids.
  pub window_id_map: WindowIdStore,
  /// The windows created by this runtime.
  pub windows: Arc<WindowsStore>,
  /// Guards against duplicate `ExitRequested` run events.
  pub exit_state: Arc<ExitState>,
  /// OHOS: window id -> is_ui_ability_main registry, threaded to the close
  /// path so a window's entry is dropped when it leaves the store (issue
  /// Eulogizethesun/tauri#241).
  #[cfg(target_env = "ohos")]
  pub ohos_main_window_registry: Arc<Mutex<HashMap<WindowId, bool>>>,
  /// OHOS: windows with an unconfirmed destroy in flight (design D2 in-flight
  /// guard), threaded to the close path like the registry above.
  #[cfg(target_env = "ohos")]
  pub ohos_pending_close: Arc<Mutex<HashSet<WindowId>>>,
  /// OHOS: close-ability in-flight attempts with `attempt_id` + deadline
  /// (design D8 CloseAbilityOnly path), threaded to the close path like the
  /// pending-close set above.
  #[cfg(target_env = "ohos")]
  pub(crate) ohos_close_ability_pending: Arc<Mutex<HashMap<WindowId, OhosCloseAbilityAttempt>>>,
  #[cfg(feature = "tracing")]
  pub active_tracing_spans: ActiveTraceSpanStore,
}

struct UserMessageContext {
  windows: Arc<WindowsStore>,
  window_id_map: WindowIdStore,
}

fn handle_user_message<T: UserEvent>(
  event_loop: &EventLoopWindowTarget<Message<T>>,
  message: Message<T>,
  context: UserMessageContext,
) {
  let UserMessageContext {
    window_id_map,
    windows,
  } = context;
  match message {
    Message::Task(task) => task(),
    #[cfg(target_os = "macos")]
    Message::SetActivationPolicy(activation_policy) => {
      event_loop.set_activation_policy_at_runtime(tao_activation_policy(activation_policy))
    }
    #[cfg(target_os = "macos")]
    Message::SetDockVisibility(visible) => event_loop.set_dock_visibility(visible),
    Message::RequestExit(_code) => panic!("cannot handle RequestExit on the main thread"),
    Message::Application(application_message) => match application_message {
      #[cfg(target_os = "macos")]
      ApplicationMessage::Show => {
        event_loop.show_application();
      }
      #[cfg(target_os = "macos")]
      ApplicationMessage::Hide => {
        event_loop.hide_application();
      }
      #[cfg(any(target_os = "macos", target_os = "ios"))]
      ApplicationMessage::FetchDataStoreIdentifiers(cb) => {
        if let Err(e) = WebView::fetch_data_store_identifiers(cb) {
          // this shouldn't ever happen because we're running on the main thread
          // but let's be safe and warn here
          log::error!("failed to fetch data store identifiers: {e}");
        }
      }
      #[cfg(any(target_os = "macos", target_os = "ios"))]
      ApplicationMessage::RemoveDataStore(uuid, cb) => {
        WebView::remove_data_store(&uuid, move |res| {
          cb(res.map_err(|_| Error::FailedToRemoveDataStore))
        })
      }
    },
    Message::Window(id, window_message) => {
      let w = windows.0.borrow().get(&id).map(|w| {
        (
          w.inner.clone(),
          w.webviews.clone(),
          w.has_children.load(Ordering::Relaxed),
          w.window_event_listeners.clone(),
        )
      });
      if let Some((Some(window), webviews, has_children, window_event_listeners)) = w {
        match window_message {
          WindowMessage::AddEventListener(id, listener) => {
            window_event_listeners.lock().unwrap().insert(id, listener);
          }

          // Getters
          WindowMessage::ScaleFactor(tx) => tx.send(window.scale_factor()).unwrap(),
          WindowMessage::InnerPosition(tx) => tx
            .send(
              window
                .inner_position()
                .map(|p| PhysicalPositionWrapper(p).into())
                .map_err(|_| Error::FailedToSendMessage),
            )
            .unwrap(),
          WindowMessage::OuterPosition(tx) => tx
            .send(
              window
                .outer_position()
                .map(|p| PhysicalPositionWrapper(p).into())
                .map_err(|_| Error::FailedToSendMessage),
            )
            .unwrap(),
          WindowMessage::InnerSize(tx) => tx
            .send(PhysicalSizeWrapper(inner_size(&window, &webviews, has_children)).into())
            .unwrap(),
          WindowMessage::OuterSize(tx) => tx
            .send(PhysicalSizeWrapper(window.outer_size()).into())
            .unwrap(),
          WindowMessage::IsFullscreen(tx) => tx.send(window.fullscreen().is_some()).unwrap(),
          WindowMessage::IsMinimized(tx) => tx.send(window.is_minimized()).unwrap(),
          WindowMessage::IsMaximized(tx) => tx.send(window.is_maximized()).unwrap(),
          WindowMessage::IsFocused(tx) => tx.send(window.is_focused()).unwrap(),
          WindowMessage::IsDecorated(tx) => tx.send(window.is_decorated()).unwrap(),
          WindowMessage::IsResizable(tx) => tx.send(window.is_resizable()).unwrap(),
          WindowMessage::IsMaximizable(tx) => tx.send(window.is_maximizable()).unwrap(),
          WindowMessage::IsMinimizable(tx) => tx.send(window.is_minimizable()).unwrap(),
          WindowMessage::IsClosable(tx) => tx.send(window.is_closable()).unwrap(),
          WindowMessage::IsVisible(tx) => tx.send(window.is_visible()).unwrap(),
          WindowMessage::Title(tx) => tx.send(window.title()).unwrap(),
          WindowMessage::CurrentMonitor(tx) => tx.send(window.current_monitor()).unwrap(),
          WindowMessage::PrimaryMonitor(tx) => tx.send(window.primary_monitor()).unwrap(),
          WindowMessage::MonitorFromPoint(tx, (x, y)) => {
            tx.send(window.monitor_from_point(x, y)).unwrap()
          }
          WindowMessage::AvailableMonitors(tx) => {
            tx.send(window.available_monitors().collect()).unwrap()
          }
          #[cfg(all(
            any(
              target_os = "linux",
              target_os = "dragonfly",
              target_os = "freebsd",
              target_os = "netbsd",
              target_os = "openbsd"
            ),
            not(target_env = "ohos")
          ))]
          WindowMessage::GtkWindow(tx) => tx.send(GtkWindow(window.gtk_window().clone())).unwrap(),
          #[cfg(all(
            any(
              target_os = "linux",
              target_os = "dragonfly",
              target_os = "freebsd",
              target_os = "netbsd",
              target_os = "openbsd"
            ),
            not(target_env = "ohos")
          ))]
          WindowMessage::GtkBox(tx) => tx
            .send(GtkBox(window.default_vbox().unwrap().clone()))
            .unwrap(),
          #[cfg(target_os = "android")]
          WindowMessage::ActivityName(tx) => {
            tx.send(window.activity_name()).unwrap();
          }
          #[cfg(target_os = "ios")]
          WindowMessage::SceneIdentifier(tx) => {
            tx.send(window.scene_identifier()).unwrap();
          }
          WindowMessage::RawWindowHandle(tx) => tx
            .send(
              window
                .window_handle()
                .map(|h| SendRawWindowHandle(h.as_raw())),
            )
            .unwrap(),
          WindowMessage::Theme(tx) => {
            tx.send(map_theme(&window.theme())).unwrap();
          }
          WindowMessage::IsEnabled(tx) => tx.send(window.is_enabled()).unwrap(),
          WindowMessage::IsAlwaysOnTop(tx) => tx.send(window.is_always_on_top()).unwrap(),
          // Setters
          WindowMessage::Center => window.center(),
          WindowMessage::RequestUserAttention(request_type) => {
            window.request_user_attention(request_type.map(|r| r.0));
          }
          WindowMessage::SetResizable(resizable) => {
            window.set_resizable(resizable);
            #[cfg(windows)]
            if !resizable {
              undecorated_resizing::detach_resize_handler(window.hwnd());
            } else if !window.is_decorated() {
              undecorated_resizing::attach_resize_handler(
                window.hwnd(),
                window.has_undecorated_shadow(),
              );
            }
          }
          WindowMessage::SetMaximizable(maximizable) => window.set_maximizable(maximizable),
          WindowMessage::SetMinimizable(minimizable) => window.set_minimizable(minimizable),
          WindowMessage::SetClosable(closable) => window.set_closable(closable),
          WindowMessage::SetTitle(title) => window.set_title(&title),
          WindowMessage::Maximize => window.set_maximized(true),
          WindowMessage::Unmaximize => window.set_maximized(false),
          WindowMessage::Minimize => window.set_minimized(true),
          WindowMessage::Unminimize => window.set_minimized(false),
          WindowMessage::SetEnabled(enabled) => window.set_enabled(enabled),
          WindowMessage::Show => window.set_visible(true),
          WindowMessage::Hide => window.set_visible(false),
          WindowMessage::Close => {
            panic!("cannot handle `WindowMessage::Close` on the main thread")
          }
          WindowMessage::Destroy => {
            panic!("cannot handle `WindowMessage::Destroy` on the main thread")
          }
          WindowMessage::SetDecorations(decorations) => {
            window.set_decorations(decorations);
            #[cfg(windows)]
            if decorations {
              undecorated_resizing::detach_resize_handler(window.hwnd());
            } else if window.is_resizable() {
              undecorated_resizing::attach_resize_handler(
                window.hwnd(),
                window.has_undecorated_shadow(),
              );
            }
          }
          WindowMessage::SetShadow(_enable) => {
            #[cfg(windows)]
            {
              window.set_undecorated_shadow(_enable);
              undecorated_resizing::update_drag_hwnd_rgn_for_undecorated(window.hwnd(), _enable);
            }
            #[cfg(target_os = "macos")]
            window.set_has_shadow(_enable);
          }
          WindowMessage::SetAlwaysOnBottom(always_on_bottom) => {
            window.set_always_on_bottom(always_on_bottom)
          }
          WindowMessage::SetAlwaysOnTop(always_on_top) => window.set_always_on_top(always_on_top),
          WindowMessage::SetVisibleOnAllWorkspaces(visible_on_all_workspaces) => {
            window.set_visible_on_all_workspaces(visible_on_all_workspaces)
          }
          WindowMessage::SetContentProtected(protected) => window.set_content_protection(protected),
          WindowMessage::SetSize(size) => {
            window.set_inner_size(SizeWrapper::from(size).0);
          }
          WindowMessage::SetMinSize(size) => {
            window.set_min_inner_size(size.map(|s| SizeWrapper::from(s).0));
          }
          WindowMessage::SetMaxSize(size) => {
            window.set_max_inner_size(size.map(|s| SizeWrapper::from(s).0));
          }
          WindowMessage::SetSizeConstraints(constraints) => {
            window.set_inner_size_constraints(tao::window::WindowSizeConstraints {
              min_width: constraints.min_width,
              min_height: constraints.min_height,
              max_width: constraints.max_width,
              max_height: constraints.max_height,
            });
          }
          WindowMessage::SetPosition(position) => {
            window.set_outer_position(PositionWrapper::from(position).0)
          }
          WindowMessage::SetFullscreen(fullscreen) => {
            if fullscreen {
              window.set_fullscreen(Some(Fullscreen::Borderless(None)))
            } else {
              window.set_fullscreen(None)
            }
          }

          #[cfg(target_os = "macos")]
          WindowMessage::SetSimpleFullscreen(enable) => {
            window.set_simple_fullscreen(enable);
          }

          WindowMessage::SetFocus => {
            window.set_focus();
          }
          WindowMessage::SetFocusable(focusable) => {
            window.set_focusable(focusable);
          }
          WindowMessage::SetIcon(icon) => {
            window.set_window_icon(Some(icon));
          }
          #[allow(unused_variables)]
          WindowMessage::SetSkipTaskbar(skip) => {
            // Upstream cfg restored verbatim, with the Linux family additionally
            // excluding OHOS (target_os is "linux" there but the backend has no
            // skip-taskbar support).
            #[cfg(any(
              windows,
              all(
                any(
                  target_os = "linux",
                  target_os = "dragonfly",
                  target_os = "freebsd",
                  target_os = "netbsd",
                  target_os = "openbsd"
                ),
                not(target_env = "ohos")
              )
            ))]
            let _ = window.set_skip_taskbar(skip);
          }
          WindowMessage::SetCursorGrab(grab) => {
            // #178: the failure used to be silently discarded (`let _ =`);
            // log-only change, the discarded Result semantics are unchanged.
            if let Err(e) = window.set_cursor_grab(grab) {
              log::warn!("failed to set cursor grab: {e}");
            }
          }
          WindowMessage::SetCursorVisible(visible) => {
            window.set_cursor_visible(visible);
          }
          WindowMessage::SetCursorIcon(icon) => {
            window.set_cursor_icon(CursorIconWrapper::from(icon).0);
          }
          WindowMessage::SetCursorPosition(position) => {
            let _ = window.set_cursor_position(PositionWrapper::from(position).0);
          }
          WindowMessage::SetIgnoreCursorEvents(ignore) => {
            let _ = window.set_ignore_cursor_events(ignore);
          }
          WindowMessage::DragWindow => {
            let _ = window.drag_window();
          }
          WindowMessage::ResizeDragWindow(direction) => {
            let _ = window.drag_resize_window(match direction {
              tauri_runtime::ResizeDirection::East => tao::window::ResizeDirection::East,
              tauri_runtime::ResizeDirection::North => tao::window::ResizeDirection::North,
              tauri_runtime::ResizeDirection::NorthEast => tao::window::ResizeDirection::NorthEast,
              tauri_runtime::ResizeDirection::NorthWest => tao::window::ResizeDirection::NorthWest,
              tauri_runtime::ResizeDirection::South => tao::window::ResizeDirection::South,
              tauri_runtime::ResizeDirection::SouthEast => tao::window::ResizeDirection::SouthEast,
              tauri_runtime::ResizeDirection::SouthWest => tao::window::ResizeDirection::SouthWest,
              tauri_runtime::ResizeDirection::West => tao::window::ResizeDirection::West,
            });
          }
          WindowMessage::RequestRedraw => {
            window.request_redraw();
          }
          WindowMessage::SetBadgeCount(_count, _desktop_filename) => {
            #[cfg(target_os = "ios")]
            window.set_badge_count(
              _count.map_or(0, |x| x.clamp(i32::MIN as i64, i32::MAX as i64) as i32),
            );

            #[cfg(target_os = "macos")]
            window.set_badge_label(_count.map(|x| x.to_string()));

            #[cfg(all(
              any(
                target_os = "linux",
                target_os = "dragonfly",
                target_os = "freebsd",
                target_os = "netbsd",
                target_os = "openbsd",
              ),
              not(target_env = "ohos")
            ))]
            window.set_badge_count(_count, _desktop_filename);
          }
          WindowMessage::SetBadgeLabel(_label) => {
            #[cfg(target_os = "macos")]
            window.set_badge_label(_label);
          }
          WindowMessage::SetOverlayIcon(_icon) => {
            #[cfg(windows)]
            window.set_overlay_icon(_icon.map(|x| x.0).as_ref());
          }
          WindowMessage::SetProgressBar(progress_state) => {
            window.set_progress_bar(ProgressBarStateWrapper::from(progress_state).0);
          }
          WindowMessage::SetTitleBarStyle(_style) => {
            #[cfg(target_os = "macos")]
            match _style {
              TitleBarStyle::Visible => {
                window.set_titlebar_transparent(false);
                window.set_fullsize_content_view(true);
              }
              TitleBarStyle::Transparent => {
                window.set_titlebar_transparent(true);
                window.set_fullsize_content_view(false);
              }
              TitleBarStyle::Overlay => {
                window.set_titlebar_transparent(true);
                window.set_fullsize_content_view(true);
              }
              unknown => {
                #[cfg(feature = "tracing")]
                tracing::warn!("unknown title bar style applied: {unknown}");

                #[cfg(not(feature = "tracing"))]
                eprintln!("unknown title bar style applied: {unknown}");
              }
            };
          }
          WindowMessage::SetTrafficLightPosition(_position) => {
            #[cfg(target_os = "macos")]
            window.set_traffic_light_inset(_position);
          }
          WindowMessage::SetTheme(theme) => {
            window.set_theme(to_tao_theme(theme));
          }
          WindowMessage::SetBackgroundColor(color) => {
            window.set_background_color(color.map(Into::into))
          }
          #[cfg(target_env = "ohos")]
          WindowMessage::OhosWindowId(tx) => {
            use tao::platform::ohos::WindowExtOpenHarmony;
            let _ = tx.send(window.window_id());
          }
        }
      }
    }
    Message::Webview(window_id, webview_id, webview_message) => {
      #[cfg(all(
        any(
          target_os = "macos",
          windows,
          target_os = "linux",
          target_os = "dragonfly",
          target_os = "freebsd",
          target_os = "netbsd",
          target_os = "openbsd"
        ),
        not(target_env = "ohos")
      ))]
      if let WebviewMessage::Reparent(new_parent_window_id, tx) = webview_message {
        let webview_handle = windows.0.borrow_mut().get_mut(&window_id).and_then(|w| {
          w.webviews
            .iter()
            .position(|w| w.id == webview_id)
            .map(|webview_index| w.webviews.remove(webview_index))
        });

        if let Some(webview) = webview_handle {
          if let Some((Some(new_parent_window), new_parent_window_webviews)) = windows
            .0
            .borrow_mut()
            .get_mut(&new_parent_window_id)
            .map(|w| (w.inner.clone(), &mut w.webviews))
          {
            #[cfg(target_os = "macos")]
            let reparent_result = {
              use wry::WebViewExtMacOS;
              webview.inner.reparent(new_parent_window.ns_window() as _)
            };
            #[cfg(windows)]
            let reparent_result = { webview.inner.reparent(new_parent_window.hwnd()) };

            #[cfg(all(
              any(
                target_os = "linux",
                target_os = "dragonfly",
                target_os = "freebsd",
                target_os = "netbsd",
                target_os = "openbsd",
              ),
              not(target_env = "ohos")
            ))]
            let reparent_result = {
              if let Some(container) = new_parent_window.default_vbox() {
                webview.inner.reparent(container)
              } else {
                Err(wry::Error::MessageSender)
              }
            };

            match reparent_result {
              Ok(_) => {
                new_parent_window_webviews.push(webview);
                tx.send(Ok(())).unwrap();
              }
              Err(e) => {
                log::error!("failed to reparent webview: {e}");
                tx.send(Err(Error::FailedToSendMessage)).unwrap();
              }
            }
          }
        } else {
          tx.send(Err(Error::FailedToSendMessage)).unwrap();
        }

        return;
      }

      #[cfg(target_env = "ohos")]
      if let WebviewMessage::Reparent(_new_parent_window_id, tx) = webview_message {
        log::warn!("Webview reparent is not supported on OHOS (BuilderNode is bound to UIContext)");
        tx.send(Err(Error::FailedToSendMessage)).unwrap();
        return;
      }

      let webview_handle = windows.0.borrow().get(&window_id).map(|w| {
        (
          w.inner.clone(),
          w.webviews.iter().find(|w| w.id == webview_id).cloned(),
        )
      });
      if let Some((Some(window), Some(webview))) = webview_handle {
        match webview_message {
          WebviewMessage::WebviewEvent(_) => { /* already handled */ }
          WebviewMessage::SynthesizedWindowEvent(_) => { /* already handled */ }
          WebviewMessage::Reparent(_window_id, _tx) => { /* already handled */ }
          WebviewMessage::AddEventListener(id, listener) => {
            webview
              .webview_event_listeners
              .lock()
              .unwrap()
              .insert(id, listener);
          }

          #[cfg(all(feature = "tracing", not(target_os = "android")))]
          WebviewMessage::EvaluateScript(script, tx, span) => {
            let _span = span.entered();
            if let Err(e) = webview.evaluate_script(&script) {
              log::error!("{e}");
            }
            tx.send(()).unwrap();
          }
          #[cfg(not(all(feature = "tracing", not(target_os = "android"))))]
          WebviewMessage::EvaluateScript(script) => {
            if let Err(e) = webview.evaluate_script(&script) {
              log::error!("{e}");
            }
          }
          #[cfg(all(feature = "tracing", not(target_os = "android")))]
          WebviewMessage::EvaluateScriptWithCallback(script, callback, tx, span) => {
            let _span = span.entered();
            if let Err(e) = webview.evaluate_script_with_callback(&script, callback) {
              log::error!("{e}");
            }
            tx.send(()).unwrap();
          }
          #[cfg(not(all(feature = "tracing", not(target_os = "android"))))]
          WebviewMessage::EvaluateScriptWithCallback(script, callback) => {
            if let Err(e) = webview.evaluate_script_with_callback(&script, callback) {
              log::error!("{e}");
            }
          }
          WebviewMessage::Navigate(url) => {
            if let Err(e) = webview.load_url(url.as_str()) {
              log::error!("failed to navigate to url {}: {}", url, e);
            }
          }
          WebviewMessage::Reload => {
            if let Err(e) = webview.reload() {
              log::error!("failed to reload: {e}");
            }
          }
          WebviewMessage::Show => {
            if let Err(e) = webview.set_visible(true) {
              log::error!("failed to change webview visibility: {e}");
            }
          }
          WebviewMessage::Hide => {
            if let Err(e) = webview.set_visible(false) {
              log::error!("failed to change webview visibility: {e}");
            }
          }
          WebviewMessage::Print => {
            let _ = webview.print();
          }
          WebviewMessage::Close => {
            #[allow(unknown_lints, clippy::manual_inspect)]
            windows.0.borrow_mut().get_mut(&window_id).map(|window| {
              if let Some(i) = window.webviews.iter().position(|w| w.id == webview.id) {
                // `wrapper` is only read by the OHOS `dispose_child` below.
                #[cfg_attr(not(target_env = "ohos"), allow(unused_variables))]
                let wrapper = window.webviews.remove(i);
                #[cfg(target_env = "ohos")]
                {
                  wrapper.inner.dispose_child();
                }
              }
              window
            });
          }
          WebviewMessage::SetBounds(bounds) => {
            let bounds: RectWrapper = bounds.into();
            let bounds = bounds.0;

            let scale_factor = window.scale_factor();
            let size = bounds.size.to_logical::<f32>(scale_factor);
            let position = bounds.position.to_logical::<f32>(scale_factor);
            let window_size = window.inner_size().to_logical::<f32>(scale_factor);

            // Dispatch first, advance the auto-resize state only on success
            // (tauri#256 review): the old order advanced `explicit` and the
            // rate targets before the dispatch, so a refused `set_bounds`
            // (wry's OHOS path errors when the bridge pump thread is dead
            // instead of returning Ok with the cache untouched) still left
            // this state machine claiming full explicitness with rates
            // derived from a request that never applied -- a later
            // `set_auto_resize(true)` then recomputed geometry from that
            // stale state. An Err keeps the previous state untouched.
            if let Err(e) = webview.set_bounds(bounds) {
              log::error!("failed to set webview size: {e}");
            } else {
              let mut auto_state = webview.bounds.lock().unwrap();
              // A full set_bounds carries all-real components: the whole wry
              // bounds cache becomes real geometry (issue
              // Eulogizethesun/tauri#244).
              auto_state.explicit = BoundsExplicitness::Full;
              // Armed → refresh the live rates; disarmed with parked rates →
              // mirror the update so a later enable restores the geometry this
              // call established, not the stale pre-disable one.
              let rate_target = if auto_state.rates.is_some() {
                auto_state.rates.as_mut()
              } else {
                auto_state.parked.as_mut()
              };
              if let Some(b) = rate_target {
                b.width_rate = size.width / window_size.width;
                b.height_rate = size.height / window_size.height;
                b.x_rate = position.x / window_size.width;
                b.y_rate = position.y / window_size.height;
              }
            }
          }
          WebviewMessage::SetSize(size) => {
            // Only the size component is being set. Back-filling the position
            // from `webview.bounds()` would read wry's bounds cache, which for
            // a natural-layout (bounds-less) webview holds the upstream
            // `WebViewAttributes` default 200x200 placeholder -- never live
            // geometry -- so the call would write a placeholder position into
            // the render layer and flip the webview away from container
            // layout (issue Eulogizethesun/tauri#241). On OHOS the unset
            // component is sent as the cross-repo sentinel instead
            // (`ohos_unspecified_position`, translated to `None` by wry's
            // `PendingOp::SetBounds` and treated as untouched by the ability's
            // `set_bounds`), leaving the live position untouched. Other platforms
            // keep the previous behavior: there `bounds()` returns real
            // geometry, so preserving it is correct.
            #[cfg(target_env = "ohos")]
            {
              let scale_factor = window.scale_factor();
              let logical_size = size.to_logical::<f32>(scale_factor);
              let window_size = window.inner_size().to_logical::<f32>(scale_factor);

              // Dispatch first, advance the auto-resize state only on
              // success (tauri#256 review): the old order advanced
              // `explicit` and the rate targets before the dispatch, so a
              // refused `set_bounds` (wry's OHOS path errors when the bridge
              // pump thread is dead instead of returning Ok with the cache
              // untouched) still left the state advanced for a request that
              // never applied. An Err keeps the previous state.
              if let Err(e) = webview.set_bounds(wry::Rect {
                position: ohos_unspecified_position(),
                size,
              }) {
                log::error!("failed to set webview size: {e}");
              } else {
                let mut auto_state = webview.bounds.lock().unwrap();
                // The size axis becomes real; the position axis keeps its
                // previous realness (the sentinel never enters the wry cache)
                // (issue Eulogizethesun/tauri#244, per-axis transitions issue
                // Eulogizethesun/tauri#256).
                auto_state.explicit = ohos_set_size_explicitness(auto_state.explicit);
                let rate_target = if auto_state.rates.is_some() {
                  auto_state.rates.as_mut()
                } else {
                  auto_state.parked.as_mut()
                };
                if let Some(b) = rate_target {
                  b.width_rate = logical_size.width / window_size.width;
                  b.height_rate = logical_size.height / window_size.height;
                }
              }
            }
            #[cfg(not(target_env = "ohos"))]
            match webview.bounds() {
              Ok(mut bounds) => {
                bounds.size = size;

                let scale_factor = window.scale_factor();
                let size = size.to_logical::<f32>(scale_factor);

                if let Some(b) = webview.bounds.lock().unwrap().rates.as_mut() {
                  let window_size = window.inner_size().to_logical::<f32>(scale_factor);
                  b.width_rate = size.width / window_size.width;
                  b.height_rate = size.height / window_size.height;
                }

                if let Err(e) = webview.set_bounds(bounds) {
                  log::error!("failed to set webview size: {e}");
                }
              }
              Err(e) => {
                log::error!("failed to get webview bounds: {e}");
              }
            }
          }
          WebviewMessage::SetPosition(position) => {
            // Only the position component is being set. Back-filling the size
            // from `webview.bounds()` would read wry's bounds cache, which for
            // a natural-layout (bounds-less) webview holds the
            // `WebViewAttributes` default (200x200) -- the call would shrink
            // the webview to 200x200 and flip it away from container layout
            // (issue Eulogizethesun/tauri#241). On OHOS the unset component is
            // sent as the cross-repo sentinel instead
            // (`ohos_unspecified_size`, translated to `None` by wry's
            // `PendingOp::SetBounds` and treated as untouched by the ability's
            // `set_bounds`), leaving the live size untouched. Other platforms
            // keep the previous behavior: there `bounds()` returns real
            // geometry, so preserving it is correct.
            #[cfg(target_env = "ohos")]
            {
              let scale_factor = window.scale_factor();
              let logical_position = position.to_logical::<f32>(scale_factor);
              let window_size = window.inner_size().to_logical::<f32>(scale_factor);

              // Dispatch first, advance the auto-resize state only on
              // success (tauri#256 review): same rationale as the SetSize
              // arm above -- an Err keeps the previous state instead of
              // advancing it for a request that never applied.
              if let Err(e) = webview.set_bounds(wry::Rect {
                position,
                size: ohos_unspecified_size(),
              }) {
                log::error!("failed to set webview position: {e}");
              } else {
                let mut auto_state = webview.bounds.lock().unwrap();
                // The position axis becomes real; the size axis keeps its
                // previous realness (the sentinel never enters the wry cache)
                // (issue Eulogizethesun/tauri#244, per-axis transitions issue
                // Eulogizethesun/tauri#256).
                auto_state.explicit = ohos_set_position_explicitness(auto_state.explicit);
                let rate_target = if auto_state.rates.is_some() {
                  auto_state.rates.as_mut()
                } else {
                  auto_state.parked.as_mut()
                };
                if let Some(b) = rate_target {
                  b.x_rate = logical_position.x / window_size.width;
                  b.y_rate = logical_position.y / window_size.height;
                }
              }
            }
            #[cfg(not(target_env = "ohos"))]
            match webview.bounds() {
              Ok(mut bounds) => {
                bounds.position = position;

                let scale_factor = window.scale_factor();
                let position = position.to_logical::<f32>(scale_factor);

                if let Some(b) = webview.bounds.lock().unwrap().rates.as_mut() {
                  let window_size = window.inner_size().to_logical::<f32>(scale_factor);
                  b.x_rate = position.x / window_size.width;
                  b.y_rate = position.y / window_size.height;
                }

                if let Err(e) = webview.set_bounds(bounds) {
                  log::error!("failed to set webview position: {e}");
                }
              }
              Err(e) => {
                log::error!("failed to get webview bounds: {e}");
              }
            }
          }
          WebviewMessage::SetZoom(scale_factor) => {
            if let Err(e) = webview.zoom(scale_factor) {
              log::error!("failed to set webview zoom: {e}");
            }
          }
          WebviewMessage::SetBackgroundColor(color) => {
            if let Err(e) =
              webview.set_background_color(color.map(Into::into).unwrap_or((255, 255, 255, 255)))
            {
              log::error!("failed to set webview background color: {e}");
            }
          }
          WebviewMessage::ClearAllBrowsingData => {
            if let Err(e) = webview.clear_all_browsing_data() {
              log::error!("failed to clear webview browsing data: {e}");
            }
          }
          #[cfg(target_env = "ohos")]
          WebviewMessage::CreatePdf(path, config, callback) => {
            let pdf_config = config.map(|c| wry::PdfConfig {
              width: c.width,
              height: c.height,
              margin_top: c.margin_top,
              margin_bottom: c.margin_bottom,
              margin_left: c.margin_left,
              margin_right: c.margin_right,
              scale: c.scale,
              should_print_background: c.should_print_background,
            });
            // NOTE: callback is consumed by create_pdf. On early errors (invalid env,
            // missing function), openharmony-ability calls callback(false) before
            // returning Err. On catastrophic NAPI failures (closure creation or call
            // fails), the callback is dropped without invocation — the JS caller
            // will hang. This is documented as unrecoverable.
            if let Err(e) = webview.create_pdf(&path, pdf_config, callback) {
              log::error!("failed to create PDF: {e}");
            }
          }
          // Getters
          WebviewMessage::Url(tx) => {
            tx.send(
              webview
                .url()
                .map(|u| u.parse().expect("invalid webview URL"))
                .map_err(|_| Error::FailedToSendMessage),
            )
            .unwrap();
          }

          WebviewMessage::Cookies(tx) => {
            tx.send(webview.cookies().map_err(|_| Error::FailedToSendMessage))
              .unwrap();
          }

          WebviewMessage::SetCookie(cookie) => {
            if let Err(e) = webview.set_cookie(&cookie) {
              log::error!("failed to set webview cookie: {e}");
            }
          }

          WebviewMessage::DeleteCookie(cookie) => {
            if let Err(e) = webview.delete_cookie(&cookie) {
              log::error!("failed to delete webview cookie: {e}");
            }
          }

          WebviewMessage::CookiesForUrl(url, tx) => {
            let webview_cookies = webview
              .cookies_for_url(url.as_str())
              .map_err(|_| Error::FailedToSendMessage);
            tx.send(webview_cookies).unwrap();
          }

          WebviewMessage::Bounds(tx) => {
            tx.send(
              webview
                .bounds()
                .map(|bounds| tauri_runtime::dpi::Rect {
                  size: bounds.size,
                  position: bounds.position,
                })
                .map_err(|_| Error::FailedToSendMessage),
            )
            .unwrap();
          }
          WebviewMessage::Position(tx) => {
            tx.send(
              webview
                .bounds()
                .map(|bounds| bounds.position.to_physical(window.scale_factor()))
                .map_err(|_| Error::FailedToSendMessage),
            )
            .unwrap();
          }
          WebviewMessage::Size(tx) => {
            tx.send(
              webview
                .bounds()
                .map(|bounds| bounds.size.to_physical(window.scale_factor()))
                .map_err(|_| Error::FailedToSendMessage),
            )
            .unwrap();
          }
          WebviewMessage::SetFocus => {
            if let Err(e) = webview.focus() {
              log::error!("failed to focus webview: {e}");
            }
          }
          WebviewMessage::SetAutoResize(auto_resize) => {
            #[cfg(target_env = "ohos")]
            {
              // OHOS auto-resize contract (issue Eulogizethesun/tauri#244):
              // the rates are Rust-side state on the handle. Disabling parks
              // them (the Resized handler stops re-firing while `rates` is
              // None); enabling re-arms by restoring the parked rates, or --
              // for a webview never armed before -- by deriving them from the
              // wry bounds cache when the geometry is fully explicit (the
              // cache then holds real values on every component, including
              // for a webview created with explicit bounds and armed only at
              // runtime). A natural-layout webview stays un-armed and keeps
              // following its ArkTS container through container layout. The
              // ArkTS render layer is render-truth only: it applies the last
              // explicit set_bounds and lets natural webviews track the
              // container -- it performs no rate re-derivation of its own
              // (openharmony-ability WebviewPlugin.ets). A partially-explicit
              // webview (one axis still holding the natural-layout
              // placeholder, no parked rates) cannot be derived from the
              // cache, and the dispatch channel is fire-and-forget -- so the
              // only honest report is a loud log naming the webview and the
              // remedy (issue a full set_bounds first).
              let mut state = webview.bounds.lock().unwrap();
              if !auto_resize {
                state.parked = state.rates.take();
              } else {
                match ohos_auto_resize_enable_decision(&state) {
                  OhosAutoResizeEnableDecision::Restore(parked) => {
                    state.rates = Some(parked);
                    state.parked = None;
                  }
                  OhosAutoResizeEnableDecision::DeriveFromCache => match webview.bounds() {
                    Ok(cache_bounds) => {
                      let scale_factor = window.scale_factor();
                      let position = cache_bounds.position.to_logical::<f32>(scale_factor);
                      let size = cache_bounds.size.to_logical::<f32>(scale_factor);
                      let window_size = window.inner_size().to_logical::<f32>(scale_factor);
                      state.rates = Some(WebviewBounds {
                        x_rate: position.x / window_size.width,
                        y_rate: position.y / window_size.height,
                        width_rate: size.width / window_size.width,
                        height_rate: size.height / window_size.height,
                      });
                    }
                    Err(e) => {
                      log::error!(
                        "set_auto_resize(true) cannot re-arm webview `{}`: failed to read the bounds cache: {e}",
                        webview.label
                      );
                    }
                  },
                  OhosAutoResizeEnableDecision::FollowContainer => {
                    // Natural-layout webview: rates stay None on purpose; the
                    // ArkTS container keeps it following window resizes.
                  }
                  OhosAutoResizeEnableDecision::LoudError => {
                    // Name the missing axis so the remedy is actionable
                    // without a debugger (per-axis states, issue
                    // Eulogizethesun/tauri#256).
                    let detail = match state.explicit {
                      BoundsExplicitness::PartialSize => "a partial set_size made the size axis explicit while the position axis still holds the natural-layout placeholder",
                      BoundsExplicitness::PartialPosition => "a partial set_position made the position axis explicit while the size axis still holds the natural-layout placeholder",
                      // The decision function returns LoudError only for the
                      // two per-axis partial states; the catch-all keeps this
                      // match total without panicking.
                      _ => "its geometry is only partially explicit",
                    };
                    log::error!(
                      "set_auto_resize(true) cannot re-arm webview `{}`: {} and no rates are parked from a previous arm; it would pin or shrink on the next window resize. Issue a full set_bounds first, then re-enable auto-resize (issue Eulogizethesun/tauri#244)",
                      webview.label,
                      detail
                    );
                    // rates stay None: the webview is left un-armed rather
                    // than armed on an underivable base.
                  }
                }
              }
            }
            #[cfg(not(target_env = "ohos"))]
            match webview.bounds() {
              Ok(bounds) => {
                let scale_factor = window.scale_factor();
                let window_size = window.inner_size().to_logical::<f32>(scale_factor);
                let mut state = webview.bounds.lock().unwrap();
                if auto_resize {
                  let size = bounds.size.to_logical::<f32>(scale_factor);
                  let position = bounds.position.to_logical::<f32>(scale_factor);
                  state.rates = Some(WebviewBounds {
                    x_rate: position.x / window_size.width,
                    y_rate: position.y / window_size.height,
                    width_rate: size.width / window_size.width,
                    height_rate: size.height / window_size.height,
                  });
                } else {
                  // Park (never read back on desktop -- the enable leg above
                  // re-derives live; keeping the parked copy is OHOS-only
                  // semantics and behavior-neutral here).
                  state.parked = state.rates.take();
                }
              }
              Err(e) => {
                log::error!("failed to get webview bounds: {e}");
              }
            }
          }
          WebviewMessage::WithWebview(_f) => {
            #[cfg(all(
              any(
                target_os = "linux",
                target_os = "dragonfly",
                target_os = "freebsd",
                target_os = "netbsd",
                target_os = "openbsd",
              ),
              not(target_env = "ohos")
            ))]
            {
              _f(webview.webview());
            }
            #[cfg(target_os = "macos")]
            {
              use wry::WebViewExtMacOS;
              _f(Webview {
                webview: Retained::into_raw(webview.webview()) as *mut objc2::runtime::AnyObject
                  as *mut std::ffi::c_void,
                manager: Retained::into_raw(webview.manager()) as *mut objc2::runtime::AnyObject
                  as *mut std::ffi::c_void,
                ns_window: Retained::into_raw(webview.ns_window()) as *mut objc2::runtime::AnyObject
                  as *mut std::ffi::c_void,
              });
            }
            #[cfg(target_os = "ios")]
            {
              use wry::WebViewExtIOS;

              _f(Webview {
                webview: Retained::into_raw(webview.inner.webview())
                  as *mut objc2::runtime::AnyObject
                  as *mut std::ffi::c_void,
                manager: Retained::into_raw(webview.inner.manager())
                  as *mut objc2::runtime::AnyObject
                  as *mut std::ffi::c_void,
                view_controller: window.ui_view_controller(),
              });
            }
            #[cfg(windows)]
            {
              _f(Webview {
                controller: webview.controller(),
                environment: webview.environment(),
              });
            }
            #[cfg(target_os = "android")]
            {
              _f(webview.handle())
            }
            #[cfg(target_env = "ohos")]
            {
              _f(webview.webview_handle());
            }
          }
          #[cfg(any(debug_assertions, feature = "devtools"))]
          WebviewMessage::OpenDevTools => {
            webview.open_devtools();
          }
          #[cfg(any(debug_assertions, feature = "devtools"))]
          WebviewMessage::CloseDevTools => {
            webview.close_devtools();
          }
          #[cfg(any(debug_assertions, feature = "devtools"))]
          WebviewMessage::IsDevToolsOpen(tx) => {
            tx.send(webview.is_devtools_open()).unwrap();
          }
        }
      }
    }
    Message::CreateWebview(window_id, handler) => {
      let window = windows
        .0
        .borrow()
        .get(&window_id)
        .map(|w| (w.inner.clone(), w.focused_webview.clone()));
      if let Some((Some(window), focused_webview)) = window {
        match handler(&window, CreateWebviewOptions { focused_webview }) {
          Ok(webview) => {
            #[allow(unknown_lints, clippy::manual_inspect)]
            windows.0.borrow_mut().get_mut(&window_id).map(|w| {
              w.webviews.push(webview);
              w.has_children.store(true, Ordering::Relaxed);
              w
            });
          }
          Err(e) => {
            log::error!("{e}");
          }
        }
      }
    }
    #[cfg(target_env = "ohos")]
    // OHOS: reply with the creation outcome so `Context::create_window` can
    // propagate a failure (e.g. tao rejecting an explicit SubWindow kind for the
    // first window) instead of resolving `build()` with a label-only zombie
    // window — same reply-channel shape as `CreateRawWindow` below.
    Message::CreateWindow(window_id, handler, sender) => match handler(event_loop) {
      Ok(webview) => {
        windows.0.borrow_mut().insert(window_id, webview);
        sender.send(Ok(())).unwrap();
      }
      Err(e) => {
        log::error!("{e}");
        sender.send(Err(e)).unwrap();
      }
    },
    #[cfg(not(target_env = "ohos"))]
    Message::CreateWindow(window_id, handler) => match handler(event_loop) {
      Ok(webview) => {
        windows.0.borrow_mut().insert(window_id, webview);
      }
      Err(e) => {
        log::error!("{e}");
      }
    },
    Message::CreateRawWindow(window_id, handler, sender) => {
      let (label, builder) = handler();

      #[cfg(windows)]
      let background_color = builder.window.background_color;
      #[cfg(windows)]
      let is_window_transparent = builder.window.transparent;

      if let Ok(window) = builder.build(event_loop) {
        window_id_map.insert(window.id(), window_id);

        let window = Arc::new(window);

        #[cfg(windows)]
        let surface = if is_window_transparent {
          if let Ok(context) = softbuffer::Context::new(window.clone()) {
            if let Ok(mut surface) = softbuffer::Surface::new(&context, window.clone()) {
              window.draw_surface(&mut surface, background_color);
              Some(surface)
            } else {
              None
            }
          } else {
            None
          }
        } else {
          None
        };

        windows.0.borrow_mut().insert(
          window_id,
          WindowWrapper {
            label,
            has_children: AtomicBool::new(false),
            inner: Some(window.clone()),
            window_event_listeners: Default::default(),
            webviews: Vec::new(),
            #[cfg(windows)]
            background_color,
            #[cfg(windows)]
            is_window_transparent,
            #[cfg(windows)]
            surface,
            focused_webview: Default::default(),
          },
        );
        sender.send(Ok(Arc::downgrade(&window))).unwrap();
      } else {
        sender.send(Err(Error::CreateWindow)).unwrap();
      }
    }

    Message::UserEvent(_) => (),
    Message::EventLoopWindowTarget(message) => match message {
      EventLoopWindowTargetMessage::CursorPosition(sender) => {
        let pos = event_loop
          .cursor_position()
          .map_err(|_| Error::FailedToSendMessage);
        sender.send(pos).unwrap();
      }
      EventLoopWindowTargetMessage::SetTheme(theme) => {
        event_loop.set_theme(to_tao_theme(theme));
      }
      #[cfg(target_env = "ohos")]
      EventLoopWindowTargetMessage::SetThemeWithReceipt(theme, receipt) => {
        event_loop.set_theme_with_receipt(to_tao_theme(theme), receipt);
      }
      EventLoopWindowTargetMessage::SetDeviceEventFilter(filter) => {
        event_loop.set_device_event_filter(DeviceEventFilterWrapper::from(filter).0);
      }
    },
  }
}

fn handle_event_loop<T: UserEvent>(
  event: Event<'_, Message<T>>,
  event_loop: &EventLoopWindowTarget<Message<T>>,
  control_flow: &mut ControlFlow,
  context: EventLoopIterationContext<'_, T>,
) {
  let EventLoopIterationContext {
    callback,
    window_id_map,
    windows,
    exit_state,
    #[cfg(target_env = "ohos")]
    ohos_main_window_registry,
    #[cfg(target_env = "ohos")]
    ohos_pending_close,
    #[cfg(target_env = "ohos")]
    ohos_close_ability_pending,
    #[cfg(feature = "tracing")]
    active_tracing_spans,
  } = context;
  // On non-OHOS platforms the close/destroy lifecycle is upstream-verbatim and
  // never reads exit_state (OHOS-only ExitRequested dedup guard).
  #[cfg(not(target_env = "ohos"))]
  let _ = exit_state;
  if *control_flow != ControlFlow::Exit {
    *control_flow = ControlFlow::Wait;
  }

  // NOTE (OHOS): the pending window-close and window-status drains that used
  // to live here moved into tao's OHOS backend (`EventLoop::run_loop`
  // dispatch): closes are synthesized as standard `CloseRequested` events
  // routed by the real OHOS window id, and windowStatusChange entries are
  // applied to tao's own state mirrors. This layer only sees standard tao
  // events — see `tao/src/platform_impl/ohos/mod.rs` (WINDOW_MIRRORS).

  match event {
    Event::NewEvents(StartCause::Init) => {
      callback(RunEvent::Ready);
    }

    // Upstream fires RunEvent::Resumed on every poll cycle; OHOS instead gets
    // an Event::Resumed from the tao backend on foreground/restore, where the
    // poll-based path never runs (ControlFlow::Wait).
    #[cfg(not(target_env = "ohos"))]
    Event::NewEvents(StartCause::Poll) => {
      callback(RunEvent::Resumed);
    }

    #[cfg(target_env = "ohos")]
    Event::Resumed => {
      callback(RunEvent::Resumed);
    }

    Event::MainEventsCleared => {
      callback(RunEvent::MainEventsCleared);
    }

    Event::LoopDestroyed => {
      #[cfg(target_env = "ohos")]
      {
        // OHOS: check if ExitRequested was already sent via the window-close path
        if !exit_state.0.load(Ordering::SeqCst) {
          // Not yet sent — fire it so user code can run cleanup
          let (tx, rx) = channel();
          callback(RunEvent::ExitRequested { code: None, tx });
          let _ = rx.try_recv();
          // Mark ExitRequested as sent to prevent duplication (terminal: the
          // teardown has already begun, so clear the tentative probe mark).
          exit_state.1.store(false, Ordering::SeqCst);
          exit_state.0.store(true, Ordering::SeqCst);
          // On OHOS, the system has begun teardown at LoopDestroyed; prevent_exit cannot stop it
          // Still fire ExitRequested to let user code perform cleanup
        }
      }
      callback(RunEvent::Exit);
    }

    // 2in1/tablet Ability pre-termination probe (UIAbility.onPrepareToTerminate
    // / onPrepareToTerminateAsync → tao Event::PrepareToTerminate, issue
    // Eulogizethesun/tauri#103): one of the two points where a
    // system-initiated close is still cancellable (the other is the main-window
    // close gate below, for window-level close requests that reach the runtime
    // through the close interceptor). Run the ExitRequested dispatch BEFORE any
    // teardown — prevent_exit() here genuinely keeps the app alive (the ArkTS
    // caller cancels the termination), unlike the LoopDestroyed path above
    // where teardown is already unstoppable. When not prevented, mark
    // ExitRequested as sent so the teardown paths (window-close / LoopDestroyed)
    // dedup against this probe and only RunEvent::Exit still fires from them.
    #[cfg(target_env = "ohos")]
    Event::PrepareToTerminate { answer } => {
      // Main-Ability-only system termination with surviving UIAbility windows (design D1
      // row 5 / D9): the OS is tearing down the main Ability while other UIAbility root
      // windows remain -- this is a handoff, not an app exit. Skip the ExitRequested probe
      // and do NOT latch exit_state, so the `requestWindowClose(0)` that
      // `NativeAbility.onPrepareToTerminate` issues next routes through
      // `on_close_requested_ohos` -> CloseAbilityOnly (handoff) instead of the ExitGate
      // (which would sweep the survivors via terminateAllAbilityWindows).
      let main_handoff = {
        use tao::platform::ohos::WindowExtOpenHarmony;
        let windows_ref = windows.0.borrow();
        let main_runtime_id = windows_ref.iter().find_map(|(id, w)| {
          (w.inner.as_ref().and_then(|inner| inner.window_id()) == Some(0)).then_some(*id)
        });
        let live_window_ids: HashSet<WindowId> = windows_ref.keys().copied().collect();
        drop(windows_ref);
        // Same surviving-window criterion as the close routing path: a window
        // whose close/destroy is already in flight (`ohos_pending_close`) is
        // not a surviving UIAbility root, so it must not turn this probe into
        // a handoff while `requestWindowClose(0)` would route through the
        // exit gate (or vice versa).
        let live_window_ids = {
          let pending = ohos_pending_close
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
          ohos_live_window_ids_excluding_pending(&live_window_ids, &pending)
        };
        let registry = ohos_main_window_registry
          .lock()
          .unwrap_or_else(|poisoned| poisoned.into_inner());
        ohos_prepare_to_terminate_main_handoff(
          exit_state.0.load(Ordering::SeqCst),
          main_runtime_id,
          &live_window_ids,
          &registry,
        )
      };
      if main_handoff {
        log::info!(
          "[wry] PrepareToTerminate: main Ability termination with surviving UIAbility windows -- deferring to close-ability handoff (no ExitRequested probe)"
        );
      } else if !exit_state.0.load(Ordering::SeqCst) {
        let (tx, rx) = channel();
        callback(RunEvent::ExitRequested { code: None, tx });
        let should_prevent = matches!(rx.try_recv(), Ok(ExitRequestedEventAction::Prevent));
        log::info!(
          "[wry] ExitRequested (prepare-to-terminate probe) should_prevent: {}",
          should_prevent
        );
        if should_prevent {
          answer.prevent();
        } else {
          // Termination will proceed — dedup the later teardown ExitRequested.
          // The latch is tentative until the close handshake settles: a
          // window-level `prevent_close` veto on the follow-up CloseRequested
          // reverts both fields (see `on_close_requested_ohos`).
          exit_state.0.store(true, Ordering::SeqCst);
          exit_state.1.store(true, Ordering::SeqCst);
        }
      }
      // Exit already in flight (explicit app.exit() / restart): allow the
      // termination — answer stays unprevented.
    }

    #[cfg(windows)]
    Event::RedrawRequested(id) => {
      if let Some(window_id) = window_id_map.get(&id) {
        let mut windows_ref = windows.0.borrow_mut();
        if let Some(window) = windows_ref.get_mut(&window_id) {
          if window.is_window_transparent {
            let background_color = window.background_color;
            if let Some(surface) = &mut window.surface {
              if let Some(window) = &window.inner {
                window.draw_surface(surface, background_color);
              }
            }
          }
        }
      }
    }

    #[cfg(feature = "tracing")]
    Event::RedrawEventsCleared => {
      active_tracing_spans.remove_window_draw();
    }

    Event::UserEvent(Message::Webview(
      window_id,
      webview_id,
      WebviewMessage::WebviewEvent(event),
    )) => {
      let windows_ref = windows.0.borrow();
      if let Some(window) = windows_ref.get(&window_id) {
        if let Some(webview) = window.webviews.iter().find(|w| w.id == webview_id) {
          let label = webview.label.clone();
          let webview_event_listeners = webview.webview_event_listeners.clone();

          drop(windows_ref);

          callback(RunEvent::WebviewEvent {
            label,
            event: event.clone(),
          });
          let listeners = webview_event_listeners.lock().unwrap();
          let handlers = listeners.values();
          for handler in handlers {
            handler(&event);
          }
        }
      }
    }

    Event::UserEvent(Message::Webview(
      window_id,
      _webview_id,
      WebviewMessage::SynthesizedWindowEvent(event),
    )) => {
      if let Some(event) = WindowEventWrapper::from(event).0 {
        let windows_ref = windows.0.borrow();
        let window = windows_ref.get(&window_id);
        if let Some(window) = window {
          let label = window.label.clone();
          let window_event_listeners = window.window_event_listeners.clone();

          drop(windows_ref);

          callback(RunEvent::WindowEvent {
            label,
            event: event.clone(),
          });

          let listeners = window_event_listeners.lock().unwrap();
          let handlers = listeners.values();
          for handler in handlers {
            handler(&event);
          }
        }
      }
    }

    Event::WindowEvent {
      event, window_id, ..
    } => {
      if let Some(window_id) = window_id_map.get(&window_id) {
        {
          let windows_ref = windows.0.borrow();
          if let Some(window) = windows_ref.get(&window_id) {
            if let Some(event) = WindowEventWrapper::parse(window, &event).0 {
              let label = window.label.clone();
              let window_event_listeners = window.window_event_listeners.clone();

              drop(windows_ref);

              callback(RunEvent::WindowEvent {
                label,
                event: event.clone(),
              });
              let listeners = window_event_listeners.lock().unwrap();
              let handlers = listeners.values();
              for handler in handlers {
                handler(&event);
              }
            }
          }
        }

        match event {
          #[cfg(windows)]
          TaoWindowEvent::ThemeChanged(theme) => {
            if let Some(window) = windows.0.borrow().get(&window_id) {
              for webview in &window.webviews {
                let theme = match theme {
                  TaoTheme::Dark => wry::Theme::Dark,
                  TaoTheme::Light => wry::Theme::Light,
                  _ => wry::Theme::Light,
                };
                if let Err(e) = webview.set_theme(theme) {
                  log::error!("failed to set theme: {e}");
                }
              }
            }
          }
          TaoWindowEvent::CloseRequested => {
            #[cfg(not(target_env = "ohos"))]
            on_close_requested(callback, window_id, windows);
            // OHOS: the close dispatcher (design D2) drives the destruction
            // initiation, the in-flight guard and the main-window exit gate;
            // it sets `ControlFlow::Exit` itself when the exit request passes.
            #[cfg(target_env = "ohos")]
            {
              on_close_requested_ohos(
                OhosCloseCtx {
                  callback,
                  windows: windows.clone(),
                  exit_state: exit_state.clone(),
                  ohos_main_window_registry: ohos_main_window_registry.clone(),
                  ohos_pending_close: ohos_pending_close.clone(),
                  ohos_close_ability_pending: ohos_close_ability_pending.clone(),
                  control_flow,
                },
                window_id,
              );
            }
          }
          TaoWindowEvent::Destroyed => {
            #[cfg(not(target_env = "ohos"))]
            {
              let removed = windows.0.borrow_mut().remove(&window_id).is_some();
              if removed {
                let is_empty = windows.0.borrow().is_empty();
                if is_empty {
                  let (tx, rx) = channel();
                  callback(RunEvent::ExitRequested { code: None, tx });

                  let recv = rx.try_recv();
                  let should_prevent = matches!(recv, Ok(ExitRequestedEventAction::Prevent));

                  if !should_prevent {
                    *control_flow = ControlFlow::Exit;
                  }
                }
              }
            }
            // OHOS: destruction-confirmation executor (design D2) -- the
            // landing point for tao's Destroyed (MainEvent::WindowDestroy
            // pairing and the Ok-resolve re-emission). Idempotent against the
            // close-path removal.
            #[cfg(target_env = "ohos")]
            {
              on_window_close_ohos(
                OhosCloseCtx {
                  callback,
                  windows: windows.clone(),
                  exit_state: exit_state.clone(),
                  ohos_main_window_registry: ohos_main_window_registry.clone(),
                  ohos_pending_close: ohos_pending_close.clone(),
                  ohos_close_ability_pending: ohos_close_ability_pending.clone(),
                  control_flow,
                },
                window_id,
              );
            }
          }
          TaoWindowEvent::Resized(size) => {
            if let Some((Some(window), webviews)) = windows
              .0
              .borrow()
              .get(&window_id)
              .map(|w| (w.inner.clone(), w.webviews.clone()))
            {
              let size = size.to_logical::<f32>(window.scale_factor());
              // This leg only re-fires for webviews that still hold armed
              // rates. A disable parks the rates (un-arming the webview), and
              // a later enable re-arms by restoring the parked rates or
              // re-deriving them from the wry bounds cache for fully-explicit
              // geometry (issue Eulogizethesun/tauri#244) -- de-arming is
              // reversible, not a permanent drop.
              for webview in webviews {
                if let Some(b) = &webview.bounds.lock().unwrap().rates {
                  if let Err(e) = webview.set_bounds(wry::Rect {
                    position: LogicalPosition::new(size.width * b.x_rate, size.height * b.y_rate)
                      .into(),
                    size: LogicalSize::new(size.width * b.width_rate, size.height * b.height_rate)
                      .into(),
                  }) {
                    log::error!("failed to autoresize webview: {e}");
                  }
                }
              }
            }
          }
          _ => {}
        }
      }
    }
    Event::UserEvent(message) => match message {
      Message::RequestExit(code) => {
        let (tx, rx) = channel();
        callback(RunEvent::ExitRequested {
          code: Some(code),
          tx,
        });

        let recv = rx.try_recv();
        let should_prevent = matches!(recv, Ok(ExitRequestedEventAction::Prevent));

        if !should_prevent {
          // OHOS: mark ExitRequested as sent to prevent the LoopDestroyed path
          // from firing a duplicate — only on the actual-exit path. When the
          // user prevents this exit, exit_state stays false, so the next
          // teardown trigger (window close / pre-close probe / LoopDestroyed
          // fallback) still dispatches ExitRequested instead of being deduped
          // away for the rest of the process lifetime (review R34).
          #[cfg(target_env = "ohos")]
          {
            exit_state.1.store(false, Ordering::SeqCst);
            exit_state.0.store(true, Ordering::SeqCst);
          }
          // OHOS: unlike the old comment claimed, ControlFlow::Exit IS consumed
          // here — the tao OHOS backend maps it (after each MainEvent dispatch)
          // to its pending-exit flag, which dispatches LoopDestroyed and then
          // terminates the process via the app-control bridge
          // (ProcessManager.exit). Skipping it left app.exit() a no-op with the
          // loop — and the process — alive (issue Eulogizethesun/tauri#100).
          *control_flow = ControlFlow::Exit;
        }
      }
      Message::Window(id, WindowMessage::Close) => {
        #[cfg(not(target_env = "ohos"))]
        on_close_requested(callback, id, windows);
        // OHOS: same dispatcher as the CloseRequested event arm (design D2):
        // app-facing veto dispatch, then initiate/gate by window kind.
        #[cfg(target_env = "ohos")]
        {
          on_close_requested_ohos(
            OhosCloseCtx {
              callback,
              windows: windows.clone(),
              exit_state: exit_state.clone(),
              ohos_main_window_registry: ohos_main_window_registry.clone(),
              ohos_pending_close: ohos_pending_close.clone(),
              ohos_close_ability_pending: ohos_close_ability_pending.clone(),
              control_flow,
            },
            id,
          );
        }
      }
      Message::Window(id, WindowMessage::Destroy) => {
        #[cfg(not(target_env = "ohos"))]
        on_window_close(id, windows);
        // OHOS: initiator without a CloseRequested dispatch (design D4) --
        // upstream `destroy()` semantics skip the veto event; the removal
        // moves to the destruction confirmation.
        #[cfg(target_env = "ohos")]
        {
          ohos_destroy_message_ohos(
            OhosCloseCtx {
              callback,
              windows: windows.clone(),
              exit_state: exit_state.clone(),
              ohos_main_window_registry: ohos_main_window_registry.clone(),
              ohos_pending_close: ohos_pending_close.clone(),
              ohos_close_ability_pending: ohos_close_ability_pending.clone(),
              control_flow,
            },
            id,
          );
        }
      }
      Message::UserEvent(t) => callback(RunEvent::UserEvent(t)),
      message => {
        handle_user_message(
          event_loop,
          message,
          UserMessageContext {
            window_id_map,
            windows,
          },
        );
      }
    },
    #[cfg(any(
      target_os = "macos",
      target_os = "ios",
      target_os = "android",
      target_env = "ohos"
    ))]
    Event::Opened { urls } => {
      callback(RunEvent::Opened { urls });
    }
    #[cfg(target_os = "macos")]
    Event::Reopen {
      has_visible_windows,
      ..
    } => callback(RunEvent::Reopen {
      has_visible_windows,
    }),
    #[cfg(target_os = "ios")]
    Event::SceneRequested { scene, options } => {
      callback(RunEvent::SceneRequested { scene, options });
    }
    _ => (),
  }
}

// Non-OHOS platforms keep the upstream close/destroy lifecycle verbatim:
// CloseRequested/null-inner close here, and the Destroyed event handler in
// `handle_event_loop` performs store removal + the all-windows-closed exit
// check. The OHOS rework below (system-driven teardown, no reliable Destroyed
// event, ExitRequested dedup) lives in separate `_ohos` functions.

#[cfg(not(target_env = "ohos"))]
fn on_close_requested<'a, T: UserEvent>(
  callback: &'a mut (dyn FnMut(RunEvent<T>) + 'static),
  window_id: WindowId,
  windows: Arc<WindowsStore>,
) {
  let (tx, rx) = channel();
  let windows_ref = windows.0.borrow();
  if let Some(w) = windows_ref.get(&window_id) {
    let label = w.label.clone();
    let window_event_listeners = w.window_event_listeners.clone();

    drop(windows_ref);

    let listeners = window_event_listeners.lock().unwrap();
    let handlers = listeners.values();
    for handler in handlers {
      handler(&WindowEvent::CloseRequested {
        signal_tx: tx.clone(),
      });
    }
    callback(RunEvent::WindowEvent {
      label,
      event: WindowEvent::CloseRequested { signal_tx: tx },
    });
    if let Ok(true) = rx.try_recv() {
    } else {
      on_window_close(window_id, windows);
    }
  }
}

#[cfg(not(target_env = "ohos"))]
fn on_window_close(window_id: WindowId, windows: Arc<WindowsStore>) {
  if let Some(window_wrapper) = windows.0.borrow_mut().get_mut(&window_id) {
    window_wrapper.inner = None;
    #[cfg(windows)]
    window_wrapper.surface.take();
  }
}

/// Shared context for the OHOS close path (design D1/D2/D8): everything the
/// dispatch/initiate/confirm helpers need, bundled so each helper stays under
/// its line budget. Built fresh per event-loop arm (the `&mut ControlFlow`
/// reborrow ends with the arm). Compiled on every target so the host UTs can
/// drive the confirmation executor and the exit gate directly; the runtime
/// callers are OHOS-only.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
struct OhosCloseCtx<'a, T: UserEvent> {
  callback: &'a mut (dyn FnMut(RunEvent<T>) + 'static),
  windows: Arc<WindowsStore>,
  exit_state: Arc<ExitState>,
  ohos_main_window_registry: Arc<Mutex<HashMap<WindowId, bool>>>,
  ohos_pending_close: Arc<Mutex<HashSet<WindowId>>>,
  ohos_close_ability_pending: Arc<Mutex<HashMap<WindowId, OhosCloseAbilityAttempt>>>,
  control_flow: &'a mut ControlFlow,
}

// The pending-close primitives exist on every target so the failure-drain
// core below and its host UT share the exact take semantics (the runtime
// callers are all OHOS-only; cfg_attr mirrors the host-testable OHOS helpers
// further down).
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_pending_close_insert(set: &Mutex<HashSet<WindowId>>, id: &WindowId) {
  set
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
    .insert(*id);
}

/// Non-consuming membership check of the in-flight close guard. Used by the
/// `Message::Destroy` initiator to stay idempotent while a close/destroy is
/// already in flight for the same window.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_pending_close_contains(set: &Mutex<HashSet<WindowId>>, id: &WindowId) -> bool {
  set
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
    .contains(id)
}

/// Returns whether the window had an unconfirmed destroy in flight. Taking the
/// registration here (not peeking) is what keeps a duplicate loopback
/// (`notifyWindowClose` fires from both the SubWindowPage button and
/// `aboutToDisappear`) from re-entering the executor twice.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_pending_close_take(set: &Mutex<HashSet<WindowId>>, id: &WindowId) -> bool {
  set
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
    .remove(id)
}

/// OHOS close-ability in-flight attempt (design D8 CloseAbilityOnly path): a
/// main-Ability `close-ability` bridge call was dispatched and the system
/// `WindowDestroy(0)` loopback has not been observed yet. `attempt_id`
/// correlates the dispatch/confirmation logs; `deadline` bounds how long the
/// entry may stay live.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OhosCloseAbilityAttempt {
  attempt_id: u64,
  deadline: Instant,
}

/// How long a `close-ability` attempt stays live while waiting for the system
/// destroy loopback. `terminateSelf` failures are only logged on the ArkTS
/// side (no failure event reaches Rust), so the entry expires on its own: a
/// stale pending close marker must never turn a later user close into a
/// destruction loopback.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
const OHOS_CLOSE_ABILITY_ATTEMPT_TTL: Duration = Duration::from_secs(5);

/// Monotonic attempt id for the close-ability dispatch logs (design D8).
#[cfg(target_env = "ohos")]
static OHOS_CLOSE_ABILITY_ATTEMPT_SEQ: std::sync::atomic::AtomicU64 =
  std::sync::atomic::AtomicU64::new(1);

#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_close_ability_attempt_insert(
  map: &Mutex<HashMap<WindowId, OhosCloseAbilityAttempt>>,
  window_id: &WindowId,
  attempt: OhosCloseAbilityAttempt,
) {
  map
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
    .insert(*window_id, attempt);
}

/// Whether the window has a LIVE (unexpired) close-ability attempt. Peek only:
/// the loopback CloseRequested must still find the attempt when it arrives,
/// and `on_window_close_ohos` takes it at confirmation time.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_close_ability_attempt_is_live(
  map: &Mutex<HashMap<WindowId, OhosCloseAbilityAttempt>>,
  window_id: &WindowId,
  now: Instant,
) -> bool {
  map
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
    .get(window_id)
    .is_some_and(|attempt| now < attempt.deadline)
}

/// Takes the attempt only while it is still live. An expired attempt is
/// removed and reads as absent, so it can never be reported as a confirmed
/// close.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_close_ability_attempt_take(
  map: &Mutex<HashMap<WindowId, OhosCloseAbilityAttempt>>,
  window_id: &WindowId,
  now: Instant,
) -> Option<OhosCloseAbilityAttempt> {
  let mut guard = map.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
  match guard.get(window_id) {
    Some(attempt) if now < attempt.deadline => guard.remove(window_id),
    Some(_) => {
      guard.remove(window_id);
      None
    }
    None => None,
  }
}

#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_close_ability_attempt_remove(
  map: &Mutex<HashMap<WindowId, OhosCloseAbilityAttempt>>,
  window_id: &WindowId,
) -> Option<OhosCloseAbilityAttempt> {
  map
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
    .remove(window_id)
}

/// Removes every expired attempt and returns the removed window ids so the
/// caller can drop their pending-close markers and log the expiry.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_close_ability_attempt_clear_expired(
  map: &Mutex<HashMap<WindowId, OhosCloseAbilityAttempt>>,
  now: Instant,
) -> Vec<WindowId> {
  let mut guard = map.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
  let expired: Vec<WindowId> = guard
    .iter()
    .filter(|(_, attempt)| now >= attempt.deadline)
    .map(|(id, _)| *id)
    .collect();
  for id in &expired {
    guard.remove(id);
  }
  expired
}

/// OHOS: drops expired close-ability attempts together with their
/// pending-close markers (design D8 failure fallback). Called from the
/// event-loop prelude (before any event dispatch) and from
/// `on_close_requested_ohos` right before its in-flight take, mirroring
/// `ohos_clear_failed_destroy_guards`.
#[cfg(target_env = "ohos")]
fn ohos_clear_expired_close_ability_attempts(
  pending_close: &Mutex<HashSet<WindowId>>,
  close_ability_pending: &Mutex<HashMap<WindowId, OhosCloseAbilityAttempt>>,
) {
  let expired = ohos_close_ability_attempt_clear_expired(close_ability_pending, Instant::now());
  for window_id in expired {
    let _ = ohos_pending_close_take(pending_close, &window_id);
    log::warn!(
      "[wry] close-ability attempt for runtime window {} expired without a system destroy loopback -- pending cleared, the next user close will be dispatched fresh",
      window_id.as_u32()
    );
  }
}

/// OHOS close dispatcher action (design D8, pure).
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OhosCloseAction {
  /// Last live window, or the main UIAbility root while a teardown is
  /// already in flight: run the generalized exit gate (ExitRequested veto,
  /// teardown, `ControlFlow::Exit`).
  ExitGate,
  /// Main UIAbility root with other live UIAbility windows: terminate only
  /// the main Ability (`close-ability`) and let the bridge session survive.
  CloseAbilityOnly,
  /// Any other non-last window: existing destroy-window initiator.
  DestroyWindow,
}

/// Decision table (design D8): `(registry_says_main, os_window_id,
/// other_live_windows, exit_in_flight)`.
///
/// - `!other_live_windows` -> `ExitGate` (the last window of any kind exits
///   through the generalized gate, keeping `prevent_exit`).
/// - `other_live_windows && registry_says_main && os_window_id == Some(0)`:
///   `exit_in_flight` -> `ExitGate` (merge the main close into the teardown
///   already in flight; the gate dedups `ExitRequested` through
///   `exit_state`), otherwise `CloseAbilityOnly` (main Ability
///   `terminateSelf`, no app exit).
/// - everything else (independent UIAbility root, Float/SubWindow child) ->
///   `DestroyWindow` (base behavior: an exit probe that latched
///   `exit_state` without closing the app must not turn closing a non-main
///   window into a whole-process exit).
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_close_action(
  registry_says_main: bool,
  os_window_id: Option<i64>,
  other_live_windows: bool,
  exit_in_flight: bool,
) -> OhosCloseAction {
  if !other_live_windows {
    OhosCloseAction::ExitGate
  } else if registry_says_main && os_window_id == Some(0) {
    if exit_in_flight {
      OhosCloseAction::ExitGate
    } else {
      OhosCloseAction::CloseAbilityOnly
    }
  } else {
    OhosCloseAction::DestroyWindow
  }
}

/// OHOS: candidate live window ids for the close decision and the
/// `PrepareToTerminate` main-handoff probe, excluding windows whose
/// close/destroy is already in flight (`ohos_pending_close`). A window being
/// torn down must not count as a surviving UIAbility root: closing the main
/// window while an independent window's Destroyed is still pending must route
/// through the exit gate, not `CloseAbilityOnly` (which would terminate the
/// main Ability and, if the app vetoes the fallback all-closed ExitRequested,
/// leave zero windows with the main Ability already gone). The prepare probe
/// uses the same set so both paths agree on which windows are survivors.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_live_window_ids_excluding_pending(
  live_window_ids: &HashSet<WindowId>,
  pending_close: &HashSet<WindowId>,
) -> HashSet<WindowId> {
  live_window_ids
    .iter()
    .copied()
    .filter(|id| !pending_close.contains(id))
    .collect()
}

/// OHOS: `other_live_windows` of the D8 decision table, pure. Counts only
/// other live UIAbility ROOT windows (registry `true`: main window /
/// independent UIAbility windows) present in `live_window_ids`. Float/SubWindow
/// children (registry `false`) are NOT counted: they are attached to their
/// owning UIAbility stage and the system destroys them together with it. An
/// id missing from the registry reads as non-root, matching
/// `ohos_registry_is_main`.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_other_live_uiability_windows(
  live_window_ids: &HashSet<WindowId>,
  registry: &HashMap<WindowId, bool>,
  exclude: &WindowId,
) -> bool {
  live_window_ids
    .iter()
    .any(|id| id != exclude && registry.get(id).copied().unwrap_or(false))
}

/// OHOS `Event::PrepareToTerminate` main-Ability handoff predicate (design D1
/// row 5 / D9, pure). The system is terminating the main Ability only: when no
/// exit is in flight and the main UIAbility root (OHOS window id 0) is still
/// in the store alongside other live UIAbility root windows, the termination
/// is a handoff, not an app exit -- the probe must neither dispatch
/// ExitRequested nor latch `exit_state`, so the `requestWindowClose(0)` that
/// `NativeAbility.onPrepareToTerminate` issues next routes through
/// `on_close_requested_ohos` -> `CloseAbilityOnly` (session survives) instead
/// of the ExitGate (which would sweep the survivors). `live_window_ids` is
/// expected to already exclude windows in `ohos_pending_close`
/// (`ohos_live_window_ids_excluding_pending`), matching the close routing
/// path's survivor criterion.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_prepare_to_terminate_main_handoff(
  exit_in_flight: bool,
  main_runtime_id: Option<WindowId>,
  live_window_ids: &HashSet<WindowId>,
  registry: &HashMap<WindowId, bool>,
) -> bool {
  if exit_in_flight {
    return false;
  }
  main_runtime_id
    .is_some_and(|main_id| ohos_other_live_uiability_windows(live_window_ids, registry, &main_id))
}

/// OHOS failure-side complement of the in-flight close guard (issue
/// Eulogizethesun/tauri#255): drains tao's destroy-failure twin queue and
/// removes the stale pending-close registration of every reported window,
/// BEFORE any event dispatch. When the destroy dispatch of a registered window
/// fails, tao announces nothing on the event lane (design D3: failure =
/// accounted, not announced): the OHOS window id lands in its twin queue
/// (`tao::platform::ohos::drain_destroy_failures`) and the loop is woken. A
/// guard left behind would misroute the next USER CloseRequested into the
/// confirmation executor (no app-facing dispatch, accounting removed for a
/// still-alive window) -- exactly the #255 bug.
///
/// Called from TWO sites: the event-loop prelude (before any event dispatch)
/// and `on_close_requested_ohos` (immediately before its in-flight take,
/// #255 review follow-up) -- the second call shrinks the unsynchronized
/// enqueue window that the prelude drain alone cannot close.
#[cfg(target_env = "ohos")]
fn ohos_clear_failed_destroy_guards(
  windows: &WindowsStore,
  pending_close: &Mutex<HashSet<WindowId>>,
) {
  let failed_os_ids = tao::platform::ohos::drain_destroy_failures();
  if failed_os_ids.is_empty() {
    return;
  }
  let index = ohos_os_id_index(windows);
  ohos_clear_pending_close_for_failures(pending_close, &index, &failed_os_ids);
}

/// Maps the runtime windows' store to their OHOS window ids -- the REVERSE of
/// the close path's existing conversion point (`WindowExtOpenHarmony::
/// window_id()`, cf. `ohos_dispatch_close_ohos`). There is no os-id ->
/// runtime-id table (the runtime `WindowId` is a creation counter, the OHOS id
/// comes from the bridge handshake; they only coincide for the id-0 root), so
/// the small store is scanned per drain batch. A wrapper without a tao window
/// or without a settled OHOS id yields no entry.
#[cfg(target_env = "ohos")]
fn ohos_os_id_index(windows: &WindowsStore) -> HashMap<i64, WindowId> {
  use tao::platform::ohos::WindowExtOpenHarmony;

  windows
    .0
    .borrow()
    .iter()
    .filter_map(|(id, w)| {
      w.inner
        .as_ref()
        .and_then(|inner| inner.window_id())
        .map(|os_id| (os_id, *id))
    })
    .collect()
}

/// Pure core of the failure drain: removes the in-flight close guard for every
/// failed window resolvable through `index`. Take semantics only
/// (`ohos_pending_close_take`): the stale marker is consumed and NO
/// CloseRequested is dispatched -- the failed destroy left the window alive
/// with all accounting intact, so a user close must reach the app fresh. A
/// drained id with no index match clears nothing (the window already left the
/// store: its confirmation ran, or it never entered), and a repeated report
/// for the same window is a no-op -- the first take consumed the marker.
/// Exists on every target for the host UT; callers are OHOS-only.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_clear_pending_close_for_failures(
  pending_close: &Mutex<HashSet<WindowId>>,
  index: &HashMap<i64, WindowId>,
  failed_os_ids: &[i64],
) {
  for os_id in failed_os_ids {
    let Some(runtime_id) = index.get(os_id) else {
      log::info!(
        "[wry] destroy dispatch failed for os_window {os_id}: no matching runtime window in the store -- nothing to clear"
      );
      continue;
    };
    if ohos_pending_close_take(pending_close, runtime_id) {
      log::info!(
        "[wry] destroy dispatch failed for os_window {os_id}: cleared the stale in-flight close guard for runtime window {} -- the next user close will be dispatched to the app",
        runtime_id.as_u32()
      );
    }
  }
}

/// Reverts the tentative `exit_state` latch when a window-level
/// `prevent_close` veto cancels the close handshake of an accepted
/// `PrepareToTerminate` probe. Only the main window's veto can cancel that
/// handshake (the probe's follow-up is `requestWindowClose(0)`); a veto on any
/// other window is unrelated and leaves the latch untouched. Returns `true` if
/// a tentative latch was reverted. Kept out of `#[cfg(target_env = "ohos")]`
/// so host builds type-check and test it; the call site is OHOS-only.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_revert_tentative_exit_on_close_veto(exit_state: &ExitState, is_main_window: bool) -> bool {
  if !is_main_window {
    return false;
  }
  if exit_state.1.swap(false, Ordering::SeqCst) {
    exit_state.0.store(false, Ordering::SeqCst);
    true
  } else {
    false
  }
}

/// OHOS variant of `on_close_requested`: the destruction INITIATOR side of the
/// confirmation-driven rework (design D2).
///
/// A CloseRequested for a window whose destroy we already requested is the
/// ArkTS destruction loopback (our own `inner.close()` -> destroyWindow ->
/// `aboutToDisappear` -> `notifyWindowClose`): it is the (b) confirmation
/// channel, NOT a fresh user close -- the app already answered once and a
/// second dispatch would duplicate the event while its veto could not stop the
/// in-flight destroy. Those go straight to the confirmation executor.
///
/// Everything else dispatches CloseRequested to the app (first veto level);
/// on veto the close ends with all accounting intact. Unvetoed, the window is
/// routed by `ohos_close_action` (design D8): the last window (any kind) goes
/// through the generalized exit gate; the main UIAbility root with other live
/// UIAbility windows terminates only the main Ability (`CloseAbilityOnly` ->
/// `close-ability`, session survives); any other window (Float/SubWindow child
/// or independent UIAbility root) only gets the destroy request dispatched --
/// the store/registry entries and the Destroyed event move to the confirmation
/// executor, so a failed bridge call leaves the accounting matching the
/// still-alive window (report zombie fix, D3).
#[cfg(target_env = "ohos")]
fn on_close_requested_ohos<T: UserEvent>(ctx: OhosCloseCtx<'_, T>, window_id: WindowId) {
  // #255 review: drain the destroy-failure queue once more, immediately
  // before the in-flight take below. The failure enqueue happens on the
  // bridge executor's thread with no synchronization against the prelude
  // drain (and the failure waker's wakeup is not a drain observation point
  // -- an empty user-event queue wakes the loop without invoking the
  // embedding handler), so a failure enqueued after the last prelude drain
  // would otherwise be misread HERE as the destruction loopback, with the
  // non-self-healing consequences documented on
  // `ohos_initiate_destroy_ohos`. This shrinks the misread window to the
  // few instructions between this drain and the take.
  ohos_clear_failed_destroy_guards(&ctx.windows, &ctx.ohos_pending_close);
  // Design D8: same placement for expired close-ability attempts (async
  // terminateSelf failure) -- drop the stale marker before the in-flight take
  // so this CloseRequested is dispatched to the app fresh.
  ohos_clear_expired_close_ability_attempts(
    &ctx.ohos_pending_close,
    &ctx.ohos_close_ability_pending,
  );

  // A live close-ability attempt means the OS is already destroying the main window
  // (`terminateSelf` in flight). Any CloseRequested arriving now -- the loopback
  // CloseRequested that tao's `handle_window_destroy` pairs with Destroyed, a repeated
  // user close, or a programmatic close -- must neither be treated as the destruction
  // loopback (that would remove the window's accounting while the OS window is still
  // alive if `terminateSelf` fails asynchronously) nor dispatched fresh. The paired
  // Destroyed event drives the confirmation in `on_window_close_ohos`.
  if ohos_close_ability_attempt_is_live(
    &ctx.ohos_close_ability_pending,
    &window_id,
    Instant::now(),
  ) {
    log::info!(
      "[wry] CloseRequested for runtime window {} while close-ability is in flight -- ignored (Destroyed confirms)",
      window_id.as_u32()
    );
    return;
  }

  // In-flight guard: this CloseRequested is the destruction loopback (both
  // the destroy-window path and the close-ability path register here).
  if ohos_pending_close_take(&ctx.ohos_pending_close, &window_id) {
    log::info!("[wry] CloseRequested for in-flight window: destruction loopback (confirmation)");
    on_window_close_ohos(ctx, window_id);
    return;
  }

  let (label, window_event_listeners) = {
    let windows_ref = ctx.windows.0.borrow();
    match windows_ref.get(&window_id) {
      Some(w) => (w.label.clone(), w.window_event_listeners.clone()),
      None => return,
    }
  };

  let (tx, rx) = channel();
  {
    // Scope the listener-table guard to this iteration. The unvetoed path
    // below re-enters the same table (the main-window gate delivers
    // Destroyed to it), and std's Mutex is not reentrant: with the guard
    // alive across the dispatch, the gate's listener pass self-locked the UI
    // thread on device (3QC0124C11000038: main thread stuck in the teardown
    // dispatch task, AAFWK THREAD_BLOCK_3S, the process never exited).
    let listeners = window_event_listeners.lock().unwrap();
    let handlers = listeners.values();
    for handler in handlers {
      handler(&WindowEvent::CloseRequested {
        signal_tx: tx.clone(),
      });
    }
  }
  (ctx.callback)(RunEvent::WindowEvent {
    label,
    event: WindowEvent::CloseRequested { signal_tx: tx },
  });
  if let Ok(true) = rx.try_recv() {
    // User prevented close: no destroy request, no accounting change.
    // Only the main window's CloseRequested is the close handshake of an
    // accepted PrepareToTerminate probe (the probe's requestWindowClose(0)):
    // a veto on it cancels that termination, so revert the tentative
    // exit_state latch and later closes route normally (main window with
    // surviving UIAbility windows -> CloseAbilityOnly, not ExitGate). A veto
    // on any other window is unrelated to the probe and leaves the latch alone.
    let is_main_window = {
      use tao::platform::ohos::WindowExtOpenHarmony;
      let windows_ref = ctx.windows.0.borrow();
      let os_window_id = windows_ref
        .get(&window_id)
        .and_then(|w| w.inner.as_ref())
        .and_then(|w| w.window_id());
      ohos_registry_is_main(&ctx.ohos_main_window_registry, &window_id) && os_window_id == Some(0)
    };
    if ohos_revert_tentative_exit_on_close_veto(&ctx.exit_state, is_main_window) {
      log::info!(
        "[wry] CloseRequested veto on the main window reverted the tentative PrepareToTerminate exit latch"
      );
    }
    return;
  }
  ohos_dispatch_close_ohos(ctx, window_id);
}

/// Unvetoed close dispatcher (design D2/D8): reads the registry, the OS window
/// id, the other-live-UIAbility-roots flag and the exit-in-flight flag, then
/// routes through the pure `ohos_close_action` decision table:
/// `ExitGate` -> generalized last-window gate, `CloseAbilityOnly` -> main
/// Ability `close-ability`, `DestroyWindow` -> destroy-window initiator.
/// Registry read strictly precedes any removal (design "先读后摘", coexists
/// with the #247 Err-path removal). The registry alone is not sufficient as
/// the root test: `ohos_record_main_window` writes `true` for EVERY
/// UIAbility-kind window (spawned instances included), so the main Ability is
/// identified by `registry_says_main && os_window_id == Some(0)`; with other
/// live UIAbility windows that is a handoff close (session survives), without
/// them it is the last window and the exit gate runs.
#[cfg(target_env = "ohos")]
fn ohos_dispatch_close_ohos<T: UserEvent>(ctx: OhosCloseCtx<'_, T>, window_id: WindowId) {
  ohos_route_close_ohos(ctx, window_id);
}

/// Shared routing core of the two OHOS close initiators (`on_close_requested_ohos`
/// after its app-facing veto dispatch, and `ohos_destroy_message_ohos` which
/// skips that dispatch): `ohos_close_action` -> the matching executor.
#[cfg(target_env = "ohos")]
fn ohos_route_close_ohos<T: UserEvent>(ctx: OhosCloseCtx<'_, T>, window_id: WindowId) {
  use tao::platform::ohos::WindowExtOpenHarmony;

  let registry_says_main = ohos_registry_is_main(&ctx.ohos_main_window_registry, &window_id);
  let (os_window_id, label, live_window_ids) = {
    let windows_ref = ctx.windows.0.borrow();
    let os_window_id = windows_ref
      .get(&window_id)
      .and_then(|w| w.inner.as_ref())
      .and_then(|w| w.window_id());
    let label = windows_ref.get(&window_id).map(|w| w.label.clone());
    let live_window_ids: HashSet<WindowId> = windows_ref.keys().copied().collect();
    (os_window_id, label, live_window_ids)
  };
  let other_live_windows = {
    let pending = ctx
      .ohos_pending_close
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner());
    let candidates = ohos_live_window_ids_excluding_pending(&live_window_ids, &pending);
    drop(pending);
    let registry = ctx
      .ohos_main_window_registry
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner());
    ohos_other_live_uiability_windows(&candidates, &registry, &window_id)
  };
  let exit_in_flight = ctx.exit_state.0.load(Ordering::SeqCst);

  match ohos_close_action(
    registry_says_main,
    os_window_id,
    other_live_windows,
    exit_in_flight,
  ) {
    OhosCloseAction::ExitGate => {
      let Some(label) = label else {
        // The window is not in the store (already removed by a concurrent
        // confirmation): nothing to gate, but do not leave in-flight close
        // markers behind -- drop them so a later close of this window starts
        // fresh.
        log::warn!(
          "[wry] ExitGate close for runtime window {}: window is not in the store -- dropping in-flight close markers and skipping the gate",
          window_id.as_u32()
        );
        let _ = ohos_pending_close_take(&ctx.ohos_pending_close, &window_id);
        let _ = ohos_close_ability_attempt_remove(&ctx.ohos_close_ability_pending, &window_id);
        return;
      };
      ohos_main_window_close_gate(ctx, window_id, label);
    }
    OhosCloseAction::CloseAbilityOnly => ohos_initiate_close_ability_ohos(ctx, window_id),
    OhosCloseAction::DestroyWindow => ohos_initiate_destroy_ohos(ctx, window_id),
  }
}

/// OHOS main-Ability close initiator (design D8 `CloseAbilityOnly`): with
/// other live UIAbility windows present, closing the main window terminates
/// only the main UIAbility (`terminateSelf`) so the surviving windows keep
/// running on the handed-off bridge session. No ExitRequested, no
/// exit_state/control_flow change, no Destroyed here. The system
/// `WindowDestroy(0)` confirmation arrives as tao's Destroyed event, whose arm
/// calls `on_window_close_ohos` directly; the loopback CloseRequested that tao
/// pairs with it is ignored while the close-ability attempt is live (early
/// return in `on_close_requested_ohos`).
///
/// In-flight guard: registers the window in `ohos_pending_close` (the loopback
/// marker, same as the destroy-window path) plus a timed attempt entry. A
/// repeated close while the attempt is live is a no-op (the pending stays for
/// the loopback). A sync bridge failure (session unavailable / no target
/// context) removes both registrations and warns -- the window stays alive and
/// a later close retries. An async `terminateSelf` failure never reaches Rust:
/// the attempt deadline (`OHOS_CLOSE_ABILITY_ATTEMPT_TTL`) expires the
/// registration so a stale pending cannot misread the next user close.
#[cfg(target_env = "ohos")]
fn ohos_initiate_close_ability_ohos<T: UserEvent>(ctx: OhosCloseCtx<'_, T>, window_id: WindowId) {
  use openharmony_ability_plugin_app_control::{AppControlExt, CloseAbilityRequest};

  let now = Instant::now();
  if ohos_close_ability_attempt_is_live(&ctx.ohos_close_ability_pending, &window_id, now) {
    log::info!(
      "[wry] close-ability already in flight for runtime window {} -- ignoring repeated close",
      window_id.as_u32()
    );
    return;
  }

  let Some(env) = ohos_main_thread_env() else {
    log::warn!(
      "[wry] close-ability for runtime window {} skipped: main-thread env not captured yet",
      window_id.as_u32()
    );
    return;
  };
  let app = OHOS_APP
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
    .clone();
  let Some(app) = app else {
    log::warn!(
      "[wry] close-ability for runtime window {} skipped: OpenHarmony app handle not set",
      window_id.as_u32()
    );
    return;
  };

  let attempt_id = OHOS_CLOSE_ABILITY_ATTEMPT_SEQ.fetch_add(1, Ordering::Relaxed);
  let attempt = OhosCloseAbilityAttempt {
    attempt_id,
    deadline: now + OHOS_CLOSE_ABILITY_ATTEMPT_TTL,
  };
  ohos_pending_close_insert(&ctx.ohos_pending_close, &window_id);
  ohos_close_ability_attempt_insert(&ctx.ohos_close_ability_pending, &window_id, attempt);

  let request = CloseAbilityRequest {
    target: Some("main".to_string()),
    window_id: None,
  };
  match app.close_ability(&env, request) {
    Ok(()) => {
      log::info!(
        "[wry] close-ability dispatched for main window runtime={} (attempt_id={attempt_id}) -- waiting for system destroy loopback",
        window_id.as_u32()
      );
    }
    Err(error) => {
      // Sync failure: the bridge call was rejected (session not ready, no
      // target context, ...). The window is still alive: drop the in-flight
      // registrations so the next user close is dispatched fresh.
      let _ = ohos_pending_close_take(&ctx.ohos_pending_close, &window_id);
      let _ = ohos_close_ability_attempt_remove(&ctx.ohos_close_ability_pending, &window_id);
      log::warn!(
        "[wry] close-ability failed for main window runtime={} (attempt_id={attempt_id}): {error} -- pending cleared, window stays alive",
        window_id.as_u32()
      );
    }
  }
}

/// OHOS destruction notification shared by the two close-chain call sites (the
/// main-window gate and the sub-window destruction executor). Both must keep
/// the same order: the `RunEvent` callback first (tauri's event handling
/// deregisters the window and its webviews from the manager there), then the
/// window's own `on_window_event` listeners. The manager's per-window listener
/// emit of `tauri://destroyed` reaches no webview at that point -- none
/// survives -- though Rust-registered listeners may still run; this pass is
/// what delivers Destroyed to Rust `Window::on_window_event` handlers.
/// Re-entering the listener table is safe
/// because `on_close_requested_ohos` scopes its own guard to the
/// CloseRequested dispatch instead of holding it across the whole close chain.
///
/// Kept out of `#[cfg(target_env = "ohos")]` so host builds type-check it; the
/// call sites are OHOS-only.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_dispatch_destroyed<T: UserEvent>(
  callback: &mut (dyn FnMut(RunEvent<T>) + 'static),
  label: String,
  window_event_listeners: WindowEventListeners,
) {
  let event = WindowEvent::Destroyed;
  callback(RunEvent::WindowEvent {
    label,
    event: event.clone(),
  });
  let listeners = window_event_listeners.lock().unwrap();
  let handler_count = listeners.len();
  let handlers = listeners.values();
  for handler in handlers {
    handler(&event);
  }
  log::info!(
    "[wry] WindowEvent::Destroyed dispatched to {} window event listener(s)",
    handler_count
  );
}

/// OHOS last-window exit gate (design D1, generalized by D8). Reached whenever
/// `ohos_close_action` returns `ExitGate`: the closed window is the LAST live
/// window (any kind -- main UIAbility root, independent UIAbility root, or a
/// Float/SubWindow child with no other UIAbility root alive), or a teardown is
/// already in flight. Its confirmed close must terminate the app through the
/// `ExitRequested` veto and the #100 terminate chain (`ControlFlow::Exit` ->
/// tao pending-exit -> `LoopDestroyed` -> app-control `terminate` ->
/// `terminateAllAbilityWindows`) and must never dispatch the bridge's
/// destroy-window (which rejects id 0 by design -- D5). When the last window
/// is an independent UIAbility root, that Ability is still alive at gate time;
/// the exit chain's `terminate` terminates every remaining stage.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_main_window_close_gate<T: UserEvent>(
  ctx: OhosCloseCtx<'_, T>,
  window_id: WindowId,
  label: String,
) {
  let OhosCloseCtx {
    callback,
    windows,
    exit_state,
    ohos_main_window_registry,
    control_flow,
    ..
  } = ctx;

  let exit_in_flight = exit_state.0.load(Ordering::SeqCst);
  let should_prevent = if exit_in_flight {
    // Teardown already in flight (RequestExit / pre-close probe / prior gate
    // run): dedup, do not ask the app again.
    false
  } else {
    let (tx, rx) = channel();
    callback(RunEvent::ExitRequested { code: None, tx });
    let prevent = matches!(rx.try_recv(), Ok(ExitRequestedEventAction::Prevent));
    log::info!(
      "[wry] ExitRequested (last window close) should_prevent: {}",
      prevent
    );
    prevent
  };

  match ohos_exit_gate_decision(exit_in_flight, should_prevent) {
    OhosExitGateAction::Cancel => {
      // Close cancelled: store/registry untouched, window commands keep
      // working (the report's zombie state is exactly what this arm avoids).
      log::info!("[wry] last window close cancelled by ExitRequested veto (label {label})");
    }
    OhosExitGateAction::ProceedTeardown | OhosExitGateAction::TeardownAndExit => {
      // Teardown first, then the exit request: Destroyed is truthful at this
      // moment (the terminate is in flight and takes the window with it).
      // Idempotent: a second gate run for the same window removes nothing.
      let removed = windows.0.borrow_mut().remove(&window_id);
      ohos_registry_remove(&ohos_main_window_registry, &window_id);
      if let Some(window_wrapper) = removed {
        // Same order as the destruction executor; see ohos_dispatch_destroyed.
        ohos_dispatch_destroyed(callback, label, window_wrapper.window_event_listeners);
      }
      exit_state.1.store(false, Ordering::SeqCst);
      exit_state.0.store(true, Ordering::SeqCst);
      *control_flow = ControlFlow::Exit;
    }
  }
}

/// OHOS destruction initiator (design D2): dispatch `inner.close()` WITHOUT
/// removing the store/registry entries and without firing Destroyed. Registers
/// the in-flight guard so the destruction loopback is recognized as the
/// confirmation. Idempotent against a window whose wrapper holds no tao window
/// (no request can be issued -> no registration -> no confirmation expected).
///
/// Failure paths (issue Eulogizethesun/tauri#255): a failed dispatch must NOT
/// leave the in-flight guard behind -- the next USER CloseRequested would be
/// misread as the destruction loopback (no app-facing dispatch, accounting
/// removed for a still-alive window). Every dispatch failure leg is handled:
/// - no tao window in the wrapper: nothing issued, nothing registered (the
///   early exit above);
/// - window without a settled OHOS id: tao's `close()` is a log-only no-op
///   there (nothing is dispatched and there is no id to key a destroy-failure
///   record on -- 0 is the main window's REAL id, so no sentinel is safe; tao
///   points the runtime at this exact observation site), so the initiator
///   reads `window_id()` HERE and returns before registering -- no marker is
///   ever created for that leg;
/// - dispatch failure after registration (tao's close() legs (b) bridge client
///   unavailable and (c) async resolve Err): tao accounts the OHOS window id
///   in its destroy-failure twin queue (`tao::platform::ohos::
///   drain_destroy_failures`) and wakes the loop; the event-loop prelude
///   (`ohos_clear_failed_destroy_guards`) drains the queue and removes the
///   stale guard before the next event dispatch.
///
/// Residual boundary (issue Eulogizethesun/tauri#255 review): the failure
/// enqueue happens on the bridge executor's thread with NO synchronization
/// against the main thread's prelude drain, and the failure waker's wakeup is
/// NOT a drain observation point -- a wake with an empty user-event queue
/// does not invoke the embedding handler, so the drain only runs when event
/// processing actually resumes. A USER CloseRequested delivered inside that
/// gap -- the enqueue landed after the last drain, before the next one --
/// is misread as the destruction loopback, and the misread is NOT
/// self-healing: `on_window_close_ohos` removes the store/registry entries
/// and fires Destroyed for a still-alive window, so a LATER close of that
/// window finds no store entry and is silently ignored (the `None => return`
/// arm -- the window is unaccounted, it does not "dispatch normally"; the
/// all-closed exit check can also fire on a phantom-empty store and exit the
/// app with the window still alive). The mitigation above (an extra drain
/// right before the in-flight take in `on_close_requested_ohos`) shrinks the
/// window to the same-thread drain-to-take interval: a failure enqueued
/// before that drain can no longer be misread, only one landing inside those
/// few instructions still can. tao announces nothing on the event lane for
/// failures (design D3), so inside the residual gap the runtime has no
/// signal to tell the legs apart; the root fix would be an attempt id on the
/// destroy wire (not just the os window id).
#[cfg(target_env = "ohos")]
fn ohos_initiate_destroy_ohos<T: UserEvent>(ctx: OhosCloseCtx<'_, T>, window_id: WindowId) {
  let inner = ctx
    .windows
    .0
    .borrow()
    .get(&window_id)
    .and_then(|w| w.inner.clone());
  let Some(inner) = inner else {
    return;
  };
  use tao::platform::ohos::WindowExtOpenHarmony;
  let Some(os_window_id) = inner.window_id() else {
    // Issue Eulogizethesun/tauri#255, tao close() leg (a): without a settled
    // OHOS id no destroy request can be issued (tao's close() would only
    // log), so by this initiator's no-request-no-registration contract the
    // in-flight guard must NOT be registered: a marker here could be
    // confirmed neither by a loopback nor by the failure drain (no id was
    // keyed on either side), and the next USER close would be misread as the
    // destruction loopback. Same outcome as the holds-no-window early exit
    // above.
    log::warn!(
      "[wry] on_window_close: runtime window {:?} has no OHOS id -- no destroy request can be dispatched, in-flight guard NOT registered",
      window_id
    );
    return;
  };
  ohos_pending_close_insert(&ctx.ohos_pending_close, &window_id);
  log::info!("[wry] on_window_close: dispatching destroy_window ohos_id={os_window_id}");
  inner.close();
}

/// OHOS core of the destruction confirmation (design D2/D8): the landing point
/// for both confirmation channels -- (b) the destruction loopback arriving as
/// an in-flight CloseRequested (destroy-window path and the main-window
/// close-ability path, whose system `WindowDestroy(0)` arrives as
/// CloseRequested + Destroyed via tao's `handle_window_destroy`), and (a) tao's
/// Ok-resolve Destroyed re-emission (plus the MainEvent::WindowDestroy pairing
/// arm, whose CloseRequested leg always runs the initiator first). Removes the
/// store entry, drops the registry record, clears both pending sets, fires
/// `Destroyed` ONCE, and runs the all-closed exit check as a fallback (design
/// D6/D8: if the last window was destroyed by the system without passing the
/// gate, ExitRequested + Exit still fire once; `exit_state` dedups against a
/// gate that already decided the exit). With surviving windows the check is
/// `Noop` -- the main-window close-ability loopback lands here and leaves the
/// session running. Idempotent: a window already removed early-exits, so
/// duplicate confirmations (CloseRequested loopback + tao Destroyed) dispatch
/// nothing.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn on_window_close_ohos<T: UserEvent>(ctx: OhosCloseCtx<'_, T>, window_id: WindowId) {
  let OhosCloseCtx {
    callback,
    windows,
    exit_state,
    ohos_main_window_registry,
    ohos_pending_close,
    ohos_close_ability_pending,
    control_flow,
  } = ctx;

  // Take the in-flight registrations (idempotent no-op for window-destroy-pair
  // or legacy confirmations that arrive without a prior initiate). The
  // close-ability attempt is taken only while live: an expired entry reads as
  // absent (the system destroy still cleans the window below).
  let _ = ohos_pending_close_take(&ohos_pending_close, &window_id);
  if let Some(attempt) =
    ohos_close_ability_attempt_take(&ohos_close_ability_pending, &window_id, Instant::now())
  {
    log::info!(
      "[wry] close-ability loopback confirmed for runtime window {} (attempt_id={})",
      window_id.as_u32(),
      attempt.attempt_id
    );
  }

  // Remove window entry from WindowsStore (idempotent)
  let removed = windows.0.borrow_mut().remove(&window_id);
  let Some(window_wrapper) = removed else {
    return;
  };

  // Drop the window's UIAbility-main record together with the store entry
  // (issue Eulogizethesun/tauri#241) so the registry stays bounded by the
  // live window count across repeated create/destroy cycles of the same
  // label.
  ohos_registry_remove(&ohos_main_window_registry, &window_id);

  // Mirror the generic dispatch pairing (Event::WindowEvent): RunEvent
  // callback first, then the window's event listeners. OHOS reaches this
  // executor instead of the generic path because map_from_tao suppresses the
  // raw tao Destroyed. The dispatched RunEvent callback runs tauri's event
  // handling synchronously, which deregisters this window and its webviews
  // from the manager, so the manager's per-window listener emit of
  // `tauri://destroyed` reaches no webview here (Rust-registered listeners
  // may still observe it); the listener pass inside ohos_dispatch_destroyed
  // is what delivers Destroyed to Rust `Window::on_window_event` handlers.
  // It runs only after the OS side has
  // confirmed the destruction (Float sub-window: after destroyWindow
  // resolves; spawned UIAbility: on onWindowStageDestroy), so no listener
  // observes a window that is still live.
  let window_event_listeners = window_wrapper.window_event_listeners;
  let label = window_wrapper.label;

  // Fire WindowEvent::Destroyed -- only now is the OS window confirmed gone.
  ohos_dispatch_destroyed(callback, label, window_event_listeners);

  // All-closed exit check (design D6/D8 fallback). Normal last-window closes
  // already decided the exit in the generalized gate; this fires only when the
  // system destroyed the last window without passing the gate, and
  // `exit_state` dedups it against a gate that already ran. A tentative
  // `PrepareToTerminate` latch (`.0 && .1`) whose close handshake never
  // settled confirms the exit here without re-dispatching ExitRequested (the
  // probe already dispatched it unvetoed). With surviving windows
  // (main-window close-ability loopback) the predicate is Noop.
  // `exit_state` is only marked when the exit request passes: a vetoed
  // all-closed moment must leave the dedup guard clear for the next trigger.
  let is_empty = windows.0.borrow().is_empty();
  let exit_state_set = exit_state.0.load(Ordering::SeqCst);
  let exit_tentative = exit_state.1.load(Ordering::SeqCst);
  match ohos_all_closed_exit_predicate(is_empty, exit_state_set, exit_tentative) {
    OhosAllClosedAction::SetExit => {
      let (tx, rx) = channel();
      callback(RunEvent::ExitRequested { code: None, tx });
      let should_prevent = matches!(rx.try_recv(), Ok(ExitRequestedEventAction::Prevent));
      log::info!(
        "[wry] ExitRequested (all windows closed) should_prevent: {}",
        should_prevent
      );
      if !should_prevent {
        exit_state.1.store(false, Ordering::SeqCst);
        exit_state.0.store(true, Ordering::SeqCst);
        // The #100 chain is the only process exit: propagate to tao's
        // pending-exit check at the end of this MainEvent dispatch.
        *control_flow = ControlFlow::Exit;
      }
    }
    OhosAllClosedAction::ConfirmTentativeExit => {
      log::info!(
        "[wry] all windows closed with a tentative PrepareToTerminate exit latch -- confirming the exit without a second ExitRequested"
      );
      exit_state.1.store(false, Ordering::SeqCst);
      exit_state.0.store(true, Ordering::SeqCst);
      *control_flow = ControlFlow::Exit;
    }
    OhosAllClosedAction::Noop => {}
  }
}

/// OHOS handler for `Message::Window(.., Destroy)` ONLY: the initiator side
/// without a CloseRequested dispatch (upstream `destroy()` semantics skip the
/// veto event). System-driven destruction (system `WindowDestroy` ->
/// tao `MainEvent::WindowDestroy` -> `CloseRequested` + `Destroyed`) never
/// reaches this handler; it lands in `on_close_requested_ohos` /
/// `on_window_close_ohos`. OHOS diverges from upstream's unconditional removal
/// (design D4): real state first, so the removal moves to the confirmation
/// executor. Routing goes through the same `ohos_close_action` decision as the
/// unvetoed close path (design D8) so this handler never runs a second gate of
/// its own: the last window (any kind) exits through the generalized gate, the
/// main UIAbility root with survivors terminates only the main Ability, and
/// every other window gets the destroy-window initiator.
#[cfg(target_env = "ohos")]
fn ohos_destroy_message_ohos<T: UserEvent>(ctx: OhosCloseCtx<'_, T>, window_id: WindowId) {
  let in_store = ctx.windows.0.borrow().contains_key(&window_id);
  if !in_store {
    return;
  }
  // Idempotent while a close/destroy for this window is already in flight:
  // a second destroy dispatch (or a programmatic destroy racing a user close)
  // must not re-issue the OS request or re-arm the guard.
  if ohos_pending_close_contains(&ctx.ohos_pending_close, &window_id)
    || ohos_close_ability_attempt_is_live(
      &ctx.ohos_close_ability_pending,
      &window_id,
      Instant::now(),
    )
  {
    log::info!(
      "[wry] Destroy for runtime window {} while a close is already in flight -- ignored",
      window_id.as_u32()
    );
    return;
  }
  ohos_route_close_ohos(ctx, window_id);
}

fn parse_proxy_url(url: &Url) -> Result<ProxyConfig> {
  let host = url.host().map(|h| h.to_string()).unwrap_or_default();
  let port = url.port().map(|p| p.to_string()).unwrap_or_default();

  if url.scheme() == "http" {
    let config = ProxyConfig::Http(ProxyEndpoint { host, port });

    Ok(config)
  } else if url.scheme() == "socks5" {
    let config = ProxyConfig::Socks5(ProxyEndpoint { host, port });

    Ok(config)
  } else {
    Err(Error::InvalidProxyUrl)
  }
}

/// OHOS core of the registry removal, shared by
/// `Context::ohos_remove_main_window` (the `create_window` Err path, issue
/// Eulogizethesun/tauri#247). Split from the method so the lock discipline is
/// exercisable by the registry UTs: tao's OHOS event loop requires the N-API
/// app env and cannot be built in a test binary, so `Context` itself is out of
/// reach there. Compiled on every target so the host UTs can drive the
/// confirmation executor / exit gate directly.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_registry_remove(registry: &Mutex<HashMap<WindowId, bool>>, window_id: &WindowId) {
  registry
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
    .remove(window_id);
}

/// OHOS core of the registry read, split from
/// `Context::ohos_is_ui_ability_main` for the same testability reason as
/// [`ohos_registry_remove`]. Unknown ids read as sub-windows (`false`): the
/// close path then falls back to the dispatch/confirm arm, and tao's own
/// main-window gate stays the backstop for that degenerate case.
#[cfg(target_env = "ohos")]
fn ohos_registry_is_main(registry: &Mutex<HashMap<WindowId, bool>>, window_id: &WindowId) -> bool {
  registry
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
    .get(window_id)
    .copied()
    .unwrap_or(false)
}

/// The last-window close gate's decision after the `ExitRequested` dispatch
/// (design D1, pure). The OHOS capability window is the app root: "prevent
/// exit but the window is closed" is structurally unreachable, so an
/// ExitRequested veto cancels the whole close.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OhosExitGateAction {
  /// A teardown is already in flight (`exit_state` set by RequestExit / the
  /// pre-close probe / a prior gate run): merge into it idempotently without
  /// re-dispatching ExitRequested (the Message::Exit confluence).
  ProceedTeardown,
  /// The app vetoed this exit: cancel the close and touch no accounting.
  Cancel,
  /// ExitRequested dispatched and unprevented: tear down and drive the #100
  /// terminate chain (ControlFlow::Exit -> tao pending-exit -> terminate).
  TeardownAndExit,
}

/// Decision table (design D1): `(exit_state_set, should_prevent)`.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_exit_gate_decision(exit_state_set: bool, should_prevent: bool) -> OhosExitGateAction {
  if exit_state_set {
    OhosExitGateAction::ProceedTeardown
  } else if should_prevent {
    OhosExitGateAction::Cancel
  } else {
    OhosExitGateAction::TeardownAndExit
  }
}

/// The destruction-confirmation executor's all-closed exit decision (design
/// D6, pure). Consumed only by `on_window_close_ohos` as the fallback when the
/// last window was destroyed without passing the generalized exit gate; the
/// gate itself sets `exit_state` + `ControlFlow::Exit` directly and never
/// consults this predicate.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OhosAllClosedAction {
  /// Store empty and no exit requested yet: dispatch ExitRequested and, if
  /// unprevented, mark `exit_state` and set `ControlFlow::Exit`.
  SetExit,
  /// Store empty and the exit latch is only the tentative `PrepareToTerminate`
  /// probe latch (`exit_state_set && exit_tentative`): the probe already
  /// dispatched ExitRequested unvetoed, but its close handshake never settled
  /// (the loopback CloseRequested was swallowed while a close-ability attempt
  /// was live, or `requestWindowClose` returned false). Confirm the exit:
  /// clear `.1` and set `ControlFlow::Exit` without a second ExitRequested.
  ConfirmTentativeExit,
  /// Windows remain, or a confirmed teardown is already in flight: no-op.
  Noop,
}

/// Decision table (design D6): `(store_empty, exit_state_set, exit_tentative)`.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_all_closed_exit_predicate(
  store_empty: bool,
  exit_state_set: bool,
  exit_tentative: bool,
) -> OhosAllClosedAction {
  if !store_empty {
    OhosAllClosedAction::Noop
  } else if !exit_state_set {
    OhosAllClosedAction::SetExit
  } else if exit_tentative {
    OhosAllClosedAction::ConfirmTentativeExit
  } else {
    OhosAllClosedAction::Noop
  }
}

fn create_window<T: UserEvent, F: Fn(RawWindow) + Send + 'static>(
  window_id: WindowId,
  webview_id: u32,
  event_loop: &EventLoopWindowTarget<Message<T>>,
  context: &Context<T>,
  pending: PendingWindow<T, Wry<T>>,
  after_window_creation: Option<F>,
) -> Result<WindowWrapper> {
  #[allow(unused_mut)]
  let PendingWindow {
    mut window_builder,
    label,
    webview,
  } = pending;

  #[cfg(feature = "tracing")]
  let _webview_create_span = tracing::debug_span!("wry::webview::create").entered();
  #[cfg(feature = "tracing")]
  let window_draw_span = tracing::debug_span!("wry::window::draw").entered();
  #[cfg(feature = "tracing")]
  let window_create_span =
    tracing::debug_span!(parent: &window_draw_span, "wry::window::create").entered();

  let window_event_listeners = WindowEventListeners::default();

  #[cfg(windows)]
  let background_color = window_builder.inner.window.background_color;
  #[cfg(windows)]
  let is_window_transparent = window_builder.inner.window.transparent;

  #[cfg(target_os = "macos")]
  {
    if window_builder.tabbing_identifier.is_none()
      || window_builder.inner.window.transparent
      || !window_builder.inner.window.decorations
    {
      window_builder.inner = window_builder.inner.with_automatic_window_tabbing(false);
    }
  }

  #[cfg(desktop)]
  if window_builder.prevent_overflow.is_some() || window_builder.center {
    let monitor = if let Some(window_position) = &window_builder.inner.window.position {
      event_loop.available_monitors().find(|m| {
        let monitor_pos = m.position();
        let monitor_size = m.size();

        // type annotations required for 32bit targets.
        let window_position = window_position.to_physical::<i32>(m.scale_factor());

        monitor_pos.x <= window_position.x
          && window_position.x < monitor_pos.x + monitor_size.width as i32
          && monitor_pos.y <= window_position.y
          && window_position.y < monitor_pos.y + monitor_size.height as i32
      })
    } else {
      event_loop.primary_monitor()
    };
    if let Some(monitor) = monitor {
      let scale_factor = monitor.scale_factor();
      let desired_size = window_builder
        .inner
        .window
        .inner_size
        .unwrap_or_else(|| TaoPhysicalSize::new(800i32, 600i32).into());
      // Only mutated by the non-OHOS `prevent_overflow` block below.
      #[cfg_attr(target_env = "ohos", allow(unused_mut))]
      let mut inner_size = window_builder
        .inner
        .window
        .inner_size_constraints
        .clamp(desired_size, scale_factor)
        .to_physical::<u32>(scale_factor);
      let mut window_size = inner_size;
      #[allow(unused_mut)]
      // Left and right window shadow counts as part of the window on Windows
      // We need to include it when calculating positions, but not size
      let mut shadow_width = 0;
      #[cfg(windows)]
      if window_builder.inner.window.decorations {
        use windows::Win32::UI::WindowsAndMessaging::{AdjustWindowRect, WS_OVERLAPPEDWINDOW};
        let mut rect = windows::Win32::Foundation::RECT::default();
        let result = unsafe { AdjustWindowRect(&mut rect, WS_OVERLAPPEDWINDOW, false) };
        if result.is_ok() {
          shadow_width = (rect.right - rect.left) as u32;
          // rect.bottom is made out of shadow, and we don't care about it
          window_size.height += -rect.top as u32;
        }
      }

      #[cfg(not(target_env = "ohos"))]
      if let Some(margin) = window_builder.prevent_overflow {
        let work_area = monitor.work_area();
        let margin = margin.to_physical::<u32>(scale_factor);
        let constraint = PhysicalSize::new(
          work_area.size.width - margin.width,
          work_area.size.height - margin.height,
        );
        if window_size.width > constraint.width || window_size.height > constraint.height {
          if window_size.width > constraint.width {
            inner_size.width = inner_size
              .width
              .saturating_sub(window_size.width - constraint.width);
            window_size.width = constraint.width;
          }
          if window_size.height > constraint.height {
            inner_size.height = inner_size
              .height
              .saturating_sub(window_size.height - constraint.height);
            window_size.height = constraint.height;
          }
          window_builder.inner.window.inner_size = Some(inner_size.into());
        }
      }

      if window_builder.center {
        window_size.width += shadow_width;
        let position = window::calculate_window_center_position(window_size, monitor);
        let logical_position = position.to_logical::<f64>(scale_factor);
        window_builder = window_builder.position(logical_position.x, logical_position.y);
      }
    }
  };

  #[cfg(target_env = "ohos")]
  {
    use tao::platform::ohos::WindowBuilderExtOpenHarmony;
    // The label is set here (once) for both the with_config and programmatic
    // paths. Window kind is resolved in tao's `Window::new`: an explicit
    // builder choice wins; otherwise the first window defaults to UIAbility
    // and later ones to SubWindow (see FIRST_WINDOW_CREATED in tao's ohos window
    // backend).
    window_builder.inner = window_builder.inner.with_label(&label);
  }

  let window = window_builder
    .inner
    .build(event_loop)
    .inspect_err(|e| log::error!("Error creating window: {e:?}"))
    .map_err(|_| Error::CreateWindow)?;

  // Issue Eulogizethesun/tauri#238: record the window's UIAbility-main status
  // while the tao window is in hand. This is the single write point covering
  // every creation path (main-thread variant and both CreateWindow message
  // arms); the user-thread dispatcher constructor reads the registry
  // afterwards, while the main-thread variant captures the flag straight from
  // the tao window in hand.
  #[cfg(target_env = "ohos")]
  {
    use tao::platform::ohos::{OHOSWindowKind, WindowExtOpenHarmony};
    context.ohos_record_main_window(window_id, window.window_kind() == OHOSWindowKind::UIAbility);
  }

  #[cfg(feature = "tracing")]
  {
    drop(window_create_span);

    context
      .main_thread
      .active_tracing_spans
      .0
      .borrow_mut()
      .push(ActiveTracingSpan::WindowDraw {
        id: window.id(),
        span: window_draw_span,
      });
  }

  context.window_id_map.insert(window.id(), window_id);

  if let Some(handler) = after_window_creation {
    let raw = RawWindow {
      #[cfg(windows)]
      hwnd: window.hwnd(),
      #[cfg(all(
        any(
          target_os = "linux",
          target_os = "dragonfly",
          target_os = "freebsd",
          target_os = "netbsd",
          target_os = "openbsd"
        ),
        not(target_env = "ohos")
      ))]
      gtk_window: window.gtk_window(),
      #[cfg(all(
        any(
          target_os = "linux",
          target_os = "dragonfly",
          target_os = "freebsd",
          target_os = "netbsd",
          target_os = "openbsd"
        ),
        not(target_env = "ohos")
      ))]
      default_vbox: window.default_vbox(),
      _marker: &std::marker::PhantomData,
    };
    handler(raw);
  }

  let mut webviews = Vec::new();

  let focused_webview = Arc::new(Mutex::new(None));

  if let Some(webview) = webview {
    // On OHOS, the initial webview always uses WindowContent (not WindowChild)
    // because ArkUI Web components fill their parent container by default ("100%").
    // Using WindowChild would set explicit pixel dimensions via WebViewStyle,
    // causing layout differences on high-DPI devices. Child webviews created via
    // add_child still use WindowChild with explicit bounds.
    let created_webview = match create_webview(
      #[cfg(all(feature = "unstable", not(target_env = "ohos")))]
      WebviewKind::WindowChild,
      #[cfg(any(not(feature = "unstable"), target_env = "ohos"))]
      WebviewKind::WindowContent,
      &window,
      Arc::new(Mutex::new(window_id)),
      webview_id,
      context,
      webview,
      focused_webview.clone(),
    ) {
      Ok(webview) => webview,
      Err(e) => {
        // Issue Eulogizethesun/tauri#247 (OHOS): the registry entry recorded
        // above (`ohos_record_main_window`) must not outlive this window when
        // creation fails. The store-based cleaner (`on_window_close_ohos`)
        // only runs for windows that entered the store, so the Err path
        // removes the entry itself before the error escapes. The record point
        // deliberately stays where it is: the user-thread dispatcher
        // constructor reads the registry during creation (see
        // `ohos_record_main_window`), so the record must precede the creation
        // reply on every path, success or failure.
        #[cfg(target_env = "ohos")]
        context.ohos_remove_main_window(&window_id);
        return Err(e);
      }
    };

    webviews.push(created_webview);
  }

  let window = Arc::new(window);

  #[cfg(windows)]
  let surface = if is_window_transparent {
    if let Ok(context) = softbuffer::Context::new(window.clone()) {
      if let Ok(mut surface) = softbuffer::Surface::new(&context, window.clone()) {
        window.draw_surface(&mut surface, background_color);
        Some(surface)
      } else {
        None
      }
    } else {
      None
    }
  } else {
    None
  };

  Ok(WindowWrapper {
    label,
    has_children: AtomicBool::new(false),
    inner: Some(window),
    webviews,
    window_event_listeners,
    #[cfg(windows)]
    background_color,
    #[cfg(windows)]
    is_window_transparent,
    #[cfg(windows)]
    surface,
    focused_webview,
  })
}

/// the kind of the webview
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum WebviewKind {
  // webview is the entire window content
  WindowContent,
  // webview is a child of the window, which can contain other webviews too
  WindowChild,
}

#[derive(Debug, Clone, PartialEq)]
struct WebviewBounds {
  x_rate: f32,
  y_rate: f32,
  width_rate: f32,
  height_rate: f32,
}

// --- OHOS auto-resize re-arm state (issue Eulogizethesun/tauri#244) ----------

/// How much of a webview's wry bounds cache holds real geometry.
///
/// Sentinels never enter the wry cache (`merge_bounds_into_cache` screens
/// them out), so realness is a per-axis property: a natural-layout
/// (bounds-less) webview's cache holds the upstream 200x200 placeholder on
/// both axes (`Natural`); a runtime `set_size`/`set_position` makes one axis
/// real and leaves the other at the placeholder (`PartialSize` /
/// `PartialPosition`, tracked per axis - issue Eulogizethesun/tauri#256);
/// explicit creation bounds, a full `set_bounds`, or the second single-axis
/// write (by then both axes have been written) make every component real
/// (`Full`).
// The per-axis partial states are only constructed by the OHOS partial-write
// arms; the type must still exist on every target for the handle state and
// the host UT.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
enum BoundsExplicitness {
  /// Created bounds-less: the cache holds the 200x200 placeholder.
  #[default]
  Natural,
  /// The size axis is explicit (a runtime `set_size`); the position axis
  /// still holds the placeholder.
  PartialSize,
  /// The position axis is explicit (a runtime `set_position`); the size axis
  /// still holds the placeholder.
  PartialPosition,
  /// Explicit creation bounds, a full set_bounds, or both single-axis writes:
  /// the cache is all-real.
  Full,
}

/// Per-webview auto-resize state carried on the handle (replaces the old
/// single-slot `Option<WebviewBounds>` rate cache).
#[derive(Default, Debug)]
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
struct WebviewAutoResizeState {
  /// Armed rates — `Some` ⇒ the `Resized` handler re-fires `set_bounds`.
  rates: Option<WebviewBounds>,
  /// Rates parked at the last disable; restored by a later enable.
  parked: Option<WebviewBounds>,
  /// How real the wry bounds cache is, tracked per axis - `Natural` (both
  /// axes hold the layout placeholder), `PartialSize`/`PartialPosition`
  /// (one axis explicit), or `Full` (all-real): the four-state model of
  /// issue Eulogizethesun/tauri#256.
  explicit: BoundsExplicitness,
}

/// The OHOS `SetAutoResize(true)` enable decision, extracted from the handler
/// as a pure function so the decision table is host-testable (issue
/// Eulogizethesun/tauri#244).
#[derive(Debug, PartialEq)]
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
enum OhosAutoResizeEnableDecision {
  /// Restore the rates parked at the last disable (disable → enable cycle).
  Restore(WebviewBounds),
  /// Derive rates from the wry bounds cache — legal only for fully-explicit
  /// geometry, where every cache component is real.
  DeriveFromCache,
  /// Natural-layout webview: stays un-armed and keeps following its ArkTS
  /// container through container layout — correct-by-construction.
  FollowContainer,
  /// Non-derivable corner: partially-explicit geometry with no parked rates.
  /// The caller logs a loud error naming the webview and the remedy — the
  /// dispatch channel is fire-and-forget, so no synchronous `Err` exists.
  LoudError,
}

#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_auto_resize_enable_decision(
  state: &WebviewAutoResizeState,
) -> OhosAutoResizeEnableDecision {
  if let Some(parked) = &state.parked {
    return OhosAutoResizeEnableDecision::Restore(parked.clone());
  }
  match state.explicit {
    BoundsExplicitness::Full => OhosAutoResizeEnableDecision::DeriveFromCache,
    BoundsExplicitness::Natural => OhosAutoResizeEnableDecision::FollowContainer,
    BoundsExplicitness::PartialSize | BoundsExplicitness::PartialPosition => {
      OhosAutoResizeEnableDecision::LoudError
    }
  }
}

/// BoundsExplicitness transition for an OHOS runtime `set_size` (per-axis,
/// issue Eulogizethesun/tauri#256): the size axis becomes real, so a
/// previously position-only webview now has both axes real (`Full`).
/// Extracted as a pure function so the state machine is host-testable, same
/// as the enable decision.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_set_size_explicitness(prev: BoundsExplicitness) -> BoundsExplicitness {
  match prev {
    BoundsExplicitness::Natural => BoundsExplicitness::PartialSize,
    BoundsExplicitness::PartialPosition => BoundsExplicitness::Full,
    // PartialSize: the size axis was already real. Full: stays all-real.
    BoundsExplicitness::PartialSize | BoundsExplicitness::Full => prev,
  }
}

/// BoundsExplicitness transition for an OHOS runtime `set_position` - the
/// mirror of [`ohos_set_size_explicitness`] (issue Eulogizethesun/tauri#256).
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn ohos_set_position_explicitness(prev: BoundsExplicitness) -> BoundsExplicitness {
  match prev {
    BoundsExplicitness::Natural => BoundsExplicitness::PartialPosition,
    BoundsExplicitness::PartialSize => BoundsExplicitness::Full,
    // PartialPosition: the position axis was already real. Full: stays
    // all-real.
    BoundsExplicitness::PartialPosition | BoundsExplicitness::Full => prev,
  }
}

// --- OHOS partial-bounds sentinel (issue Eulogizethesun/tauri#241) -----------

/// OHOS wire sentinel for "this bounds component is not set by this call".
///
/// `i32::MIN` rather than `-1`: real multi-monitor window/webview coordinates
/// are routinely negative, so `-1` could collide with a genuine position.
///
/// The sentinel is sent as a LOGICAL value on purpose: wry's OHOS
/// `set_bounds` converts physical input to ArkUI vp by dividing it by the
/// live display ratio (physical / vp, wry's `to_logical`), but passes logical
/// input through unchanged -- so the
/// exact value reaches wry's cache merge and `PendingOp::SetBounds` whatever
/// the vp is. `PendingOp::SetBounds` translates any component equal to the
/// sentinel to `None` before calling the ability's `set_bounds`, which treats
/// `None` as untouched; the unspecified ones keep the webview's live geometry
/// (for a natural-layout webview that is container-driven layout, not the
/// cached default). This is the cross-repo wire contract with
/// openharmony-ability (issue Eulogizethesun/tauri#241).
#[cfg(target_env = "ohos")]
const OHOS_BOUNDS_UNSET: f64 = i32::MIN as f64;

/// OHOS: the position sent when a bounds update must not touch the live
/// position (every component equals [`OHOS_BOUNDS_UNSET`]).
#[cfg(target_env = "ohos")]
fn ohos_unspecified_position() -> Position {
  Position::Logical(LogicalPosition::new(OHOS_BOUNDS_UNSET, OHOS_BOUNDS_UNSET))
}

/// OHOS: the size sent when a bounds update must not touch the live size
/// (every component equals [`OHOS_BOUNDS_UNSET`]).
#[cfg(target_env = "ohos")]
fn ohos_unspecified_size() -> Size {
  Size::Logical(LogicalSize::new(OHOS_BOUNDS_UNSET, OHOS_BOUNDS_UNSET))
}

#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
fn is_ohos_close_window_url(url: &str) -> bool {
  let rest = match url.split_once("://") {
    Some((scheme, rest))
      if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") =>
    {
      rest
    }
    Some(_) => return false,
    // Scheme-less input has no authority delimiter to anchor on: accept only
    // the bare host form used by legacy callers, not relative URLs with a
    // path, query or fragment.
    None => {
      if url.contains(['/', '\\', '?', '#']) {
        return false;
      }
      url
    }
  };
  // WHATWG URL parsing also treats a backslash as an authority terminator for
  // special schemes (http/https), so stop the authority at one.
  let authority = rest.split(['/', '\\', '?', '#']).next().unwrap_or(rest);
  let host_port = authority
    .rsplit_once('@')
    .map_or(authority, |(_, host)| host);
  let host = host_port.split(':').next().unwrap_or(host_port);
  let host = host.strip_suffix('.').unwrap_or(host);
  host.eq_ignore_ascii_case("close-window.invalid")
}

fn create_webview<T: UserEvent>(
  kind: WebviewKind,
  window: &Window,
  window_id: Arc<Mutex<WindowId>>,
  id: WebviewId,
  context: &Context<T>,
  pending: PendingWebview<T, Wry<T>>,
  #[allow(unused_variables)] focused_webview: Arc<Mutex<Option<String>>>,
) -> Result<WebviewWrapper> {
  if !context.webview_runtime_installed {
    #[cfg(all(not(debug_assertions), windows))]
    dialog::error(
      r#"Could not find the WebView2 Runtime.

Make sure it is installed or download it from <A href="https://developer.microsoft.com/en-us/microsoft-edge/webview2">https://developer.microsoft.com/en-us/microsoft-edge/webview2</A>

You may have it installed on another user account, but it is not available for this one.
"#,
    );

    if cfg!(target_os = "macos") {
      log::warn!("WebKit webview runtime not found, attempting to create webview anyway.");
    } else if cfg!(target_env = "ohos") {
      // ArkWeb is an always-present system component on OpenHarmony; the probe's
      // `Err` only reflects the version CAPI export being absent on devices below
      // API 20. Match the macOS precedent for system-provided WebView runtimes.
      log::warn!(
        "ArkWeb engine version unavailable (device below API 20); ArkWeb is an always-present system component, attempting to create webview anyway."
      );
    } else {
      return Err(Error::WebviewRuntimeNotInstalled);
    }
  }

  #[allow(unused_mut)]
  let PendingWebview {
    webview_attributes,
    uri_scheme_protocols,
    label,
    ipc_handler,
    url,
    ..
  } = pending;

  let mut web_context = context
    .main_thread
    .web_context
    .lock()
    .expect("poisoned WebContext store");
  let is_first_context = web_context.is_empty();
  // the context must be stored on the HashMap because it must outlive the WebView on macOS
  let automation_enabled = std::env::var("TAURI_WEBVIEW_AUTOMATION").as_deref() == Ok("true");
  let web_context_key = webview_attributes.data_directory;
  let entry = web_context.entry(web_context_key.clone());
  let web_context = match entry {
    Occupied(occupied) => {
      let occupied = occupied.into_mut();
      occupied.referenced_by_webviews.insert(label.clone());
      occupied
    }
    Vacant(vacant) => {
      let mut web_context = WryWebContext::new(web_context_key.clone());
      web_context.set_allows_automation(if automation_enabled {
        is_first_context
      } else {
        false
      });
      vacant.insert(WebContext {
        inner: web_context,
        referenced_by_webviews: [label.clone()].into(),
        registered_custom_protocols: HashSet::new(),
      })
    }
  };

  let mut webview_builder = WebViewBuilder::new_with_web_context(&mut web_context.inner)
    .with_id(&label)
    .with_focused(webview_attributes.focus)
    .with_transparent(webview_attributes.transparent)
    .with_accept_first_mouse(webview_attributes.accept_first_mouse)
    .with_incognito(webview_attributes.incognito)
    .with_clipboard(webview_attributes.clipboard)
    .with_hotkeys_zoom(webview_attributes.zoom_hotkeys_enabled)
    .with_general_autofill_enabled(webview_attributes.general_autofill_enabled);

  if url != "about:blank" {
    webview_builder = webview_builder.with_url(&url);
  }

  #[cfg(target_os = "macos")]
  if let Some(webview_configuration) = webview_attributes.webview_configuration {
    webview_builder = webview_builder.with_webview_configuration(webview_configuration);
  }

  #[cfg(any(target_os = "windows", target_os = "android"))]
  {
    webview_builder = webview_builder.with_https_scheme(webview_attributes.use_https_scheme);
  }

  #[cfg(target_env = "ohos")]
  {
    use tao::platform::ohos::WindowExtOpenHarmony;
    use wry::WebViewBuilderExtOhos;
    if let Some(window_id) = window.window_id() {
      webview_builder = webview_builder.with_window_id(window_id);
    }
    // Forward use_https_scheme to wry (OHOS branch was missing this — Windows/Android
    // branch above sets it, but OHOS didn't, so pl_attrs.use_https was always false
    // and rewrite_https_url_if_matching never triggered). See ohos-webview-https-scheme.
    webview_builder = webview_builder.with_https_scheme(webview_attributes.use_https_scheme);
    // Forward drag_drop_overlay to wry (OHOS-only: transparent Stack that receives
    // ArkUI drag events when ArkWeb doesn't bubble OS file drags to Web handlers).
    // See ohos-webview-drag-drop-overlay.
    webview_builder = webview_builder.with_drag_drop_overlay(webview_attributes.drag_drop_overlay);
    // Pass the BridgeRuntime from the tao Window to wry's WebViewBuilder.
    // This is required for the bridge-based webview backend (Phase B2).
    let bridge_runtime = window.bridge_runtime();
    webview_builder = webview_builder.with_bridge_runtime(bridge_runtime);
    // Automatic element-fullscreen chain (Windows parity): when the page
    // requests `requestFullscreen()` (ArkWeb `onFullScreenEnter`/`onFullScreenExit`),
    // drive the hosting window fullscreen — same payload shape as the
    // WebView2 `ContainsFullScreenElementChanged` hook below. See
    // ohos-webview-fullscreen.
    // Registered unconditionally (no WindowKind gate) — deliberate parity
    // with the Windows `ContainsFullScreenElementChanged` hook below, which
    // is likewise registered on every webview. Edge case: a Float/sub-window's
    // window set_fullscreen may be rejected by the OS (tao side is warn-only);
    // the failure path exists in code, whether it fires on device is
    // unverified. The `lock().unwrap()` payload shape below is the same as
    // the Windows handler / drag_drop handler (shared mutex-poisoning surface,
    // pre-existing pattern).
    let proxy_clone = context.proxy.clone();
    let window_id_ = window_id.clone();
    webview_builder = webview_builder.with_fullscreen_changed_handler(move |entering: bool| {
      let _ = proxy_clone.send_event(Message::Window(
        *window_id_.lock().unwrap(),
        WindowMessage::SetFullscreen(entering),
      ));
    });
  }

  if let Some(background_throttling) = webview_attributes.background_throttling {
    webview_builder = webview_builder.with_background_throttling(match background_throttling {
      tauri_utils::config::BackgroundThrottlingPolicy::Disabled => {
        wry::BackgroundThrottlingPolicy::Disabled
      }
      tauri_utils::config::BackgroundThrottlingPolicy::Suspend => {
        wry::BackgroundThrottlingPolicy::Suspend
      }
      tauri_utils::config::BackgroundThrottlingPolicy::Throttle => {
        wry::BackgroundThrottlingPolicy::Throttle
      }
    });
  }

  if webview_attributes.javascript_disabled {
    webview_builder = webview_builder.with_javascript_disabled();
  }

  if let Some(color) = webview_attributes.background_color {
    webview_builder = webview_builder.with_background_color(color.into());
  }

  if webview_attributes.drag_drop_handler_enabled {
    let proxy = context.proxy.clone();
    let window_id_ = window_id.clone();
    webview_builder = webview_builder.with_drag_drop_handler(move |event| {
      let event = match event {
        WryDragDropEvent::Enter {
          paths,
          position: (x, y),
        } => DragDropEvent::Enter {
          paths,
          position: PhysicalPosition::new(x as _, y as _),
        },
        WryDragDropEvent::Over { position: (x, y) } => DragDropEvent::Over {
          position: PhysicalPosition::new(x as _, y as _),
        },
        WryDragDropEvent::Drop {
          paths,
          position: (x, y),
        } => DragDropEvent::Drop {
          paths,
          position: PhysicalPosition::new(x as _, y as _),
        },
        WryDragDropEvent::Leave => DragDropEvent::Leave,
        _ => unimplemented!(),
      };

      let message = if kind == WebviewKind::WindowContent {
        WebviewMessage::SynthesizedWindowEvent(SynthesizedWindowEvent::DragDrop(event))
      } else {
        WebviewMessage::WebviewEvent(WebviewEvent::DragDrop(event))
      };

      let _ = proxy.send_event(Message::Webview(*window_id_.lock().unwrap(), id, message));
      true
    });
  }

  #[cfg(target_env = "ohos")]
  {
    use tao::platform::ohos::WindowExtOpenHarmony;
    // The ability shell no longer intercepts the close-window page
    // convention itself (ability #150 moved webview plugins to generic
    // events and keeps window lifecycle in the window plugin). Keep the
    // Tauri-side convention here for sub-windows: navigating to
    // `close-window.invalid` requests the regular vetoable close workflow
    // instead of loading the URL. Only OS-level sub-windows / spawned
    // UIAbility windows (window id > 0) take part; the id-0 role main
    // window stays page-close-silent as before. Install this even when the
    // caller supplied no navigation handler so direct runtime-wry callers
    // get the same sub-window convention as full Tauri apps.
    let navigation_handler = pending.navigation_handler;
    let ohos_sub_window = window.window_id().is_some_and(|id| id > 0);
    if ohos_sub_window || navigation_handler.is_some() {
      let close_proxy = context.proxy.clone();
      let close_window_id = window_id.clone();
      webview_builder = webview_builder.with_navigation_handler(move |url| {
        if ohos_sub_window && is_ohos_close_window_url(&url) {
          let _ = close_proxy.send_event(Message::Window(
            *close_window_id.lock().unwrap(),
            WindowMessage::Close,
          ));
          return false;
        }
        navigation_handler.as_ref().map_or(true, |handler| {
          url.parse().map(|url| handler(&url)).unwrap_or(true)
        })
      });
    }
  }

  #[cfg(not(target_env = "ohos"))]
  if let Some(navigation_handler) = pending.navigation_handler {
    webview_builder = webview_builder.with_navigation_handler(move |url| {
      url
        .parse()
        .map(|url| navigation_handler(&url))
        .unwrap_or(true)
    });
  }

  if let Some(new_window_handler) = pending.new_window_handler {
    #[cfg(all(desktop, not(target_env = "ohos")))]
    let context = context.clone();
    webview_builder = webview_builder.with_new_window_req_handler(move |url, features| {
      let Ok(url) = url.parse() else {
        return wry::NewWindowResponse::Deny;
      };
      let response = new_window_handler(
        url,
        tauri_runtime::webview::NewWindowFeatures::new(
          features.size,
          features.position,
          tauri_runtime::webview::NewWindowOpener {
            #[cfg(all(desktop, not(target_env = "ohos")))]
            webview: features.opener.webview,
            #[cfg(windows)]
            environment: features.opener.environment,
            #[cfg(target_os = "macos")]
            target_configuration: features.opener.target_configuration,
          },
        ),
      );
      match response {
        tauri_runtime::webview::NewWindowResponse::Allow => wry::NewWindowResponse::Allow,
        #[cfg(all(desktop, not(target_env = "ohos")))]
        tauri_runtime::webview::NewWindowResponse::Create { window_id } => {
          let windows = &context.main_thread.windows.0;
          let webview = windows
            .borrow()
            .get(&window_id)
            .unwrap()
            .webviews
            .first()
            .unwrap()
            .clone();

          #[cfg(all(desktop, not(target_env = "ohos")))]
          wry::NewWindowResponse::Create {
            #[cfg(target_os = "macos")]
            webview: wry::WebViewExtMacOS::webview(&*webview).as_super().into(),
            #[cfg(all(
              any(
                target_os = "linux",
                target_os = "dragonfly",
                target_os = "freebsd",
                target_os = "netbsd",
                target_os = "openbsd"
              ),
              not(target_env = "ohos")
            ))]
            webview: webview.webview(),
            #[cfg(windows)]
            webview: webview.webview(),
          }
        }
        #[cfg(target_env = "ohos")]
        tauri_runtime::webview::NewWindowResponse::Create { window_id: _ } => {
          wry::NewWindowResponse::Create {}
        }
        tauri_runtime::webview::NewWindowResponse::Deny => wry::NewWindowResponse::Deny,
      }
    });
  }

  if let Some(document_title_changed_handler) = pending.document_title_changed_handler {
    webview_builder =
      webview_builder.with_document_title_changed_handler(document_title_changed_handler)
  }

  let webview_bounds = if let Some(bounds) = webview_attributes.bounds {
    let bounds: RectWrapper = bounds.into();
    let bounds = bounds.0;

    let scale_factor = window.scale_factor();
    let position = bounds.position.to_logical::<f32>(scale_factor);
    let size = bounds.size.to_logical::<f32>(scale_factor);

    webview_builder = webview_builder.with_bounds(bounds);

    let window_size = window.inner_size().to_logical::<f32>(scale_factor);

    // Explicit creation bounds: the wry cache is seeded with the requested
    // rect, so the geometry is fully real whether or not auto-resize arms at
    // creation (a runtime enable can derive from it, issue
    // Eulogizethesun/tauri#244).
    let rates = if webview_attributes.auto_resize {
      Some(WebviewBounds {
        x_rate: position.x / window_size.width,
        y_rate: position.y / window_size.height,
        width_rate: size.width / window_size.width,
        height_rate: size.height / window_size.height,
      })
    } else {
      None
    };
    WebviewAutoResizeState {
      rates,
      parked: None,
      explicit: BoundsExplicitness::Full,
    }
  } else {
    #[cfg(all(feature = "unstable", not(target_env = "ohos")))]
    {
      webview_builder = webview_builder.with_bounds(wry::Rect {
        position: LogicalPosition::new(0i32, 0i32).into(),
        size: window.inner_size().into(),
      });
      WebviewAutoResizeState {
        rates: Some(WebviewBounds {
          x_rate: 0.,
          y_rate: 0.,
          width_rate: 1.,
          height_rate: 1.,
        }),
        parked: None,
        explicit: BoundsExplicitness::Full,
      }
    }
    #[cfg(all(not(feature = "unstable"), not(target_env = "ohos")))]
    {
      WebviewAutoResizeState::default()
    }
    // On OHOS, a webview created without explicit bounds must stay bounds-less:
    // wry marks it natural-layout in WebViewStyle (no width/height -> the ArkTS
    // render layer renders the wrapper at "100%"), so it follows window resizes
    // through container layout. Explicit bounds are consumed by the ArkTS render
    // layer as the rendered geometry (create-time style.width/height drive the
    // wrapper Stack; a runtime set_bounds applies the full geometry and flips a
    // natural webview to explicit sizing -- openspec ohos-webview-sizing).
    // Natural creation: the bounds cache holds the upstream 200x200
    // placeholder, so a runtime enable must NOT derive from it -- the webview
    // keeps following its ArkTS container (issue Eulogizethesun/tauri#244).
    #[cfg(target_env = "ohos")]
    WebviewAutoResizeState::default()
  };

  if let Some(download_handler) = pending.download_handler {
    let download_handler_ = download_handler.clone();
    webview_builder = webview_builder.with_download_started_handler(move |url, path| {
      if let Ok(url) = url.parse() {
        download_handler_(DownloadEvent::Requested {
          url,
          destination: path,
        })
      } else {
        false
      }
    });
    webview_builder = webview_builder.with_download_completed_handler(move |url, path, success| {
      if let Ok(url) = url.parse() {
        download_handler(DownloadEvent::Finished { url, path, success });
      }
    });
  }

  if let Some(page_load_handler) = pending.on_page_load_handler {
    webview_builder = webview_builder.with_on_page_load_handler(move |event, url| {
      let _ = url.parse().map(|url| {
        page_load_handler(
          url,
          match event {
            wry::PageLoadEvent::Started => tauri_runtime::webview::PageLoadEvent::Started,
            wry::PageLoadEvent::Finished => tauri_runtime::webview::PageLoadEvent::Finished,
          },
        )
      });
    });
  }

  if let Some(user_agent) = webview_attributes.user_agent {
    webview_builder = webview_builder.with_user_agent(&user_agent);
  }

  if let Some(proxy_url) = webview_attributes.proxy_url {
    let config = parse_proxy_url(&proxy_url)?;

    webview_builder = webview_builder.with_proxy_config(config);
  }

  #[cfg(windows)]
  {
    if let Some(additional_browser_args) = webview_attributes.additional_browser_args {
      webview_builder = webview_builder.with_additional_browser_args(&additional_browser_args);
    }

    if let Some(environment) = webview_attributes.environment {
      webview_builder = webview_builder.with_environment(environment);
    }

    webview_builder = webview_builder.with_theme(match window.theme() {
      TaoTheme::Dark => wry::Theme::Dark,
      TaoTheme::Light => wry::Theme::Light,
      _ => wry::Theme::Light,
    });

    webview_builder =
      webview_builder.with_scroll_bar_style(match webview_attributes.scroll_bar_style {
        ScrollBarStyle::Default => WryScrollBarStyle::Default,
        ScrollBarStyle::FluentOverlay => WryScrollBarStyle::FluentOverlay,
        _ => unreachable!(),
      });
  }

  #[cfg(windows)]
  {
    webview_builder = webview_builder
      .with_browser_extensions_enabled(webview_attributes.browser_extensions_enabled);
  }

  #[cfg(all(
    any(
      windows,
      target_os = "linux",
      target_os = "dragonfly",
      target_os = "freebsd",
      target_os = "netbsd",
      target_os = "openbsd",
    ),
    not(target_env = "ohos")
  ))]
  {
    if let Some(path) = &webview_attributes.extensions_path {
      webview_builder = webview_builder.with_extensions_path(path);
    }
  }

  #[cfg(all(
    any(
      target_os = "linux",
      target_os = "dragonfly",
      target_os = "freebsd",
      target_os = "netbsd",
      target_os = "openbsd",
    ),
    not(target_env = "ohos")
  ))]
  {
    if let Some(related_view) = webview_attributes.related_view {
      webview_builder = webview_builder.with_related_view(related_view);
    }
  }

  #[cfg(any(target_os = "macos", target_os = "ios"))]
  {
    if let Some(data_store_identifier) = &webview_attributes.data_store_identifier {
      webview_builder = webview_builder.with_data_store_identifier(*data_store_identifier);
    }

    webview_builder =
      webview_builder.with_allow_link_preview(webview_attributes.allow_link_preview);

    if let Some(on_web_content_process_terminate_handler) =
      pending.on_web_content_process_terminate_handler
    {
      webview_builder = webview_builder
        .with_on_web_content_process_terminate_handler(on_web_content_process_terminate_handler);
    } else {
      log::debug!("web content process terminated");
      let context_ = context.clone();
      let window_id_ = window_id.clone();
      webview_builder = webview_builder.with_on_web_content_process_terminate_handler(move || {
        if let Ok(windows) = &context_.main_thread.windows.0.try_borrow() {
          if let Some(window) = windows.get(&*window_id_.lock().unwrap()) {
            if let Some(webview) = window.webviews.iter().find(|w| w.id == id) {
              match webview.reload() {
                Ok(_) => log::debug!("webview reloaded"),
                Err(e) => log::error!("failed to reload webview: {}", e),
              }
            } else {
              log::error!("failed to find webview")
            }
          } else {
            log::error!("failed to get window")
          }
        } else {
          log::error!("failed to borrow windows")
        }
      });
    }
  }

  #[cfg(target_os = "ios")]
  {
    if let Some(input_accessory_view_builder) = webview_attributes.input_accessory_view_builder {
      webview_builder = webview_builder
        .with_input_accessory_view_builder(move |webview| input_accessory_view_builder.0(webview));
    }
  }

  #[cfg(target_os = "macos")]
  {
    if let Some(position) = &webview_attributes.traffic_light_position {
      webview_builder = webview_builder.with_traffic_light_inset(*position);
    }
  }

  webview_builder = webview_builder.with_ipc_handler(create_ipc_handler(
    kind,
    window_id.clone(),
    id,
    context.clone(),
    label.clone(),
    ipc_handler,
  ));

  for script in webview_attributes.initialization_scripts {
    webview_builder = webview_builder
      .with_initialization_script_for_main_only(script.script, script.for_main_frame_only);
  }

  for (scheme, protocol) in uri_scheme_protocols {
    // on Linux the custom protocols are associated with the web context
    // and you cannot register a scheme more than once
    #[cfg(all(
      any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
      ),
      not(target_env = "ohos")
    ))]
    {
      if web_context.registered_custom_protocols.contains(&scheme) {
        continue;
      }

      web_context
        .registered_custom_protocols
        .insert(scheme.clone());
    }

    webview_builder = webview_builder.with_asynchronous_custom_protocol(
      scheme,
      move |webview_id, request, responder| {
        protocol(
          webview_id,
          request,
          Box::new(move |response| responder.respond(response)),
        )
      },
    );
  }

  #[cfg(any(debug_assertions, feature = "devtools"))]
  {
    webview_builder = webview_builder.with_devtools(webview_attributes.devtools.unwrap_or(true));
  }

  #[cfg(target_os = "android")]
  {
    if let Some(on_webview_created) = pending.on_webview_created {
      webview_builder = webview_builder.on_webview_created(move |ctx| {
        on_webview_created(tauri_runtime::webview::CreationContext {
          env: ctx.env,
          activity: ctx.activity,
          webview: ctx.webview,
        })
      });
    }
  }

  let webview = match kind {
    #[cfg(not(any(
      target_os = "windows",
      target_os = "macos",
      target_os = "ios",
      target_os = "android",
      target_env = "ohos"
    )))]
    WebviewKind::WindowChild => {
      // only way to account for menu bar height, and also works for multiwebviews :)
      let vbox = window.default_vbox().unwrap();
      webview_builder.build_gtk(vbox)
    }
    #[cfg(any(
      target_os = "windows",
      target_os = "macos",
      target_os = "ios",
      target_os = "android",
      target_env = "ohos"
    ))]
    WebviewKind::WindowChild => webview_builder.build_as_child(&window),
    WebviewKind::WindowContent => {
      #[cfg(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_env = "ohos"
      ))]
      let builder = webview_builder.build(&window);
      #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_env = "ohos"
      )))]
      let builder = {
        let vbox = window.default_vbox().unwrap();
        webview_builder.build_gtk(vbox)
      };
      builder
    }
  }
  .map_err(|e| Error::CreateWebview(Box::new(e)))?;

  if kind == WebviewKind::WindowContent {
    #[cfg(all(
      any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
      ),
      not(target_env = "ohos")
    ))]
    undecorated_resizing::attach_resize_handler(&webview);
    #[cfg(windows)]
    if window.is_resizable() && !window.is_decorated() {
      undecorated_resizing::attach_resize_handler(window.hwnd(), window.has_undecorated_shadow());
    }
  }

  #[cfg(windows)]
  {
    let controller = webview.controller();
    let proxy_clone = context.proxy.clone();
    let window_id_ = window_id.clone();
    let mut token = 0;
    unsafe {
      let label_ = label.clone();
      let focused_webview_ = focused_webview.clone();
      controller.add_GotFocus(
        &FocusChangedEventHandler::create(Box::new(move |_, _| {
          let mut focused_webview = focused_webview_.lock().unwrap();
          // when using multiwebview mode, we should check if the focus change is actually a "webview focus change"
          // instead of a window focus change (here we're patching window events, so we only care about the actual window changing focus)
          let already_focused = focused_webview.is_some();
          focused_webview.replace(label_.clone());

          if !already_focused {
            let _ = proxy_clone.send_event(Message::Webview(
              *window_id_.lock().unwrap(),
              id,
              WebviewMessage::SynthesizedWindowEvent(SynthesizedWindowEvent::Focused(true)),
            ));
          }
          Ok(())
        })),
        &mut token,
      )
    }
    .unwrap();
    unsafe {
      let label_ = label.clone();
      let window_id_ = window_id.clone();
      let proxy_clone = context.proxy.clone();
      controller.add_LostFocus(
        &FocusChangedEventHandler::create(Box::new(move |_, _| {
          let mut focused_webview = focused_webview.lock().unwrap();
          // when using multiwebview mode, we should handle webview focus changes
          // so we check is the currently focused webview matches this webview's
          // (in this case, it means we lost the window focus)
          //
          // on multiwebview mode if we change focus to a different webview
          // we get the gotFocus event of the other webview before the lostFocus
          // so this check makes sense
          let lost_window_focus = focused_webview.as_ref().map_or(true, |w| w == &label_);

          if lost_window_focus {
            // only reset when we lost window focus - otherwise some other webview is focused
            *focused_webview = None;
            let _ = proxy_clone.send_event(Message::Webview(
              *window_id_.lock().unwrap(),
              id,
              WebviewMessage::SynthesizedWindowEvent(SynthesizedWindowEvent::Focused(false)),
            ));
          }
          Ok(())
        })),
        &mut token,
      )
    }
    .unwrap();

    if let Ok(webview) = unsafe { controller.CoreWebView2() } {
      let proxy_clone = context.proxy.clone();
      unsafe {
        let _ = webview.add_ContainsFullScreenElementChanged(
          &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
            let mut contains_fullscreen_element = windows::core::BOOL::default();
            sender
              .ok_or_else(windows::core::Error::empty)?
              .ContainsFullScreenElement(&mut contains_fullscreen_element)?;
            let _ = proxy_clone.send_event(Message::Window(
              *window_id.lock().unwrap(),
              WindowMessage::SetFullscreen(contains_fullscreen_element.as_bool()),
            ));
            Ok(())
          })),
          &mut token,
        );
      }
    }
  }

  Ok(WebviewWrapper {
    label,
    id,
    inner: Rc::new(webview),
    context_store: context.main_thread.web_context.clone(),
    webview_event_listeners: Default::default(),
    context_key: if automation_enabled {
      None
    } else {
      web_context_key
    },
    bounds: Arc::new(Mutex::new(webview_bounds)),
  })
}

/// Create a wry ipc handler from a tauri ipc handler.
fn create_ipc_handler<T: UserEvent>(
  _kind: WebviewKind,
  window_id: Arc<Mutex<WindowId>>,
  webview_id: WebviewId,
  context: Context<T>,
  label: String,
  ipc_handler: Option<WebviewIpcHandler<T, Wry<T>>>,
) -> Box<IpcHandler> {
  Box::new(move |request| {
    if let Some(handler) = &ipc_handler {
      handler(
        DetachedWebview {
          label: label.clone(),
          dispatcher: WryWebviewDispatcher {
            window_id: window_id.clone(),
            webview_id,
            context: context.clone(),
          },
        },
        request,
      );
    }
  })
}

#[cfg(target_os = "macos")]
fn inner_size(
  window: &Window,
  webviews: &[WebviewWrapper],
  has_children: bool,
) -> TaoPhysicalSize<u32> {
  if !has_children && !webviews.is_empty() {
    use wry::WebViewExtMacOS;
    let webview = webviews.first().unwrap();
    let view = unsafe { Retained::cast_unchecked::<objc2_app_kit::NSView>(webview.webview()) };
    let view_frame = view.frame();
    let logical: TaoLogicalSize<f64> = (view_frame.size.width, view_frame.size.height).into();
    return logical.to_physical(window.scale_factor());
  }

  window.inner_size()
}

#[cfg(not(target_os = "macos"))]
#[allow(unused_variables)]
fn inner_size(
  window: &Window,
  webviews: &[WebviewWrapper],
  has_children: bool,
) -> TaoPhysicalSize<u32> {
  window.inner_size()
}

fn to_tao_theme(theme: Option<Theme>) -> Option<TaoTheme> {
  match theme {
    Some(Theme::Light) => Some(TaoTheme::Light),
    Some(Theme::Dark) => Some(TaoTheme::Dark),
    _ => None,
  }
}

#[cfg(test)]
mod with_config_tests {
  use super::*;
  use tauri_utils::config::{Color, PreventOverflowConfig, PreventOverflowMargin, WindowConfig};

  #[test]
  fn with_config_default_applies_shared_flags() {
    let cfg = WindowConfig::default();
    let wb = WindowBuilderWrapper::with_config(&cfg);
    assert!(!wb.center);
    assert!(wb.prevent_overflow.is_none());
    assert_eq!(wb.inner.window.title, cfg.title);
    // Mobile targets ignore the config size (see `with_config`); desktop and
    // OHOS apply the default 800x600.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    assert!(wb.inner.window.inner_size.is_some());
  }

  #[test]
  fn with_config_explicit_position_and_center() {
    let cfg = WindowConfig {
      label: "main".into(),
      x: Some(10.0f64),
      y: Some(20.0f64),
      ..Default::default()
    };
    let wb = WindowBuilderWrapper::with_config(&cfg);
    assert!(!wb.center);
    assert!(wb.inner.window.position.is_some());

    let centered = WindowConfig {
      center: true,
      ..Default::default()
    };
    let wb = WindowBuilderWrapper::with_config(&centered);
    assert!(wb.center);
  }

  #[test]
  fn with_config_size_constraints_and_background() {
    let cfg = WindowConfig {
      width: 800.0,
      height: 600.0,
      min_width: Some(200.0f64),
      min_height: Some(100.0f64),
      max_width: Some(1000.0f64),
      max_height: Some(900.0f64),
      background_color: Some(Color(1, 2, 3, 4)),
      ..Default::default()
    };
    let wb = WindowBuilderWrapper::with_config(&cfg);
    // Mobile targets ignore the config size (see `with_config`).
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    assert!(wb.inner.window.inner_size.is_some());
    let c = &wb.inner.window.inner_size_constraints;
    assert!(c.min_width.is_some());
    assert!(c.min_height.is_some());
    assert!(c.max_width.is_some());
    assert!(c.max_height.is_some());
  }

  #[test]
  fn with_config_prevent_overflow_variants() {
    let margin = WindowConfig {
      prevent_overflow: Some(PreventOverflowConfig::Margin(PreventOverflowMargin {
        width: 12,
        height: 34,
      })),
      ..Default::default()
    };
    let wb = WindowBuilderWrapper::with_config(&margin);
    assert!(wb.prevent_overflow.is_some());

    let disabled = WindowConfig {
      prevent_overflow: Some(PreventOverflowConfig::Enable(false)),
      ..Default::default()
    };
    let wb = WindowBuilderWrapper::with_config(&disabled);
    assert!(wb.prevent_overflow.is_none());

    let enabled = WindowConfig {
      prevent_overflow: Some(PreventOverflowConfig::Enable(true)),
      ..Default::default()
    };
    let wb = WindowBuilderWrapper::with_config(&enabled);
    assert!(wb.prevent_overflow.is_some());
  }

  // ─── S9 fmt batch: WindowBuilderWrapper Debug impl (L915, host-constructible) ──

  #[test]
  fn window_builder_wrapper_debug_formats_fields() {
    let cfg = WindowConfig::default();
    let wb = WindowBuilderWrapper::with_config(&cfg);
    let dbg = format!("{wb:?}");
    assert!(
      dbg.contains("WindowBuilderWrapper"),
      "struct name missing: {dbg}"
    );
    assert!(dbg.contains("center"), "center field missing: {dbg}");
    assert!(
      dbg.contains("prevent_overflow"),
      "prevent_overflow field missing: {dbg}"
    );
    assert!(!dbg.trim().is_empty());

    let centered = WindowConfig::default();
    let wb2 = WindowBuilderWrapper::with_config(&centered);
    let dbg2 = format!("{wb2:?}");
    assert!(
      dbg2.contains("center"),
      "second format run missing center: {dbg2}"
    );
  }
}

/// S7 pure-transform batch: runtime-abstract → tao type enum/struct mappings.
/// These arms never fire naturally on OHOS (cursor changes, progress bar, DPI
/// changes, …), so tests light them up directly from constructed inputs.
#[cfg(test)]
mod mapping_tests {
  use super::*;
  use tauri_runtime::window::CursorIcon;
  use tauri_runtime::{ProgressBarState, ProgressBarStatus, UserAttentionType};

  #[test]
  fn cursor_icon_wrapper_maps_all_variants() {
    type CursorCase = (CursorIcon, fn(TaoCursorIcon) -> bool);
    let cases: Vec<CursorCase> = vec![
      (CursorIcon::Default, |i| matches!(i, TaoCursorIcon::Default)),
      (CursorIcon::Crosshair, |i| {
        matches!(i, TaoCursorIcon::Crosshair)
      }),
      (CursorIcon::Hand, |i| matches!(i, TaoCursorIcon::Hand)),
      (CursorIcon::Arrow, |i| matches!(i, TaoCursorIcon::Arrow)),
      (CursorIcon::Move, |i| matches!(i, TaoCursorIcon::Move)),
      (CursorIcon::Text, |i| matches!(i, TaoCursorIcon::Text)),
      (CursorIcon::Wait, |i| matches!(i, TaoCursorIcon::Wait)),
      (CursorIcon::Help, |i| matches!(i, TaoCursorIcon::Help)),
      (CursorIcon::Progress, |i| {
        matches!(i, TaoCursorIcon::Progress)
      }),
      (CursorIcon::NotAllowed, |i| {
        matches!(i, TaoCursorIcon::NotAllowed)
      }),
      (CursorIcon::ContextMenu, |i| {
        matches!(i, TaoCursorIcon::ContextMenu)
      }),
      (CursorIcon::Cell, |i| matches!(i, TaoCursorIcon::Cell)),
      (CursorIcon::VerticalText, |i| {
        matches!(i, TaoCursorIcon::VerticalText)
      }),
      (CursorIcon::Alias, |i| matches!(i, TaoCursorIcon::Alias)),
      (CursorIcon::Copy, |i| matches!(i, TaoCursorIcon::Copy)),
      (CursorIcon::NoDrop, |i| matches!(i, TaoCursorIcon::NoDrop)),
      (CursorIcon::Grab, |i| matches!(i, TaoCursorIcon::Grab)),
      (CursorIcon::Grabbing, |i| {
        matches!(i, TaoCursorIcon::Grabbing)
      }),
      (CursorIcon::AllScroll, |i| {
        matches!(i, TaoCursorIcon::AllScroll)
      }),
      (CursorIcon::ZoomIn, |i| matches!(i, TaoCursorIcon::ZoomIn)),
      (CursorIcon::ZoomOut, |i| matches!(i, TaoCursorIcon::ZoomOut)),
      (CursorIcon::EResize, |i| matches!(i, TaoCursorIcon::EResize)),
      (CursorIcon::NResize, |i| matches!(i, TaoCursorIcon::NResize)),
      (CursorIcon::NeResize, |i| {
        matches!(i, TaoCursorIcon::NeResize)
      }),
      (CursorIcon::NwResize, |i| {
        matches!(i, TaoCursorIcon::NwResize)
      }),
      (CursorIcon::SResize, |i| matches!(i, TaoCursorIcon::SResize)),
      (CursorIcon::SeResize, |i| {
        matches!(i, TaoCursorIcon::SeResize)
      }),
      (CursorIcon::SwResize, |i| {
        matches!(i, TaoCursorIcon::SwResize)
      }),
      (CursorIcon::WResize, |i| matches!(i, TaoCursorIcon::WResize)),
      (CursorIcon::EwResize, |i| {
        matches!(i, TaoCursorIcon::EwResize)
      }),
      (CursorIcon::NsResize, |i| {
        matches!(i, TaoCursorIcon::NsResize)
      }),
      (CursorIcon::NeswResize, |i| {
        matches!(i, TaoCursorIcon::NeswResize)
      }),
      (CursorIcon::NwseResize, |i| {
        matches!(i, TaoCursorIcon::NwseResize)
      }),
      (CursorIcon::ColResize, |i| {
        matches!(i, TaoCursorIcon::ColResize)
      }),
      (CursorIcon::RowResize, |i| {
        matches!(i, TaoCursorIcon::RowResize)
      }),
    ];
    for (icon, check) in cases {
      let mapped = CursorIconWrapper::from(icon).0;
      assert!(check(mapped), "CursorIcon mapping mismatch for {icon:?}");
    }
  }

  #[test]
  fn map_theme_covers_light_dark_and_fallback() {
    assert!(matches!(map_theme(&TaoTheme::Light), Theme::Light));
    assert!(matches!(map_theme(&TaoTheme::Dark), Theme::Dark));
  }

  #[test]
  fn progress_state_wrapper_maps_all_statuses() {
    type ProgressCase = (ProgressBarStatus, fn(TaoProgressState) -> bool);
    let cases: Vec<ProgressCase> = vec![
      (ProgressBarStatus::None, |s| {
        matches!(s, TaoProgressState::None)
      }),
      (ProgressBarStatus::Normal, |s| {
        matches!(s, TaoProgressState::Normal)
      }),
      (ProgressBarStatus::Indeterminate, |s| {
        matches!(s, TaoProgressState::Indeterminate)
      }),
      (ProgressBarStatus::Paused, |s| {
        matches!(s, TaoProgressState::Paused)
      }),
      (ProgressBarStatus::Error, |s| {
        matches!(s, TaoProgressState::Error)
      }),
    ];
    for (status, check) in cases {
      let mapped = ProgressStateWrapper::from(status).0;
      assert!(
        check(mapped),
        "ProgressState mapping mismatch for {status:?}"
      );
    }
  }

  #[test]
  fn progress_bar_state_wrapper_maps_fields() {
    let full = ProgressBarState {
      status: Some(ProgressBarStatus::Paused),
      progress: Some(42),
      desktop_filename: Some("app.desktop".into()),
    };
    let mapped = ProgressBarStateWrapper::from(full).0;
    assert_eq!(mapped.progress, Some(42));
    assert_eq!(mapped.desktop_filename.as_deref(), Some("app.desktop"));
    assert!(matches!(mapped.state, Some(TaoProgressState::Paused)));

    let none_state = ProgressBarState {
      status: None,
      progress: None,
      desktop_filename: None,
    };
    let mapped = ProgressBarStateWrapper::from(none_state).0;
    assert!(mapped.state.is_none());
    assert_eq!(mapped.progress, None);
  }

  #[test]
  fn device_event_filter_wrapper_maps_all_variants() {
    assert!(matches!(
      DeviceEventFilterWrapper::from(DeviceEventFilter::Always).0,
      TaoDeviceEventFilter::Always
    ));
    assert!(matches!(
      DeviceEventFilterWrapper::from(DeviceEventFilter::Never).0,
      TaoDeviceEventFilter::Never
    ));
    assert!(matches!(
      DeviceEventFilterWrapper::from(DeviceEventFilter::Unfocused).0,
      TaoDeviceEventFilter::Unfocused
    ));
  }

  #[test]
  fn size_and_position_wrappers_map_logical_and_physical() {
    let logical_size = SizeWrapper::from(Size::Logical(LogicalSize::new(640.0f64, 480.0f64)));
    assert!(matches!(logical_size.0, TaoSize::Logical(_)));
    let physical_size = SizeWrapper::from(Size::Physical(PhysicalSize::new(800u32, 600u32)));
    assert!(matches!(physical_size.0, TaoSize::Physical(_)));

    let logical_pos =
      PositionWrapper::from(Position::Logical(LogicalPosition::new(1.0f64, 2.0f64)));
    assert!(matches!(logical_pos.0, TaoPosition::Logical(_)));
    let physical_pos = PositionWrapper::from(Position::Physical(PhysicalPosition::new(3i32, 4i32)));
    assert!(matches!(physical_pos.0, TaoPosition::Physical(_)));
  }

  #[test]
  fn user_attention_type_wrapper_maps_both_variants() {
    assert!(matches!(
      UserAttentionTypeWrapper::from(UserAttentionType::Critical).0,
      TaoUserAttentionType::Critical
    ));
    assert!(matches!(
      UserAttentionTypeWrapper::from(UserAttentionType::Informational).0,
      TaoUserAttentionType::Informational
    ));
  }

  #[test]
  fn dpi_wrapper_roundtrips_fields() {
    let pos = PhysicalPosition::new(10i32, 20i32);
    let wrapped: PhysicalPositionWrapper<i32> = PhysicalPositionWrapper::from(pos);
    let back: PhysicalPosition<i32> = wrapped.into();
    assert_eq!((back.x, back.y), (10i32, 20i32));

    let size = PhysicalSize::new(640u32, 480u32);
    let wrapped: PhysicalSizeWrapper<u32> = PhysicalSizeWrapper::from(size);
    let back: PhysicalSize<u32> = wrapped.into();
    assert_eq!((back.width, back.height), (640, 480));
  }

  #[test]
  fn rect_wrapper_maps_position_and_size() {
    let rect = tauri_runtime::dpi::Rect {
      position: Position::Physical(PhysicalPosition::new(1i32, 2i32)),
      size: Size::Physical(PhysicalSize::new(3u32, 4u32)),
    };
    let mapped = RectWrapper::from(rect).0;
    assert!(matches!(mapped.position, TaoPosition::Physical(_)));
    assert!(matches!(mapped.size, TaoSize::Physical(_)));
  }

  #[test]
  fn synthesized_window_event_maps_focused_and_drag_drop() {
    let focused = WindowEventWrapper::from(SynthesizedWindowEvent::Focused(true));
    assert!(matches!(focused.0, Some(WindowEvent::Focused(true))));

    let drop_event = DragDropEvent::Enter {
      paths: vec![std::path::PathBuf::from("/tmp/a.txt")],
      position: PhysicalPosition::new(5.0f64, 6.0f64),
    };
    let dd = WindowEventWrapper::from(SynthesizedWindowEvent::DragDrop(drop_event));
    assert!(matches!(dd.0, Some(WindowEvent::DragDrop(_))));
  }
}

/// OHOS SetAutoResize enable-decision table, host-tested as a pure function
/// (issue Eulogizethesun/tauri#244): restore / derive-from-cache / follow-
/// container / loud-error, one row each, plus the parked-beats-derive
/// precedence. A regression in any arm (e.g. re-silencing the partial corner
/// or dropping the park) fails here without needing an OHOS device.
#[cfg(test)]
mod auto_resize_enable_decision_tests {
  use super::*;

  fn rates(x: f32, y: f32, w: f32, h: f32) -> WebviewBounds {
    WebviewBounds {
      x_rate: x,
      y_rate: y,
      width_rate: w,
      height_rate: h,
    }
  }

  // Row 1: parked rates present → restore (the disable → enable re-arm), and
  // parked takes precedence over a derivable (Full) cache.
  #[test]
  fn enable_restores_parked_rates_and_parked_beats_derive() {
    let parked = rates(0.1, 0.2, 0.3, 0.4);
    let mut state = WebviewAutoResizeState {
      rates: None,
      parked: Some(parked.clone()),
      explicit: BoundsExplicitness::Full,
    };
    assert_eq!(
      ohos_auto_resize_enable_decision(&state),
      OhosAutoResizeEnableDecision::Restore(parked)
    );

    // Precedence holds even when the webview was never fully explicit: a
    // parked rate set is the geometry the previous arm actually used.
    state.explicit = BoundsExplicitness::PartialSize;
    let parked2 = rates(0.5, 0.6, 0.7, 0.8);
    state.parked = Some(parked2.clone());
    assert_eq!(
      ohos_auto_resize_enable_decision(&state),
      OhosAutoResizeEnableDecision::Restore(parked2)
    );
  }

  // Row 2: no parked rates, fully-explicit geometry → derive from the cache
  // (covers "created with explicit bounds, armed only at runtime").
  #[test]
  fn enable_derives_for_fully_explicit_geometry() {
    let state = WebviewAutoResizeState {
      rates: None,
      parked: None,
      explicit: BoundsExplicitness::Full,
    };
    assert_eq!(
      ohos_auto_resize_enable_decision(&state),
      OhosAutoResizeEnableDecision::DeriveFromCache
    );
  }

  // Row 3: natural-layout webview → stays un-armed, follows the ArkTS
  // container; must NOT read as an error (it is correct-by-construction).
  #[test]
  fn enable_keeps_natural_webview_un_armed_without_error() {
    let state = WebviewAutoResizeState::default();
    assert_eq!(state.explicit, BoundsExplicitness::Natural);
    assert_eq!(
      ohos_auto_resize_enable_decision(&state),
      OhosAutoResizeEnableDecision::FollowContainer
    );
  }

  // Row 4: partially-explicit geometry with no parked rates → loud error, so
  // enable can never silently arm on the underivable placeholder axis
  // (the old behavior silently left rates unset while returning Ok). Both
  // per-axis partial states are loud (issue Eulogizethesun/tauri#256).
  #[test]
  fn enable_loud_errors_on_partial_geometry_without_parked_rates() {
    for explicit in [
      BoundsExplicitness::PartialSize,
      BoundsExplicitness::PartialPosition,
    ] {
      let state = WebviewAutoResizeState {
        rates: None,
        parked: None,
        explicit,
      };
      assert_eq!(
        ohos_auto_resize_enable_decision(&state),
        OhosAutoResizeEnableDecision::LoudError
      );
    }
  }

  // Issue Eulogizethesun/tauri#256: the per-axis write transitions. The
  // acceptance sequence — natural-layout webview, setSize, setPosition,
  // set_auto_resize(true) — must end derivable (armed), not LoudError: the
  // second single-axis write completes the cache, so the state reaches Full.
  #[test]
  fn partial_writes_accumulate_into_full_regardless_of_axis_order() {
    // set_size first, then set_position.
    let mut state = WebviewAutoResizeState::default();
    assert_eq!(state.explicit, BoundsExplicitness::Natural);
    state.explicit = ohos_set_size_explicitness(state.explicit);
    assert_eq!(state.explicit, BoundsExplicitness::PartialSize);
    state.explicit = ohos_set_position_explicitness(state.explicit);
    assert_eq!(state.explicit, BoundsExplicitness::Full);
    assert_eq!(
      ohos_auto_resize_enable_decision(&state),
      OhosAutoResizeEnableDecision::DeriveFromCache
    );

    // Mirrored order: set_position first, then set_size.
    let mut state = WebviewAutoResizeState::default();
    state.explicit = ohos_set_position_explicitness(state.explicit);
    assert_eq!(state.explicit, BoundsExplicitness::PartialPosition);
    state.explicit = ohos_set_size_explicitness(state.explicit);
    assert_eq!(state.explicit, BoundsExplicitness::Full);
    assert_eq!(
      ohos_auto_resize_enable_decision(&state),
      OhosAutoResizeEnableDecision::DeriveFromCache
    );
  }

  // Re-writing the same axis is idempotent, and a full set_bounds (or
  // creation bounds) over any state stays all-real: a Full webview that
  // receives another single-axis write stays Full, never regressing to a
  // per-axis partial state (PartialSize/PartialPosition, issue
  // Eulogizethesun/tauri#256).
  #[test]
  fn single_axis_writes_never_regress_full() {
    let mut state = WebviewAutoResizeState::default();
    state.explicit = ohos_set_size_explicitness(state.explicit);
    assert_eq!(
      ohos_set_size_explicitness(state.explicit),
      BoundsExplicitness::PartialSize
    );
    state.explicit = ohos_set_position_explicitness(state.explicit);
    assert_eq!(state.explicit, BoundsExplicitness::Full);
    assert_eq!(
      ohos_set_size_explicitness(state.explicit),
      BoundsExplicitness::Full
    );
    assert_eq!(
      ohos_set_position_explicitness(state.explicit),
      BoundsExplicitness::Full
    );

    // A Full webview (created with bounds) taking a lone set_size keeps its
    // all-real cache: the position axis was real from creation.
    let created_full = WebviewAutoResizeState {
      rates: None,
      parked: None,
      explicit: BoundsExplicitness::Full,
    };
    assert_eq!(
      ohos_set_size_explicitness(created_full.explicit),
      BoundsExplicitness::Full
    );
    assert_eq!(
      ohos_set_position_explicitness(created_full.explicit),
      BoundsExplicitness::Full
    );
  }
}

/// Issue Eulogizethesun/tauri#255: the failure-side clearing of the in-flight
/// close guard. `ohos_clear_pending_close_for_failures` is the pure core
/// (take-only semantics over the pending set, resolution through an explicit
/// os-id index); the tao queue drain and the store scan (`ohos_clear_failed_
/// destroy_guards`, `ohos_os_id_index`) are OHOS-only wiring that needs real
/// tao windows and is review-verified, same split as the device-side registry
/// and exit-gate modules below.
#[cfg(test)]
mod ohos_destroy_failure_guard_tests {
  use super::*;

  fn pending() -> Arc<Mutex<HashSet<WindowId>>> {
    Arc::new(Mutex::new(HashSet::new()))
  }

  fn index_of(pairs: &[(i64, u32)]) -> HashMap<i64, WindowId> {
    pairs
      .iter()
      .map(|(os, rt)| (*os, WindowId::from(*rt)))
      .collect()
  }

  fn has(pending: &Arc<Mutex<HashSet<WindowId>>>, id: u32) -> bool {
    pending
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .contains(&WindowId::from(id))
  }

  // The failed window's guard is consumed and NOTHING else is: a sibling
  // window with its own in-flight destroy keeps its marker, so its loopback
  // is still recognized as the confirmation.
  #[test]
  fn failure_clears_only_the_failed_window_guard() {
    let pending = pending();
    ohos_pending_close_insert(&pending, &WindowId::from(1));
    ohos_pending_close_insert(&pending, &WindowId::from(2));
    let index = index_of(&[(10, 1), (20, 2)]);

    ohos_clear_pending_close_for_failures(&pending, &index, &[10]);

    assert!(!has(&pending, 1));
    assert!(has(&pending, 2));
  }

  // A drained id with no index match (window already gone: its confirmation
  // ran, or the wrapper never entered the store) clears nothing -- in
  // particular it must not fall back to any arithmetic id mapping.
  #[test]
  fn unknown_failed_os_id_clears_nothing() {
    let pending = pending();
    ohos_pending_close_insert(&pending, &WindowId::from(1));
    let index = index_of(&[(10, 1)]);

    ohos_clear_pending_close_for_failures(&pending, &index, &[99]);

    assert!(has(&pending, 1));
  }

  // Take semantics: the marker is consumed exactly once, so a duplicated
  // failure report (the same id drained again) clears nothing extra and can
  // never re-arm a guard.
  #[test]
  fn repeated_failure_report_for_the_same_window_is_a_noop() {
    let pending = pending();
    ohos_pending_close_insert(&pending, &WindowId::from(1));
    let index = index_of(&[(10, 1)]);

    ohos_clear_pending_close_for_failures(&pending, &index, &[10]);
    ohos_clear_pending_close_for_failures(&pending, &index, &[10]);

    assert!(!has(&pending, 1));
  }

  // The runtime id is resolved through the os-id index, NOT arithmetic
  // equality of the two id spaces: os id 10 maps to runtime window 4 here. A
  // naive equality mapping would have cleared window 10's guard and left
  // window 4's stale marker behind -- exactly the misroute of #255.
  #[test]
  fn resolution_goes_through_the_index_not_id_equality() {
    let pending = pending();
    ohos_pending_close_insert(&pending, &WindowId::from(4));
    ohos_pending_close_insert(&pending, &WindowId::from(10));
    let index = index_of(&[(10, 4)]);

    ohos_clear_pending_close_for_failures(&pending, &index, &[10]);

    assert!(has(&pending, 10)); // not the failed destroy's window: untouched
    assert!(!has(&pending, 4)); // the failed destroy's window: cleared
  }

  // A window whose close/destroy is already in flight is not a surviving
  // UIAbility root: closing the main window while an independent window's
  // Destroyed is still pending must not count that pending window as a
  // survivor (that would route to CloseAbilityOnly instead of the exit gate).
  #[test]
  fn pending_close_window_does_not_count_as_surviving_root() {
    let live: HashSet<WindowId> = [WindowId::from(0), WindowId::from(1)].into_iter().collect();
    let mut pending_set = HashSet::new();
    pending_set.insert(WindowId::from(1));
    let candidates = ohos_live_window_ids_excluding_pending(&live, &pending_set);
    assert!(!candidates.contains(&WindowId::from(1)));
    assert!(candidates.contains(&WindowId::from(0)));
    let registry: HashMap<WindowId, bool> = [(WindowId::from(0), true), (WindowId::from(1), true)]
      .into_iter()
      .collect();
    assert!(!ohos_other_live_uiability_windows(
      &candidates,
      &registry,
      &WindowId::from(0)
    ));
  }
}

/// Issue Eulogizethesun/tauri#247: registry-level UTs for the failed-creation
/// cleanup. Scope note: the full `create_window` path is not drivable from any
/// test binary -- tao's OHOS `EventLoopBuilder::build` panics without the
/// N-API app env, so `EventLoop`/`Context` cannot be constructed outside the
/// app process. These UTs therefore exercise the real removal implementation
/// (`ohos_registry_remove`, the exact function the `create_window` Err arm
/// reaches through `Context::ohos_remove_main_window`) against a standalone
/// registry; the Err-arm wiring itself is review-verified and the residual gap
/// is disclosed in the issue reply.
#[cfg(test)]
mod ohos_close_window_url_tests {
  use super::is_ohos_close_window_url;

  #[test]
  fn matches_only_the_close_window_host() {
    assert!(is_ohos_close_window_url("http://close-window.invalid/"));
    assert!(is_ohos_close_window_url("https://close-window.invalid"));
    assert!(is_ohos_close_window_url("close-window.invalid"));
    assert!(is_ohos_close_window_url(
      "http://close-window.invalid/path?q=1#frag"
    ));
    assert!(is_ohos_close_window_url("HTTP://CLOSE-WINDOW.INVALID/"));
    assert!(is_ohos_close_window_url("http://close-window.invalid:80/"));
    assert!(is_ohos_close_window_url("https://close-window.invalid.:443/x"));
    assert!(is_ohos_close_window_url(
      "https://user:pass@close-window.invalid/path"
    ));
  }

  #[test]
  fn rejects_other_hosts_and_lookalikes() {
    assert!(!is_ohos_close_window_url(
      "http://close-window.invalid.evil.com/"
    ));
    assert!(!is_ohos_close_window_url("http://evil.com/close-window.invalid"));
    assert!(!is_ohos_close_window_url("https://example.com/"));
    assert!(!is_ohos_close_window_url("ftp://close-window.invalid/"));
    assert!(!is_ohos_close_window_url(
      "http://close-window.invalid@evil.com/"
    ));
    assert!(!is_ohos_close_window_url(
      "http://evil.com\\@close-window.invalid/"
    ));
    assert!(!is_ohos_close_window_url("close-window.invalid/path"));
    assert!(!is_ohos_close_window_url(""));
  }
}

#[cfg(all(test, target_env = "ohos"))]
mod ohos_main_window_registry_tests {
  use super::*;

  fn registry() -> Arc<Mutex<HashMap<WindowId, bool>>> {
    Arc::new(Mutex::new(HashMap::new()))
  }

  fn contains_entry(registry: &Arc<Mutex<HashMap<WindowId, bool>>>, id: WindowId) -> bool {
    registry
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .contains_key(&id)
  }

  // The create_webview Err arm must drop the recorded entry for the failed
  // window only -- a sibling window that created successfully keeps its entry
  // (its own dispatcher still reads it).
  #[test]
  fn remove_drops_only_the_failed_window_entry() {
    let registry = registry();
    // create_window's record point: the entry exists before any creation reply.
    registry
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .insert(WindowId::from(7), true);
    registry
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .insert(WindowId::from(9), false);

    ohos_registry_remove(&registry, &WindowId::from(7));

    assert!(!contains_entry(&registry, WindowId::from(7)));
    assert!(contains_entry(&registry, WindowId::from(9)));
  }

  // Reaching the Err arm twice (or removing an id that never got recorded)
  // must be a no-op, mirroring on_window_close_ohos's idempotent remove.
  #[test]
  fn remove_is_idempotent_on_unknown_id() {
    let registry = registry();
    ohos_registry_remove(&registry, &WindowId::from(404));
    ohos_registry_remove(&registry, &WindowId::from(404));
    assert!(registry
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .is_empty());
  }

  // A panicking event-loop thread poisons the lock; the Err-path cleanup must
  // still land (same recovery discipline as the record/remove close paths).
  #[test]
  fn remove_recovers_from_poisoned_registry_lock() {
    let registry = registry();
    registry
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .insert(WindowId::from(3), true);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      let _guard = registry.lock().unwrap();
      panic!("poison the registry lock");
    }));

    ohos_registry_remove(&registry, &WindowId::from(3));

    assert!(!contains_entry(&registry, WindowId::from(3)));
  }

  // The registry read side must keep the unknown-id fallback: an id that never
  // got recorded (or whose record was already dropped) reads as a sub-window so
  // the close path falls back to the dispatch/confirm arm instead of the
  // main-window exit gate (lib.rs `ohos_is_ui_ability_main` contract).
  #[test]
  fn is_main_reads_unknown_id_as_false() {
    let registry = registry();
    assert!(!ohos_registry_is_main(&registry, &WindowId::from(404)));
  }

  // A recorded UIAbility-kind window reads true; a recorded sub-window reads
  // false -- the exact values `ohos_record_main_window` writes.
  #[test]
  fn is_main_reads_recorded_kinds() {
    let registry = registry();
    registry
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .insert(WindowId::from(0), true);
    registry
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .insert(WindowId::from(5), false);
    assert!(ohos_registry_is_main(&registry, &WindowId::from(0)));
    assert!(!ohos_registry_is_main(&registry, &WindowId::from(5)));
  }
}

/// Design D8 close/exit split: the `ohos_close_action` decision table, the
/// `other_live_windows` predicate, the close-ability attempt lifecycle, and
/// host-level execution of the generalized exit gate and the destruction
/// confirmation executor. The pure helpers and the two executors are compiled
/// on every target so these UTs can drive the real functions with constructed
/// stores/registries/callbacks (tao's OHOS event loop itself still cannot be
/// built in a test binary).
#[cfg(test)]
mod ohos_close_action_tests {
  use super::*;

  fn window_wrapper(label: &str) -> WindowWrapper {
    WindowWrapper {
      label: label.to_string(),
      inner: None,
      has_children: AtomicBool::new(false),
      webviews: Vec::new(),
      window_event_listeners: Default::default(),
      #[cfg(windows)]
      background_color: None,
      #[cfg(windows)]
      is_window_transparent: false,
      #[cfg(windows)]
      surface: None,
      focused_webview: Arc::new(Mutex::new(None)),
    }
  }

  fn store_with(windows: &[(u32, &str)]) -> Arc<WindowsStore> {
    let mut map = BTreeMap::new();
    for (id, label) in windows {
      map.insert(WindowId::from(*id), window_wrapper(label));
    }
    Arc::new(WindowsStore(RefCell::new(map)))
  }

  fn registry_with(entries: &[(u32, bool)]) -> Arc<Mutex<HashMap<WindowId, bool>>> {
    Arc::new(Mutex::new(
      entries
        .iter()
        .map(|(id, is_root)| (WindowId::from(*id), *is_root))
        .collect(),
    ))
  }

  /// Records the events the close path dispatches; optionally answers every
  /// ExitRequested with Prevent (the app's prevent_exit()).
  fn recorded_callback(
    events: Rc<RefCell<Vec<String>>>,
    prevent_exit: bool,
  ) -> impl FnMut(RunEvent<()>) + 'static {
    move |event| match event {
      RunEvent::ExitRequested { tx, .. } => {
        events.borrow_mut().push("ExitRequested".to_string());
        if prevent_exit {
          let _ = tx.send(ExitRequestedEventAction::Prevent);
        }
      }
      RunEvent::WindowEvent { label, event } => {
        if matches!(event, WindowEvent::Destroyed) {
          events.borrow_mut().push(format!("Destroyed:{label}"));
        }
      }
      _ => {}
    }
  }

  // Decision table (design D8): the last window (any kind) goes to the gate;
  // with survivors, the main UIAbility root closes only the main Ability (or
  // merges into an exit already in flight), while every other window gets the
  // destroy-window initiator even when an exit probe latched `exit_state`.
  #[test]
  fn close_action_decision_table() {
    // exit already in flight -> main root merges into the gate (no duplicate
    // ExitRequested); a non-main window with survivors stays destroy-window
    // (base behavior: an unconfirmed exit probe must not make closing a
    // subwindow exit the whole process).
    assert_eq!(
      ohos_close_action(true, Some(0), true, true),
      OhosCloseAction::ExitGate
    );
    assert_eq!(
      ohos_close_action(false, Some(3), true, true),
      OhosCloseAction::DestroyWindow
    );
    assert_eq!(
      ohos_close_action(true, Some(0), false, true),
      OhosCloseAction::ExitGate
    );
    assert_eq!(
      ohos_close_action(false, Some(3), false, true),
      OhosCloseAction::ExitGate
    );
    // last window (main root / independent root / float child) -> gate.
    assert_eq!(
      ohos_close_action(true, Some(0), false, false),
      OhosCloseAction::ExitGate
    );
    assert_eq!(
      ohos_close_action(true, Some(1), false, false),
      OhosCloseAction::ExitGate
    );
    assert_eq!(
      ohos_close_action(false, Some(2), false, false),
      OhosCloseAction::ExitGate
    );
    // main UIAbility root with survivors -> close only the main Ability.
    assert_eq!(
      ohos_close_action(true, Some(0), true, false),
      OhosCloseAction::CloseAbilityOnly
    );
    // independent UIAbility root / float child with survivors -> destroy.
    assert_eq!(
      ohos_close_action(true, Some(1), true, false),
      OhosCloseAction::DestroyWindow
    );
    assert_eq!(
      ohos_close_action(false, Some(2), true, false),
      OhosCloseAction::DestroyWindow
    );
    // a registry main entry whose OS id is not 0 (or not settled) is never
    // the main Ability.
    assert_eq!(
      ohos_close_action(true, Some(5), true, false),
      OhosCloseAction::DestroyWindow
    );
    assert_eq!(
      ohos_close_action(true, None, true, false),
      OhosCloseAction::DestroyWindow
    );
  }

  // other_live_windows counts only other live UIAbility ROOT windows: Float
  // children and unknown ids are not counted, so main + float child is the
  // last-window case while main + worker keeps the session alive.
  #[test]
  fn other_live_windows_counts_only_uiability_roots() {
    let live: HashSet<WindowId> = [0u32, 1, 2].iter().map(|id| WindowId::from(*id)).collect();
    let registry: HashMap<WindowId, bool> = [
      (WindowId::from(0), true),  // main root
      (WindowId::from(1), false), // float child
      (WindowId::from(2), true),  // independent UIAbility root
    ]
    .into_iter()
    .collect();

    assert!(ohos_other_live_uiability_windows(
      &live,
      &registry,
      &WindowId::from(0)
    ));
    assert!(ohos_other_live_uiability_windows(
      &live,
      &registry,
      &WindowId::from(2)
    ));
    assert!(ohos_other_live_uiability_windows(
      &live,
      &registry,
      &WindowId::from(1)
    ));

    let main_and_float: HashSet<WindowId> =
      [0u32, 1].iter().map(|id| WindowId::from(*id)).collect();
    assert!(!ohos_other_live_uiability_windows(
      &main_and_float,
      &registry,
      &WindowId::from(0)
    ));

    let with_unknown: HashSet<WindowId> = [0u32, 9].iter().map(|id| WindowId::from(*id)).collect();
    assert!(!ohos_other_live_uiability_windows(
      &with_unknown,
      &registry,
      &WindowId::from(0)
    ));
  }

  // PrepareToTerminate main-handoff predicate (design D1 row 5 / D9): the
  // main Ability (os id 0) terminating while another UIAbility root window
  // stays live is a handoff (true); without survivors, without the main
  // window in the store, or with an exit already in flight it is not (false).
  #[test]
  fn prepare_to_terminate_main_handoff_only_with_survivors_and_no_exit_in_flight() {
    let live: HashSet<WindowId> = [0u32, 1].iter().map(|id| WindowId::from(*id)).collect();
    let registry: HashMap<WindowId, bool> = [
      (WindowId::from(0), true),
      (WindowId::from(1), true),
    ]
    .into_iter()
    .collect();
    let main = Some(WindowId::from(0));

    assert!(ohos_prepare_to_terminate_main_handoff(
      false, main, &live, &registry
    ));
    // Exit already in flight: never treated as a handoff.
    assert!(!ohos_prepare_to_terminate_main_handoff(
      true, main, &live, &registry
    ));
    // Main window already gone from the store: nothing to hand off.
    assert!(!ohos_prepare_to_terminate_main_handoff(
      false, None, &live, &registry
    ));
    // No surviving UIAbility root: only the main window, or main + float child.
    let main_only: HashSet<WindowId> = [0u32].iter().map(|id| WindowId::from(*id)).collect();
    assert!(!ohos_prepare_to_terminate_main_handoff(
      false,
      main,
      &main_only,
      &registry
    ));
    let main_float: HashSet<WindowId> = [0u32, 2].iter().map(|id| WindowId::from(*id)).collect();
    let registry_float: HashMap<WindowId, bool> = [
      (WindowId::from(0), true),
      (WindowId::from(2), false),
    ]
    .into_iter()
    .collect();
    assert!(!ohos_prepare_to_terminate_main_handoff(
      false,
      main,
      &main_float,
      &registry_float
    ));
    // A survivor whose close/destroy is already in flight is not a surviving
    // UIAbility root: the prepare probe uses the same pending-excluded set as
    // the close routing path, so it must not treat this as a handoff.
    let pending: HashSet<WindowId> = [WindowId::from(1)].into_iter().collect();
    let candidates = ohos_live_window_ids_excluding_pending(&live, &pending);
    assert!(!ohos_prepare_to_terminate_main_handoff(
      false,
      main,
      &candidates,
      &registry
    ));
  }

  fn attempt(attempt_id: u64, deadline: Instant) -> OhosCloseAbilityAttempt {
    OhosCloseAbilityAttempt {
      attempt_id,
      deadline,
    }
  }

  // A live close-ability attempt is peekable (the loopback still sees it) and
  // is taken exactly once at confirmation time.
  #[test]
  fn close_ability_attempt_live_lifecycle() {
    let map = Mutex::new(HashMap::new());
    let t0 = Instant::now();
    let id = WindowId::from(0);
    let inserted = attempt(7, t0 + OHOS_CLOSE_ABILITY_ATTEMPT_TTL);
    ohos_close_ability_attempt_insert(&map, &id, inserted);

    assert!(ohos_close_ability_attempt_is_live(&map, &id, t0));
    // peek does not consume: still live right before the deadline.
    assert!(ohos_close_ability_attempt_is_live(
      &map,
      &id,
      inserted.deadline - Duration::from_millis(1)
    ));
    assert_eq!(
      ohos_close_ability_attempt_take(&map, &id, t0 + Duration::from_secs(1)),
      Some(inserted)
    );
    assert_eq!(
      ohos_close_ability_attempt_take(&map, &id, t0 + Duration::from_secs(1)),
      None
    );
    assert!(!ohos_close_ability_attempt_is_live(&map, &id, t0));
  }

  // An expired attempt is neither live nor takeable, and taking it removes the
  // entry -- a stale pending can never turn a later user close into a loopback.
  #[test]
  fn expired_close_ability_attempt_is_never_live_or_taken() {
    let map = Mutex::new(HashMap::new());
    let t0 = Instant::now();
    let id = WindowId::from(0);
    ohos_close_ability_attempt_insert(&map, &id, attempt(3, t0));

    assert!(!ohos_close_ability_attempt_is_live(&map, &id, t0));
    assert_eq!(ohos_close_ability_attempt_take(&map, &id, t0), None);
    assert!(map.lock().unwrap().is_empty());
  }

  #[test]
  fn clear_expired_removes_only_expired_attempts() {
    let map = Mutex::new(HashMap::new());
    let t0 = Instant::now();
    let live_id = WindowId::from(1);
    let expired_id = WindowId::from(2);
    ohos_close_ability_attempt_insert(
      &map,
      &live_id,
      attempt(1, t0 + OHOS_CLOSE_ABILITY_ATTEMPT_TTL),
    );
    ohos_close_ability_attempt_insert(&map, &expired_id, attempt(2, t0));

    let cleared = ohos_close_ability_attempt_clear_expired(&map, t0);

    assert_eq!(cleared, vec![expired_id]);
    assert!(ohos_close_ability_attempt_is_live(&map, &live_id, t0));
    assert!(!ohos_close_ability_attempt_is_live(&map, &expired_id, t0));
    assert!(ohos_close_ability_attempt_clear_expired(&map, t0).is_empty());
  }

  // An accepted PrepareToTerminate probe latches exit_state tentatively; the
  // follow-up requestWindowClose(0) can still be vetoed by window-level
  // prevent_close. That veto cancels the termination, so the tentative latch
  // must be reverted -- otherwise a later main-window close with a surviving
  // UIAbility window would see exit_in_flight and exit the whole app instead
  // of routing through CloseAbilityOnly.
  #[test]
  fn close_veto_reverts_tentative_exit_state() {
    let exit_state = ExitState(AtomicBool::new(true), AtomicBool::new(true));
    assert!(ohos_revert_tentative_exit_on_close_veto(&exit_state, true));
    assert!(!exit_state.0.load(Ordering::SeqCst));
    assert!(!exit_state.1.load(Ordering::SeqCst));
    // A second veto has nothing left to revert.
    assert!(!ohos_revert_tentative_exit_on_close_veto(&exit_state, true));
    assert!(!exit_state.0.load(Ordering::SeqCst));
  }

  // A veto on any window other than the main UIAbility window is unrelated to
  // the PrepareToTerminate probe's requestWindowClose(0) handshake and must
  // leave the tentative latch untouched -- otherwise a sub-window's veto could
  // demote a system-level exit to a CloseAbilityOnly handoff.
  #[test]
  fn non_main_close_veto_leaves_tentative_exit_state() {
    let exit_state = ExitState(AtomicBool::new(true), AtomicBool::new(true));
    assert!(!ohos_revert_tentative_exit_on_close_veto(
      &exit_state,
      false
    ));
    assert!(exit_state.0.load(Ordering::SeqCst));
    assert!(exit_state.1.load(Ordering::SeqCst));
  }

  // A confirmed exit (explicit app.exit() / gate / all-closed) is not
  // tentative: a window-level close veto must leave exit_state set so the
  // teardown already in flight is not forgotten.
  #[test]
  fn close_veto_keeps_confirmed_exit_state() {
    let exit_state = ExitState::new(true);
    assert!(!ohos_revert_tentative_exit_on_close_veto(&exit_state, true));
    assert!(exit_state.0.load(Ordering::SeqCst));
    assert!(!exit_state.1.load(Ordering::SeqCst));
  }

  // Last window + ExitRequested veto: the close is cancelled, nothing is
  // removed, no Destroyed, no exit.
  #[test]
  fn last_window_gate_prevented_cancels_without_teardown() {
    let windows = store_with(&[(0, "main")]);
    let registry = registry_with(&[(0, true)]);
    let exit_state = Arc::new(ExitState::new(false));
    let pending_close = Arc::new(Mutex::new(HashSet::new()));
    let close_ability_pending = Arc::new(Mutex::new(HashMap::new()));
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut callback = recorded_callback(events.clone(), true);
    let mut control_flow = ControlFlow::Wait;

    ohos_main_window_close_gate(
      OhosCloseCtx {
        callback: &mut callback,
        windows: windows.clone(),
        exit_state: exit_state.clone(),
        ohos_main_window_registry: registry.clone(),
        ohos_pending_close: pending_close.clone(),
        ohos_close_ability_pending: close_ability_pending.clone(),
        control_flow: &mut control_flow,
      },
      WindowId::from(0),
      "main".to_string(),
    );

    assert_eq!(*events.borrow(), vec!["ExitRequested".to_string()]);
    assert!(windows.0.borrow().contains_key(&WindowId::from(0)));
    assert!(registry.lock().unwrap().contains_key(&WindowId::from(0)));
    assert!(!exit_state.0.load(Ordering::SeqCst));
    assert!(!matches!(control_flow, ControlFlow::Exit));
  }

  // Last window is an independent UIAbility root: the generalized gate tears
  // it down, dispatches Destroyed once, and exits. A repeated gate run (second
  // close while the exit is in flight) dispatches neither a second
  // ExitRequested nor a second Destroyed.
  #[test]
  fn last_window_gate_unprevented_exits_once_for_independent_root() {
    let windows = store_with(&[(3, "worker")]);
    let registry = registry_with(&[(3, true)]);
    let exit_state = Arc::new(ExitState::new(false));
    let pending_close = Arc::new(Mutex::new(HashSet::new()));
    let close_ability_pending = Arc::new(Mutex::new(HashMap::new()));
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut callback = recorded_callback(events.clone(), false);
    let mut control_flow = ControlFlow::Wait;

    ohos_main_window_close_gate(
      OhosCloseCtx {
        callback: &mut callback,
        windows: windows.clone(),
        exit_state: exit_state.clone(),
        ohos_main_window_registry: registry.clone(),
        ohos_pending_close: pending_close.clone(),
        ohos_close_ability_pending: close_ability_pending.clone(),
        control_flow: &mut control_flow,
      },
      WindowId::from(3),
      "worker".to_string(),
    );
    assert!(exit_state.0.load(Ordering::SeqCst));
    assert!(matches!(control_flow, ControlFlow::Exit));

    ohos_main_window_close_gate(
      OhosCloseCtx {
        callback: &mut callback,
        windows: windows.clone(),
        exit_state: exit_state.clone(),
        ohos_main_window_registry: registry.clone(),
        ohos_pending_close: pending_close.clone(),
        ohos_close_ability_pending: close_ability_pending.clone(),
        control_flow: &mut control_flow,
      },
      WindowId::from(3),
      "worker".to_string(),
    );

    assert_eq!(
      *events.borrow(),
      vec!["ExitRequested".to_string(), "Destroyed:worker".to_string()]
    );
    assert!(windows.0.borrow().is_empty());
    assert!(registry.lock().unwrap().is_empty());
  }

  // System destroys the main window (WindowDestroy(0) loopback) while a
  // survivor is alive: the store/registry entries are dropped, Destroyed is
  // dispatched exactly once, both pending sets are cleared, and the session
  // keeps running (no ExitRequested, no exit_state, no ControlFlow::Exit).
  #[test]
  fn system_destroy_of_main_with_survivor_keeps_session_and_dispatches_destroyed_once() {
    let windows = store_with(&[(0, "main"), (1, "worker")]);
    let registry = registry_with(&[(0, true), (1, true)]);
    let exit_state = Arc::new(ExitState::new(false));
    let pending_close = Arc::new(Mutex::new(HashSet::new()));
    let close_ability_pending = Arc::new(Mutex::new(HashMap::new()));
    ohos_pending_close_insert(&pending_close, &WindowId::from(0));
    ohos_close_ability_attempt_insert(
      &close_ability_pending,
      &WindowId::from(0),
      attempt(11, Instant::now() + OHOS_CLOSE_ABILITY_ATTEMPT_TTL),
    );
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut callback = recorded_callback(events.clone(), false);
    let mut control_flow = ControlFlow::Wait;

    on_window_close_ohos(
      OhosCloseCtx {
        callback: &mut callback,
        windows: windows.clone(),
        exit_state: exit_state.clone(),
        ohos_main_window_registry: registry.clone(),
        ohos_pending_close: pending_close.clone(),
        ohos_close_ability_pending: close_ability_pending.clone(),
        control_flow: &mut control_flow,
      },
      WindowId::from(0),
    );

    assert!(!windows.0.borrow().contains_key(&WindowId::from(0)));
    assert!(windows.0.borrow().contains_key(&WindowId::from(1)));
    assert!(!registry.lock().unwrap().contains_key(&WindowId::from(0)));
    assert!(registry.lock().unwrap().contains_key(&WindowId::from(1)));
    assert!(pending_close.lock().unwrap().is_empty());
    assert!(close_ability_pending.lock().unwrap().is_empty());
    assert_eq!(*events.borrow(), vec!["Destroyed:main".to_string()]);
    assert!(!exit_state.0.load(Ordering::SeqCst));
    assert!(!matches!(control_flow, ControlFlow::Exit));

    // Duplicate confirmation (tao Destroyed after the CloseRequested
    // loopback) dispatches nothing.
    on_window_close_ohos(
      OhosCloseCtx {
        callback: &mut callback,
        windows: windows.clone(),
        exit_state: exit_state.clone(),
        ohos_main_window_registry: registry.clone(),
        ohos_pending_close: pending_close.clone(),
        ohos_close_ability_pending: close_ability_pending.clone(),
        control_flow: &mut control_flow,
      },
      WindowId::from(0),
    );
    assert_eq!(*events.borrow(), vec!["Destroyed:main".to_string()]);
  }

  // Fallback: the system destroys the LAST window without passing the gate
  // (and no exit is in flight) -> Destroyed once, then one ExitRequested and
  // the exit. A duplicate confirmation dispatches nothing.
  #[test]
  fn system_destroy_of_last_window_falls_back_to_exit_once() {
    let windows = store_with(&[(0, "main")]);
    let registry = registry_with(&[(0, true)]);
    let exit_state = Arc::new(ExitState::new(false));
    let pending_close = Arc::new(Mutex::new(HashSet::new()));
    let close_ability_pending = Arc::new(Mutex::new(HashMap::new()));
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut callback = recorded_callback(events.clone(), false);
    let mut control_flow = ControlFlow::Wait;

    on_window_close_ohos(
      OhosCloseCtx {
        callback: &mut callback,
        windows: windows.clone(),
        exit_state: exit_state.clone(),
        ohos_main_window_registry: registry.clone(),
        ohos_pending_close: pending_close.clone(),
        ohos_close_ability_pending: close_ability_pending.clone(),
        control_flow: &mut control_flow,
      },
      WindowId::from(0),
    );
    assert!(exit_state.0.load(Ordering::SeqCst));
    assert!(matches!(control_flow, ControlFlow::Exit));

    on_window_close_ohos(
      OhosCloseCtx {
        callback: &mut callback,
        windows: windows.clone(),
        exit_state: exit_state.clone(),
        ohos_main_window_registry: registry.clone(),
        ohos_pending_close: pending_close.clone(),
        ohos_close_ability_pending: close_ability_pending.clone(),
        control_flow: &mut control_flow,
      },
      WindowId::from(0),
    );

    assert_eq!(
      *events.borrow(),
      vec!["Destroyed:main".to_string(), "ExitRequested".to_string()]
    );
  }

  // Fallback dedup: the last window removed after the gate already decided
  // the exit (exit_state set) dispatches Destroyed only, never a second
  // ExitRequested.
  #[test]
  fn system_destroy_after_gate_does_not_repeat_exit_requested() {
    let windows = store_with(&[(0, "main")]);
    let registry = registry_with(&[(0, true)]);
    let exit_state = Arc::new(ExitState::new(true));
    let pending_close = Arc::new(Mutex::new(HashSet::new()));
    let close_ability_pending = Arc::new(Mutex::new(HashMap::new()));
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut callback = recorded_callback(events.clone(), false);
    let mut control_flow = ControlFlow::Wait;

    on_window_close_ohos(
      OhosCloseCtx {
        callback: &mut callback,
        windows: windows.clone(),
        exit_state: exit_state.clone(),
        ohos_main_window_registry: registry.clone(),
        ohos_pending_close: pending_close.clone(),
        ohos_close_ability_pending: close_ability_pending.clone(),
        control_flow: &mut control_flow,
      },
      WindowId::from(0),
    );

    assert_eq!(*events.borrow(), vec!["Destroyed:main".to_string()]);
    assert!(!matches!(control_flow, ControlFlow::Exit));
  }

  // An accepted PrepareToTerminate probe latched exit_state tentatively
  // (`.0 && .1`), then its close handshake never settled (the loopback
  // CloseRequested was swallowed while a close-ability attempt was live, or
  // requestWindowClose returned false) and the system confirmed the last
  // window destroyed. The all-closed fallback must confirm the exit
  // (ControlFlow::Exit, `.1` cleared) without a second ExitRequested.
  #[test]
  fn all_closed_with_tentative_exit_confirms_without_second_exit_requested() {
    let windows = store_with(&[(0, "main")]);
    let registry = registry_with(&[(0, true)]);
    let exit_state = Arc::new(ExitState(AtomicBool::new(true), AtomicBool::new(true)));
    let pending_close = Arc::new(Mutex::new(HashSet::new()));
    let close_ability_pending = Arc::new(Mutex::new(HashMap::new()));
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut callback = recorded_callback(events.clone(), false);
    let mut control_flow = ControlFlow::Wait;

    on_window_close_ohos(
      OhosCloseCtx {
        callback: &mut callback,
        windows: windows.clone(),
        exit_state: exit_state.clone(),
        ohos_main_window_registry: registry.clone(),
        ohos_pending_close: pending_close.clone(),
        ohos_close_ability_pending: close_ability_pending.clone(),
        control_flow: &mut control_flow,
      },
      WindowId::from(0),
    );

    assert!(windows.0.borrow().is_empty());
    assert_eq!(*events.borrow(), vec!["Destroyed:main".to_string()]);
    assert!(exit_state.0.load(Ordering::SeqCst));
    assert!(!exit_state.1.load(Ordering::SeqCst));
    assert!(matches!(control_flow, ControlFlow::Exit));
  }
}

/// Design D1/D6 pure decision helpers: the last-window exit gate and the
/// all-closed predicate, extracted so the decision tables are exercisable by
/// host/device UTs (the full executor needs the N-API app env and cannot be
/// built in a test binary -- see `ohos_main_window_registry_tests`).
#[cfg(test)]
mod ohos_exit_gate_tests {
  use super::*;

  // Decision table (design D1): exit already in flight always merges into the
  // in-flight teardown (Message::Exit idempotent confluence), whatever the
  // (not-even-asked) veto answer would be.
  #[test]
  fn exit_gate_in_flight_always_proceeds_to_teardown() {
    assert_eq!(
      ohos_exit_gate_decision(true, false),
      OhosExitGateAction::ProceedTeardown
    );
    assert_eq!(
      ohos_exit_gate_decision(true, true),
      OhosExitGateAction::ProceedTeardown
    );
  }

  // First exit request vetoed: the close is cancelled and NO accounting is
  // touched (store/registry entries stay; the window stays fully usable --
  // the report's zombie state is exactly what this arm prevents).
  #[test]
  fn exit_gate_vetoed_cancels_without_teardown() {
    assert_eq!(
      ohos_exit_gate_decision(false, true),
      OhosExitGateAction::Cancel
    );
  }

  // First exit request passes: tear down and drive the #100 terminate chain.
  #[test]
  fn exit_gate_unprevented_tears_down_and_exits() {
    assert_eq!(
      ohos_exit_gate_decision(false, false),
      OhosExitGateAction::TeardownAndExit
    );
  }

  // Decision table (design D6): last confirmed removal empties the store and
  // no exit was requested yet -> request the exit.
  #[test]
  fn all_closed_empty_and_unrequested_sets_exit() {
    assert_eq!(
      ohos_all_closed_exit_predicate(true, false, false),
      OhosAllClosedAction::SetExit
    );
  }

  // Store empty with only the tentative PrepareToTerminate latch (the probe
  // already dispatched ExitRequested unvetoed, its close handshake never
  // settled): confirm the exit without a second ExitRequested.
  #[test]
  fn all_closed_empty_with_tentative_exit_confirms_exit() {
    assert_eq!(
      ohos_all_closed_exit_predicate(true, true, true),
      OhosAllClosedAction::ConfirmTentativeExit
    );
  }

  // Store empty but a teardown is already in flight (exit_state set by the
  // main-window gate / RequestExit / pre-close probe): no second exit request.
  #[test]
  fn all_closed_empty_but_exit_in_flight_is_noop() {
    assert_eq!(
      ohos_all_closed_exit_predicate(true, true, false),
      OhosAllClosedAction::Noop
    );
  }

  // Windows remain: never exit, whatever the exit state.
  #[test]
  fn all_closed_nonempty_is_noop_regardless_of_exit_state() {
    assert_eq!(
      ohos_all_closed_exit_predicate(false, false, false),
      OhosAllClosedAction::Noop
    );
    assert_eq!(
      ohos_all_closed_exit_predicate(false, true, false),
      OhosAllClosedAction::Noop
    );
    assert_eq!(
      ohos_all_closed_exit_predicate(false, true, true),
      OhosAllClosedAction::Noop
    );
  }
}
