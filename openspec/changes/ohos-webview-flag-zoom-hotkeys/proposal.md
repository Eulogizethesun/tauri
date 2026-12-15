## Why

wry 的 `with_zoom_hotkeys_enabled(bool)` / `with_hotkeys_zoom` 在 OHOS 后端被静默丢弃——`InnerWebView::new_inner` 解构时 `zoom_hotkeys_enabled` 落入 `..`，开发者设 `false` 无法禁用。ArkWeb 引擎响应 Ctrl+=/-/0，功能"默认能用"但"关不掉"，跨平台契约缺口。取代 `webview-desktop-features` R91 旧决策。

> **2026-12-15 真机更正**：上文"引擎负责缩放"的描述不准确。引擎键盘组合缩放为**相对步进且延迟落地**（hilog `HandleZoomEventWithInput`），与 Tauri 注入的 `zoom-hotkey.js` 绝对目标叠加会产生偶发 144%/回弹；单独依赖引擎（无 JS 注入）则连按 5 次不缩放。最终方案为引擎键盘/滚轮组合缩放固定关闭（`.zoomControlAccess(false)`），缩放执行者只有 `zoom-hotkey.js`（flag=true）或 onKeyPreIme 拦截（flag=false）。详见 `specs/ohos-webview-flag-zoom-hotkeys/spec.md` 同日更正块。

## What Changes

- **wry**：`new_inner` 解构 `zoom_hotkeys_enabled`，调用 `WebViewBuilder::zoom_hotkeys_enabled(...)`
- **openharmony-ability (Rust)**：`WebViewBuilder` 加 `zoom_hotkeys_enabled` 字段 + setter；`WebViewInitData` 加字段；`build()` 透传
- **openharmony-ability (ArkTS)**：`WebviewInitData` 加 `zoomHotkeysEnabled`；`accelerator_matcher.ets` 加 `matchesZoomShortcut` + per-window flag 存储；`ArkHelper.createWebview` 注册；`MainPage`/`FloatPage` `onKeyPreIme` 在 flag=false 且匹配 zoom 组合键时消费事件

## Capabilities

### Modified Capabilities
- `ohos-webview-flag-zoom-hotkeys`: wry zoom hotkeys flag 在 OHOS 生效。取代 `webview-desktop-features` R91。

## Impact

- 跨平台契约对齐：flag=false 禁用缩放热键
- 默认行为不变（flag=true 时 Ctrl+=/-/0 缩放仍可用；执行者为 `zoom-hotkey.js`，与上游其他桌面平台一致——2026-12-15 更正：引擎键盘组合缩放固定关闭）
- 程序化 `controller.zoom()` 不受影响
- 方案对比（2026-12-15 真机定案，详见 spec 更正块）：A 短路 JS 注入、依赖引擎否决（引擎延迟步进不落地，功能全失效）；B 保留 JS、引擎 no-op 不可行（引擎路径无法按 flag 关闭）；C（采用）引擎键盘/滚轮组合缩放固定 `.zoomControlAccess(false)` + 保留 JS 注入
