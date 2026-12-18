# Tasks

## 约束（实现须遵守）

- 行为范围：仅删除 `CreationAttrPlan::no_initial_focus` 与 `seed_creation_attrs` 的重放 leg；`set_focusable` 的同步/延迟派发、失败处理、`spawn_or_queue_deferred` 语义原样保留，`attrs.focusable` 不接线。
- 日志：`[tao-ohos]` info，恰一次；只写在 `seed_creation_attrs` 内（不进 deferred 闭包），内容含 window id、创建期 `focused` 被忽略、窗口仍可聚焦、创建后 `set_focusable(false)` 替代指引。
- cfg 铁律：改动全部位于 OHOS 后端（`tao/src/platform_impl/ohos/`）与 rustdoc；不得影响 Windows/macOS/Linux 行为。
- spec：只改本 change 的 delta，不手改 `openspec/specs/` 下的 live spec；本 change 的 `ohos-window-focus-state` 采用 REMOVED+ADDED（RENAMED+MODIFIED 被 `openspec validate` 的场景保留规则拒绝）。
- 测试：tao OHOS UT 用 `--lib`；交叉编译产物目录复用，禁删 `aarch64-unknown-linux-ohos` 等既有产物（D 盘紧张）。
- git：commit 显式点名文件，禁 `git add -A`；不 push、不建 PR（提交/发布留到 ship 阶段由用户确认）。
- 工作区：tauri（D:/xuqiu/tauri-3.0/tauri）与 tao（D:/xuqiu/tauri-3.0/tao）均在 `ohdev` 分支。

## 1. tao 回归测试（先行，当前应红）

- [x] 1.1 新增 UT：`focused:false` 创建的 pending 窗口不产生任何焦点排队 — anchor: tao/src/platform_impl/ohos/window.rs::seed_creation_attrs（ut 模块）
  —— 函数名 `ut_creation_seed_focused_false_queues_no_focus_op`；断言 `PENDING_WINDOW_OPS` 中该窗口无条目（对照既有 `ut_creation_seed_sub_window_resizable_false_queues_both_legs` 的 pending 复位写法）；验证 = 该用例在设备 UT `cargo test --lib` 中可编译执行（实现前应为红：现状会排队 `set_focusable(false)`）
- [x] 1.2 新增 UT：运行期 `set_focusable(false)` 在桥未就绪时仍入队 — anchor: tao/src/platform_impl/ohos/window.rs::set_focusable（ut 模块）
  —— 函数名 `ut_runtime_set_focusable_still_queues_on_pending_window`；注册 pending 窗口后调用 `set_focusable(false)`，断言该窗口恰 1 条 deferred op；验证 = 用例通过（现状即应通过，锁定 API 不回退）
- [x] 1.3 更新既有断言：删除对 `plan.no_initial_focus` 的引用 — anchor: tao/src/platform_impl/ohos/window.rs::ut_creation_seed_always_on_top_holds_in_queue_before_ready, tao/src/platform_impl/ohos/window.rs::ut_creation_plan_default_attrs_produce_zero_seeds
  —— 默认属性"零播种"与 always_on_top 排队断言保留，仅去掉已删字段的断言行；验证 = 与 1.1/1.2 同批设备 UT 全绿

## 2. tao 创建期焦点映射回退

- [x] 2.1 删除 `CreationAttrPlan.no_initial_focus` 字段及其 PERSISTENT/gtk 对齐注释 — anchor: tao/src/platform_impl/ohos/window.rs::CreationAttrPlan
  —— 保留 fullscreen/maximized/always_on_top/decoration_flags/resize_by_drag 等既有字段与注释；验证 = `cargo check -p tao --target aarch64-unknown-linux-ohos`（或既有交叉检查脚本）零 error
- [x] 2.2 删除 `creation_attr_plan` 中的 `no_initial_focus: !attrs.focused` 赋值 — anchor: tao/src/platform_impl/ohos/window.rs::creation_attr_plan
  —— 验证 = 同上编译检查；`grep -n "no_initial_focus" tao/src` 零命中
- [x] 2.3 删除 `seed_creation_attrs` 的 `if plan.no_initial_focus { self.set_focusable(false) }` 重放 leg，原位替换为一次性 `[tao-ohos]` info 日志 — anchor: tao/src/platform_impl/ohos/window.rs::seed_creation_attrs
  —— 日志条件 `!attrs.focused`，含 window id 与"忽略/仍可聚焦/需要持久不可聚焦时创建后调 set_focusable(false)"；验证 = `grep -n "no_initial_focus\|set_focusable(false)" tao/src/platform_impl/ohos/window.rs` 仅剩日志文案/显式 API 自身引用，且日志位置不在任何 deferred 闭包内（代码级自检，见 design D2）
- [x] 2.4 清理失去指代的注释：`Window::new` 中 seed 说明、`set_focusable` 中 "creation-time no_initial_focus seed was permanently lost" 注释、`enqueue_deferred_window_op` 文档注释中的 "creation seeds (... focusable ...)" 列举 — anchor: tao/src/platform_impl/ohos/window.rs::Window::new, tao/src/platform_impl/ohos/window.rs::set_focusable, tao/src/platform_impl/ohos/window.rs::enqueue_deferred_window_op
  —— 注释改为描述"创建期 focused 不消费、显式 API 为唯一控制面"；验证 = 全文件 grep `no_initial_focus` 零命中，且 `enqueue_deferred_window_op` 注释不再把 `focusable` 列为创建期 seed
- [x] 2.5 转绿验证：设备 UT `--lib` 全绿（含 1.1-1.3 与既有 `ut_creation_seed_*`/`ut_deferred_seed_*`） — anchor: tao/src/platform_impl/ohos/window.rs（ut 模块）
  —— 交叉编译后 hdc 推送执行 `cargo test --lib`，0 failed；顺带确认默认属性零流量用例仍绿

## 3. 公开文档（tao + tauri）

- [x] 3.1 tao `WindowAttributes::focused` / `focusable` 平台行补 OHOS 披露 — anchor: tao/src/window.rs::WindowAttributes
  —— 现有 Android/iOS Unsupported 旁新增 OHOS 行：创建期 `focused` 忽略、窗口保持可聚焦、持久不可聚焦用运行期 `set_focusable`
- [x] 3.2 tauri facade 与配置文档补 OHOS 行 — anchor: tauri/crates/tauri/src/webview/webview_window.rs::WebviewWindowBuilder::focused, tauri/crates/tauri/src/window/mod.rs::WindowBuilder::focused, tauri/crates/tauri-utils/src/config.rs
  —— 覆盖 `focused()`（两处 facade）、deprecated `focus()`、`focusable()` 与配置 `focus`/`focusable` 字段；措辞统一为 design D4
- [x] 3.3 文档一致性检查 — anchor: 文档验证（无代码锚点）
  —— `cargo check -p tauri-utils` 通过；逐点 grep 确认 6 处文档均含 OHOS 行且不含"focused 持久映射"旧口径

## 4. 门禁验证（全 change）

- [x] 4.1 openspec 严格校验 — anchor: 文档验证（无代码锚点）
  —— `openspec validate ohos-window-focus-revert --strict` 通过
- [x] 4.2 OHOS 编译与回归 — anchor: tao / tauri（交叉检查与设备 UT）
  —— tao OHOS 交叉 `cargo check` 通过；tao 设备 UT `--lib` 全绿；tauri host `cargo check`（tauri、tauri-utils、tauri-runtime-wry）通过
- [x] 4.3 范围审计 — anchor: 三仓 grep（无代码锚点）
  —— tao 仓库 diff 仅含本 change 列出的文件；`git status` 无 schema.json/无关 churn；tauri 仓库新增本 change 目录（`openspec/changes/ohos-window-focus-revert/`），并在实现提交 `64f47b396` 同步修改了 3.2 的公开文档：`crates/tauri-utils/src/config.rs`、`crates/tauri/src/webview/webview_window.rs`、`crates/tauri/src/window/mod.rs`

## Workflow follow-up

> **归档后状态（2026-12-18 注）**：本 change 已归档（提交 `8b46eedf8`），live specs 已同步，实现已合入 PR；以下三条为归档时遗留的待办记录，均已完成：
- [x] 可选（非门禁）：用 D:/xuqiu/tauri-3.0/demos/focusdemo 重建 HAP，在 HAD-W24 复验"`focused(false)` 创建后数字键正常 + 窗口 Focusable:true"（无需改 demo 代码）。—— 2026-12-08 已用 demos/focusdemo 实测（默认 focused 正常；运行期 set_focusable(true) 后可达）
- [x] ship 阶段：用户确认后再 commit/push；PR 描述采用 design.md「PR 描述（回退原因）」小节，说明为何回退。—— 已推入 PR
- [x] 归档 change 并同步 live specs。—— 已完成（`8b46eedf8`）
