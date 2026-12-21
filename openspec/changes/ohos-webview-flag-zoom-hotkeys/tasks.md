# ohos-webview-flag-zoom-hotkeys Tasks

> 2026-12-15：以下为当时的验证实现（ability #63 之前的 `helper/webview_key_policy.ets` / `helper/key_synthesis.ets` 版本，commit `ed9662aa` 等）。这些文件在 openharmony-ability#63 重构中移入 `plugins/webview/src/main/ets/`：`WebviewBuilder.ets:870`（API 22+ 分支 `.zoomControlAccess(false)`）、`WebviewWindowBinding.ets`（`WebviewShortcutPolicy`/`resolveShortcutPolicy`/`matchesZoomKey`/priority-50 拦截器/`onWindowEvent`）、`WebviewKeySynthesis.ets`（`KeySynthesisSession`）、`WebviewContracts.ets:140-163`（`WebviewCreatePayload`）、`plugins/menu/src/main/ets/MenuPlugin.ets:123-129`（`editTarget.isZoomAllowed?.()`）。2.x 条目保留历史实现名并逐条注明现行位置。

## 1. Rust flag 转发
- [x] 1.1 `WebViewAttributes` 加 `pub zoom_hotkeys_enabled: bool`（默认 false）
- [x] 1.2 新增 `pub fn with_hotkeys_zoom(self, zoom: bool)` setter
- [x] 1.3 `WebviewCreateRequest`（`crates/plugin-webview/src/contracts.rs:140,178`）加 `pub zoom_hotkeys: Option<bool>`（原设计类型名 `WebViewInitData`；`ability/type.ets` 的同名接口仍保留 `zoomHotkeysEnabled` 字段，create 路径使用 `WebviewCreateRequest`）
- [x] 1.4 tauri-runtime-wry 创建 webview 时透传 `.with_hotkeys_zoom(webview_attributes.zoom_hotkeys_enabled)`（`crates/tauri-runtime-wry/src/lib.rs` 的 webview create 路径）到 `WebViewAttributes`
- [x] 1.5 `wry/src/ohos/mod.rs` `new_inner` 解构 `zoom_hotkeys_enabled`（1849 行），并以字段赋值 `create_req.zoom_hotkeys = Some(zoom_hotkeys_enabled)`（2400 行）转发；wry 侧该字段的构建入口 `WebViewBuilder::with_hotkeys_zoom`（`src/lib.rs`）只写入 `WebViewAttributes`，OHOS 平台实现无平台专属构建方法

## 2. ETS onKeyPreIme 拦截
- [x] 2.1 `WebviewCreatePayload` 加 `zoomHotkeys?: boolean | null`（验证时在 `plugins/webview/src/main/ets/WebviewPlugin.ets`；#63 现行位置 `WebviewContracts.ets:140-163`）
- [x] 2.2 per-window flag 存储（验证时：`helper/window_flags.ets` 的 `setZoomHotkeysEnabled`/`isZoomHotkeysEnabled`/`clearZoomHotkeysEnabled`；#63 现行位置：`WebviewWindowBinding.ets` 的 `entryPolicies: Map<WebviewController, WebviewShortcutPolicy>` + `resolveShortcutPolicy`，按 controller 条目存储，缺省 `?? true`）
- [x] 2.3 `plugins/menu/src/main/ets/accelerator_matcher.ets` 加 `matchesZoomShortcut(event)`（Ctrl + `+`/`=`/`equals`/`0`/`-`/`minus`）
- [x] 2.4 onKeyPreIme 拦截分支（验证时：`WindowManager.setWebviewFlags` + `WebviewKeyPolicy.shouldBlock`；#63 现行位置：`WebviewWindowBinding.ets` 的 priority-50 `registerWindowKeyPreImeInterceptor` 回调，`matchesZoomKey` 匹配 `CTRL_ZOOM_CHARS`/`CTRL_ZOOM_KEYCODES`）
- [x] 2.5 主窗口接入拦截（验证时 `MainPage.ets` 经 `WebviewKeyPolicy.shouldBlock`；#63 现行实现按宿主窗口统一由 `WebviewWindowBinding` 注册）
- [x] 2.6 Float 窗口接入拦截（验证时 `FloatPage.ets`；#63 同一 `WebviewWindowBinding` 路径）
- [x] 2.7 `MenuPlugin.ets` onKeyPreIme 在 `matchesZoomShortcut` 命中时先于菜单加速器匹配处理：flag=true 返回 `false` 放行、flag=false 返回 `true` 消费（2026-12-15 菜单放行分支，与剪贴板放行分支一致，菜单同组合键加速器不抢占；#63 现行代码 `MenuPlugin.ets:123-129` 查询 `editTarget.isZoomAllowed?.()`）
- [x] 2.8 失焦复位：合成器新增 `resetModifiersAndPressedKeys()`（清 `pressedKeys` 与修饰键状态，**保留 `dispatchedKeys`** 供失焦后 keyup 配对；验证时名为 `helper/key_synthesis.ets` 的 `resetKeySynthesisState()`）；窗口 `windowEvent` 的 `WINDOW_INACTIVE` 复位修饰键与合成器状态（#63 现行位置：`WebviewWindowBinding.onWindowEvent` 处理 `WINDOW_INACTIVE`/`WINDOW_HIDDEN`/`WINDOW_ACTIVE`，清 `pressedModifiers` 并调 `KeySynthesisSession.resetModifiersAndPressedKeys()`；每窗口一个 `KeySynthesisSession`，非模块级单例）。修复焦点切换丢修饰键 key-up 后状态永久卡 true（普通缩放键被吞/合成事件带 ctrlKey 误缩放）

## 3. 验证（2026-12-15 设备完成，3QC0124C11000038；全部为调试版（devtools）构建，发布版未构建未验证；键盘缩放验证仅主窗口，Float 子窗口未验证）
- [x] 3.1 `zoom_hotkeys_enabled(false)` + Ctrl+= → 不缩放（调试版实测 `visualViewport.scale` 恒 1.0；M27-07 绿臂过 + 红臂正确）
- [x] 3.2 `zoom_hotkeys_enabled(true)` + Ctrl+= → 放大一档（1.0 → 1.2，由注入的 `zoom-hotkey.js` 执行 `set_webview_zoom`；API 22+ 构建分支 `.zoomControlAccess(false)` 关闭了引擎键盘组合缩放，不再是执行者——原「ArkWeb 原生缩放」措辞作废；API 15–21 引擎路径保持开启，见 spec Known Limitations 第 5 条）
- [x] 3.3 `zoom_hotkeys_enabled(false)` + Ctrl+0 → 不重置（onKeyPreIme 拦截；keyCode:2000 实抓）
- [x] 3.4 程序化 `controller.zoom()` 不受影响（M36-42/45 程序化缩放 PASS；`zoomAccess(true)` 保留）
- [x] 3.5 keyCode/keyText 映射设备确认（修饰键 Ctrl 的 keyCode=2072 与普通键 EQ=2058、MINUS=2057、0=2000 分属两类，分别验证；uinput 注入链路实测命中）
- [x] 3.6 菜单挂 `Ctrl+=` 加速器且 flag=true → 按键不被菜单抢占、由 polyfill 放大（2026-12-15 菜单放行分支；menu HAR 重建后真机验证：同窗口 Ctrl+= 实键 1.0→1.2 由 polyfill 执行、加速器未触发；对照 Ctrl+O 加速器正常触发；仅主窗口，Float 子窗口未验证）
- [x] 3.7 失焦丢 key-up 回归 A/B（3QC0124C11000038，uinput 长按跨焦点切换 + CDP 捕获 DOM 事件）：旧包（md5 `eca420a9c80256e1532d03abbe74b34a`）是上一版复位实现（`resetKeySynthesisState()` 中含 `dispatchedKeys.clear()`），主窗按住 `j`/Ctrl 失焦→回焦后只见 `keydown`、无 `keyup`（状态卡死复现，Float 探测窗 `=` 不落框；「无 keyup」可明确归因于该 clear，而非复位逻辑缺失）。新包（md5 `78fce6c85fc90547d8310dc354725f87`，不含 `dispatchedKeys.clear()`）同一序列转正：`j`/Shift/Ctrl 跨失焦回窗抬起均派发合成 `keyup`（n=3）；Ctrl 回窗后普通 `=` 合成 `ctrlKey:false`（不再被吞）、Shift 回窗后普通 `j` 合成 `shiftKey:false`；无失焦的 Shift+J 仍合成 `J` `shiftKey:true`、重复按下 `repeat:true` 判定正常（无回退）；主窗 flag=false 下 Ctrl+= 仍被策略吞掉不下发、`visualViewport.scale` 恒 1（行为无回退）。Float 探测窗无 DOM 合成通道（按键不落框），属已记录限制（见 spec.md「已知限制」第 2 条）
