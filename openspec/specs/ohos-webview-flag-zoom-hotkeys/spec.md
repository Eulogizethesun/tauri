# ohos-webview-flag-zoom-hotkeys Specification

> **验证状态：真机验证已完成（2026-12-15，device 3QC0124C11000038，调试版 + 发布版）。** 代码见 `44e9bcc`（openharmony-ability）+ `9e3f8aa`（wry），引擎键盘组合缩放固定关闭见 openharmony-ability `bdb00e3c`（`.zoomControlAccess(false)`）。openspec change `ohos-webview-flag-zoom-hotkeys` 的 5 项设备验证 task 已全部完成（见 change 内 tasks.md §3）。change 归档后去掉本标注。

## Purpose
让 wry 的 `zoom_hotkeys_enabled` 开关在 OHOS 后端真正禁用缩放热键。OHOS 上键盘缩放组合键（Ctrl+= / Ctrl+- / Ctrl+0）涉及两路实现：
1. Tauri 注入的 `zoom-hotkey.js`（`crates/tauri/src/manager/webview.rs:567-586`，`cfg(all(desktop, not(target_os = "windows")))`）——尊重 `zoom_hotkeys_enabled`：`false` 时不注入 JS；`true` 时由它按绝对目标调用 `set_webview_zoom` 执行缩放（含 Ctrl+0 重置）。
2. ArkWeb 引擎自己的组合键缩放——历史上不受 flag 控制。2026-12-15 真机实测（见下）后已固定关闭：`plugins/webview/src/main/ets/WebviewPlugin.ets` 的 Web 构建处 `.zoomControlAccess(false)`，引擎不再执行键盘组合缩放。

契约 = flag 转发 + ArkUI onKeyPreIme 拦截，实现「`false` 真正禁用；`true` 时只由 polyfill 执行」。

本 spec 取代 `webview-desktop-features` spec 中 "R91 Hotkey zoom works on OHOS desktop" 的旧结论——该结论称「已实现」仅覆盖 JS 路径，未覆盖 flag=false 时热键仍生效的缺口。

> **2026-12-15 实测更正（device 3QC0124C11000038）**：上文对「第 2 路」的行为描述不准确。实测结论：
> - 引擎收到热键后只记 `HandleZoomEventWithInput` / `ContentsZoomChange` 日志，其缩放为**相对步进且延迟落地**——单独按键（无 JS 注入时连按 5 次）vvs 恒 1.0，不产生任何应用级缩放；
> - 有 JS 注入时引擎的延迟步进会在后续 scale change 之后叠加到 polyfill 已设定的绝对目标上：M27-08 8 轮复现 3 轮异常（其中一轮的日志序列为 `100->120 / 120->100 / 100->120`，末段无 `set-zoom` 桥调用；另一轮放大落到 144%）。
> - 因此「true 维持 ArkWeb 原生行为」不可用；正确做法是引擎键盘组合缩放**固定关闭**（`.zoomControlAccess(false)`，`WebviewPlugin.ets` Web 构建处；Ctrl+滚轮缩放由 tauri 的 polyfill 监听处理），缩放动作只来自 Tauri 的 `zoom-hotkey.js`（flag=true）或 onKeyPreIme 拦截（flag=false，零缩放）。`zoomAccess(true)` 保留手势与 `zoom()`/`zoomIn()`/`zoomOut()` 程序化缩放。
> - 由此 Ctrl+0 在 flag=true 时由 polyfill 处理（`zoomLevel = 1` → `set_webview_zoom(1.0)`），不再是「平台不适用」。

## ADDED Requirements

### Requirement: wry OHOS SHALL forward zoom_hotkeys_enabled flag to the ArkTS create payload
`InnerWebView::new_inner` SHALL 在解构 `WebViewAttributes` 时显式保留 `zoom_hotkeys_enabled` 字段（不再落入 `..` catch-all），并通过 `WebViewBuilder::zoom_hotkeys_enabled(bool)`（新增）转发给 `openharmony-ability`，最终写入 `WebviewCreatePayload.zoomHotkeys`（`plugins/webview/src/main/ets/WebviewPlugin.ets`）并经 `WindowManager.setWebviewFlags` 保存到 per-window 策略（`window_flags.ets`）供 ArkTS 读取。wry 路径的默认值 `false` 与 `WebViewAttributes::default()` 一致（ability 直调省略字段时 ETS 侧缺省为 true，见下方 optional 场景的定案注）。

#### Scenario: zoom_hotkeys_enabled(false) reaches ArkTS
- **WHEN** 开发者创建 OHOS webview 且 `zoom_hotkeys_enabled = false`
- **THEN** `WebviewCreatePayload.zoomHotkeys` SHALL 为 `false`
- **AND** Rust 端 SHALL 不再静默丢弃该字段

#### Scenario: zoom_hotkeys_enabled(true) reaches ArkTS
- **WHEN** 开发者调用 `.with_zoom_hotkeys(true)` 创建 OHOS webview
- **THEN** `WebviewCreatePayload.zoomHotkeys` SHALL 为 `true`

### Requirement: the ArkTS create payload SHALL carry the zoomHotkeys field
`WebviewCreatePayload`（`plugins/webview/src/main/ets/WebviewPlugin.ets`）SHALL 带 `zoomHotkeys?: boolean | null` 字段。该字段在 create 路径下经 `WindowManager.setWebviewFlags` 保存进 per-window 策略表，供 onKeyPreIme 拦截器读取。

#### Scenario: zoomHotkeys field optional
- **WHEN** 创建载荷未提供 `zoomHotkeys`
- **THEN** 拦截器 SHALL 视为 `true`（放行按键），与 `isZoomHotkeysEnabled` 的缺省 `?? true` 一致
- **AND** 放行按键 SHALL NOT 产生引擎缩放（引擎键盘组合缩放已在构建处固定关闭）；仅当宿主注入了自己的 polyfill 时才可能缩放

> **2026-12-15 定案**：原 SHALL（缺省视为 `false` 拦截）写于引擎键盘缩放仍开启的时期；引擎路径固定关闭后，缺省放行不再带来引擎缩放，且经 wry/tauri 的路径总是显式传值（`create_req.zoom_hotkeys = Some(bool)`），本场景只在直接调用 ability 时可达。故契约与 `?? true` 对齐，不改代码缺省。

> **foreign-tree / native-target mounts（2026-12-15 复核）**：`create-native`（外部树挂载，带 native targetId）没有可靠的目标窗口，因此不写入 per-window 标志，沿用 map-miss 缺省（放行按键）。引擎键盘组合缩放已固定关闭，这类 webview 不会因此缩放；wry/tauri 走普通 `create`（`nativeTarget === null`），标志总会写入。

### Requirement: onKeyPreIme SHALL block zoom combos when zoomHotkeys=false
ArkUI 容器（`MainPage.ets` 主窗口、`FloatPage.ets` 浮窗）的 `onKeyPreIme` 处理器 SHALL 在 `data.zoomHotkeys !== true` 且按下组合键属于 `ZOOM_HOTKEY_ACCELERATORS`（`ctrl+=`、`ctrl+-`、`ctrl+0`）时返回 `true` 消费事件，阻止其下发到 ArkWeb。当 `data.zoomHotkeys === true` 时 SHALL 不拦截，按键到达页面后由 Tauri 注入的 `zoom-hotkey.js` 执行缩放；ArkWeb 引擎键盘组合缩放 SHALL 固定关闭（`.zoomControlAccess(false)`，见上文 2026-12-15 更正与下方协调 Requirement 方案 C），因此不存在双重缩放。

#### Scenario: zoomHotkeys=false blocks Ctrl+=
- **WHEN** `data.zoomHotkeys === false` 且用户按下 Ctrl+=（放大）
- **THEN** `onKeyPreIme` SHALL 返回 `true`
- **AND** ArkWeb SHALL NOT 收到该按键事件
- **AND** webview 缩放级别 SHALL NOT 改变

#### Scenario: zoomHotkeys=false blocks Ctrl+-
- **WHEN** `data.zoomHotkeys === false` 且用户按下 Ctrl+-（缩小）
- **THEN** `onKeyPreIme` SHALL 返回 `true`
- **AND** webview 缩放级别 SHALL NOT 改变

#### Scenario: zoomHotkeys=false blocks Ctrl+0
- **WHEN** `data.zoomHotkeys === false` 且用户按下 Ctrl+0（重置）
- **THEN** `onKeyPreIme` SHALL 返回 `true`
- **AND** webview 缩放级别 SHALL NOT 重置

#### Scenario: zoomHotkeys=true preserves behavior（2026-12-15 更正）
- **WHEN** `data.zoomHotkeys === true` 且用户按下 Ctrl+=/-/0
- **THEN** `onKeyPreIme` SHALL 返回 `false`（不拦截）
- **AND** 按键 SHALL 到达页面，由 Tauri 注入的 `zoom-hotkey.js` 执行缩放（`set_webview_zoom`）
- **AND** ArkWeb 引擎组合键缩放 SHALL NOT 响应（`zoomControlAccess(false)` 固定关闭；见上文实测更正）

#### Scenario: non-zoom combos unaffected
- **WHEN** `data.zoomHotkeys === false` 且用户按下任意非 ZOOM_HOTKEY_ACCELERATORS 组合键（如 Ctrl+C、Ctrl+F）
- **THEN** `onKeyPreIme` SHALL 不因本规则拦截

### Requirement: ZOOM_HOTKEY_ACCELERATORS SHALL be defined alongside CLIPBOARD_ACCELERATORS
`accelerator_matcher.ets` SHALL 新增 `ZOOM_HOTKEY_ACCELERATORS: Set<string>` 常量，包含 `'ctrl+=`、`'ctrl+-'`、`'ctrl+0'`。该常量供 onKeyPreIme 拦截器读取。`AcceleratorMatcher.matches` SHALL 也跳过这些组合键的菜单加速器匹配（与剪贴板键同处理），避免菜单 Ctrl+= 抢占。

#### Scenario: zoom combos skipped by menu accelerator matching
- **WHEN** 菜单含 `Ctrl+=` 加速器且 `data.zoomHotkeys === true`，用户按下 Ctrl+=
- **THEN** `AcceleratorMatcher.matches` SHALL 返回 `false`（跳过）
- **AND** onKeyPreIme 拦截器 SHALL 不拦截（zoomHotkeys=true）
- **AND** `zoom-hotkey.js` SHALL 放大（引擎组合键缩放已关闭，见 2026-12-15 更正）

### Requirement: zoomHotkeys flag SHALL coordinate with Tauri JS injection
当 `zoom_hotkeys_enabled=true` 时，Tauri (`crates/tauri/src/manager/webview.rs`) 注入 `zoom-hotkey.js` 并注册 `set_webview_zoom` IPC。协调方案（2026-12-15 定为方案 C，A/B 均经真机实测否决）：
- 方案 A（原推荐，**否决**）：去掉 JS 注入、依赖 ArkWeb 原生缩放。实测无 JS 时引擎连按 5 次 vvs 恒 1.0（只记日志、延迟不落地），功能全失效。
- 方案 B（**否决**）：保留 JS、让 ArkWeb 原生 no-op。引擎路径无法在应用侧按 flag 关闭，且引擎延迟步进会叠加到 polyfill 的绝对目标上（M27-08 偶发 1.44/回弹）。
- 方案 C（**采用**）：在 `WebviewPlugin.ets` 的 Web 组件构建处固定 `.zoomControlAccess(false)`，关闭引擎键盘组合缩放（不影响手势与程序化缩放，`zoomAccess(true)` 保留），保留 tauri `zoom-hotkey.js` 注入。flag=true 时 polyfill 是唯一缩放执行者；flag=false 时 JS 不注入 + onKeyPreIme 拦截，彻底禁用缩放。

#### Scenario: no double zoom on OHOS desktop
- **WHEN** `zoom_hotkeys_enabled=true` 且 OHOS desktop 用户按下 Ctrl+=
- **THEN** webview SHALL 仅放大一档（20%，1.0 → 1.2，不翻倍、不落 1.44）
- **AND** ArkWeb 原生组合键缩放 SHALL NOT 触发（`zoomControlAccess(false)`）

### Requirement: Programmatic zoom SHALL NOT be affected
`InnerWebView::zoom(scale_factor)` 通过 `Webview::set_zoom` → `controller.zoom()` 程序化缩放 SHALL 不受 `zoomHotkeys` flag 影响。flag 仅控制键盘热键，不控制程序化 API。

#### Scenario: programmatic zoom works when flag false
- **WHEN** `zoom_hotkeys_enabled=false` 且 Rust 调用 `webview.zoom(1.5)`
- **THEN** webview SHALL 缩放到 1.5 倍
- **AND** SHALL NOT 被拦截

### Requirement: zoomHotkeys interception SHALL apply on every device form (no desktop gate)
键盘 Ctrl+=/-/0 缩放仅在外接键盘场景下有意义，但 onKeyPreIme 拦截不按 `__openharmony_ability_is_desktop__` 门控（2026-12-15 定案，撤销原 desktop-only 要求）：

- mobile 软键盘没有 Ctrl 组合键，拦截无实际影响；
- 外接键盘且 `zoomHotkeys=false` 时，拦截（页面收不到 keydown）与放行（页面收到 keydown 但不缩放，引擎组合已关闭）的结果一致，都是零缩放；
- 门控依赖 AppStorage 的初始化时序：若按键先于 `__openharmony_ability_is_desktop__` 写入，桌面端会被误判为 mobile 而漏拦截，风险高于收益。

#### Scenario: mobile with external keyboard consumes when flag false
- **WHEN** `OHOS_DEVICE_TYPE=mobile`、`data.zoomHotkeys === false` 且外接键盘按下 Ctrl+=
- **THEN** onKeyPreIme SHALL 拦截（与桌面一致）
- **AND** webview 缩放（引擎路径与宿主 polyfill 路径）SHALL NOT 改变

#### Scenario: desktop intercepts when flag false
- **WHEN** `OHOS_DEVICE_TYPE=desktop`、`data.zoomHotkeys === false` 且用户按下 Ctrl+=
- **THEN** onKeyPreIme SHALL 拦截
