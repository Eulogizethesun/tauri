# Proposal

## Why

OHOS 窗口创建期 `focused:false` 被映射成持久的 `set_focusable(false)`：窗口从创建那一刻起永久不可聚焦——不接收键盘事件、不绑定输入法，物理按键落到主窗口。该映射由 2026-10-21 的 `cbe44271`（creation attrs seeding）引入，`4389839c`（#174）又删掉了 `window_id > 0` 门槛，使其对主窗与子窗一律生效；`2e79eda7`（2026-11-05）重建 `ohdev-git` 发布分支后，重新拉依赖的构建全部带上。

真机实证（畅言智慧课堂预热登录窗、本地 focusdemo）：登录窗以 `focused:false` 创建后在窗口管理器里 `Focusable:false`，数字键被路由到主窗口输入框，字母只能经输入法进入，用户表现为"按数字键像按 Tab"。这不是应用用错 API：tao 上一发布点（2026-09-01 `4c4f3075`，PR #23）的创建路径从不读取 `attrs.focused`，`focused:false` 被静默忽略，窗口一直可聚焦——该持久化语义是本次适配新引入的行为回归。

回退而不保留+文档披露的理由：
1. **与 upstream 语义冲突**：upstream `focused` 的文档语义是"创建时是否聚焦"，Windows 实现为创建不聚焦但保持可聚焦；持久不可聚焦是 gtk `accept_focus(false)` 的另一种语义，被刻意翻译过来却没有平台必要性（OHOS 也没有"创建不聚焦但可聚焦"的原生表达，什么都不做即与旧发布行为一致）。
2. **静默破坏且无法枚举受影响应用**：应用在桌面端写 `focused(false)` 是为了"创建时不抢焦点"，在桌面端一直是安全的；框架无法区分这个意图与"想要永久不可聚焦"，文档披露无法可靠触达已发布的应用与已打包的二进制。
3. **回退成本最小、恢复已发布行为**：删除两处代码即可让所有受影响的窗口自动恢复键盘输入；需要持续不可聚焦的应用仍可在运行期调用 `set_focusable(false)`，该公开 API 与队列语义保持不变。

## What Changes

- **tao（唯一代码仓库）**：删除 `creation_attr_plan` 的 `no_initial_focus` 规划字段与 `seed_creation_attrs` 的 `if plan.no_initial_focus { self.set_focusable(false) }` 重放；创建期 `focused` 属性在 OHOS 恢复为不消费（窗口保持系统默认可聚焦）。显式 `set_focusable` 运行期 API 及其 deferred 补发路径不变。
- **tao 诊断日志**：创建期请求 `focused:false` 时输出一次 `[tao-ohos]` info 日志，说明 OHOS 忽略创建期焦点意图、窗口仍可聚焦、需要持续不可聚焦时请在创建后调用 `set_focusable(false)`。
- **文档**：tao `WindowAttributes::focused`；tauri `WebviewWindowBuilder::focused` / `WindowBuilder::focused` / 配置 `focus` 字段补 OHOS 平台行；`focusable()` 与配置 `focusable` 补 OHOS 行，说明运行期 `set_focusable` 才是可用的控制面。
- **openspec**：REMOVED + ADDED `ohos-window-focus-state`（撤除"持久映射"旧 requirement 并建立"创建期不改变可聚焦性"新 requirement；RENAMED+MODIFIED 组合被 `openspec validate` 的场景保留规则拒绝）、MODIFIED `ohos-window-ops`（补发清单去掉 `focused`）、MODIFIED + ADDED `ohos-platform-limitations`（披露创建期 `focused` 被忽略与适配方式）。
- **测试**：删除两条 `!plan.no_initial_focus` 断言；新增回归单测——`focused(false)` 创建不产生任何焦点相关排队操作（含桥未就绪的 pending 路径）。

## Capabilities

### New Capabilities

（无）

### Modified Capabilities

- `ohos-window-focus-state`: 创建期焦点意图不再映射为持久可聚焦性；窗口保持可聚焦，运行期 `set_focusable` 仍是唯一控制面。
- `ohos-window-ops`: 创建期补发清单移除 `focused`。
- `ohos-platform-limitations`: 创建期 `focused` 在 OHOS 被忽略的披露与适配说明（新增 requirement），并修正"focused 已由 pending-ops 覆盖"的旧表述。

## Impact

- 依赖 tao OHOS 后端的 tauri 应用：创建期 `focused:false` 不再导致窗口永久失去键盘输入；行为回到 2026-09-01 发布点语义。
- 2026-10-21 之后被该映射影响的应用（如畅言预热登录窗）自动恢复，无需改代码。
- 少数自该映射上线后依赖"创建即永久不可聚焦"的应用需改为创建后调用 `set_focusable(false)`；该 API 不受本变更影响。
- 不涉及 ArkTS、桥协议、公开 API 签名或新增依赖；`focusable` 配置的接线仍是独立遗留项（本次仅文档披露，行为不变）。
