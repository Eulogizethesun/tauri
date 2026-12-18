# ohos-webview-flag-clipboard 实施计划

**创建时间**：2026-07-20
**功能描述**：让 wry `with_clipboard(bool)` 在 OHOS 后端生效——flag=false 时拦截剪贴板组合键（Ctrl+C/X/V/A/Z/Y），flag=true 时维持 ArkWeb 原生行为。
**关联 spec**：`openspec/specs/ohos-webview-flag-clipboard/spec.md`
**取代**：`webview-desktop-features` spec 中「R82 Clipboard attribute is always-on」旧决策

## 背景
ArkWeb 默认允许页面剪贴板访问。wry 的 `clipboard` 字段在 `wry/src/ohos/mod.rs` 解构时落入 `..` catch-all 被丢弃，开发者设 false 无法禁用。`plugins/menu/src/main/ets/accelerator_matcher.ets` 已有 `CLIPBOARD_ACCELERATORS` 集合用于「菜单加速器跳过剪贴板键」；本计划在 ArkTS 侧新增每个 controller 条目的剪贴板策略，其键集合 `CTRL_CLIPBOARD_CHARS`/`CTRL_CLIPBOARD_KEYCODES` 与该集合互为镜像（webview 插件不得依赖可选的 menu 插件；集合同步责任见 spec 协调 Requirement）。

> **2026-12-18 结构名更正**：下文各 Phase 是验证时的设计记录（`native_ability` 的 `helper/webview_key_policy.ets` `WebviewKeyPolicy`/`CLIPBOARD_KEYS`、`WebviewInitData`、`DefaultWebview.ets`、`MainPage`/`FloatPage` 的 `onKeyPreIme` 接入）。openharmony-ability#63 已把实现重构进 `plugins/webview/src/main/ets/`：`WebviewContracts.ets` 的 `WebviewCreatePayload.clipboard?: boolean | null`、`WebviewWindowBinding.ets` 的 `WebviewShortcutPolicy`/`resolveShortcutPolicy`/`matchesClipboardKey`/`CTRL_CLIPBOARD_CHARS`/`CTRL_CLIPBOARD_KEYCODES`/`entryPolicies` 与 priority-50 `onKeyPreIme` 拦截器、`WebviewEntryFactory.ets`/`WebviewSurface.ets` 的策略透传，菜单侧 `MenuPlugin.ets` 的 `editTarget.isClipboardAllowed?.()`。

## Phase 列表

| Phase | 名称 | 涉及层 | 预估文件 | 验证方式 |
|-------|------|--------|---------|---------|
| 1 | ETS 端 onKeyPreIme 拦截 | ArkTS | 3 | clipboard=false 时 Ctrl+C 不复制 |
| 2 | Rust flag 转发 + NAPI 桥接 | wry+OHA | 4 | `WebviewCreatePayload.clipboard` 正确传递（验证时名为 `WebviewInitData.clipboard`） |
| 3 | 验证与协调 | 全栈 | 0 | clipboard=true 原生行为 + 与加速器协调 |

## Phase 详细说明

### Phase 1: ETS 端 onKeyPreIme 拦截
- **目标**（#63 现行实现）：在 `WebviewWindowBinding.ets` 的 priority-50 `onKeyPreIme` 拦截器中按当前 controller 条目的策略拦截剪贴板组合键；`WebviewCreatePayload`（`WebviewContracts.ets`）新增 `clipboard?: boolean | null` 字段，由 `resolveShortcutPolicy(clipboard, zoomHotkeys)`（缺省 `?? true`）写入 `entryPolicies`
- **文件列表（#63 现行）**：
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewContracts.ets`（`WebviewCreatePayload.clipboard`）
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewWindowBinding.ets`（`WebviewShortcutPolicy`、`resolveShortcutPolicy`、`CTRL_CLIPBOARD_CHARS`/`CTRL_CLIPBOARD_KEYCODES`、`matchesClipboardKey`、priority-50 拦截器、`isClipboardAllowed()`）
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewEntryFactory.ets` / `WebviewSurface.ets`（create 载荷到 `attachController`/`onEntryFocus` 的策略透传）
  - `openharmony-ability/plugins/menu/src/main/ets/MenuPlugin.ets`（`editTarget.isClipboardAllowed?.()` 放行分支）
- 验证时（#63 之前）的实现：`native_ability/src/main/ets/helper/webview_key_policy.ets` 的 `WebviewKeyPolicy`/`CLIPBOARD_KEYS`、`webview/DefaultWebview.ets` 的 `WebviewInitData.clipboard`、`components/MainPage.ets` 与 `FloatPage.ets` 的 `onKeyPreIme` 接入——均已在 #63 移除/迁移
- **拦截逻辑**（伪代码，与 #63 现实现一致）：
  ```ts
  // WebviewWindowBinding priority-50 onKeyPreIme interceptor
  if (event.type === KeyType.Down && !this.clipboard && matchesClipboardKey(event)) {
    return true; // clipboard=false 的 c/x/v/a/z/y
  }
  ```
- **协调**：与 `AcceleratorMatcher.matches` 既有的 CLIPBOARD_ACCELERATORS 跳过逻辑正交——matcher 总是跳过剪贴板键（返回 false 不触发菜单），拦截器在 flag=false 时消费。两者组合见 spec 协调 Requirement。
- **依赖**：Phase 2 提供 `data.clipboard` 字段；Phase 1 可先用硬编码 false 验证拦截，再接 Phase 2

### Phase 2: Rust flag 转发 + NAPI 桥接
- **目标**：`InnerWebView::new_inner` 显式解构 `clipboard`，经 `WebViewBuilder::clipboard(bool)` → NAPI → ArkTS `WebviewCreatePayload.clipboard`（验证时名为 `WebviewInitData.clipboard`）
- **文件列表**：
  - `wry/src/ohos/mod.rs`（解构 `clipboard`，调用 `.clipboard(clipboard)`）
  - `openharmony-ability/crates/ability/src/native_web/mod.rs`（`WebViewBuilder` 加 `clipboard` setter，存入 init data）
  - `openharmony-ability/crates/ability/src/helper/webview.rs`（如需 NAPI 透传，视实现而定）
  - `openharmony-ability/plugins/webview/src/main/ets/WebviewContracts.ets`（`WebviewCreatePayload.clipboard`；#63 前在 `native_ability/src/main/ets/webview/DefaultWebview.ets` 的 `WebviewInitData`）
- **依赖**：Phase 1 的 `WebviewCreatePayload.clipboard` 字段定义

### Phase 3: 验证与协调
- **目标**：端到端验证三种场景 + 与菜单加速器协调
- **验证用例**：
  1. `with_clipboard(false)` + 页面选中文本 + Ctrl+C → 剪贴板内容不变
  2. `with_clipboard(true)` + Ctrl+C → 正常复制
  3. `with_clipboard(false)` + 菜单含 Ctrl+C 加速器 + Ctrl+C → 既不复制也不触发菜单（拦截器消费）
  4. `with_clipboard(false)` + Ctrl+F（非剪贴板键） → 正常（不拦截）
  5. 程序化 `@ohos.pasteboard` 读写不受影响
- **依赖**：Phase 1 + Phase 2 完成

## 风险
- ArkUI `onKeyPreIme` 对 Web 组件焦点的覆盖范围：需确认 Web 组件获得焦点时父容器的 onKeyPreIme 仍能收到事件（既有加速器路径已验证此点，剪贴板拦截复用同一入口，风险低）
- `CLIPBOARD_ACCELERATORS` 含 `ctrl+a/z/y`——`ctrl+a`（全选）拦截可能影响文本框全选体验。这是 flag=false 的预期语义（与 Windows `with_clipboard(false)` 一致），但需在文档中明确
