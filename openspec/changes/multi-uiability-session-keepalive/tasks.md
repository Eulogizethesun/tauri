# Implementation Tasks — multi-uiability-session-keepalive（方案 B）

按 design.md 五阶段交付。**Phase 0 门禁未 GO/CONDITIONAL 前不写产品代码**。
每阶段先跑单测/最小设备用例再进下一阶段；Phase 4 全量回归。
ArkTS 改动后一律清 `oh_modules` + CompileArkTS 缓存重建（R6）。
分支：`.option-b-ability` / `.option-b-tauri` / `.option-b-tao`（均 `multi-uiability-session-keepalive`）。

## 0. Phase 0 — 平台可行性真机门禁（Go/No-Go）

- [x] 0.1 在 `ohdev-git` 基线（或最小临时调试命令，不入库）构建 desktop 包并安装到 2in1 真机
      （12-23：examples/api desktop prod devtools，HAR=ohdev-git 0a98450b 干净基线，pid 36488）
- [x] 0.2 启动主窗口 + 创建 2 个独立 UIAbility 窗口；确认当前多实例基线正常
      （api1 9633 / api2 9649，CDP 点击可交互）
- [x] 0.3 仅对主 `UIAbilityContext` 调用 `terminateSelf()`（不扫尾独立窗口）
      （点主窗 ✕ → ExitRequested → AppControl terminateSelf → stage id=0 unregistered）
- [x] 0.4 E1：记录主 Ability `onDestroy`、存活窗口白屏/可点击/可拖动/可输入/插件调用表现
      （存活窗白屏、CDP 0 target、桥接会话死亡；见 design §11.2）
- [x] 0.5 E2：存活窗口前台可见 ≥ 20 分钟，记录进程存活、AMS prepare-terminate/ProcessMgr 日志、
      被回收准确时间与触发条件（失焦/最小化/锁屏/切后台/静置）
      （≥20min34s 存活，无 AMS 回收行；§11.3）
- [x] 0.6 E3：存活窗口最小化/失焦/遮挡后恢复行为（最小化→ZOrd -1、dock 卡片恢复、失焦存活；§11.4）
- [x] 0.7 E4：主 Ability 已销毁时再次 `startAbility` 主 Ability（桌面图标/深链）→ 新实例行为、
      want 参数、`onPrepareToTerminate`（新实例/新窗创建，但旧会话不可恢复、api3 白屏；§11.5）
- [x] 0.8 E5：存活独立窗口 `win.restore()`/`showWindow()` 前台化能力
      （基线应用层不可达；平台 dock 卡片可前台化；§11.6）
- [x] 0.9 E6：托盘/菜单栏/状态栏在无主 Ability 时系统表现
      （基线托盘随主会话移除；§11.7）
- [x] 0.10 E7：存活窗口 `windowWillClose`/`onPrepareToTerminate` 是否正常触发
      （死会话下 CloseDirectly 绕过拦截；§11.8）
- [x] 0.11 重复 3 次（含冷启动）记录最小存活时长；把结果与 hilog 摘录写入 design.md §11
      （3 轮冷启动：36488/42481/43597；§11.9）
- [x] 0.12 给出结论 GO / CONDITIONAL / NO-GO；NO-GO 停止并回报用户做产品决策
      （**GO**，§11.10；R1/OQ1 关闭）
- [x] 0.13 还原 0.1 的任何临时调试改动（如有）
      （无 ArkTS 临时调试改动；构建后还原 25 个 Cargo.toml 本地 path 与 ability.har 备份）

## 1. Phase 1 — openharmony-ability 会话交接 + Rust 主 stage 提升

### 1.1 ArkTS 会话与主指针

- [x] 1.1 `AbilityStageRegistry`：新增 `primaryWindowId` 与 `getPrimaryWindowId/Stage/Context/Window`；
      `unregisterStage(0, ...)` 提升存活已绑定独立 stage（优先聚焦，否则最小 id）；
      primary 独立 stage 销毁时重选；`getStage/Context(0)` 语义保持
- [x] 1.2 `WindowManager`：primary 访问器；`context` 随 primary 更新；
      `hasLiveUIAbilityWindows()`/`hasLiveUIAbilityWindowsExcluding(id)`/`promotePrimaryStage(id)`；
      `getAbilityContext(0)` 回退 primary；`getPrimaryWindow()`；`registerUIAbilityStage(0,...)` 重置
      primary=0
- [x] 1.3 `ProcessInitializer`：`rebindPrimaryContext(module, context, stage)`；
      `createSubWindowForModule` 使用当前映射；交接时不清 `lifecycleByModule`
- [x] 1.4 `ManagedWindowCreator`：`launchContext`/`ownerStage` 取 `ownerContext ?? primaryContext ??
      getStageContext(0) ?? fallback`
- [x] 1.5 `BridgeHostRegistry`：`rebindPrimary(sessionId, windowId, context, stage)`、
      `getPrimaryWindowId`；`beginClosing` 仅最终 teardown/显式退出调用；
      `teardownSessionIfEmpty`/协调器（幂等）
- [x] 1.6 `BridgeSessionHost`：`abilityContext` 可变/getter；`rebindPrimary`（更新 context +
      windowStage，按序投递 `window-stage-create` / `ui-context-ready`）；
      `getWindowForPlugin` 无组件时回退 `WindowManager.getPrimaryWindow()`；
      `getWindowStageForPlugin` 返回当前 primary stage
- [x] 1.7 `BridgeContexts`：`BaseBridgePluginContext.abilityContext` 动态 getter（委托 host）；
      `getWindowStage()`/`getWindow()` 动态
- [x] 1.8 `NativeAbility.onDestroy`：`hasSurvivors` 判定（入队前 + 执行时各一次）；
      交接路径 `handoffSession`（清主 stage → rebindPrimary → 通知 Rust promote → 只清本实例字段）；
      最终 teardown 路径保持现有语义；移除无条件 `terminateIndependentAbilityWindows`
- [x] 1.9 `NativeAbility.onWindowStageDestroy` + `destroyMainWindowStageForHandoff`：
      `onWindowStageDestroy` 同步检查 `hasLiveUIAbilityWindowsExcluding(0)` → 置 `handoffPending`
      且不 enqueue `destroyWindowStageIfActive`；`handoffSession` 为 `onWindowStageDestroy(0)` 唯一
      调用方；交接路径只 `clearWindowStage` + `onWindowStageDestroy(0)`，不调 `disposeAllRenders`
- [x] 1.10 `DefaultXComponent`/derive：新增 `dispose_window_render(window_id)` NAPI；交接兜底调
      `dispose_window_render(0)`；确认主组件 `releaseAttachment` 只释放自身 renderOwner；
      `BridgeSessionHost.detachComponent` 加 owner/generation epoch（交接时同步 claim/invalidate
      主组件，迟到 detach 为 no-op）；`rebindPrimary` 同时恢复 `uiContextReady` 与
      `uiContextLifecycleReady`
- [x] 1.11 `NativeWindowAbility`：`onDestroy`/`onWindowStageDestroy` 后调用
      `SessionTeardown.maybeFinalize()`（无存活 stage 时最终 teardown：`onAbilityDestroy` +
      `ability-destroy` + `releaseModuleBridges` + `forgetLifecycle` + 清 storage + dispose）；
      primary 独立 stage 销毁时重选 primary
- [x] 1.12 `createBridgeBindings` 的 `createSubWindow` 改**会话级静态分派**（D7 强制）：
      `BridgeHostRegistry` 按 `(sessionId, moduleName)` 查活跃会话（`isSessionActive`）并调用会话级
      coordinator；不依赖旧 `NativeAbility` 闭包，不重跑 `module.init`（R4/OQ7 关闭）
- [x] 1.13 `type.ets`：`OhosWindowStageEventCallback` 增加 `onPrimaryStagePromoted` 类型
- [x] 1.14 `AppControlPlugin`：新增 `close-ability` action（目标主/primary context，setTimeout(0)
      `terminateSelf`，不扫尾）；`terminate` 改 `terminateAllAbilityWindows()` + primary
      `terminateSelf`；`restart/hide/show/set-color-mode` 使用 primary context
- [x] 1.15 `WindowManager.terminateAllAbilityWindows()`：先终止非 primary stage，再 terminateSelf
      primary；超时（1500ms）/失败日志；与 `close-ability` 共用同一
      `terminatingAbilityWindows: Set<number>` 防重入守卫（加入/跳过规则一致）

### 1.2 Rust（crates/ability / derive / plugin-app-control）

- [x] 1.16 `lifecycle.rs`：新增 `on_primary_stage_promoted(window_id, native_window_id) -> bool`；
      派发具体事件 `PluginLifecycleEvent::PrimaryStagePromoted`（= `WindowStageCreated` +
      `UiContextReady` 语义，不合成 `AbilityCreated`，不重置 `session_active`/`session_claimed`/
      插件激活状态，不 emit `Event::WindowCreate`/`Event::Destroy`）；顺序 destroy → create →
      ui-context-ready；ArkTS 唯一调用点 = `handoffSession` 第 3 步 `rebindPrimary` 之后；鼠标观察
      绑定到 `window_id`；核对 `on_window_stage_create` 的 `observe_window_mouse(0, ...)` 是否需要
      参数化
- [x] 1.17 `session.rs`/`registry.rs`：确认主 Ability 销毁交接不触发 `release_bridge_session`/
      `AbilityDestroyed`/`close_active_bridge_runtime`；`WindowStageDestroyed` 只清
      `readiness.window_stage/ui_context`、不重置插件 `activated`；`PrimaryStagePromoted` 恢复
      readiness 后 `dispatch_main_thread_event`/`invokeSync` 可用；`clearWindowStage` 不通知 Rust
      生命周期（Rust `WindowStageDestroyed` 仅来自 `onWindowStageDestroy(0)`）
- [x] 1.18 `plugin-app-control`：`close-ability` 请求/响应类型与 `AppControlExt` 方法；
      `terminate` 语义/文档更新（进程级退出）
- [x] 1.19 derive：`dispose_window_render(window_id)` 生成函数（按 `ROOT_NODES` window_id 释放 +
      `release_render(owner)`）
- [x] 1.20 Rust 单测：promotion 后 readiness/session_active/事件序列；最终 teardown 幂等；
      close-ability/terminate 请求；`dispose_window_render` 只删目标窗口
- [x] 1.21 ArkTS LocalUnit 单测：交接保留会话、primary 切换/重选、动态 context/stage、最终
      teardown 幂等、terminateAll 顺序、重启检测；更新既有 1:1 独占测试
- [x] 1.22 最小设备验证（可用临时命令触发主 Ability terminate）：B-1/B-2/B-4/B-7 的会话存续面
      （白屏/交互/新建窗口/显式退出；12-23 真机 B-1/B-2/B-4/B-7 全过）

## 2. Phase 2 — tauri-runtime-wry 关窗/退出拆分 + tao 按需

- [x] 2.1 `tauri-runtime-wry`：`OhosCloseAction`/`ohos_close_action` 纯函数（含单测）
- [x] 2.2 `ohos_dispatch_close_ohos`：`CloseAbilityOnly` 分支（pending close + 调用 close-ability
      桥接，不 ExitRequested/exit_state/ControlFlow::Exit）；`ExitGate` 泛化到任意最后窗口；
      `DestroyWindow` 保持
- [x] 2.3 `ohos_main_window_close_gate` 泛化（最后窗口=任意类型），保持 prevent_exit 语义与
      `Destroyed` 顺序
- [x] 2.4 `ohos_initiate_close_ability_ohos`：调用 `AppControlExt::close_ability`（经
      `OpenHarmonyApp`）；同步失败清 pending + warn；异步失败 pending 带 `attempt_id` + 截止时间
      （5s TTL）到期清除（ArkTS 侧失败只记日志、无回发事件；仿照
      `ohos_clear_failed_destroy_guards`）
- [x] 2.5 系统销毁落点改为真实路径：系统 `WindowDestroy(0)` 经 tao `MainEvent::WindowDestroy` →
      `handle_window_destroy` → `CloseRequested`+`Destroyed` → runtime-wry `on_close_requested_ohos`
      （pending 分支）+ `on_window_close_ohos`（移除 store/registry、派发一次 Destroyed、`all_closed`
      判定、其他存活 → Noop）；`ohos_destroy_message_ohos` 仅处理 `Message::Window(id, Destroy)`，
      不重复 gate；`other_live_windows` 只计 UIAbility 根窗口（不计 Float/SubWindow）
- [x] 2.6 `on_window_close_ohos`/`ohos_all_closed_exit_predicate` 复核：主窗口 pending 回环支持、
      不重复 ExitRequested、`windows` 空兜底
- [x] 2.7 runtime-wry 单测：决策表、主窗口关+存活不退出、最后窗口（主/独立）退出/prevent、
      系统销毁主窗口+存活、Destroyed 一次（宿主 22 测试通过）
- [x] 2.8 `tauri/src/window/mod.rs`、`tauri/src/app.rs`：OHOS close/destroy/exit/ExitRequested/
      prevent_exit 文档与注释更新
- [x] 2.9 tao 核对（`.option-b-tao`）：`MainEvent::Input` window 0 假设、`handle_window_destroy`、
      `app.terminate` 目标；若最后一个 Ability 在 tao 下一次 `MainEvent` 前已被系统销毁，
      `with_main_thread_bridge` 报 "Synchronous bridge is not ready"（`session.rs:344-359`）且 tao 在
      `p.exit` 置位期间每轮重试 → 增加会话检查/按会话代际的有界重试（会话已释放时保留 `p.exit`
      待新会话接入；预算按 `session_generation` 计数，用尽后跳过 `app.terminate` 不锁终态）；仅在确认
      需要时改，附单测/设备验证（已确认需要：`TerminateAttempt::{Done,SessionGone,Retry,RetriesExhausted}` +
      `ut_terminate_attempt_reports_session_gone_without_active_session`）
- [x] 2.10 设备验证：B-1/B-4/B-5/B-6 完整走通（含 prevent_exit；12-24 真机全过）

## 3. Phase 3 — 插件分诊实现 + 重启恢复 + 深链

- [x] 3.1 按 design D11 清单逐项处理 ArkTS 插件：menu（`MenuPlugin`/`menu.ets` primary 重绑与
      预定义动作）、statusbar（`StatusbarPlugin`/`StatusBarUtils` 重新 claim 与点击恢复）、
      files/notification/system-state+NowPlaying/accessibility/account/resource/url/permission/
      updater/autostart/navigation/webview 的动态 primary 或 primary 窗口回退；clipboard/audio/
      fault-injection 核对无需改（已改：menu `showAbility`/退出执行器改 `restoreWindow`/`terminateAllAbilityWindows`、
      statusbar `onLifecycle('ui-context-ready')` 重绑 `addToStatusBar` + `iconClickHandler` 恢复 primary 窗、
      resource 重推 `resourceManager`、webview `get-url` 按 id 回退；其余逐项审计已用动态 primary 或无需改）
- [x] 3.2 Rust 侧插件主窗口假设核对（menu/statusbar/app-control/window/files 客户端
      `session_generation`/`is_active()` 在交接后保持有效；`tao` 焦点路由主窗口假设）（审计结论：
      `bind_generation` 对比 `session_generation` 会话创建时设定、交接不变；无 window-0 假设；
      tao 焦点按 window id 路由，无需改）
- [x] 3.3 `NativeAbility.onCreate` 活跃会话检测（D10）：在 `publishStorage("moduleName"/"loadMode")`
      与 `initializeSession`/`ProcessInitializer.initialize`/`WindowManager.init` **之前**判断
      （判据 = `findActiveSessionIdForModule` 存在或 `hasLiveUIAbilityWindows()`，**不用**
      `isInitialized()`）；不重复 `prepare/init`、不覆盖 `WindowManager.context`；跳过
      `loadWindowStageContent`；`restorePrimaryWindow()` + `terminateSelf()`（实现为
      `deferToExistingSession` + `setTimeout(0)` 二次校验 `recoverExistingSession`，竞态回退走正常
      初始化并重放 `deferredWindowStage`；LocalUnit 62/62 通过）
- [x] 3.4 深链/want：恢复路径写入 `latestWantUri`（或按 OQ3 处理）；不丢 URI（`deferToExistingSession`
      与 `onNewWant` 延迟分支均写 `setLatestWantUri`；事件转发按 OQ3 后续）
- [x] 3.5 `NativeWindowAbility` 恢复路径与活跃会话的交互核对（审计：独立窗恢复走
      `WindowManager.restoreWindow`，无新建 Ability；与 D10 无冲突）
- [x] 3.6 设备验证：B-3/B-8/B-9/B-10（12-24 真机全过：B-3 存活窗建/关独立窗+Float；B-8 重启动
      D10 恢复 primary 并 `terminateSelf`；B-9 深链进 D10 路径 URI 写 `latestWantUri`（OQ3）；
      B-10 window/menu/tray/statusbar 含真点托盘图标 `iconClickHandler` 恢复 primary 窗）

## 4. Phase 4 — 全量回归、文档与验收

- [x] 4.1 388 例 RunAll 全量回归（head 对比）——12-24 真机 `Total: 388 | Pass: 376 | Fail: 0 | Skip: 12`
      与基线 `e877382d8` 一致；3 个 UIAbility 派生用例保留实例不关闭，`zombieCloseTests` 前置 +
      残留实例 skip 守卫 + 确认弹窗抑制（详见 test-plan.md §4）；12-24 晚二轮全量复验仍
      `376/0/12`（`runall-demo-1224-phase4e.log`）
- [x] 4.2 手动套件（hypium）回归 ——12-24 全量 230 例 `PASS 199 / FAIL 22 / INFRA 9`；31 条非绿
      复验全部 PASS（环境自愈：通知权限/定位授权/定位总开关/hilog 级别；M27-03 ③ 按 30 分钟兜底
      口径改判据；M04 夹具+侧栏判位修；M01-07 随 Quit 修复 PASS；M14-08 暴露的 Quit 白屏真缺陷已修
      = 进程级退出闩锁 `BridgeHostRegistry.markProcessExiting()`，18:35 HAP 3/4 PASS；重启前被平台侧
      SCB `AppClientNotifier` 表满 50 条僵尸 pid 阻塞的 3 条在设备重启后复验全 PASS：M01-03 48.0s、
      M01-09 21.5s、M14-08 连跑 3 轮 23.6/23.9/23.5s）；debug 换装段 M15-02 三链全过；
      12-24 晚二轮全量复验（重启后）230 例 `229 过/0 失败/1 基建错`（M36-26 采样点基建错，单例
      复跑 PASS 22.4s），M15-02 三链全过（`hypium-runall-1224-r2.log`）
- [x] 4.3 Float 子窗口 + 多 UIAbility 既有设备用例回归 ——12-24 真机 M37-01..06 全部 PASS
- [x] 4.4 B-11 系统终止、B-12 长时间存活（≥20min）复验 ——12-24 真机通过（见 design.md §11.11）
- [x] 4.5 mobile 形态回归（确认无独立 UIAbility 窗口路径不受影响）——mobile 构建 + 设备回归通过
- [x] 4.6 文档：`doc/OHOS窗口遗留问题.md` 问题八/问题九更新（方案 B 实现与已知限制）、
      design.md §11 Phase 0 记录、openspec specs 同步 ——test-plan.md §4 / design.md §11.11 /
      问题九「验证」/ `openspec/specs/ohos-multi-uiability-session-keepalive/` 已回填
- [x] 4.7 代码审查 + 独立复核；用户验收 ——代码审查 + 独立复核已完成（11 项修复复核全过，
      无阻塞项，非阻塞项记入已知限制）；用户验收已确认（2026-12-25）
- [x] 4.8 汇总改动到分支（不 push / 不开 PR，除非用户明确要求）——三个工作树分支已提交：
      `.option-b-ability` `47665e70`（+ 前序 `f6f4423d`/`76a3c801`）、`.option-b-tao` `a12cfc75`
      （+ `db8676ab`）、`.option-b-tauri` `fa8b27594`（+ 前序 `62c022a41`..`fd13595cf`）；
      主仓（tauri/tao/wry/muda/tray-icon/window-vibrancy/plugins-workspace/openharmony-ability）
      构建补丁与 Cargo.toml path 切换已还原
