# Design

## Context

本变更回退 OHOS 创建期 `focused:false` → 持久 `set_focusable(false)` 的映射。现状事实（行号以本地 `ohdev` 工作树为准）：

- **规划侧**：`CreationAttrPlan`（`tao/src/platform_impl/ohos/window.rs:818`）在 :863-876 用大段注释记录"PERSISTENT `accept_focus(false)`、刻意异于 Windows"的语义；字段 `no_initial_focus: bool` 在 :877，由 `creation_attr_plan` :946 以 `!attrs.focused` 计算。
- **重放侧**：`seed_creation_attrs`（:1458）在 build() 尾由 `Window::new` 调用一次（:1359）；:1572-1577 执行 `if plan.no_initial_focus { self.set_focusable(false); }`。plan 注释（:1449-1457）把该 leg 与 always_on_top/decoration/fullscreen/maximized 并列。
- **运行期 API**：`set_focusable`（:1986-2023）在桥未就绪时经 `spawn_or_queue_deferred("set_focusable", ...)` 入 `PENDING_WINDOW_OPS`，:1998-2002 的注释明确提到"the creation-time no_initial_focus seed"——回退后该注释失去指代对象。
- **调用链**：tauri `WebviewWindowBuilder::focused(false)`（`crates/tauri/src/webview/webview_window.rs:539`）或配置 `focus: false`（`crates/tauri-utils/src/config.rs`，`#[serde(default = "default_true")]`）→ runtime-wry（`.focused(config.focus)`）→ tao `WindowAttributes.focused=false`（默认 true，`tao/src/window.rs:268`）→ `creation_attr_plan` → `set_focusable(false)` → plugin-window `set-window-focusable` → ArkTS `WindowPlugin.ets:768` `win.setFocusable(false)`。SDK 语义：false 后窗口"不支持绑定输入法、不接收键盘事件"，与真机症状（数字键落主窗口、字母仅经输入法进入）精确吻合。
- **回归来源**：`cbe44271`（2026-10-21，creation attrs seeding）引入；`4389839c`（#174，同日）删除 `window_id > 0` 门槛；`736ca6a7`（2026-10-22）注释固化了持久语义；`6b0053cb`（2026-10-23）补 deferred 路径；`2e79eda7`（2026-11-05）重建 `ohdev-git`，重新拉依赖的构建从 11-21 起带上该行为。上一发布点 `4c4f3075`（2026-09-01，PR #23）的 OHOS 后端（当时是 `src/platform_impl/ohos/mod.rs`）创建路径从不读取 `attrs.focused`。
- **测试现状**：两条 UT 断言 `!plan.no_initial_focus`（:3293、:3409）；`ut_creation_seed_sub_window_resizable_false_queues_both_legs`（:3842）用 pending 队列计数检查播种流量；deferred 队列测试（:3931）是通用机制测试，不涉及 focused。
- **相关 spec**：`ohos-window-focus-state` 的 "Creation-time focus intent SHALL map to persistent focusability (p3 修复变体 m1)" 固化了本次要回退的语义；`ohos-window-ops` 的创建期补发 requirement 把 `focused` 列入补发清单；`ohos-platform-limitations` :206 声称 `focused` 已由 pending-ops 覆盖、不在披露范围。

## Goals / Non-Goals

**Goals:**

- 创建期 `focused:false` 在 OHOS 恢复为不消费：不派发 `set_focusable`，窗口保持系统默认可聚焦，行为与 2026-09-01 发布点一致。
- 删除规划字段与重放 leg，不留死字段，防止后续误接回。
- 显式 `set_focusable` 运行期 API、deferred 队列语义完全不变。
- 创建期出现 `focused:false` 时有一条可检索的 `[tao-ohos]` 诊断日志，说明该属性被忽略及替代方式。
- 文档与 spec 同步：tauri/tao rustdoc 平台行；`ohos-window-focus-state`、`ohos-window-ops`、`ohos-platform-limitations` 的 delta。

**Non-Goals:**

- 不接通 `attrs.focusable` / 配置 `focusable`（OHOS 仍未消费该属性；本次只补文档披露，接线是独立变更）。
- 不在 OHOS 上实现"创建时不抢焦点"（平台没有等价表达；什么都不做即旧发布语义）。
- 不改动 `set_focus`（保持子窗 `raiseToAppTop`、主窗 `shiftAppWindowFocus` 的既有分派）。
- 不改动窗口焦点镜像（`WindowStateMirror` focused 位）与焦点事件链。

## Decisions

### D1：整体回退创建期映射，而不是"保留 + 文档披露"

回退对象是 `creation_attr_plan` 的 `no_initial_focus` 字段与 `seed_creation_attrs` 的重放 leg，二者一并删除。

备选与取舍：

- **保留行为 + 文档披露**（上一版方向）：应用无法被可靠枚举（该映射经 `ohdev-git` 重建扩散到已发布二进制），文档触达不到已打包应用；且与 upstream `focused` 的"initially focused"语义直接冲突。拒绝。
- **瞬时翻转**（Rust 侧把 false→true 串成一个任务）：依赖时序，存在与用户代码/ArkTS 队列的竞态，还产生额外流量与"看似有实现"的误导。拒绝。
- **ArkTS 创建期 wrapper**（show 前后 false/true）：改动面扩大到桥与 ArkTS，且回退后不再需要。拒绝。
- **回退**：代码面最小（删字段+删 3 行 leg），恢复上一发布点已验证行为，且窗口键盘输入对所有受影响应用自动修复。采纳。

### D2：创建期 `focused` 变为"忽略"，并输出一次性 info 日志

`seed_creation_attrs` 在 `!attrs.focused` 时输出一条 `log::info!`，稳定前缀 `[tao-ohos]`，内容含 window id、OHOS 忽略创建期焦点意图、窗口仍可聚焦、替代方式（创建后调 `set_focusable(false)`）。

- 位置：`seed_creation_attrs` 内、plan 计算之后（原重放 leg 的位置），不进入任何队列闭包。
- 恰一次保证：`seed_creation_attrs` 每个成功创建窗口只调用一次（`Window::new` 尾 :1359）；桥未就绪时的补发发生在 `set_focusable` 内部，不会回到本函数；日志不在 deferred future 里，重放不会重复打印。
- 级别选 `info`：忽略属性是恢复后的预期行为（旧发布点一直如此），用 `warn` 会对每个预热窗口刷告警；`info` 与 tao OHOS 队列重放日志（:466 等）同级，应用侧可按 tag/前缀检索。
- 默认属性（`focused:true`）零日志、零流量，满足既有"默认属性零额外流量"契约。

### D3：运行期 `set_focusable` 完全不动，`focusable` 配置维持未接线

- `set_focusable` 是应用显式表达"永久不可聚焦"的唯一正确入口；它的同步/延迟派发、失败 warn、主窗 #174 门槛移除全部保留。
- `attrs.focusable` 与 tauri 配置 `focusable` 在 OHOS 仍不被消费；本次只在 rustdoc 补 OHOS 行说明"创建期不生效，请在运行期用 `set_focusable`"。不接线，避免把两个语义（创建焦点意图 vs 显式可聚焦性）再次混在一起，也避免扩大测试面。

### D4：文档措辞统一

- tauri `WebviewWindowBuilder::focused`（webview_window.rs:539）、`WindowBuilder::focused`（window/mod.rs:929）与 deprecated `focus`（:922）、配置 `focus`（config.rs `pub focus`）：OHOS 忽略创建期 `focused`；窗口默认可聚焦；要持久不可聚焦请在创建后调用 `set_focusable(false)`。
- `focusable` doc 行（webview_window.rs:874、window/mod.rs:936、config.rs `pub focusable`）：OHOS 创建期不生效（未接线），同样引导到运行期 `set_focusable`。
- tao `WindowAttributes::focused`（window.rs:268）与 `focusable`（:275）：在既有 `**Android / iOS:** Unsupported.` 之外补 OHOS 行。
- 措辞与 doc 中已有 OHOS 平台行风格一致（`- **OHOS:** ...` / `**OpenHarmony:** ...`），不新造句式。

### D5：spec 处理方式

- `ohos-window-focus-state`：旧 requirement 头名 "Creation-time focus intent SHALL map to persistent focusability (p3 修复变体 m1)" 与全部场景名（如 "Builder focused false persists non-focusable"）都断言被回退的行为。实测 `openspec validate --strict` 拒绝 RENAMED+MODIFIED 组合：MODIFIED 必须保留原场景名，而保留旧场景名会写出自相矛盾的契约。改用 `## REMOVED Requirements`（原头名 + **Reason** + **Migration**）+ `## ADDED Requirements`（新头 "Creation-time focus intent SHALL NOT alter window focusability"，新场景），语义上就是"撤除旧契约、建立新契约"。
- `ohos-window-ops`：头名不变（"Creation-time window attributes SHALL seed and replay via pending ops" 仍成立），MODIFIED 正文把补发清单从 `fullscreen/maximized/focused` 改为 `fullscreen/maximized`，并修正 "default attributes" 场景里的 `focused` 列举。
- `ohos-platform-limitations`：MODIFIED 旧 requirement 去掉"`focused` 已由 pending-ops 覆盖、不在披露范围"的断言；ADDED 新 requirement 披露创建期 `focused` 被忽略、窗口保持可聚焦、适配方式与 `focusable` 配置未接线。
- 不回写历史归档（`archive/2026-10-22-ohos-committer-issues-jia-p3` 保留原决策记录），以本 change 的 delta 为准。

## Risks / Trade-offs

- [自 2026-10-21 起依赖"创建即永久不可聚焦"的应用失去该效果] → 这是本映射唯一的正当用法；迁移方式为创建后调用 `set_focusable(false)`（公开 API 未变），在 PR 描述与 release note 中说明。
- [预热窗口可能在创建/显示时获得系统焦点（回到旧发布行为）] → 平台没有"创建不聚焦"表达，接受；需要不可聚焦的应用可显式 `set_focusable(false)`，需要不抢焦点可结合显示时机处理。
- [日志无法自动断言] → 现有 tao 测试无 log 捕获设施；以"单一调用点 + 不在 deferred 闭包内"做代码级自检，回归测试锁定"focused(false) 零排队"这一行为事实。
- [spec 变更格式被 validate 拒绝] → 已实测：RENAMED+MODIFIED 因"MODIFIED 不得丢弃既有场景名"被拒；已改用 REMOVED（带 Reason/Migration）+ ADDED，`openspec validate --strict` 通过（gate 已验证）。
- [文档行与实现再次漂移] → 平台行同时写入 tao 与 tauri 两个公开面，并在 spec 中落为可回归的披露 requirement。

## Migration Plan

1. 合并后，重新构建的 OHOS 应用自动恢复创建期键盘输入；不需要应用改代码。
2. 需要持久不可聚焦的应用：在窗口创建完成后调用 `window.set_focusable(false)`（已有 API）。
3. 回滚：恢复 `no_initial_focus` 字段、`creation_attr_plan` 的一行赋值与 `seed_creation_attrs` 的三行重放即可回到旧行为；无数据/协议迁移。

### PR 描述（回退原因，供 ship 阶段使用）

> 回退 OHOS 创建期 `focused:false` → 持久 `set_focusable(false)` 的映射（`cbe44271` 引入，#174 扩到所有窗口）。
>
> 原因：upstream `focused` 的语义是"创建时是否聚焦"；Windows 实现为创建不聚焦但保持可聚焦。OHOS 适配把它翻译成 gtk `accept_focus(false)` 的持久不可聚焦，导致预热窗口/子窗从此不接收键盘事件、不绑定输入法（真机：数字键落主窗口、字母仅经输入法进入），而应用代码在桌面端一直正常、无法从框架侧枚举。该翻译也没有平台必要性：OHOS 没有"创建不聚焦但可聚焦"的表达，什么都不做即上一发布点（`4c4f3075`）的行为，且显式 `set_focusable` 运行期 API 已能表达"永久不可聚焦"。
>
> 影响：创建期 `focused:false` 恢复为不消费；需要持久不可聚焦的应用请在创建后调用 `set_focusable(false)`。文档与 spec 同步更新。

## Test Design

### 测试策略

- 单元测试：tao `src/platform_impl/ohos/window.rs` 内既有 `#[cfg(test)] mod tests`（pending 队列计数与 plan 纯函数测试，不需要真桥）。
- 集成/真机：不新增；回退恢复的是 2026-09-01 发布点行为，现有套件覆盖。可选：用本地 focusdemo 重新构建做一次数字键回归（非门禁）。

### Spec → Test 映射

| Spec Scenario | Test Function | Type | 期望值 |
|---------------|--------------|------|--------|
| Builder focused false leaves window focusable | `ut_creation_seed_focused_false_queues_no_focus_op` | unit | `WindowAttributes::default()` 后置 `focused=false`，pending 窗口上调用 `seed_creation_attrs` 后 `PENDING_WINDOW_OPS` 无该 id 条目（零排队）[来源：plan 不再携带焦点 leg，seed 仅 fullscreen/maximized/always_on_top/decoration/resize_by_drag] |
| Config focus false follows the same ignore path | `ut_creation_seed_focused_false_queues_no_focus_op`（同一入口：config 经 runtime-wry 透传为 `attrs.focused=false`） | unit | 同上，零排队 [来源：`crates/tauri-runtime-wry/src/lib.rs` `.focused(config.focus)`] |
| Default and explicit-true stay no-ops | `ut_creation_plan_default_attrs_produce_zero_seeds`（更新断言） | unit | 默认 attrs 零排队 [来源：既有断言保留，仅删 `no_initial_focus` 行] |
| Runtime set_focusable remains authoritative | `ut_runtime_set_focusable_still_queues_on_pending_window` | unit | 桥未就绪 + pending 窗口调用 `set_focusable(false)` → `PENDING_WINDOW_OPS` 该 id 恰 1 条 deferred op [来源：`set_focusable` :1997-2011] |
| always_on_top seeds before ready | `ut_creation_seed_always_on_top_holds_in_queue_before_ready`（既有，更新断言） | unit | pending 窗口上恰 1 条 always_on_top op [来源：既有用例 :3271-3334，行为不变] |
| fullscreen attr replays after handshake | `ut_deferred_seed_queues_while_bridge_down_and_replays_after_handshake`（既有） | unit | 队列补发路径全量重放、顺序不变（与 focused 无关）[来源：既有用例 :3931] |
| already-ready window applies immediately | 既有 dispatch_or_queue 立即下发路径（本 change 未改动该逻辑，无新增用例） | regression | build 尾 setter 在就绪窗口上直接派发（行为不变）[来源：`dispatch_or_queue` 既有实现，本 change 不触碰] |
| default attributes produce no extra traffic | `ut_creation_plan_default_attrs_produce_zero_seeds` 与 `ut_creation_seed_sub_window_resizable_false_queues_both_legs`（既有） | unit | 默认 attrs 零排队；resizable(false) 仍恰 2 条（decoration + drag）[来源：既有用例 :3403/:3842] |
| OHOS main-window three-button seeds are skipped | 既有主窗三钮 skip 用例（本 change 未改动该逻辑） | regression | 三钮不入队、子窗照常（行为不变）[来源：既有 ut 模块主窗 seed 用例] |
| focused=false creation queues no focus op | `ut_creation_seed_focused_false_queues_no_focus_op` | unit | `PENDING_WINDOW_OPS` 无该 id 条目（队列为空即握手补发阶段无焦点内容可重放）[来源：本 change 2.3] |
| Facade documents the ignored creation-time focus | 文档结构检查（grep 平台行） | manual | webview_window.rs/window/mod.rs 的 focused/focus 与 config `focus` 均含 OHOS 行 [来源：本 design D4] |
| focusable docs point to the runtime API | 文档结构检查（grep 平台行） | manual | facade `focusable()` 与 config `focusable` 均含 OHOS 行，指向运行期 `set_focusable` [来源：本 design D4] |
| tao attributes carry the same disclosure | 文档结构检查（grep 平台行） | manual | tao `WindowAttributes::focused/focusable` 均含 OHOS 行 [来源：本 design D4] |
| Diagnostic log guides adaptation exactly once | 代码级自检（无 log 捕获设施） | manual | 日志仅位于 `seed_creation_attrs` 重放区、不在 deferred 闭包；`seed_creation_attrs` 每窗口恰一次调用 [来源：window.rs:1359] |
| Adaptation recipe is reproducible | 文档结构检查（grep 配方） | manual | OHOS 文档行含 (a) 删除 focused(false)/(b) 创建后 `set_focusable(false)`，并注明 `set_focus()` 不转移子窗输入焦点 [来源：本 design D4] |
| Facade documents unapplied attributes（MODIFIED 保留场景） | 文档结构检查（grep 平台行） | regression | `with_visible(false)`/`with_window_icon`/`with_theme` 维持不生效且 facade 披露（既有行为不变，无新增用例）[来源：live spec ohos-platform-limitations:208-212] |

### 测试基础设施

- Fixtures: 照搬 `ut_creation_seed_sub_window_resizable_false_queues_both_legs` 内的 `make_window(id)` 局部闭包写法（该闭包定义在用例内部，新用例需复制而非直接复用）与 `openharmony_ability::register_pending_ui_ability` / `drop_pending_window_ops` 幂等复位。
- Shared: `PENDING_WINDOW_OPS` 队列查询沿用现有测试写法（先绑定 guard 再断言，避免 panic 污染队列）。
- 外部依赖: 无新增。

## Task Signals

tags: [ohos]
routed_skills: [rust-ohos]

> `rust-ohos` 的知识面集中在 OHOS 构建模板（BUILD.gn/ohos_cargo_crate）；本变更不触达构建系统，其清单不产生额外约束。日志/队列模式沿用本文件既有 `[tao-ohos]` 日志与 `spawn_or_queue_deferred` 约定。

## 文件粒度规划

- `tao/src/platform_impl/ohos/window.rs`：净删约 20 行注释/字段/leg，新增 1 条日志与 2 个 UT；单函数改动远低于 150 行。
- `tao/src/window.rs`：字段文档 +2 行。
- `tauri` 三个文档点：各 +3~5 行。
- 无新文件、无模块拆分。
