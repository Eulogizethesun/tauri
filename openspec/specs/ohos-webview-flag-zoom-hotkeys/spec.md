# ohos-webview-flag-zoom-hotkeys Specification

> **验证状态：真机验证已完成（2026-12-15，device 3QC0124C11000038，仅调试版、仅主窗口；发布版未构建、未验证，Float 子窗口未验证）。** 被验证的实现已全部提交：wry `2b18016`（`create_req.zoom_hotkeys = Some(...)` 转发）+ openharmony-ability `ed9662aa`（`native_ability/src/main/ets/helper/webview_key_policy.ets`、`key_synthesis.ets`，以及 `MainPage.ets`/`FloatPage.ets` 的接入；`FloatPage` 只接入策略复位，无 DOM 合成路径）+ `9d3347cd`（`plugins/menu/src/main/ets/MenuPlugin.ets` 的菜单放行分支）+ `0b922787`（引擎组合缩放钉死改为 API 22+ 构建分支）。2026-12-16 检视复核：`zoomControlAccess` 为 @since 22，API 15–21 上引擎组合缩放无法在应用侧关闭，见下文 Known Limitations 第 5 条。openspec change `ohos-webview-flag-zoom-hotkeys` 的 7 项设备验证 task 已全部完成（见 change 内 tasks.md §3）；2026-12-15 新增的「菜单放行分支」对应 task 3.6，已在真机验证通过（同窗口菜单挂 `Ctrl+=` 加速器时按键放行给页面由 polyfill 缩放、加速器不触发；对照 `Ctrl+O` 加速器正常触发）。task 3.7（失焦丢 key-up 回归 A/B）：旧包（其 `resetKeySynthesisState()` 含 `dispatchedKeys.clear()`）复现「按住键跨失焦后无 keyup」、新包（去掉该 clear）同序列转正，见 tasks.md §3.7。注意：「菜单放行分支」与下文已否决的协调「方案 B」不是同一事物。change 归档后去掉本标注。

## Purpose
让 wry 的 `zoom_hotkeys_enabled` 开关在 OHOS 后端真正禁用缩放热键。OHOS 上键盘缩放组合键（Ctrl+= / Ctrl+- / Ctrl+0）涉及两路实现：
1. Tauri 注入的 `zoom-hotkey.js`（`crates/tauri/src/manager/webview.rs:567-586`，`cfg(all(desktop, not(target_os = "windows")))`）——尊重 `zoom_hotkeys_enabled`：`false` 时不注入 JS；`true` 时由它按绝对目标调用 `set_webview_zoom` 执行缩放（含 Ctrl+0 重置）。
2. ArkWeb 引擎自己的组合键缩放——历史上不受 flag 控制。2026-12-15 真机实测（见下）后已固定关闭：`plugins/webview/src/main/ets/WebviewPlugin.ets` 的 Web 构建处 `.zoomControlAccess(false)`，引擎不再执行键盘组合缩放（`zoomControlAccess` 为 API 22+；兼容 SDK 更低时构建有兼容性告警，且引擎路径是否已关闭未验证）。

契约 = flag 转发 + ArkUI onKeyPreIme 拦截，实现「`false` 真正禁用；`true` 时只由 polyfill 执行」。

本 spec 取代 `webview-desktop-features` spec 中 "R91 Hotkey zoom works on OHOS desktop" 的旧结论——该结论称「已实现」仅覆盖 JS 路径，未覆盖 flag=false 时热键仍生效的缺口。

> **2026-12-15 实测更正（device 3QC0124C11000038）**：上文对「第 2 路」的行为描述不准确。实测结论：
> - 引擎收到热键后只记 `HandleZoomEventWithInput` / `ContentsZoomChange` 日志，其缩放为**相对步进且延迟落地**——单独按键（无 JS 注入时连按 5 次）vvs 恒 1.0，不产生任何应用级缩放；
> - 有 JS 注入时引擎的延迟步进会在后续 scale change 之后叠加到 polyfill 已设定的绝对目标上：M27-08 8 轮复现 3 轮异常（其中一轮的日志序列为 `100->120 / 120->100 / 100->120`，末段无 `set-zoom` 桥调用；另一轮放大落到 144%）。
> - 因此「true 维持 ArkWeb 原生行为」不可用；正确做法是引擎键盘组合缩放**在 API 22+ 固定关闭**（`.zoomControlAccess(false)`，`WebviewPlugin.ets` Web 构建处；API 15–21 无此属性，见 Known Limitations 第 5 条；Ctrl+滚轮缩放由 tauri 的 polyfill 监听处理），缩放动作只来自 Tauri 的 `zoom-hotkey.js`（flag=true）或 onKeyPreIme 拦截（flag=false，零缩放）。`zoomAccess(true)` 保留手势与 `zoom()`/`zoomIn()`/`zoomOut()` 程序化缩放。
> - 由此 Ctrl+0 在 flag=true 时由 polyfill 处理（`zoomLevel = 1` → `set_webview_zoom(1.0)`），不再是「平台不适用」。

## ADDED Requirements

### Requirement: wry OHOS SHALL forward zoom_hotkeys_enabled flag to the ArkTS create payload
`InnerWebView::new_inner` SHALL 在解构 `WebViewAttributes` 时显式保留 `zoom_hotkeys_enabled` 字段（不再落入 `..` catch-all），并以字段赋值 `create_req.zoom_hotkeys = Some(zoom_hotkeys_enabled)`（`wry/src/ohos/mod.rs`）交给 `openharmony-ability`，最终写入 `WebviewCreatePayload.zoomHotkeys`（`plugins/webview/src/main/ets/WebviewPlugin.ets`）并经 `WindowManager.setWebviewFlags` 保存到 per-window 策略（`window_flags.ets`）供 ArkTS 读取。wry 侧该字段的公开构建入口是 `WebViewBuilder::with_hotkeys_zoom`（`wry/src/lib.rs`），它只把值写进 `WebViewAttributes`，OHOS 平台实现无平台专属构建方法，转发走 `WebviewCreateRequest.zoom_hotkeys`；tauri 开发者侧的入口是 `WebviewWindowBuilder::zoom_hotkeys_enabled`。wry 路径的默认值 `false` 与 `WebViewAttributes::default()` 一致（ability 直调省略字段时 ETS 侧缺省为 true，见下方 optional 场景的定案注）。

#### Scenario: zoom_hotkeys_enabled(false) reaches ArkTS
- **WHEN** 开发者创建 OHOS webview 且 `zoom_hotkeys_enabled = false`
- **THEN** `WebviewCreatePayload.zoomHotkeys` SHALL 为 `false`
- **AND** Rust 端 SHALL 不再静默丢弃该字段

#### Scenario: zoom_hotkeys_enabled(true) reaches ArkTS
- **WHEN** 开发者调用 `.zoom_hotkeys_enabled(true)`（tauri `WebviewWindowBuilder`；wry 对等入口为 `with_hotkeys_zoom(true)`）创建 OHOS webview
- **THEN** `WebviewCreatePayload.zoomHotkeys` SHALL 为 `true`

### Requirement: the ArkTS create payload SHALL carry the zoomHotkeys field
`WebviewCreatePayload`（`plugins/webview/src/main/ets/WebviewPlugin.ets`）SHALL 带 `zoomHotkeys?: boolean | null` 字段。该字段在 create 路径下经 `WindowManager.setWebviewFlags` 保存进 per-window 策略表，供 onKeyPreIme 拦截器读取。

#### Scenario: zoomHotkeys field optional
- **WHEN** 创建载荷未提供 `zoomHotkeys`
- **THEN** 拦截器 SHALL 视为 `true`（放行按键），与 `isZoomHotkeysEnabled` 的缺省 `?? true` 一致
- **AND** 放行按键 SHALL NOT 产生引擎缩放（引擎键盘组合缩放已在 API 22+ 构建处固定关闭；更低兼容 SDK 上引擎路径保持开启，见 Known Limitations 第 5 条）；仅当宿主注入了自己的 polyfill 时才可能缩放（OHOS desktop：tauri 仅在 `cfg(all(desktop, not(target_os = "windows")))` 下注入，且 `set_webview_zoom` 命令仅 `#[cfg(desktop)]` 注册；OHOS mobile 上即使宿主自行注入也调不到该命令，放行按键零缩放）

> **2026-12-15 定案**：原 SHALL（缺省视为 `false` 拦截）写于引擎键盘缩放仍开启的时期；引擎路径在 API 22+ 固定关闭后（旧 API 上仍开启），缺省放行不再带来引擎缩放，且经 wry/tauri 的路径总是显式传值（`create_req.zoom_hotkeys = Some(bool)`），本场景只在直接调用 ability 时可达。故契约与 `?? true` 对齐，不改代码缺省。

> **foreign-tree / native-target mounts（2026-12-15 复核）**：`create-native`（外部树挂载，带 native targetId）没有可靠的目标窗口，因此不写入 per-window 标志，沿用 map-miss 缺省（放行按键）。引擎键盘组合缩放已在 API 22+ 固定关闭，这类 webview 在 22+ 设备上不会因此缩放（更低 API 上引擎路径仍开启，见 Known Limitations 第 5 条）；wry/tauri 走普通 `create`（`nativeTarget === null`），标志总会写入。

### Requirement: onKeyPreIme SHALL block zoom combos when zoomHotkeys=false
ArkUI 容器（`MainPage.ets` 主窗口、`FloatPage.ets` 浮窗，经 `WebviewKeyPolicy.shouldBlock`）与菜单桥（`MenuPlugin.ets`，经 `AcceleratorMatcher.matchesZoomShortcut`）的 `onKeyPreIme` 处理器 SHALL 在 `isZoomHotkeysEnabled(windowId) === false` 且按下组合键属于缩放键集合（`native_ability/src/main/ets/helper/webview_key_policy.ets` 的 `ZOOM_KEYS`：`+`/`=`/`equals`/`0`/`-`/`minus`）时返回 `true` 消费事件，阻止其下发到 ArkWeb。当 `data.zoomHotkeys === true` 时 SHALL 不拦截，按键到达页面后由 Tauri 注入的 `zoom-hotkey.js` 执行缩放（OHOS desktop；移动端 tauri 不注入 polyfill 且 `set_webview_zoom` 为 desktop 注册命令，按键放行但零缩放）；ArkWeb 引擎键盘组合缩放 SHALL 在 API 22+ 固定关闭（`.zoomControlAccess(false)`，见上文 2026-12-15 更正与下方协调 Requirement 方案 C）；API 15–21 上该属性不存在，引擎组合缩放保持开启，polyfill 与引擎延迟步进存在叠加风险（见 Known Limitations 第 5 条；真机 API 26 不受影响）。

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
- **AND** 按键 SHALL 到达页面，由 Tauri 注入的 `zoom-hotkey.js` 执行缩放（`set_webview_zoom`；OHOS desktop，移动端无注入、零缩放）
- **AND** ArkWeb 引擎组合键缩放 SHALL NOT 响应（API 22+；`zoomControlAccess(false)` 固定关闭；见上文实测更正与 Known Limitations 第 5 条）

#### Scenario: non-zoom combos unaffected
- **WHEN** `data.zoomHotkeys === false` 且用户按下任意非缩放键集合（`ZOOM_KEYS`）组合键（如 Ctrl+C、Ctrl+F）
- **THEN** `onKeyPreIme` SHALL 不因本规则拦截

### Requirement: zoom combos SHALL be resolved before menu accelerator matching
`accelerator_matcher.ets` SHALL 提供 `matchesZoomShortcut(event)`（`Ctrl` + `+`/`=`/`equals`/`0`/`-`/`minus`，含 `KEYCODE_*` 形式）；页面级拦截的键集合由 `webview_key_policy.ets` 的 `ZOOM_KEYS` 提供。本处理仅适用于注册了 WebView 键盘策略的窗口（`hasWebviewKeyboardPolicy`：窗口至少设置过 clipboard 或 zoomHotkeys 之一）；没有策略的原生窗口不进入该分支。`MenuPlugin.ets` 的 `onKeyPreIme` SHALL 在 `matchesZoomShortcut` 命中时**先于** `AcceleratorMatcher.matches` 处理（2026-12-15 起，菜单放行分支）：
- `isZoomHotkeysEnabled(windowId) === false` → 返回 `true`（消费，零缩放）；
- 否则 → 返回 `false`（放行，且不再进入菜单匹配），与 `matchesNativeClipboardShortcut` 的放行分支同处理。

菜单中显式注册的同组合键加速器 SHALL NOT 抢占该键。

#### Scenario: zoom combos not stolen by menu accelerators
- **WHEN** 菜单含 `Ctrl+=` 加速器且 `data.zoomHotkeys === true`，用户按下 Ctrl+=
- **THEN** `onKeyPreIme` SHALL 返回 `false`（不拦截、也不触发菜单项）
- **AND** 按键 SHALL 到达页面，由 `zoom-hotkey.js` 放大（OHOS desktop；移动端无注入，零缩放；引擎组合键缩放在 API 22+ 已关闭，见 2026-12-15 更正）

### Requirement: zoomHotkeys flag SHALL coordinate with Tauri JS injection
当 `zoom_hotkeys_enabled=true` 时，Tauri (`crates/tauri/src/manager/webview.rs`) 在 OHOS desktop 上注入 `zoom-hotkey.js` 并注册 `set_webview_zoom` IPC（注入受 `cfg(all(desktop, not(target_os = "windows")))` 门控，命令注册为 `#[cfg(desktop)]`；OHOS mobile 上两者都不存在，宿主自行注入也调不到该命令）。协调方案（2026-12-15 定为方案 C，A/B 均经真机实测否决；本节 A/B/C 指引擎与 polyfill 的协调方案，与上文「菜单放行分支」无关）：
- 方案 A（原推荐，**否决**）：去掉 JS 注入、依赖 ArkWeb 原生缩放。实测无 JS 时引擎连按 5 次 vvs 恒 1.0（只记日志、延迟不落地），功能全失效。
- 方案 B（**否决**）：保留 JS、让 ArkWeb 原生 no-op。引擎路径无法在应用侧按 flag 关闭，且引擎延迟步进会叠加到 polyfill 的绝对目标上（M27-08 偶发 1.44/回弹）。
- 方案 C（**采用**）：在 `WebviewPlugin.ets` 的 Web 组件构建处（API 22+ 分支）固定 `.zoomControlAccess(false)`，关闭引擎键盘组合缩放（不影响手势与程序化缩放，`zoomAccess(true)` 保留；API 15–21 无此属性，无法在应用侧关闭，见 Known Limitations 第 5 条），保留 tauri `zoom-hotkey.js` 注入。flag=true 时 polyfill 是唯一缩放执行者（API 22+ 的 OHOS desktop；移动端无 polyfill，零缩放）；flag=false 时 JS 不注入 + onKeyPreIme 拦截，彻底禁用缩放。

#### Scenario: no double zoom on OHOS desktop
- **WHEN** `zoom_hotkeys_enabled=true` 且 OHOS desktop 用户按下 Ctrl+=
- **THEN** webview SHALL 仅放大一档（20%，1.0 → 1.2，不翻倍、不落 1.44）
- **AND** ArkWeb 原生组合键缩放 SHALL NOT 触发（API 22+；`zoomControlAccess(false)`）

### Requirement: Programmatic zoom SHALL NOT be affected
`InnerWebView::zoom(scale_factor)` 通过 `Webview::set_zoom` → `controller.zoom()` 程序化缩放 SHALL 不受 `zoomHotkeys` flag 影响。flag 仅控制键盘热键，不控制程序化 API。

#### Scenario: programmatic zoom works when flag false
- **WHEN** `zoom_hotkeys_enabled=false` 且 Rust 调用 `webview.zoom(1.5)`
- **THEN** webview SHALL 缩放到 1.5 倍
- **AND** SHALL NOT 被拦截

### Requirement: zoomHotkeys interception SHALL apply on every device form (no desktop gate)
键盘 Ctrl+=/-/0 缩放仅在外接键盘场景下有意义，但 onKeyPreIme 拦截不按 `__openharmony_ability_is_desktop__` 门控（2026-12-15 定案，撤销原 desktop-only 要求）：

- mobile 软键盘没有 Ctrl 组合键，拦截无实际影响；
- 外接键盘且 `zoomHotkeys=false` 时，拦截（页面收不到 keydown）与放行（页面收到 keydown 但不缩放，引擎组合在 API 22+ 已关闭）的结果一致，都是零缩放；
- 门控依赖 AppStorage 的初始化时序：若按键先于 `__openharmony_ability_is_desktop__` 写入，桌面端会被误判为 mobile 而漏拦截，风险高于收益。

#### Scenario: mobile with external keyboard consumes when flag false
- **WHEN** `OHOS_DEVICE_TYPE=mobile`、`data.zoomHotkeys === false` 且外接键盘按下 Ctrl+=
- **THEN** onKeyPreIme SHALL 拦截（与桌面一致）
- **AND** webview 缩放（引擎路径与宿主 polyfill 路径）SHALL NOT 改变

#### Scenario: desktop intercepts when flag false
- **WHEN** `OHOS_DEVICE_TYPE=desktop`、`data.zoomHotkeys === false` 且用户按下 Ctrl+=
- **THEN** onKeyPreIme SHALL 拦截

### Requirement: held-key state SHALL be reset when the hosting window goes inactive
主窗口（`MainPage.ets`）SHALL 在 `windowEvent` 收到 `WINDOW_INACTIVE` 时调用 `WebviewKeyPolicy.resetModifiers()`（清零 `ctrlDown`）与 `resetKeySynthesisState()`（清空 `pressedKeys`、把 `modState` 的四个修饰标志清零）；浮窗（`FloatPage.ets`）SHALL 调用 `WebviewKeyPolicy.resetModifiers()`。

`resetKeySynthesisState()` 只由主窗口调用：合成器状态是模块级单例，且只有主窗口的 `onKeyPreIme` 喂入（`this.windowId === MAIN_WINDOW_ID` 门控，Rust key 转发与 `synthesizeDomKeyEvent` 同此门控）。该门控同时是防御性的：当前二级 UIAbility 窗口渲染 `FloatPage`（`WindowManager.initializeSubWindow`），不存在第二个 `MainPage` 实例。`FloatPage` 无 DOM 合成路径，只复位自己的策略修饰键。

原因：焦点切换时按住的修饰键，其 key-up 会被系统投递给新获得焦点的窗口，本窗口收不到 Up；自跟踪的 `ctrlDown`/`modState` 因此永久保持 true。表现为 flag=false 时普通 `=`/`-`/`0` 被 `shouldBlock` 吞掉（页面收不到 keydown），或 flag=true 时合成事件带 `ctrlKey/shiftKey: true`，polyfill 把普通 `=` 当作 Ctrl+= 缩放。`pressedKeys` 同时须清空，否则失焦后第一次按键会被误报为 auto-repeat（`repeat: true`）。

`dispatchedKeys` SHALL NOT 在失焦时清空：跨失焦期间按住的键，其 keydown 已经投递给页面；若窗口重新获得焦点后该键在本窗口内抬起，keyup SHALL 仍与之前的 keydown 配对派发。保留条目无副作用——它只在该键的下一次 Up 时被消费。

#### Scenario: plain zoom key works after focus round-trip (flag=false)
- **WHEN** `data.zoomHotkeys === false`，用户按住 Ctrl 期间焦点切到其他窗口，随后在其他窗口松开 Ctrl（本窗口收不到该 Up），焦点切回后单独按 `=`
- **THEN** `onKeyPreIme` SHALL NOT 因缩放规则拦截该 `=`
- **AND** 合成的 keydown（若该窗口有合成路径）SHALL 携带 `ctrlKey: false`

#### Scenario: synthetic modifier state reflects release after refocus (flag=true)
- **WHEN** `data.zoomHotkeys === true`，用户按住 Shift 期间焦点切走，焦点切回后单独按 `j`
- **THEN** 合成 keydown SHALL 携带 `shiftKey: false`，`key` SHALL 为小写 `j`
- **AND** `zoom-hotkey.js` SHALL NOT 因该按键缩放

#### Scenario: first key after refocus is not a repeat
- **WHEN** 窗口失焦后再获得焦点，用户按下任意键
- **THEN** 合成 keydown SHALL 携带 `repeat: false`

#### Scenario: keyup still pairs after refocus
- **WHEN** 用户在按住某键期间焦点切走，焦点切回后该键在本窗口内抬起
- **THEN** SHALL 派发与该 keydown 配对的合成 keyup（`dispatchedKeys` 未在失焦时清空）

#### Scenario: Float window policy state resets too
- **WHEN** `FloatPage` 所在窗口失焦
- **THEN** `ctrlDown` SHALL 被清零
- **AND** 焦点回到该窗口后，flag=false 时普通 `=`/`-`/`0` SHALL NOT 被吞掉

## Known Limitations
1. **修饰键跨焦点持续按住时，回到窗口后的第一次组合键可能不生效（flag=true 窗口）**：焦点回到窗口时 `modState` 已被复位，而物理 Ctrl 仍按住；此后第一次合成 keydown 携带 `ctrlKey: false`，polyfill 不缩放（该次按键会作为普通 `=` 到达页面）。Shift 同理：若物理 Shift 一直按住，回窗后第一个字母合成的是小写（`shiftKey: false`）。松开并重新按下修饰键后恢复正常。flag=false 的拦截不受影响（策略查询物理修饰键状态，并以 `ctrlDown` 兜底，两者都能反映释放）。
2. **Float 子窗口没有 DOM 合成路径**：`synthesizeDomKeyEvent` 只在 `MainPage.onKeyPreIme` 的 fall-through 分支调用，`FloatPage.onKeyPreIme` 不调用，`KEY_SYNTHESIS_SHIM` 也只注入主窗口。因此 Float 窗口内 flag=true 时 polyfill 收不到合成 keydown，Ctrl+= 不缩放（API 22+ 引擎键盘组合缩放已关闭；更低 API 见第 5 条）；flag=false 的拦截在 Float 窗口仍生效（`shouldBlock` 已接入）。本结论来自代码路径分析；Float 窗口 flag=true 的缩放与失焦复位尚未单独真机验证。
3. **页面视图的修饰键状态在「键在别的窗口抬起」时保持旧值**：按住 Ctrl/Shift 期间焦点切走、在别的窗口松开后，页面只见过 keydown、从未收到该键的 keyup（合成器也只在键于本窗口抬起时才派发 keyup）。Tauri 合成事件自带正确的修饰键位，polyfill 不受影响；但页面自身若直接读原生事件的 `ctrlKey/shiftKey`，会在下一次按键前看到过期的按下态。
4. **Rust 侧按键重复判定未随失焦复位**：tao OHOS 的按键按下表（`PRESSED_KEYS`）不感知 `WINDOW_INACTIVE`，跨失焦按住的键在回窗后再次按下时，Rust `keydown` 事件上的 repeat 位可能与本窗口 DOM 合成流的 `repeat:false` 不一致。仅代码路径分析，未真机构造该用例。
5. **API 15–21 上引擎键盘组合缩放无法关闭**：关闭所用的 `zoomControlAccess` 为 @since 22，`WebviewPlugin.ets` 只在 API 22+ 构建分支调用 `.zoomControlAccess(false)`；15–21 上 flag=true 时 `zoom-hotkey.js` 的绝对目标仍可能与引擎相对延迟步进叠加（M27-08 式回弹/多放一档），flag=false 时按键被 onKeyPreIme 拦截、不触发引擎缩放。当前真机为 API 26，不受影响。
