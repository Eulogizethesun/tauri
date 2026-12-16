## Why

wry 的 `with_hotkeys_zoom(bool)` / `WebViewAttributes.zoom_hotkeys_enabled` 在 OHOS 后端被静默丢弃——`InnerWebView::new_inner` 解构时 `zoom_hotkeys_enabled` 落入 `..`，开发者设 `false` 无法禁用。ArkWeb 引擎响应 Ctrl+=/-/0，功能"默认能用"但"关不掉"，跨平台契约缺口。取代 `webview-desktop-features` R91 旧决策。

> **2026-12-15 真机更正**：上文"引擎负责缩放"的描述不准确。引擎键盘组合缩放为**相对步进且延迟落地**（hilog `HandleZoomEventWithInput`），与 Tauri 注入的 `zoom-hotkey.js` 绝对目标叠加会产生偶发 144%/回弹；单独依赖引擎（无 JS 注入）则连按 5 次不缩放。最终方案为引擎键盘组合缩放在 API 22+ 固定关闭（`.zoomControlAccess(false)`；API 15–21 无此属性、保持开启，见 spec Known Limitations 第 5 条），缩放执行者只有 `zoom-hotkey.js`（flag=true）或 onKeyPreIme 拦截（flag=false）。详见 `specs/ohos-webview-flag-zoom-hotkeys/spec.md` 同日更正块。

> **2026-12-15 结构名校正**：下文 `What Changes` 中的结构名已按最终实现更新，原设计名保留在括注中。

## What Changes

- **wry**：`new_inner` 解构 `zoom_hotkeys_enabled`（约 1374 行），以字段赋值 `create_req.zoom_hotkeys = Some(zoom_hotkeys_enabled)`（约 1902 行）转发；wry 侧构建入口 `WebViewBuilder::with_hotkeys_zoom`（`src/lib.rs`）只写入 `WebViewAttributes`，OHOS 平台实现无平台专属构建方法
- **openharmony-ability (Rust)**：`WebviewCreateRequest`（`crates/plugin-webview/src/lib.rs`）加 `zoom_hotkeys: Option<bool>`（原设计类型名 `WebViewInitData`）；`WebViewAttributes.zoom_hotkeys_enabled` 字段 + `with_hotkeys_zoom(...)` setter（wry）转发
- **openharmony-ability (ArkTS)**：`WebviewCreatePayload` 加 `zoomHotkeys?: boolean | null`（原设计名 `WebviewInitData.zoomHotkeysEnabled`）；`accelerator_matcher.ets` 加 `matchesZoomShortcut`，per-window flag 存储在 `helper/window_flags.ets`；`WindowManager.setWebviewFlags` 注册；`MainPage`/`FloatPage` 经 `WebviewKeyPolicy.shouldBlock` 在 flag=false 且匹配 zoom 组合键时消费事件；`MenuPlugin` 在 `matchesZoomShortcut` 命中时先于菜单加速器匹配处理（flag=true 放行、flag=false 消费，2026-12-15 菜单放行分支；与下方协调「方案 B」不是同一事物），菜单同组合键加速器不抢占；`MainPage` 在窗口失活（`WINDOW_INACTIVE`）时复位自跟踪的修饰键与合成器状态（`resetModifiers`/`resetKeySynthesisState`，后者仅主窗口调用——合成器状态模块级且只由主窗口喂入），`FloatPage` 只复位修饰键（无 DOM 合成路径），2026-12-15 失焦丢 key-up 修复

## Capabilities

### Modified Capabilities
- `ohos-webview-flag-zoom-hotkeys`: wry zoom hotkeys flag 在 OHOS 生效。取代 `webview-desktop-features` R91。

## Impact

- 跨平台契约对齐：flag=false 禁用缩放热键
- 跨平台默认语义对齐：flag 默认 false 即禁用缩放热键。注意 OHOS 本机的默认路径行为随之改变：旧版默认路径还能依靠引擎键盘组合缩放，现在默认零缩放（flag=true 才由 `zoom-hotkey.js` 执行；OHOS desktop 有注入，移动端无注入、零缩放）
- 程序化 `controller.zoom()` 不受影响
- 协调方案对比（2026-12-15 真机定案，详见 spec 更正块；本节 A/B/C 指引擎与 polyfill 的协调方案，与上文「菜单放行分支」无关）：方案 A 短路 JS 注入、依赖引擎，否决（引擎延迟步进不落地，功能全失效）；方案 B 保留 JS、引擎 no-op，否决（引擎路径无法在应用侧按 flag 关闭）；方案 C（采用）引擎键盘组合缩放固定 `.zoomControlAccess(false)` + 保留 JS 注入
