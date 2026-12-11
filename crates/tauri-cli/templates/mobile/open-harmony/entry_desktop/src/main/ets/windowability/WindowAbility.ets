// Host UIAbility for independent Tauri windows (openharmony-ability #145).
//
// Every window created with `create_os_window(independent: true)` (tao routes
// both `create_ui_ability_window` and extra `WebviewWindowBuilder` windows
// here) is a separate UIAbility instance of this class. `NativeWindowAbility`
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
import { NativeWindowAbility } from '@ohos-rs/ability'

export default class WindowAbility extends NativeWindowAbility {}
