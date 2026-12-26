// Host UIAbility for independent Tauri windows (openharmony-ability #145).
//
// Every window created with `create_os_window(independent: true)` is a
// separate UIAbility instance of this class. tao only requests that for the
// explicit UIAbility window kind (`create_ui_ability_window` and windows built
// with `ohos_window_kind(OHOSWindowKind::UIAbility)`); extra
// `WebviewWindowBuilder` windows default to `OHOSWindowKind::SubWindow` and
// stay sub-windows of the main ability. `NativeWindowAbility`
// owns the whole per-window lifecycle: it claims the pending window id passed
// in the Want, attaches the WindowStage, and tears the native window down when
// the stage closes. It runs no plugin lifecycle of its own — the process-wide
// initializer and the main `EntryAbility` session own that.
//
// Registration requirements (all three are needed or the request silently
// degrades to a sub-window of the main ability):
//   1. this ability is declared with `"launchType": "multiton"` in
//      module.json5 — every `startAbility` must create a fresh instance;
//   2. the main `EntryAbility` sets `independentWindowAbility` to this
//      ability's name (`WindowAbility`);
//   3. the build targets a desktop form (2in1/tablet) — mobile-form builds
//      reject additional UIAbility windows in tao.
import { NativeWindowAbility } from '@ylong-rs/ohrs-ability'

export default class WindowAbility extends NativeWindowAbility {}
