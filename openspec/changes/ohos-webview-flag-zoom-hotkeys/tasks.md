# ohos-webview-flag-zoom-hotkeys Tasks

> 2026-12-15：下列条目中的结构名已按最终实现校正，原设计名保留在括注中。

## 1. Rust flag 转发
- [x] 1.1 `WebViewAttributes` 加 `pub zoom_hotkeys_enabled: bool`（默认 false）
- [x] 1.2 新增 `pub fn with_hotkeys_zoom(self, zoom: bool)` setter
- [x] 1.3 `WebviewCreateRequest`（`crates/plugin-webview/src/lib.rs`）加 `pub zoom_hotkeys: Option<bool>`（原设计类型名 `WebViewInitData`；`ability/type.ets` 的同名接口仍保留 `zoomHotkeysEnabled` 字段，create 路径使用 `WebviewCreateRequest`）
- [x] 1.4 tauri-runtime-wry 创建 webview 时透传 `.with_hotkeys_zoom(webview_attributes.zoom_hotkeys_enabled)`（`crates/tauri-runtime-wry/src/lib.rs` 的 webview create 路径）到 `WebViewAttributes`
- [x] 1.5 `wry/src/ohos/mod.rs` `new_inner` 解构 `zoom_hotkeys_enabled`（约 1374 行），并以字段赋值 `create_req.zoom_hotkeys = Some(zoom_hotkeys_enabled)`（约 1902 行）转发；wry 侧该字段的构建入口 `WebViewBuilder::with_hotkeys_zoom`（`src/lib.rs`）只写入 `WebViewAttributes`，OHOS 平台实现无平台专属构建方法

## 2. ETS onKeyPreIme 拦截
- [x] 2.1 `WebviewCreatePayload`（`plugins/webview/src/main/ets/WebviewPlugin.ets`）加 `zoomHotkeys?: boolean | null`（原设计路径 `DefaultWebview.ets`；`ability/type.ets` 同名接口的 `zoomHotkeysEnabled` 字段仍保留，create 路径使用本字段）
- [x] 2.2 `native_ability/src/main/ets/helper/window_flags.ets` 加 per-window flag 存储 `setZoomHotkeysEnabled`/`isZoomHotkeysEnabled`/`clearZoomHotkeysEnabled`（原设计在 `accelerator_matcher.ets`）
- [x] 2.3 `plugins/menu/src/main/ets/accelerator_matcher.ets` 加 `matchesZoomShortcut(event)`（Ctrl + `+`/`=`/`equals`/`0`/`-`/`minus`）
- [x] 2.4 `WindowManager.setWebviewFlags` 记录 per-window 策略（`setZoomHotkeysEnabled(windowId, ...)`，缺省 `?? true`）（原设计入口 `ArkHelper.createWebview`）
- [x] 2.5 `MainPage.ets` onKeyPreIme 接入 `WebviewKeyPolicy.shouldBlock`（含 zoom 拦截分支）
- [x] 2.6 `FloatPage.ets` onKeyPreIme 接入 `WebviewKeyPolicy.shouldBlock`（含 zoom 拦截分支）
- [x] 2.7 `MenuPlugin.ets` onKeyPreIme 在 `matchesZoomShortcut` 命中时先于菜单加速器匹配处理：flag=true 返回 `false` 放行、flag=false 返回 `true` 消费（2026-12-15 菜单放行分支，与剪贴板放行分支一致，菜单同组合键加速器不抢占）
- [x] 2.8 失焦复位：`helper/key_synthesis.ets` 新增 `resetKeySynthesisState()`（清 `pressedKeys` 与 `modState`，**保留 `dispatchedKeys`** 供失焦后 keyup 配对）；`MainPage` 在 `windowEvent` 的 `WINDOW_INACTIVE` 调用 `WebviewKeyPolicy.resetModifiers()` 与 `resetKeySynthesisState()`（后者仅在 `windowId === MAIN_WINDOW_ID` 时调用——合成器是模块级单例且只由主窗口喂入；该门控为防御性，当前二级 UIAbility 窗口渲染 `FloatPage`，无第二个 `MainPage` 实例）；`FloatPage` 只调用 `resetModifiers()`（Float 无 DOM 合成路径）。修复焦点切换丢修饰键 key-up 后状态永久卡 true（普通缩放键被吞/合成事件带 ctrlKey 误缩放）

## 3. 验证（2026-12-15 设备完成，3QC0124C11000038；全部为调试版（devtools）构建，发布版未构建未验证；键盘缩放验证仅主窗口，Float 子窗口未验证）
- [x] 3.1 `zoom_hotkeys_enabled(false)` + Ctrl+= → 不缩放（调试版实测 `visualViewport.scale` 恒 1.0；M27-07 绿臂过 + 红臂正确）
- [x] 3.2 `zoom_hotkeys_enabled(true)` + Ctrl+= → 放大一档（1.0 → 1.2，由注入的 `zoom-hotkey.js` 执行 `set_webview_zoom`；ArkWeb 引擎键盘组合缩放已固定 `.zoomControlAccess(false)` 关闭，不再是执行者——原「ArkWeb 原生缩放」措辞作废）
- [x] 3.3 `zoom_hotkeys_enabled(false)` + Ctrl+0 → 不重置（onKeyPreIme 拦截；keyCode:2000 实抓）
- [x] 3.4 程序化 `controller.zoom()` 不受影响（M36-42/45 程序化缩放 PASS；`zoomAccess(true)` 保留）
- [x] 3.5 keyCode/keyText 映射设备确认（修饰键 Ctrl 的 keyCode=2072 与普通键 EQ=2058、MINUS=2057、0=2000 分属两类，分别验证；uinput 注入链路实测命中）
- [x] 3.6 菜单挂 `Ctrl+=` 加速器且 flag=true → 按键不被菜单抢占、由 polyfill 放大（2026-12-15 菜单放行分支；menu HAR 重建后真机验证：同窗口 Ctrl+= 实键 1.0→1.2 由 polyfill 执行、加速器未触发；对照 Ctrl+O 加速器正常触发；仅主窗口，Float 子窗口未验证）
- [x] 3.7 失焦丢 key-up 回归 A/B（3QC0124C11000038，uinput 长按跨焦点切换 + CDP 捕获 DOM 事件）：旧包（md5 `eca420a9c80256e1532d03abbe74b34a`）是上一版复位实现（`resetKeySynthesisState()` 中含 `dispatchedKeys.clear()`），主窗按住 `j`/Ctrl 失焦→回焦后只见 `keydown`、无 `keyup`（状态卡死复现，Float 探测窗 `=` 不落框；「无 keyup」可明确归因于该 clear，而非复位逻辑缺失）。新包（md5 `78fce6c85fc90547d8310dc354725f87`，不含 `dispatchedKeys.clear()`）同一序列转正：`j`/Shift/Ctrl 跨失焦回窗抬起均派发合成 `keyup`（n=3）；Ctrl 回窗后普通 `=` 合成 `ctrlKey:false`（不再被吞）、Shift 回窗后普通 `j` 合成 `shiftKey:false`；无失焦的 Shift+J 仍合成 `J` `shiftKey:true`、重复按下 `repeat:true` 判定正常（无回退）；主窗 flag=false 下 Ctrl+= 仍被策略吞掉不下发、`visualViewport.scale` 恒 1（行为无回退）。Float 探测窗无 DOM 合成通道（按键不落框），属已记录限制（见 spec.md「已知限制」第 2 条）
