# ohos-webview-flag-zoom-hotkeys 实施计划

**创建时间**：2026-07-20
**功能描述**：让 wry `zoom_hotkeys_enabled` 在 OHOS 后端真正禁用缩放热键。最终实现：flag 经 wry 字段赋值转发到 ArkTS，flag=false 时页面级策略与 onKeyPreIme 拦截；flag=true 时引擎键盘组合缩放在 API 22+ 固定关闭（更低兼容 SDK 保持开启，见 spec Known Limitations 第 5 条）、由 Tauri 注入的 `zoom-hotkey.js` 作为唯一执行者；菜单同组合键加速器在 flag=true 时放行给页面（菜单放行分支）。（2026-12-15 更正，以本文件顶部更正注为准）
**关联 spec**：`openspec/specs/ohos-webview-flag-zoom-hotkeys/spec.md`
**取代**：`webview-desktop-features` spec 中「R91 Hotkey zoom works on OHOS desktop」旧结论（仅覆盖 JS 路径，未覆盖 flag=false 缺口）

> **2026-12-15 完成与更正**：本计划已实施并在真机（3QC0124C11000038）验证完成——验证范围为**调试版、仅主窗口**，发布版未构建未验证，Float 子窗口未验证。Phase 3「JS/原生双路协调」的最终结论与本文早期描述不同：引擎键盘组合缩放固定关闭（`.zoomControlAccess(false)`，openharmony-ability `bdb00e3c`；2026-12-16 起该 pin 仅作用于 API 22+ 构建分支，见 `0b922787`），flag=true 时缩放只由 `zoom-hotkey.js` 执行；flag=false 时 JS 不注入 + onKeyPreIme 拦截。方案 A（依赖引擎）与方案 B（保留 JS、引擎 no-op）均经真机实测否决。以 spec 的 2026-12-15 更正块为准。

## 背景
OHOS 桌面端缩放有两路：
1. Tauri 注入 `zoom-hotkey.js`（`crates/tauri/src/manager/webview.rs:567-586`，`cfg(all(desktop, not(target_os = "windows")))`）——已尊重 flag，false 时不注入
2. ArkWeb 原生 Ctrl+=/-/0——不受 flag 控制，flag=false 时仍生效（2026-12-15 更正：该路已在 API 22+ 固定关闭，见顶部注）

契约差距 = 第 2 路无法禁用。本计划转发 flag + onKeyPreIme 拦截原生热键。

## Phase 列表

| Phase | 名称 | 涉及层 | 预估文件 | 验证方式 |
|-------|------|--------|---------|---------|
| 1 | ETS 端 onKeyPreIme 拦截 + 缩放键集合（验证时尚名为 `ZOOM_KEYS`；#63 现行 `WebviewWindowBinding.ets` 的 `matchesZoomKey`） | ArkTS | 4 | flag=false 时 Ctrl+= 不缩放 |
| 2 | Rust flag 转发 + NAPI 桥接 | wry+OHA | 4 | `WebviewCreatePayload.zoomHotkeys` 正确传递 |
| 3 | JS/原生双重缩放协调 | tauri | 1 | flag=true 时 Ctrl+= 仅缩放一档 |
| 4 | 验证 | 全栈 | 0 | 三场景 + 程序化缩放不受影响 |

## Phase 详细说明

### Phase 1: ETS 端 onKeyPreIme 拦截（最终实现）
- **目标**（#63 现行实现）：`WebviewWindowBinding.ets` 用 `resolveShortcutPolicy(clipboard, zoomHotkeys)`（缺省 `?? true`）按 controller 条目保存策略，priority-50 `onKeyPreIme` 拦截器用 `matchesZoomKey`（`CTRL_ZOOM_CHARS`/`CTRL_ZOOM_KEYCODES`）拦截 flag=false 的 Ctrl+缩放键（无 desktop 门控，全设备形态生效）；`WebviewCreatePayload.zoomHotkeys`（`WebviewContracts.ets:140-163`）经 `WebviewEntryFactory`/`WebviewSurface` 传入条目策略。菜单加速器冲突用「菜单放行分支」解决：`MenuPlugin.onKeyPreIme`（`MenuPlugin.ets:123-129`）查询 `editTarget.isZoomAllowed?.()`，命中 `matchesZoomShortcut` 时先于 `AcceleratorMatcher.matches` 返回，flag=true 放行、flag=false 消费，`matches` 本身不改（见 spec 同日 Requirement）。
- **文件列表（#63 现行）**：
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewWindowBinding.ets`（`WebviewShortcutPolicy`、`resolveShortcutPolicy`、`matchesClipboardKey`/`matchesZoomKey`、priority-50 拦截器、`onWindowEvent` 失焦复位）
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewKeySynthesis.ets`（`KeySynthesisSession`，每窗口持有，`resetModifiersAndPressedKeys` 保留 `dispatchedKeys`）
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewContracts.ets`（`WebviewCreatePayload.zoomHotkeys`，`:140-163`）
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewBuilder.ets`（`:870`，`deviceInfo.sdkApiVersion >= 22` 分支 `.zoomControlAccess(false)`）
  - `openharmony-ability/plugins/menu/src/main/ets/accelerator_matcher.ets`（`matchesZoomShortcut`；菜单冲突在 `MenuPlugin.onKeyPreIme` 的 `matches` 之前解决）
- **拦截逻辑**（伪代码，与 #63 现实现一致）：
  ```ts
  // WebviewWindowBinding priority-50 onKeyPreIme interceptor
  if (event.type === KeyType.Down && !this.zoomHotkeys && matchesZoomKey(event)) {
    return true; // zoomHotkeys=false 的 Ctrl+=/-/0
  }
  ```
- **依赖**：Phase 2 提供条目策略；缺省按 `resolveShortcutPolicy` 的 `?? true` 处理
- 历史（#63 之前）实现：`native_ability/src/main/ets/helper/webview_key_policy.ets` 的 `ZOOM_KEYS`/`WebviewKeyPolicy.shouldBlock`、`MainPage.ets`/`FloatPage.ets` 接入、`WindowManager.setWebviewFlags`、`helper/key_synthesis.ets` 的 `resetKeySynthesisState()`——均已在 #63 移除/迁移

### Phase 2: Rust flag 转发（最终实现）
- **目标**：`InnerWebView::new_inner` 显式解构 `zoom_hotkeys_enabled`，以字段赋值 `create_req.zoom_hotkeys = Some(zoom_hotkeys_enabled)` 写入 `WebviewCreateRequest`，经 NAPI 到达 ArkTS `WebviewCreatePayload.zoomHotkeys`；wry 侧构建入口 `WebViewBuilder::with_hotkeys_zoom` 只把值写进 `WebViewAttributes`，OHOS 平台实现无平台专属构建方法。
- **文件列表**：
  - `wry/src/ohos/mod.rs`（`new_inner` 解构 `zoom_hotkeys_enabled` 在 1854 行；字段赋值 `create_req.zoom_hotkeys = Some(zoom_hotkeys_enabled)` 在 2405 行）
  - `tauri/crates/tauri-runtime-wry/src/lib.rs`（创建 webview 时 `.with_hotkeys_zoom(webview_attributes.zoom_hotkeys_enabled)`）
  - `openharmony-ability/crates/plugin-webview/src/contracts.rs`（`WebviewCreateRequest` 在 140 行，`zoom_hotkeys: Option<bool>` 在 178 行）
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewContracts.ets:140-163`（`WebviewCreatePayload.zoomHotkeys`）
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewWindowBinding.ets`（按 controller 条目的 `entryPolicies` 存储，`resolveShortcutPolicy` 缺省 `?? true`）
- **依赖**：Phase 1 的 `WebviewCreatePayload.zoomHotkeys` 字段定义
- 历史实现：`WebviewPlugin.ets` + `WindowManager.setWebviewFlags` + `helper/window_flags.ets`（#63 已移除）

### Phase 3: JS/原生双重缩放协调（最终采用方案 C）
- **目标**：flag=true 时避免 `zoom-hotkey.js` 与 ArkWeb 原生同时缩放
- **文件列表**：
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewBuilder.ets:870`（`deviceInfo.sdkApiVersion >= 22` 分支 `.zoomControlAccess(false)` 固定关闭引擎键盘组合缩放；`.zoomAccess(true)` 保留手势与程序化缩放）
  - `tauri/crates/tauri/src/manager/webview.rs`（保持 `zoom-hotkey.js` 注入，不改）
- **决策（2026-12-15 真机定案）**：采用方案 C——引擎键盘组合缩放在 API 22+ 固定关闭（更低兼容 SDK 无法关闭），`zoom-hotkey.js` 是唯一缩放执行者。
  - 方案 A（OHOS desktop 不注入 JS、完全依赖 ArkWeb 原生）**否决**：实测无 JS 时引擎连按 5 次不缩放（延迟步进不落地），功能全失效。
  - 方案 B（保留 JS、让引擎 no-op）**否决**：引擎路径无法在应用侧按 flag 关闭，且引擎延迟相对步进会叠加到 polyfill 的绝对目标（M27-08 偶发 144%/回弹）。
- **依赖**：Phase 1 + Phase 2

### Phase 4: 验证
- **验证用例**：
  1. `zoom_hotkeys_enabled=false` + OHOS desktop + Ctrl+= → 不缩放
  2. `zoom_hotkeys_enabled=true` + OHOS desktop + Ctrl+= → 缩放一档（非两档）
  3. `zoom_hotkeys_enabled=false` + 程序化 `webview.zoom(1.5)` → 正常缩放
  4. `zoom_hotkeys_enabled=false` + Ctrl+C（非 zoom 键） → 不拦截
  5. mobile 形态 + `zoom_hotkeys_enabled=false` + Ctrl+= → 拦截（与桌面一致；2026-12-15 撤销 desktop 门控，全形态生效）
  6. 失焦丢 key-up 回归（2026-12-15 新增，任务 3.7）：按住 Ctrl 期间焦点切走再切回后，普通 `=`/`-` 不被吞、合成事件 `ctrlKey=false`；Shift 同理；跨失焦按住的键回焦后在本窗抬起仍派发合成 keyup（`dispatchedKeys` 保留）
- **依赖**：Phase 1-3 完成

## 风险
- （已解决）ArkWeb 原生 Ctrl+=/-/0 的 keyCode/keyText 与归一化输出匹配：2026-12-15 设备确认 Ctrl=2072、EQ=2058、MINUS=2057、0=2000
- （已失效，针对被否决的方案 A）方案 A 短路 JS 注入改变 OHOS desktop 既有行为；最终方案 C 保留 JS 路径，不涉及该风险
- （已失效，针对被否决的方案 A）移除 JS 路径后 `set_webview_zoom` IPC 的兼容性评估；最终方案 C 保留该命令
