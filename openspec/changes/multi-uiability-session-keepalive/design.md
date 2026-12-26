# Design — multi-uiability-session-keepalive（方案 B）

> 2026-12-23。调研输入：openharmony-ability / tauri / tao 三仓代码走读 + 三个只读调研子
> agent（会话与窗口管理、tauri 关窗/退出链、插件主上下文耦合）+ 既有
> `multi-uiability-windows/design.md` 与 `doc/OHOS窗口遗留问题.md` 问题八/问题九。
> 分支：openharmony-ability `multi-uiability-session-keepalive`（worktree `.option-b-ability`）、
> tauri `multi-uiability-session-keepalive`（worktree `.option-b-tauri`）、
> tao `multi-uiability-session-keepalive`（worktree `.option-b-tao`）。

## 1. 背景

### 1.1 目标语义

多 UIAbility 窗口在系统层面是平等的 UIAbility 实例（`NativeAbility` 主窗口 id 0；
`NativeWindowAbility` 独立窗口 id > 0）。系统语义：`terminateSelf()` 只结束调用者自己，其他
UIAbility 实例继续存活。方案 B 要求 Tauri 应用也满足：

| 操作 | 期望结果 |
|---|---|
| 关闭任意一个窗口（含主窗口）且还有其他窗口 | 只关闭该窗口对应的 UIAbility 实例；其他窗口保持显示、可交互、可新建/关闭窗口、可调用插件 API |
| 关闭最后一个窗口 | 退出应用（现有 `ExitRequested` / `prevent_exit` 语义保留） |
| 显式退出应用（`app.exit()`、`request_exit()`、托盘退出、菜单退出） | 结束所有窗口/UIAbility 实例并退出 |
| 主窗口关闭后再次启动应用 | 见 D10：恢复并聚焦存活的提升主窗口；新主 Ability 自行 `terminateSelf()` |

### 1.2 当前实现（事实基线）

**主窗口关闭 = 退出应用**（`tauri-runtime-wry`）：
`ohos_dispatch_close_ohos` 对「registry main 且 OS window id == 0」走
`ohos_main_window_close_gate` → `ExitRequested` → `ohos_exit_gate_decision`
→ `TeardownAndExit` → 移除 store/registry、派发 `Destroyed`、`exit_state=true`、
`ControlFlow::Exit` → tao 在每个 `MainEvent` 派发结束时（`p.exit` 已置位）先
`dispatch_loop_destroyed_once`（`RunEvent::Exit` 先于 `app.terminate` 触发）再
`app.terminate(&env, 0)`（失败重试；`tao/src/platform_impl/ohos/event_loop.rs:1963-1995`）→ Rust
`AppControlExt::terminate` → `AppControlPlugin.ets` terminate（方案 A 会先
`WindowManager.terminateIndependentAbilityWindows()`）→ `ctx.terminateSelf()`（主 Ability）。
注意：显式退出时 `RunEvent::Exit` 会先于 `terminateAllAbilityWindows` 的终止动作发生。

**主 Ability 销毁 = 会话销毁**（`openharmony-ability` ArkTS + Rust）：
`NativeAbility.onDestroy` 无条件执行
`BridgeHostRegistry.beginClosing(sessionId)` → `notifyRuntimesDestroy`（Rust
`on_ability_destroy` → `AbilityDestroyed` → `close_active_bridge_runtime` + `Event::Destroy`）
→ enqueue `ability-destroy`（再次 `beginClosing` → `destroyWindowStageIfActive`（含进程级
`disposeAllRenders()` + `on_window_stage_destroy(0)`）→ `notifyBridgeLifecycle ability-destroy`
→ finally `releaseModuleBridges`（`disposeBridge` + `ProcessInitializer.forgetLifecycle`）→
`resetSessionState` → `BridgeHostRegistry.dispose(sessionId)`）。

**独立 UIAbility 窗口不持有会话**：`NativeWindowAbility` 只做 `hasPendingAbilityWindow` 认领、
`attachAbilityWindow`、关闭时 `requestWindowClose`/`unregisterUIAbilityStage`；其 `FloatPage` +
`DefaultXComponent` 使用主会话 `bridgeSessionId` 渲染（`renderWindow` 创建独立 render owner），
但不参与会话生命周期、不触发插件生命周期。

**Rust 会话是单例**：每个 native module 一个 `ActiveBridgeSession { owner, runtime }`；
`begin_bridge_session` 拒绝第二个活跃会话；`BridgePluginRegistryState` 的
`readiness{ability, window_stage, ui_context}`/`session_active` 是单份；`WindowStageDestroyed`
清空 window_stage/ui_context；`AbilityDestroyed` 清空 readiness 并停用全部插件；`Event::Destroy`
驱动 tao `LoopDestroyed` → `RunEvent::Exit`。

**关键单点**（本设计必须解耦）：
1. `NativeAbility.onDestroy` 的会话 teardown（含 `disposeAllRenders` 进程级清渲染）。
2. `BridgeSessionHost.abilityContext`（readonly，主 Ability 的 context）与 `windowStage`（仅主
   `NativeAbility.onWindowStageCreate` 写入）；`BaseBridgePluginContext` 构造时快照
   `abilityContext`。
3. `WindowManager.context`、`AbilityStageRegistry.unregisterStage(0)` 的 0 号提升逻辑
   （仅提升「未绑定」stage，已绑定独立 stage 不会被提升，导致主 stage 注销后
   `getStage(0)/getContext(0)/getMainWindow(0)` 为空）。
4. `ProcessInitializer.contextByModule/stageByModule/lifecycleByModule`（仅主 Ability 写入；
   `forgetLifecycle` 清空）。
5. `tauri-runtime-wry` 的「main id 0 关闭 = 退出」二选一判断与 `ohos_all_closed_exit_predicate`。
6. `AppControlPlugin` terminate 只 `terminateSelf()` 主/当前上下文。
7. `DefaultXComponent` 主窗口模式通过 `BridgeHostRegistry.attachComponent` 绑定
   `componentHost`（每 module 仅一个活跃 component）；独立窗口模式（`moduleName && windowId > 0`）
   走 `renderWindow` + `WindowManager.registerComponentRoot/UIContext`，不占 `componentHost`。

### 1.3 平台限制与已知实测（`doc/OHOS窗口遗留问题.md` 问题八/问题九）

| # | 限制/实测 | 对本方案的含义 |
|---|---|---|
| L1 | 主窗口 id 0 不能被应用 `destroyWindow` 销毁（`WindowPlugin.ets` 拒绝 `windowId === 0`） | 主窗口关闭只能通过**主 Ability `terminateSelf()`** 走系统销毁；不能复用 sub-window destroy 路径 |
| L2 | UIAbility 类型窗口没有窗口级隐藏 API（`set_visible(false)` 对 UIAbility kind 只打日志 no-op） | 不能「隐藏主窗口保留 Ability」替代关闭 |
| L3 | `hideAbility()` 在 PC/2in1 被拒（`The StartOptions check failed`） | 同上，主窗口关闭只能 terminateSelf |
| L4 | 绕过关闭拦截器让系统直接关主窗口会 ClearSession 直接杀进程（无 `ExitRequested`） | 主窗口关闭必须继续经过 `requestWindowClose` 拦截链；方案 B 在拦截链内改走 close-ability |
| L5 | 问题八实测：主 Ability 被 terminate 后，3 个存活独立 UIAbility 实例继续存活约 **11 分钟**，随后 AMS prepare-terminate 逐一回收（`ProcessMgr isLast:0/0/1`）；期间退出链重试 terminate 报 `Synchronous bridge is not ready` | **最高风险**：必须 Phase 0 真机门禁确认「存活窗口在前台/可见时能否持续存活」；若系统仍短时回收，方案 B 无可行形态，需回到产品决策 |
| L6 | 问题九实测：主 Ability 销毁后独立窗口白屏且进程残留约 11 分钟 | 白屏根因=会话被销毁；11 分钟与 L5 同源 |

## 2. Goals / Non-Goals

**Goals**
- G1 关闭主窗口且存在其他窗口时：主 Ability 正常 `terminateSelf()`，其余独立窗口不白屏、可交互、
  可继续使用 bridge/插件 API。
- G2 任意非最后窗口关闭只影响自身 UIAbility 实例；独立窗口关闭保持现有行为。
- G3 最后一个窗口关闭时退出应用，保留 `ExitRequested`、`prevent_exit` 语义与 `Destroyed` 事件。
- G4 显式退出应用终止全部 UIAbility 实例并退出（替代方案 A 的「主销毁时扫尾」）。
- G5 主 Ability 销毁后 ArkTS 会话/Rust bridge/插件实例/渲染根对存活窗口保持有效；主上下文与主
  WindowStage 可转移到存活 stage。
- G6 主 Ability 销毁后用户再次启动应用不崩溃、不重复初始化、不白屏（恢复聚焦存活主窗口）。
- G7 全部改动 `cfg(target_env = "ohos")` 隔离，不影响其他平台；ArkTS 只改 openharmony-ability。
- G8 既有 388 例 RunAll、手动套件、Float 子窗口路径零回归。

**Non-Goals**
- NG1 不改 mobile（无独立 UIAbility 窗口，维持 singleton 语义）。
- NG2 不把进程级插件（tray/global-shortcut/menu/statusbar/accessibility）per-ability 化。
- NG3 不引入每 Ability 多 Tauri Runtime/EventLoop。
- NG4 不实现「重启时新主 Ability 接管为新主窗口」（D10 仅恢复聚焦存活窗口；接管列为后续增强）。
- NG5 不恢复旧版 per-window Rust 会话 join 模型（`activeSessionForModules`/`sessionParticipants`
  等）；仅在重启路径做最小「已有活跃会话」检测。
- NG6 不改变退出码恒 0；不引入主线程 `block_on`/`recv_timeout`。
- NG7 不保证主 Ability 销毁后系统托盘/菜单栏等 app 级能力与主窗口时期完全等价（按 D11 降级/
  回退，真机验证记录限制）。

## 3. 硬约束

| # | 约束 | 依据 |
|---|---|---|
| HC-1 | ArkTS 系统调用只进 openharmony-ability；tauri/tao 经 bridge facade/NAPI 间接调用 | CLAUDE.md 铁律① |
| HC-2 | 所有改动 `cfg(target_env = "ohos")` 隔离，不影响 Windows/macOS/Linux；OHOS 的 target_os="linux" 依赖加 `not(target_env = "ohos")` | 铁律② |
| HC-3 | desktop 与 mobile 分别验证；mobile 路径不变 | 铁律③ |
| HC-4 | 主窗口关闭继续走 `requestWindowClose` 拦截链（禁止绕过导致 ClearSession 杀进程） | 问题九 L4 |
| HC-5 | 禁止主线程 `block_on`/`recv_timeout` 等待 ArkTS 回报；跨线程回调必须事件/TSFN 异步 | 既有铁律/坑 |
| HC-6 | 主 Ability 销毁交接时不得调用进程级 `disposeAllRenders()`；不得 `release_bridge_session` / `AbilityDestroyed` / `Event::Destroy`（仍有存活窗口时） | 问题九根因 + 本设计 |
| HC-7 | 显式退出前必须释放/终止所有 UIAbility stage，避免进程残留 ~11 分钟 | 问题八 |
| HC-8 | 会话最终 teardown 必须幂等，可被 `NativeAbility` 或最后一个 `NativeWindowAbility` 触发 | 竞态安全 |
| HC-9 | 不得在交接期间清空 `AppStorage`/存活窗口 LocalStorage 的 `bridgeSessionId` | 独立窗口渲染/插件依赖 |
| HC-10 | 新增/修改 NAPI 生命周期函数保持向后兼容（旧签名可忽略新参数或新增独立函数） | 跨仓版本 |

## 4. 架构基线（参与者与状态）

```
UIAbility 实例层（ArkTS）
  NativeAbility (主, 0) ──┐
  NativeWindowAbility (1..N) ──┤ 各自 WindowStage/UIAbilityContext，注册到
                              ▼
  WindowManager / AbilityStageRegistry（stages: Map<windowId, stage/context>，windowKinds，windows）
  ProcessInitializer（initialized，lifecycleByModule/contextByModule/stageByModule）
                              │
Bridge 会话层（ArkTS）
  BridgeHostRegistry（sessions: Map<sessionId, Map<module, BridgeSessionHost>>，
                      moduleOwners，windowIdBase）
  BridgeSessionHost（abilityContext, windowStage, pluginManager, componentHost, 生命周期队列）
                              │ NAPI / bridge callbacks
Rust 会话层（openharmony-ability）
  ActiveBridgeSession { owner, runtime }（每 module 单例）
  BridgePluginRegistryState（readiness, lifecycle_history, session_active, session_claimed）
  tao EventLoop / MainEvent（WindowCreate/WindowDestroy/Destroy/CloseRequested/PrepareToTerminate）
                              │
tauri-runtime-wry
  windows store, ohos_main_window_registry, ohos_pending_close, exit_state, control_flow
```

方案 B 的核心改动是：**会话（BridgeHostRegistry + Rust ActiveBridgeSession）的生命周期从「主
Ability 实例」改为「至少一个 UIAbility 实例存活」**；同时把「主上下文/主 WindowStage」从
「主 Ability 的固定属性」改为「指向某个存活 Ability 的可转移指针」。

## 5. Decisions

### D1 语义与状态机

窗口关闭分三类（`tauri-runtime-wry` 判定，见 D8）：

| 情形 | 关闭对象 | 会话/进程 | 事件 |
|---|---|---|---|
| 主窗口关闭，且还有其他存活窗口 | 主 Ability `terminateSelf()`（close-ability 动作） | 会话存续，主指针提升到存活 stage | `Destroyed`（主窗口）；**不** `ExitRequested`；**不** `ControlFlow::Exit` |
| 任意非最后独立窗口关闭 | 该 Ability `terminateSelf()`（现有 destroy-window 路径） | 会话存续 | `Destroyed`；不退出 |
| 最后一个存活的 UIAbility 根窗口关闭（主或独立；仅剩主 + Float 子窗口时关闭主窗口也属此类） | 退出 gate → `ExitRequested`（可被 `prevent_exit` 否决）→ 退出链终止全部 | 会话最终 teardown，进程退出 | `ExitRequested` → `ControlFlow::Exit` → `Exit` → `LoopDestroyed` |
| 显式退出（`app.exit`/`request_exit`/托盘退出） | 终止全部 UIAbility 窗口 + 主/提升上下文 `terminateSelf()` | 会话最终 teardown，进程退出 | 现有 `ExitRequested{code}` 路径 |
| 系统主动销毁（任务栏/Dock 关闭、AMS 回收、`onPrepareToTerminate`） | 系统决定；若只销毁主 Ability 且存活窗口在 → 按交接处理；若全部销毁 → 最终 teardown | 见 D3/D7 | 按现有系统回调 |

**主窗口关闭流程（方案 B）**：
1. 用户点主窗口 ✕（API 15+ `windowWillClose`）→ `WindowManager.requestWindowClose(0, win)` →
   关闭拦截器（`WindowPlugin`）→ Rust `dispatch_window_close_requested(0)` → tao
   `Event::WindowCloseRequested` → runtime-wry `on_close_requested_ohos(ctx, 0)`。
2. `WindowEvent::CloseRequested` 派发 + 回调；若被阻止 → 返回（窗口保留）。
3. `ohos_dispatch_close_ohos`：检测到还有其他存活窗口 → **不进入** `ohos_main_window_close_gate`；
   插入 `ohos_pending_close` 并调用新桥接动作 `close-ability`（目标 = 主 Ability，见 D8/D9）→
   `mainContext.terminateSelf()`。
4. 系统关闭主窗口 → ArkTS `NativeAbility.onWindowStageDestroy`（主 stage 通知）→ `onDestroy`
   （交接路径，D3-D7）→ Rust `on_window_stage_destroy(0)` → tao `MainEvent::WindowDestroy{0}` →
   runtime-wry `on_window_close_ohos`（pending close 回环）→ 移除主窗口 store/registry、派发
   `Destroyed`；`windows` 非空 → `ohos_all_closed_exit_predicate` 返回 `Noop`。
5. 存活窗口继续运行；主指针已提升（D4）；Rust readiness 已重新武装（D7）。
6. `terminateSelf` 失败处理：同步失败（桥接不可用等）→ 立即移除 pending close 并 warn（窗口保持，
   可重试）；异步失败（`terminateSelf()` reject / 窗口仍在）→ `ohos_pending_close` 条目带
   `attempt_id` + 截止时间（5s），到期由下一次 CloseRequested 或定时器清除（仿照
   `ohos_clear_failed_destroy_guards`，`tauri-runtime-wry/src/lib.rs:5817-5827`）；ArkTS 侧
   `terminateSelf` 失败只记日志、不回发事件，因此没有独立的失败事件通道，靠 TTL 兜底；避免陈旧
   pending 把下一次用户关闭误判为销毁回环（`lib.rs:5902-5955`、`6174-6240`）。

**最后窗口关闭流程**：复用现有 gate 决策，但「last window」判定泛化到任意存活的 UIAbility 根窗口（D8）。若最后
窗口是独立 UIAbility 窗口，先派发 `ExitRequested`（可 prevent），未阻止则走退出链终止全部实例。

### D2 Phase 0 — 平台可行性真机门禁（Go/No-Go，先于任何产品改动）

**目的**：验证 L5/L6 的 ~11 分钟回收是否因「无前台主 Ability / 窗口白屏不可交互」导致，还是
2in1 平台对「无主 Ability 进程」的硬回收。

**实验步骤（当前 `ohdev-git` 基线，临时调试命令，不入产品代码）**：
1. 构建 desktop 包安装到 2in1 真机；启动应用，主窗口 + 创建 2 个独立 UIAbility 窗口。
2. 通过临时调试动作只对主 `UIAbilityContext` 调用 `terminateSelf()`（**不**调用
   `terminateIndependentAbilityWindows`；不改其他代码）。
3. 记录：
   - E1：主 Ability `onDestroy` 是否触发？存活窗口是否白屏/可点击/可拖动/可输入/可调用插件
     （临时命令）？
   - E2：存活窗口保持前台/可见 ≥ 20 分钟，进程是否存活？hilog 是否出现 AMS
     prepare-terminate/`ProcessMgr isLast`？被回收的准确时间与触发条件（失焦/最小化/锁屏/切后台/
     静置超时）？
   - E3：存活窗口最小化/失焦/被遮挡后再恢复，行为如何？
   - E4：主 Ability 已销毁时再次 `startAbility` 主 Ability（桌面图标/深链）→ 新主 Ability 是否
     创建？其 `onCreate/onWindowStageCreate/onPrepareToTerminate` 表现？want 参数？
   - E5：对存活独立窗口调用 `win.restore()`/`showWindow()` 能否前台化？
   - E6：托盘/菜单栏/状态栏在无主 Ability 时的系统表现。
   - E7：存活窗口上 `windowWillClose` / `onPrepareToTerminate` 是否仍正常触发？
4. 重复 3 次（含冷启动后），记录最小存活时长与触发条件。

**判定规则**：
- **GO**：主 Ability 正常 `terminateSelf` 后，存活窗口在前台/可见（含正常交互）下可存活 ≥ 20 分钟，
  且无立即白屏/失活/崩溃。→ 进入 Phase 1。
- **CONDITIONAL**：仅在特定条件（如窗口可见且前台）下存活，切后台/最小化即被系统回收。→ 记录
  为已知限制（用户最小化全部窗口后系统可回收，属平台行为），进入 Phase 1；产品文档明示。
- **NO-GO**：存活窗口被立即/分钟级回收或无法交互。→ 停止实现，回产品决策（保留方案 A 或改为
  「有独立窗口时拒绝关闭主窗口」）。

**Phase 0 结论写入**：本文件 §11 记录实测数据、hilog 摘录与结论（GO/CONDITIONAL/NO-GO）。

### D3 会话生命周期 = 参与者（ArkTS）

**参与者定义**：`WindowManager.stages` 中仍存活的 UIAbility stage（主 id 0 或独立 id > 0，且不在
`terminatingAbilityWindows`/销毁流程中）。Float 子窗口不独立构成参与者（依附于所属 UIAbility）。
**存活性判定唯一定义**：`hasLiveUIAbilityWindows*`（ArkTS）与 runtime `other_live_windows`（D8）都只
统计**存活的 UIAbility 根窗口**；Float/SubWindow 子窗口是所属 UIAbility 的附属，不计入。所属
UIAbility stage 终止时，系统一并销毁其 Float 子窗口（每个子窗口各自收到 `WindowDestroy` →
runtime 清理 store/registry 并派发一次 `Destroyed`）。仅剩主窗口 + Float 子窗口时关闭主窗口 →
无存活独立 UIAbility stage → 最终 teardown / `ExitGate`（两侧判定一致）。

**`NativeAbility.onDestroy` 分流**：
```
onDestroy():
  acceptingLifecycle=false; generations++; detach observer/display; unregisterOwnedWindowStage()
  const sessionId = this.bridgeSessionId
  const hasSurvivors = sessionId != "" && WindowManager.hasLiveUIAbilityWindowsExcluding(0)
  if (hasSurvivors) → enqueue("ability-destroy-handoff", () => handoffSession(sessionId))
  else            → 现有路径：beginClosing → notifyRuntimesDestroy → enqueue("ability-destroy",
                    destroyWindowStageIfActive → notifyBridgeLifecycle ability-destroy →
                    releaseModuleBridges → resetSessionState → dispose(sessionId))
```
注意：`hasSurvivors` 在 enqueue 执行时**再次检查**（异步队列期间存活窗口可能已关闭）。

**`onWindowStageDestroy` 与交接的先后（系统先调 `onWindowStageDestroy` 再调 `onDestroy`）**：
当前 `NativeAbility.onWindowStageDestroy()`（`NativeAbility.ets:633-658`）同步递增
`windowStageGeneration`、调用 `BridgeHostRegistry.invalidateWindowStage`（同步置
`uiContextReady/windowStageReady=false` 并 `cancelCallsWithMissingContext()`，
`BridgeSessionHost.ets:440-453`），随后 enqueue `destroyWindowStageIfActive`
（`NativeAbility.ets:660-681`：`clearWindowStage` + 进程级 `disposeAllRenders()` +
`lifecycle.windowStageEventCallback.onWindowStageDestroy(MAIN_WINDOW_ID)`）。该 queued op 会先于
`onDestroy` enqueue 的交接 op 执行。方案 B 改动：
- `onWindowStageDestroy` 同步检查 `WindowManager.hasLiveUIAbilityWindowsExcluding(0)`：存在存活独立
  stage → 置 `handoffPending = true`，**不** enqueue `destroyWindowStageIfActive`（同步 invalidate
  与主组件释放照常）；无存活 → 走现有路径。
- `handoffSession` 是 `onWindowStageDestroy(0)`（Rust `on_window_stage_destroy(0)`）的唯一调用方；
  `destroyMainWindowStageForHandoff()` 只做 `clearWindowStage` + `onWindowStageDestroy(0)`，
  绝不调用进程级 `disposeAllRenders()`（HC-6）。
- `rebindPrimary` 必须同时恢复 `uiContextReady` 与 `uiContextLifecycleReady`（抵消 invalidate 的置 false）。

**`handoffSession(sessionId)` 步骤（按序）**：
1. 选择提升目标 `survivor`：优先当前聚焦且存活的独立 stage；否则按 windowId 升序第一个存活 stage
   （确定性）。`WindowManager.promotePrimaryStage(survivorId)`（D4）。
2. 只清主窗口 stage（不进程级清渲染，D6）：
   - 主组件 `DefaultXComponent` 正常销毁（ArkUI 回收页面时 `releaseAttachment` →
     `disposeRender(mainRenderOwner)` + `BridgeHostRegistry.detachComponent`）；兜底按 window 0
     清理 render owner（D6）。
   - `BridgeHostRegistry.clearWindowStage(sessionId, module)`（`BridgeSessionHost.ets:400-438`：
     仅在主组件已被 claim 时投递 `ui-context-destroy`；始终向 ArkTS 插件投递
     `window-stage-destroy`；**不**通知 Rust 生命周期；不置 `closing`）。
   - `lifecycle.windowStageEventCallback.onWindowStageDestroy(MAIN_WINDOW_ID)`（Rust
     `on_window_stage_destroy(0)` → `WindowStageDestroyed` + `Event::WindowDestroy{0}`，tao 驱动
     主窗口 Destroyed）。
3. 重新绑定主指针到 survivor：
   - `BridgeHostRegistry.rebindPrimary(sessionId, survivorId, survivorContext, survivorStage)`：
     更新每个 `BridgeSessionHost` 的 primary context/stage，并执行等价 `setWindowStage` 的插件
     `window-stage-create` 投递；若 survivor 窗口已有自身 UI context/component roots（独立窗口
     模式），视为 ui-context 就绪。
   - `ProcessInitializer`：`rememberLifecycle(module, lifecycle, survivorContext)` +
     `bindStage(module, survivorStage)`（保持 `lifecycleByModule` 不变）。
   - `WindowManager.context = survivorContext`；`AbilityStageRegistry` primary 指针已切换。
   - 通知 Rust `on_primary_stage_promoted(survivorId, survivorNativeWindowId)`（D7）重新武装
     readiness 与鼠标观察。
4. 清理本 Ability 实例字段但**不清会话共享状态**：`this.bridgeSessionId=""`、
   `this.moduleRuntimes=[]`、`clearSessionNativeMouseTracked(this session)`?（鼠标追踪按
   session/module/window 维度，保留 survivor 的；只清 window 0 的）——**不得**清
   `AppStorage.bridgeSessionId`、不得 `ProcessInitializer.forgetLifecycle`、不得
   `disposeBridge`、不得 `BridgeHostRegistry.dispose`。
5. 若步骤 1-3 期间最后一个存活 stage 也进入销毁：`NativeWindowAbility.onDestroy` 会调用
   `BridgeHostRegistry.teardownSessionIfEmpty()`（D3 最终 teardown），交接步骤检测会话已
   closing/disposed 时中止并不重复清理（幂等）。

**最终 teardown（会话无参与者时）**：
由以下任一路径触发，统一入口 `SessionTeardown.finalize(sessionId)`（新模块或
`BridgeHostRegistry` 静态协调器；ArkTS 单线程 + 幂等标志）：
- 主 `NativeAbility.onDestroy` 且无存活独立窗口（现有路径）。
- 最后一个 `NativeWindowAbility.onDestroy`（`unregisterUIAbilityStage` 后 `stages` 为空）：
  - 用 `ProcessInitializer.getLifecycles()`（会话存续期间仍保留）对每个 module 调用
    `windowStageEventCallback.onAbilityDestroy()`（Rust `on_ability_destroy` → `AbilityDestroyed`
    → `close_active_bridge_runtime` + `Event::Destroy`）。
  - `notifyBridgeLifecycle(ability-destroy)`（经 `BridgeHostRegistry` 会话，若仍有 host）。
  - `releaseModuleBridges`（`disposeBridge(bridgeOwner)`）+ `ProcessInitializer.forgetLifecycle`。
  - 清 `AppStorage`/LocalStorage `bridgeSessionId`（若仍是本会话）；`BridgeHostRegistry.dispose`。
- 显式退出路径（D9）：terminate 动作完成终止全部 stage 后由最后销毁的 Ability 触发上述流程；
  进程退出前不强制等待 ArkTS teardown（`LoopDestroyed` → `RunEvent::Exit` 已先行）。

**独立窗口 `NativeWindowAbility.onDestroy` 改动**：在现有 `unregisterUIAbilityStage(windowId, stage)`
后调用 `SessionTeardown.maybeFinalize()`：若 `WindowManager` 已无任何存活 UIAbility stage 且
存在活跃 session（`BridgeHostRegistry.findActiveSessionIdForModule` 或 `ProcessInitializer` 有
lifecycle）→ 执行最终 teardown。若仍有其他 stage（主或其他独立）→ 无操作；若被销毁的是当前
primary 独立 stage，`AbilityStageRegistry` 需重新选择 primary（D4）。

### D4 主指针模型（ArkTS）

**术语**：`primaryWindowId` = 会话当前默认 Ability/WindowStage 的托管 windowId。主 Ability 存活时
为 0；主 Ability 销毁后提升为某个存活独立窗口 id（> 0）。**不把独立 stage 改名/改 id 为 0**（避免
窗口 id 与 tauri/OS id 混淆、避免 `destroy-window` 0 号拒绝误伤）。

- `AbilityStageRegistry`：
  - 新增 `primaryWindowId: number`（默认 0）、`getPrimaryWindowId()`、`getPrimaryStage()`、
    `getPrimaryContext()`、`getPrimaryWindow()`。
  - `unregisterStage(0, ...)`：若存在存活的已绑定独立 stage（`uiAbilityStages` 中 id > 0 且
    `activeAbilityStages` 包含其 stage），把 `primaryWindowId` 设为选中 survivor（优先聚焦，否则
    最小 id）；**保留**该独立 stage 的原 id 条目；不再走旧的「仅提升未绑定 stage」分支。
  - `unregisterStage(wid > 0, ...)`：若 `wid === primaryWindowId` 且仍有其他 stage → 重新选择
    primary（优先聚焦/最小 id）；若 `wid === 0` 且无 survivor → `primaryWindowId = -1`（无主）。
  - `getStage(0)/getContext(0)/getMainWindow(0)`：语义保持「window id 0 的 stage」；新增
    `getPrimary*` 供内部/插件使用。`getContextForWindow(win)` 等按实际 stage 查找不变。
  - `isStageCurrent(windowId, stage)`：0 号只在主 stage 存在时 true；primary 查询用
    `isPrimaryStageCurrent` 或按 primaryWindowId 查询。
- `WindowManager`：
  - `this.context` 在 `registerUIAbilityStage(0, ...)` 与 primary 切换时更新为 primary context；
    `getContext()` 返回 primary context（不再可能指向已销毁主 Ability）。
  - 新增 `getPrimaryWindowId()`、`getPrimaryWindow()`、`getPrimaryStage()`、
    `getPrimaryContext()`、`hasLiveUIAbilityWindows()`、`hasLiveUIAbilityWindowsExcluding(id)`、
    `promotePrimaryStage(windowId)`。
  - `getAbilityContext(0)`：主 stage 存在时返回主 context；主 stage 不存在时回退返回
    `getPrimaryContext()`（插件/旧代码用 0 表示「主上下文」时仍可用；窗口操作不要传 0 表示
    survivor）。`getAbilityContext(wid > 0)` 保持按 id 查 stage context。
  - `getWindow(0)` 保持严格按 0 号查（主窗口销毁后 undefined）；新增 `getPrimaryWindow()` 给
    需要「某个可用的应用主窗口」的调用方（D11）。
  - `requestWindowClose(windowId, targetWindow)` 的 close interceptor session 过滤保持不变
    （会话未销毁，`ownsManagedWindowId` 对存活窗口仍为 true）；0 号窗口关闭由主 Ability 路径处理。
  - `registerUIAbilityStage(0, ...)`（重启后新主 Ability 或原主 Ability 重新创建 stage）：重置
    `primaryWindowId = 0`，`context = context`。
- `ProcessInitializer`：新增 `rebindPrimaryContext(moduleName, context, stage)`（更新
  `contextByModule/stageByModule`，保留 lifecycle/independentAbility）；`createSubWindowForModule`
  使用这些映射，确保主 Ability 销毁后从存活窗口新建 Float/独立窗口仍用存活 context 调
  `startAbility`。
- `ManagedWindowCreator.createAbilityWindow` 中 `launchContext = owner?.ownerContext ??
  this.host.getStageContext(0) ?? this.host.getFallbackContext()` 改为使用 `ownerContext ??
  host.getPrimaryContext() ?? getStageContext(0) ?? fallback`，避免取到已销毁主 context。
- `WindowManager.restoreWindow(primaryWindowId, {focus:true})` 用于重启恢复（D10）；独立
  UIAbility 窗口的 `win.restore()` 可用（`restoreWindow` 对 UIAbility kind 走 `win.restore()`）。

### D5 插件上下文动态绑定

问题：`BridgeSessionHost.abilityContext` 为 readonly 且 `BaseBridgePluginContext` 构造时快照
`this.abilityContext = host.abilityContext`；主 Ability 销毁后插件实例持有的 context 已失效。
`BridgeSessionHost.windowStage` 仅主 Ability 写入；`getWindowStageForPlugin()` 在无 stage 时抛错。
`componentHost` 仅主窗口组件绑定；`getWindow()` 返回主窗口组件 window。

改动：
- `BridgeSessionHost`：
  - `abilityContext` 改为可变（或拆成 `private primaryAbilityContext` + getter），新增
    `getPrimaryAbilityContext()`；`rebindPrimary(context, windowStage)` 在 lifecycleQueue 内原子
    更新 `abilityContext` + `windowStage`，并投递 `window-stage-create`（与 `setWindowStage` 相同
    的插件生命周期），保持 `abilityReady`/`uiContextReady` 语义（见下）。
  - `getWindowStageForPlugin(pluginId)` 返回当前 `windowStage`（交接后为 survivor stage）。
  - `getWindowForPlugin()` / 组件 window 解析：`componentHost` 无活跃组件（主窗口已销毁）时回退
    到 `WindowManager.getPrimaryWindow()`；有活跃组件时保持组件 window（兼容主窗口期行为）。
  - `uiContextReady` 在交接后：survivor 窗口有自己的 UIContext 与 component roots（独立窗口
    模式未走 `attachComponent`），`rebindPrimary` 在 lifecycleQueue 内按序投递
    `window-stage-create` → `ui-context-ready`，并将 `uiContextReady = true`、
    `uiContextLifecycleReady = true`（抵消 `onWindowStageDestroy` 同步 invalidate 的置 false）；
    确保 `requires: ["ui-context"]` 插件可继续被调用；Rust 侧对应 `on_primary_stage_promoted`（D7）。
  - `attachComponent`/`detachComponent`：主组件销毁（`detachComponent`，`BridgeSessionHost.ets:294-337`）
    同步置 `uiContextReady = false`、投递 `ui-context-destroy`、调用
    `notifyRustLifecycle("ui-context-destroy")`。ArkUI 页面回收时机不保证早于交接 op，故
    `detachComponent` 必须带 owner/generation epoch 校验（交接时同步 claim/invalidate 主组件，
    类似 `invalidateWindowStage`，`BridgeSessionHost.ets:440-453`）：迟到的旧主组件 detach 成为
    no-op，不得在 `rebindPrimary` 之后把 readiness 翻回 false。
- `BridgeContexts.ets`：
  - `BaseBridgePluginContext.abilityContext` 改为 getter（委托 host 当前 primary context）；或
    在 `BridgeCallContextImpl` 每次调用时读取 host 当前 context。
  - `getWindowStage()` 继续委托 `host.getWindowStageForPlugin(pluginId)`；`getWindow()` 走动态
    回退。
  - 插件实例无需重建（`CLAIMED_PLUGIN_INSTANCES` 不变），避免状态丢失。
- `BridgeHostRegistry`：
  - 新增 `rebindPrimary(sessionId, windowId, abilityContext, windowStage)`（遍历 session 下
    hosts）与 `getPrimaryWindowId(sessionId)`。
  - `findActiveSessionIdForModule`、`ownsManagedWindowId`、`isSessionWindowActive` 逻辑不变
    （会话未关闭）。
  - `beginClosing` 只在最终 teardown 或显式退出时调用；交接路径绝不调用。
- 插件侧逐项分诊见 D11（待调研报告返回后填写/核对）。

### D6 渲染清理按窗口

- `NativeAbility.destroyWindowStageIfActive()` 当前在 `clearWindowStage` 后对每个 module 调用
  `runtime.module.disposeAllRenders()`（进程级清空全部 render root，含独立窗口）。方案 B：
  - 事实：`crates/derive/src/lib.rs` 生成的 `ROOT_NODES` 已按 **window_id** 建索引（主窗口 0，
    独立窗口 `render_window` 传入的 windowId）；`dispose_render(owner)` 只删 owner 匹配的条目并
    `release_render(owner)`；`dispose_all_renders()` 删除 0 号与全部其他条目。`surfaces.rs` 的
    `release_render_by_owner(owner)` 已按 owner 映射 window_id 并清理该窗口几何缓存/输入状态。
  - 交接路径调用 `destroyMainWindowStageForHandoff()`：执行 `clearWindowStage` +
    `onWindowStageDestroy(0)`，**不调用** `disposeAllRenders()`；主窗口渲染由 ArkUI 页面销毁时
    `DefaultXComponent.releaseAttachment` → `nativeModule.disposeRender(renderOwner)` 释放；
  - 兜底：derive 新增 NAPI `dispose_window_render(window_id: u32)`（按 `ROOT_NODES` 的 window_id
    删除该条目并 `release_render(owner)`），交接时只调用 `dispose_window_render(0)`（幂等：条目
    已删则无操作）；不触碰其他 windowId 的渲染根。
  - 最终 teardown 仍可调用 `disposeAllRenders()`（此时无存活窗口，安全）。
- 独立窗口关闭仍由 `DefaultXComponent` 的 `nativeSubWindow` 分支 `disposeRender(renderOwner)` 清理；
  其 `WindowManager.unregisterComponentRoot/UnderlayComponentRoot` 不变。

### D7 Rust 会话与生命周期

**原则**：`ActiveBridgeSession`/`BridgePluginRegistryState.session_active` 在仍有存活窗口时保持
活跃；主 Ability 销毁只意味着「主窗口（window 0）的 stage 销毁 + 主指针转移」，不是会话结束。

- **`NativeAbility` 交接时不调用**：`notifyRuntimesDestroy`（`on_ability_destroy`）、
  `releaseModuleBridges`（`disposeBridge` → `release_bridge_session`）、`notifyBridgeLifecycle
  ability-destroy`、`BridgeHostRegistry.dispose`。
- **主窗口 stage 销毁仍调用**：`lifecycle.windowStageEventCallback.onWindowStageDestroy(0)` →
  `dispatch_window_stage_destroyed(0)`（现有：清 0 号几何缓存、`WindowStageDestroyed`、
  `Event::WindowDestroy{0}`）。Rust `dispatch_lifecycle(WindowStageDestroyed)`
  （`crates/ability/src/bridge/registry.rs:253-334`）只清 `readiness.window_stage/ui_context`，
  **不**重置插件 `activated`（只有 `AbilityCreated` `:256-261` / `AbilityDestroyed` `:312-317`
  会重置）；这是可接受且必要的「主窗口已销毁」信号。注意 ArkTS `clearWindowStage`
  （`BridgeSessionHost.ets:400-438`）只通知 ArkTS 插件（`window-stage-destroy`），**不**通知 Rust
  生命周期——Rust 侧 `WindowStageDestroyed` 只来自 `onWindowStageDestroy(0)`。
- **新增具体事件 `PluginLifecycleEvent::PrimaryStagePromoted`**（`crates/ability/src/bridge/registry.rs`
  与 ArkTS 类型同步；语义 = `WindowStageCreated` + `UiContextReady`，不合成 `AbilityCreated`，
  不重置 `session_active`/`session_claimed`/插件激活状态，不重放 `lifecycle_history` 重置）：
  - ArkTS 唯一调用点：`handoffSession` 第 3 步 `rebindPrimary` 之后（经 `lifecycleQueue` 串行投递）。
  - 顺序固定为 **destroy → create → ui-context-ready**：① 交接前 `onWindowStageDestroy(0)` 已发
    `WindowStageDestroyed`（清 0 号 readiness）；② `rebindPrimary` 投递 `window-stage-create`
    （`WindowStageCreated` 语义：置 `readiness.window_stage=true`）；③ 再投递 `ui-context-ready`
    （置 `readiness.ui_context=true`）。`dispatch_main_thread_event`（`registry.rs:219-245`）与
    `invokeSync`（`BridgeSessionHost.ets:517-551`）要求 `ability`/`window_stage`/`ui_context` 均
    就绪，故 ③ 完成前不得放行插件调用。
  - 新增 NAPI 回调 `on_primary_stage_promoted(window_id: i64, native_window_id: Option<i32>) -> bool`
    （`lifecycle.rs` 的 `OhosWindowStageEventCallback` 增加字段，ArkTS `ApplicationLifecycle` 类型
    同步）。
  - 重新绑定鼠标观察：`observe_window_mouse(window_id, native_window_id)`（替换/扩展当前
    `on_window_stage_create` 硬编码 `observe_window_mouse(0, native_window_id)`；现有
    `on_window_stage_create` 是否也参数化见改动清单）。
  - **不** emit `Event::WindowCreate`（避免 tao/tauri 误认为新建主窗口）；**不** emit
    `Event::Destroy`。
- **Rust 插件对主窗口的依赖**：`PluginLifecycleEvent::WindowStageCreated` 当前不带 window_id；
  Phase 1 保持事件形态，但 Rust 插件若在 `on_lifecycle(WindowStageCreated)` 内通过 main-thread
  bridge 调用 ArkTS 插件操作 window 0，会落到已销毁的主窗口。处理：
  - 调研报告 D11 列出的 Rust 侧主窗口假设；Phase 1 优先在 ArkTS 插件侧对 windowId 0 做
    「0 → primary」回退（仅限明确语义为「应用主窗口」的插件动作），或让 Rust 插件使用
    `WindowManager.getPrimaryWindowId()` 查询到的 id（经桥接参数传递）。
  - 若范围过大，Phase 1 将相关进程级插件（menu/statusbar/tray）在主窗口销毁后降级为 no-op 并
    记录已知限制，后续 Phase 补全。最终范围以 D11 分诊为准。
- **最终 teardown**：最后一个 Ability 销毁时调用 `on_ability_destroy`（Rust `AbilityDestroyed` →
  `close_active_bridge_runtime` + `Event::Destroy`）→ tao `LoopDestroyed` → `RunEvent::Exit`；
  或显式退出链先 `app.terminate`（AppControl terminate → `release_bridge_session` 后进程退出）。
  两条路径幂等（`release_bridge_session` owner 匹配；`on_ability_destroy` 已有 `session_active`
  守卫）。
- **`window_creation` / waker / `OHOS_MAIN_THREAD_ENV`**：均进程级静态，不随主 Ability 销毁清空；
  存活窗口新建 Float/独立窗口继续使用（`NativeModuleLoader` 缓存 module 对象仍在）。
  **强制方案（Phase 1 必做，不再是开放问题）**：`BridgeBindings.createSubWindow` 当前闭包检查
  `this.acceptingLifecycle / this.bridgeSessionId / this.abilityGeneration`
  （`NativeAbility.ets:416-486`，stale 检查 `:455-459`）；`onDestroy` 置 `acceptingLifecycle=false`
  并递增 generation（`:748-791`），且 `module.init` 不可重跑（`crates/ability/src/app/session.rs:398-434`
  拒绝第二个活跃会话；derive `init` `crates/derive/src/lib.rs:173-201` 调 `attach_bridge_session`）。
  → 把 `createSubWindow` 分派改为**会话级静态绑定**：`BridgeHostRegistry` 按
  `(sessionId, moduleName)` 查活跃会话（`isSessionActive`）并调用会话级 coordinator 创建窗口，
  `NativeAbility` 实例只负责初始化与 teardown；不依赖旧 Ability 闭包，也不在交接后重跑
  `module.init`。R4/OQ7 由此关闭。

### D8 tauri-runtime-wry 关窗/退出拆分

**状态**：`windows: HashMap<WindowId, Window>`, `ohos_main_window_registry: HashMap<WindowId,bool>`
（bool=UIAbility kind）, `ohos_pending_close: HashSet<WindowId>`, `exit_state: (AtomicBool,
AtomicBool)`（`.0` = 去重锁存，`.1` = 该锁存来自已被接受的 `PrepareToTerminate` 探测、其
`requestWindowClose(0)` 关闭握手尚未落定；`control_flow`）。探测接受后仅当**主窗口**
（`registry_says_main && os_window_id == Some(0)`）的 `CloseRequested` 被窗口级 `prevent_close`
否决，才撤销两个字段（`ohos_revert_tentative_exit_on_close_veto(exit_state, is_main_window)`），
之后关主窗口仍按 `CloseAbilityOnly` 处理而不是 `ExitGate`；其他窗口的否决与探测握手无关，不动锁存。
若握手一直未落定（回环 `CloseRequested` 被在途 close-ability 忽略，或 `requestWindowClose` 返回
false）而系统确认最后一个窗口已销毁，all-closed 兜底识别 `.0 && .1` 的暂定锁存：清 `.1` 并置
`ControlFlow::Exit`（探测已派发过 `ExitRequested`，不重复派发）。其余确认/终态写者清 `.1`。

**判定函数**（新纯函数，便于单测）：
```
enum OhosCloseAction { ExitGate, CloseAbilityOnly, DestroyWindow }
ohos_close_action(
  registry_says_main: bool,
  os_window_id: Option<i64>,
  other_live_windows: bool,
  exit_in_flight: bool,
) -> OhosCloseAction
```
- `!other_live_windows` → `ExitGate`（最后窗口：泛化 gate 到任意窗口，保持 `prevent_exit`）。
- `other_live_windows && registry_says_main && os_window_id == Some(0)`：
  - `exit_in_flight == true` → `ExitGate`（把主窗口关闭并入已在进行中的 teardown，沿用现有
    `ProceedTeardown` 语义，不重复 ExitRequested）。
  - 否则 → `CloseAbilityOnly`（主 Ability `terminateSelf`，不退出）。
- 其余（独立 UIAbility / SubWindow，非最后窗口）→ `DestroyWindow`（现有
  `ohos_initiate_destroy_ohos`）。`exit_in_flight` 不改变这一类：`PrepareToTerminate` 探测已锁
  `exit_state` 但主窗口随后被 `prevent_close` 保留时，关闭非主窗口仍只销毁该窗口（基线行为），
  不会整进程退出；只有关闭最后窗口或主窗口才走 gate。该否决同时撤销暂定 `exit_state`
  （见上），所以之后再关主窗口也恢复为 `CloseAbilityOnly`。
- **`other_live_windows` 定义（与 D3 存活性判定一致）**：只统计 `windows` store 中**其他存活的
  UIAbility 根窗口**（主窗口/独立 UIAbility 窗口），且排除 `ohos_pending_close` 中正在关闭的窗口
  （`ohos_live_window_ids_excluding_pending`；`PrepareToTerminate` 主交接探测用同一口径）；
  Float/SubWindow 子窗口是所属 UIAbility 的
  附属，不计入（与 `hasLiveUIAbilityWindows*` 同口径）。所属 UIAbility stage 终止时系统一并销毁其
  Float 子窗口：每个子窗口各自收到 `WindowDestroy` → runtime 清理 store/registry 并派发一次
  `Destroyed`。仅剩主窗口 + Float 子窗口时关主窗口 → 无存活独立 UIAbility stage → `ExitGate`。

**`ohos_dispatch_close_ohos`**：
- 若 `CloseAbilityOnly`：
  - 若 `ohos_pending_close_take(window_id)` 已有 → 说明已发起关闭，直接返回/或按回环处理。
  - 插入 `ohos_pending_close(window_id)`，调用新桥接动作 `close-ability`（D9）——目标：主
    Ability 的 `UIAbilityContext.terminateSelf()`（经 `WindowPlugin`/`AppControl` 新 action；
    fire-and-forget，避免主线程 block）。
  - 不派发 `ExitRequested`，不改 `exit_state`/`control_flow`，不派发 `Destroyed`（等系统
    WindowDestroy(0) 回环）。
  - 失败回退：若桥接调用同步失败（如会话不可用），立即移除 pending close 并记录 warn（窗口保持，
    可重试）；若 `terminateSelf()` 异步失败（reject/窗口仍在），pending 条目带 `attempt_id` +
    截止时间（5s），到期由下一次 CloseRequested 或定时器清除；ArkTS 侧失败只记日志、不回发
    事件，没有 `close-ability-failed` 通道，靠 TTL 兜底（同 D1 步骤 6；仿照
    `ohos_clear_failed_destroy_guards`，`lib.rs:5817-5827`），避免陈旧 pending 把下一次用户关闭
    误判为销毁回环（`lib.rs:5902-5955`、`:6174-6240`）。
- 若 `ExitGate`：
  - `ohos_main_window_close_gate` 泛化：不再硬编码 `registry_says_main && os == Some(0)` 条件
    进入；对任意最后窗口生效。决策：
    - `Cancel`（prevent_exit）→ 什么都不动（现有行为）。
    - `ProceedTeardown`/`TeardownAndExit` → 移除该窗口 store/registry、派发 Destroyed、
      `exit_state=true`、`ControlFlow::Exit`。随后 tao 退出链 `app.terminate` → terminate 全部
      （D9）。注意：若最后窗口是独立 UIAbility 窗口，其 Ability 此时尚未终止；退出链的
      AppControl terminate 必须能终止它（见 D9）。
- 若 `DestroyWindow` → 现有 `ohos_initiate_destroy_ohos`。

**系统驱动销毁的真实落点（非 `ohos_destroy_message_ohos`）**：
- 系统 `WindowDestroy(0)`（`terminateSelf` 回环或系统关窗）经 tao `MainEvent::WindowDestroy` →
  `handle_window_destroy`（`tao/src/platform_impl/ohos/event_loop.rs:1032-1052`、`:1864-1880`）→
  `CloseRequested` + `Destroyed` → runtime-wry `on_close_requested_ohos`
  （`tauri-runtime-wry/src/lib.rs:5519-5538`、`:5902-5955`：命中 `ohos_pending_close` 时走
  `on_window_close_ohos` 回环分支）+ `on_window_close_ohos`（`:5540-5576`、`:6174-6240`：移除
  store/registry、派发一次 `Destroyed`、`all_closed` 判定；其他窗口存活 → Noop）。
- `ohos_destroy_message_ohos`（`:6250-6274`）只处理 tauri 内部 `Message::Window(id, Destroy)`，
  系统驱动销毁**不**经过它；不改其语义，仅核对它不再对 `ExitGate` 场景重复 gate。
- `CloseAbilityOnly` 场景下若系统先销毁主窗口（未经用户点击）：`on_close_requested_ohos` 的
  pending 分支同样适用（pending 已存在或按回环处理）；`ExitGate` 场景保持现有 gate；
  `DestroyWindow` 场景保持现有 initiate destroy。
- **`on_window_close_ohos`**：保持 `ohos_all_closed_exit_predicate(windows.is_empty(),
  exit_state)` 作为兜底（若因竞态最后窗口由系统销毁而未经过 gate，仍触发一次 ExitRequested +
  Exit）。D8 的 gate 泛化后，正常路径在最后窗口 CloseRequested 时就已决定退出；此兜底不应重复
  派发（`exit_state` 去重）。
- **主窗口 pending close 清理**：`on_window_close_ohos` 需支持主窗口（当前 `on_close_requested_ohos`
  对 pending close take 后调用它）。确保 `windows.get(0)` 的 `inner.window_id()==Some(0)` 不导致
  重复 gate。
- **`is_ui_ability_main`（kind-based）**：保持用于 `set_maximizable/minimizable/closable/hide`
  的 OHOS 限制；不影响本判定（本判定用 registry + OS id 0）。
- **`Destroyed` 事件**：主窗口在系统销毁回环（或 gate）时派发一次；不得提前派发导致应用误以为
  窗口已销毁但 Ability 仍存活。

### D9 退出目标与显式退出

**新桥接动作 `close-ability`**（openharmony-ability 插件层）：
- 位置：`plugins/window` 或 `plugins/app-control` 新增 action（建议 `app-control` 的
  `close-ability`，请求带 `windowId` 或 `target: "main"`；Rust 侧 `AppControlExt` 或
  `WindowExt` 暴露；tao/runtime-wry 经 `OpenHarmonyApp` 调用）。禁止 tauri/tao 直接调 ArkTS。
- ArkTS 实现：解析目标（默认主/当前 primary 的 `UIAbilityContext`），`setTimeout(0)` 中调用
  `context.terminateSelf()`（与现有 terminate 分支同款逃逸 NAPI 重入）；**不**调用
  `terminateIndependentAbilityWindows()`。
- 目标选择：主 Ability 存活 → `WindowManager.getAbilityContext(0)`；主已销毁（理论上不会收到
  主窗口 close）→ `getPrimaryContext()`。若目标 context 不存在 → 返回错误（runtime 侧 warn 并
  清 pending）。

**显式退出 / 最后窗口退出**：
- `AppControlPlugin.terminate` 是**同步** `MainThreadSyncBridge` handler
  （`crates/plugin-app-control/src/lib.rs:187`；`AppControlPlugin.ets:131-156` 用 `SyncPluginBase` +
  `setTimeout(0)` 逃逸重入），由 tao `app.terminate` 在 Rust 侧同步调用；**必须保持
  fire-and-forget，不能改成 `await`**。改造：`terminate` handler 内发起
  `WindowManager.terminateAllAbilityWindows()`（返回 Promise，内部在 `setTimeout(0)` 执行）并立即
  返回 Ok。
  - `terminateAllAbilityWindows()`（新方法，`WindowManager.ets`）：枚举 `stages.getLiveStageIds()` 所有
    存活 stage，顺序逐一 `terminateAbilityWindow(wid, true)`：先终止除「当前 primary」外的所有
    stage，最后对 primary context `terminateSelf()`；每一步（含 primary）各设 500ms 步超时，
    超时释放终止占位（`terminatingAbilityWindows`）并继续下一步，外层 1500ms 兜底只保证返回的
    Promise 落定；循环结束后若仍有存活且已注册的 stage（终止失败、超时或被并发 `closeAbility`
    占位而跳过），直接 `SessionTeardown.finalize` 当前会话，避免显式退出留下存活会话。
    等价于方案 A 的 `terminateIndependentAbilityWindows()` 但包含 0 号主 stage 与提升后的 primary。
  - **共享防重入守卫**：`terminateAllAbilityWindows` 与 `close-ability` 共用同一个
    `terminatingAbilityWindows: Set<number>`（`WindowManager` 级），加入/跳过规则一致；显式退出
    时若某 stage 已被 `close-ability` 加入集合则跳过，避免并发重复 terminate。
- `NativeAbility.onDestroy`：移除无条件 `terminateIndependentAbilityWindows()`（方案 A 的
  `NativeAbility` 兜底只应在「系统主动销毁主 Ability 且我们决定退出应用」时触发；普通主窗口
  关闭走交接）。若系统 `onPrepareToTerminate` 未被阻止导致主 Ability 销毁，**不扫尾**存活独立
  窗口（系统终止主 Ability 不等于用户关闭主窗口；若系统随后终止它们，各自走独立销毁/最终
  teardown；E7 实测系统关闭单个独立 Ability 只影响该 Ability）。
- 退出链与边界：
  - `ControlFlow::Exit` → tao 在每个 `MainEvent` 派发结束时（`p.exit` 已置位）先
    `dispatch_loop_destroyed_once`（`RunEvent::Exit` 先于 `app.terminate`）再
    `app.terminate(&env, 0)`（失败重试，`event_loop.rs:1963-1995`）→ `AppControl terminate` →
    `terminateAllAbilityWindows()` 终止所有存活 stage → 进程自然退出。
  - `app.terminate` 在 `setTimeout(0)` 发出后即返回 `Ok`，tao 置 `terminated=true` 不再重试
    （`event_loop.rs:1984`）；ArkTS 侧 terminate 失败不会被重试——可接受，超时兜底 1500ms。
  - `app.exit`（0 窗口时也成立）：`Message::RequestExit`（`lib.rs:5611-5638`）派发 `ExitRequested`
    并置 `exit_state`/`ControlFlow::Exit`，不依赖 windows store。
  - 若最后一个 Ability 在 tao 下一次 `MainEvent` 运行 `app.terminate` 之前已被系统销毁
    （`on_ability_destroy` 释放会话 → `Event::Destroy`），`with_main_thread_bridge` 报
    "Synchronous bridge is not ready"（`crates/ability/src/app/session.rs:344-359`）；tao 在
    `p.exit` 置位期间会对每个后续 `MainEvent` 重试——task 2.9 增加有界重试/终态检查（会话已
    释放或窗口全无即停止重试）。
- `cleanup_before_exit` / `RunEvent::Exit`：最后窗口退出经 gate 时，gate 内先派发 `Destroyed`
  再 `ControlFlow::Exit`；`LoopDestroyed` 后 `RunEvent::Exit`；显式退出时 `RunEvent::Exit` 先于
  `terminateAllAbilityWindows` 的终止动作发生（见上）。保持该顺序。

### D10 重启恢复策略

**触发**：主窗口已关闭（会话存活、primary 为独立窗口）后，用户点击桌面图标/托盘恢复/深链等
启动主 Ability → 新 `NativeAbility` 实例 `onCreate`。

**检测**：`NativeAbility.onCreate` 在 `publishStorage("moduleName"/"loadMode")`
（`NativeAbility.ets:219-221`）与 `initializeSession`（`:233-363`，内部先调
`ProcessInitializer.initialize`，`ProcessInitializer.ets:194-218` 又调 `WindowManager.init`）**之前**
判断：`BridgeHostRegistry.findActiveSessionIdForModule(requestedModules[0])` 存在 **或**
`WindowManager.hasLiveUIAbilityWindows()`。**不得**用 `ProcessInitializer.isInitialized()` 作判据
（`forgetLifecycle` 不重置 `initialized`，`NativeAbility.ets:52-58`，终态后仍为 true）。

**策略（Phase 1）**：
- 若检测到活跃会话：本 Ability 不调用 `publishStorage`/`ProcessInitializer.initialize`/
  `WindowManager.init`（`WindowManager.init` 在 `!hasStage(0)` 时会覆盖 `context`，
  `WindowManager.ets:161-168`）/`BridgeHostRegistry.prepare`/`module.init`；设置
  `deferredToExistingSession = true`；在 `onWindowStageCreate` 或 `onCreate` 末尾（`setTimeout(0)`）
  调用 `WindowManager.restorePrimaryWindow()`（对 primary 独立窗口 `win.restore()`/
  `restoreWindow(primaryId, {focus:true})`），随后 `this.context.terminateSelf()`。
- `onWindowStageCreate` 不加载页面内容（避免白屏闪窗）：若 `deferredToExistingSession`，跳过
  `loadWindowStageContent`/`registerUIAbilityStage(0,...)`；直接 `terminateSelf`。
- 深链/`want.uri`：新主 Ability 的 `want.uri` 在恢复路径中可写入会话 `setLatestWantUri` 或转发
  `onNewWant` 给存活会话（Phase 1 至少不丢：调用
  `BridgeHostRegistry.setLatestWantUri(sessionId, uri)`；事件转发列为后续增强/OQ）。
- **不采用**：新主 Ability 接管为新主窗口（需要 Rust 侧为既有会话重建 tauri 主窗口 + 新 NAPI
  绑定，复杂且非用户当前诉求；列为后续增强 OQ）。
- 竞态：若检测到活跃会话后、terminateSelf 前最后一个独立窗口也关闭 → 会话 teardown；新主
  Ability 的 terminateSelf 仍安全；或者新主 Ability 可以正常初始化成为新会话（在检测时
  re-check 会话是否仍活跃，不活跃则走正常初始化）。

### D11 插件主上下文耦合分诊

> 依据第三个调研子 agent 的全量清单（ArkTS 核心/插件、Rust 桥接/客户端、tauri/tao/muda/tray-icon/wry）
> 整理。所有 ArkTS 插件实例都由主 Ability 的 `BridgeHostRegistry.prepare` 创建，均持有
> `BridgePluginContext.abilityContext`（构造时快照的主 Ability context）与 `getWindowStage()`/
> `getWindow()`（主 WindowStage/主组件窗口）。方案 B 下会话与插件实例**不销毁**（D3），
> 因此关键是把「快照的主 context/stage」变成「动态 primary」（D5），而不是重建插件。

**总原则**：
1. 语义为「应用主窗口/主上下文」的调用 → 改用动态 primary（`host.getPrimaryAbilityContext()`、
   `WindowManager.getPrimaryWindow()/getPrimaryStage()/getPrimaryContext()`）。
2. 语义明确只针对 0 号主窗口、且主窗口不存在时无法成立的 API（`destroy-window(0)` 拒绝、
   `hide-ability` PC 被拒）→ 保持原有限制/返回明确错误。
3. 进程级能力（tray/menu/statusbar）→ 依赖「会话存活 + primary 重绑」而非新会话重建；
   若平台侧（statusBarManager 等）在 primary 变更后需要重新 claim，则按下列清单重绑；
   仍不可行则降级 no-op 并记入已知限制（Phase 0 E6 / B-10 实测）。
4. Rust 侧因为 `ActiveBridgeSession` 保持存活、`session_active` 不重置（D7），
   `MenuClient`/`StatusBarClient`/`AppControlClient`/`WindowClient`/`FilesClient` 的 `is_active()`
   继续为 true，`muda`/`tray-icon` 的 `active_menu_client`/`active_statusbar_client` 缓存命中，
   **不需要**走「新会话懒重建」路径；只需核对 readiness（D7 `on_primary_stage_promoted`）与
   事件 sender 不丢。

**ArkTS 插件逐项分诊**：

| 插件 | 主上下文/主窗口耦合点 | 方案 B 处理 |
|---|---|---|
| `ohos.app-control` | `restart`/`set-color-mode` 用 `abilityContext.getApplicationContext()`；`terminate` 用 `ctx.terminateSelf()`；`hide/show-ability` 用 `ctx` | D9：新增 `close-ability`（primary context `terminateSelf`，不扫尾）；`terminate` 改 `terminateAllAbilityWindows()` + primary `terminateSelf`；其余经动态 `context.abilityContext` 走 primary |
| `ohos.window` | `isAbilityMainWindow` 比对 `context.getWindowStage().getMainWindowSync()`；`destroy-window` 拒绝 id 0；`isSessionWindowActive(context.sessionId, id)`；`resolveTargetWindowAfterIntake` 0→`context.getWindow()` | D5 动态 `getWindowStage()/getWindow()`；`isAbilityMainWindow` 改用 `WindowManager.isUIAbilityMainWindow`/primary 判定（不再依赖主 WindowStage 存在）；id 0 拒绝保持；`sessionId` 存活不变；`set-window-icon` 主窗口分支用 primary context |
| `ohos.menu`（`MenuPlugin.ets` + `menu.ets`） | `onInstall` `bindWindow(0, context.getWindow(), context)`；`resolveWindow("main"/"0")`→`context.getWindow()`；`PredefinedActionExecutor` 用 `hostContext.terminateSelf()`；预定义动作 `getLastInteractedWindow() ?? getFocusedWindow() ?? getWindow(MAIN_WINDOW_ID)` 与 `getAbilityContext(MAIN_WINDOW_ID)`；`closeWindow` id 0→`hideAbility`；`showAbility` 用 `this.context.startAbility` | 主窗口销毁后 `bindWindow(0)` 需重绑到 primary 窗口（D5 `rebindPrimary` 后 `window-stage-create` 触发 `MenuPlugin` 重新 `bindWindow`，解析 0/"main" 走 `getPrimaryWindow()`）；`PredefinedActionExecutor` 的 `terminateSelf` 改为走 D9 退出/close-ability 语义（关闭当前/最后窗口，不因主窗口关闭误杀存活窗）；`closeWindow(0)` 保持 hide 限制或改为 primary 窗口语义；`showAbility` 用 primary context 启动主 Ability（走 D10 恢复） |
| `ohos.statusbar`（`StatusbarPlugin.ets` + `StatusBarUtils.ets`） | `statusBarManager.addToStatusBar(abilityContext)`、`claimStatusBarOwner`、`removeFromStatusBar` 均用主 `abilityContext`；`StatusBarUtils` 模块级全局 `activeOwner/activePluginContext/abilityContext`，`iconClickHandler` 用 `abilityContext.startAbility(want)` 再 `invokeNativeSync("icon-click")`；`onDispose` 移除状态栏项 | 会话不销毁则 `onDispose` 不触发；`abilityContext` 改为动态 primary（`claimStatusBarOwner`/`addToStatusBar` 在 primary 变更后重新 claim + 重新 add，由 D5 `rebindPrimary` 回调驱动）；`StatusBarUtils` 的 `abilityContext` 重绑为 primary（`startAbility` 主 Ability 走 D10）；E6/B-10 实测状态栏项在无主 Ability 时是否保持可见，若平台强制移除则降级为已知限制 |
| `ohos.files` | `resourceManager`、`DocumentViewPicker(abilityContext[, parent])`、`parentWindowId===0 ? context.getWindow()`、`open-file`/`reveal-in-dir` 用 `abilityContext.startAbility` | D5 动态 getter；parent 0 → primary 窗口（`getWindowForPlugin` 回退） |
| `ohos.notification` | `requestEnableNotification(context.abilityContext)`；wantAgent `START_ABILITY` 用 `abilityContext.abilityInfo` | 动态 primary；wantAgent 仍指向主 Ability 元素名（重启走 D10 恢复） |
| `ohos.system-state` / `NowPlayingController` | `bundleCodeDir`/`resourceManager`/`createAVSession(abilityContext)`；`context.isActive()` | 动态 primary；`createAVSession` 在 primary 变更后重建（或 application context，Phase 3 核对）；`isActive()` 语义改为会话活跃（D3） |
| `ohos.accessibility` | `abilityInfo.bundleName`、`config.fontSizeScale` | 动态 primary（信息基本静态） |
| `ohos.account` | `AuthenticationController(abilityContext)`、`loginWithHuaweiID`、`performLogout` | 动态 primary（需要存活 UIAbility context） |
| `ohos.resource` | `onInstall` 推送 `abilityContext.resourceManager` 给 Rust | D5 重绑时重新推送 primary 的 `resourceManager`（或 `getApplicationContext().resourceManager`） |
| `ohos.url` | `abilityInfo.name`、`abilityContext.openLink` | 动态 primary |
| `ohos.deep-link` | `getInitialWantUri()/getLatestWantUri()`（来自主 Ability want） | D10 恢复路径 `setLatestWantUri`；初始 URI 保持会话级（Rust `release_bridge_session` 才清） |
| `ohos.permission` | `context.getWindow().getUIContext().getHostContext()` 回退 `context.abilityContext` | D5 动态 `getWindow()`（回退 primary）+ primary context |
| `ohos.updater` | `checkAppUpdate(abilityContext)`、`showUpdateDialog(abilityContext)` | 动态 primary |
| `ohos.autostart` | `abilityContext.startAbility(settings want)` | 动态 primary |
| `ohos.navigation` | `bindWindow(0, context.getWindow())`；`pluginContext.getWindow()` 作为 mainWindow | 同 menu：`rebindPrimary` 后重绑 primary 窗口 |
| `ohos.webview` | `WebviewWindowBinding` `MAIN_WINDOW_ID`、`pluginContext.getWindow()`（id 0）；id>0 已用 `WindowManager.getWindow(id)` | 0 号绑定走 primary 窗口；webview 实例归属存活窗口的宿主 UIContext（交接时主窗口 webview 随主组件销毁，存活窗口 webview 保留） |
| `ohos.clipboard` / `ohos.audio` / `ohos.fault-injection` | 仅 `requires=["ability"]` 或 `isActive()` | 会话存活即可，无需改动 |

**ArkTS 核心耦合点（已确认，对应 §6.1）**：
- `AbilityStageRegistry.unregisterStage(0)` 当前提升逻辑只考虑 `activeAbilityStages` 中不在
  `uiAbilityStages` 的未绑定 stage，而独立 `NativeWindowAbility` 都已绑定 → 永不提升。D4 改为
  显式 `primaryWindowId` 模型并允许已绑定独立 stage 被选为 primary。
- `WindowManager.this.context` 仅在 `init`/`registerUIAbilityStage(0)`/promotion 更新；主 stage 注销
  后变 stale → D4 随 primary 更新。
- `ManagedWindowCreator` 的 `getStage(0)`/`getStageContext(0)`/`getFallbackContext()` 回退 → D4
  primary 回退（避免 `"WindowStage not set"`）。
- `ProcessInitializer.forgetLifecycle` 删除 `stageByModule/contextByModule/independentAbilityByModule`
  → 仅最终 teardown 调用；交接时 `rebindPrimaryContext` 重写映射（D3/D4）。
- `PluginBase.attachContext` 禁止同一插件实例跨会话 host 复用：方案 B 不重建 host/插件实例，
  只更新既有 host 的 context/stage，规避该限制。

**Rust 侧核对点**：
- `with_active_bridge_session`/`begin_bridge_session`：会话保持存活，不触发
  `AbilityDestroyed`/`release_bridge_session`（D7）。
- `MenuSessionState`/`StatusBarSessionState`/`AppControlSessionState` 的 `session_generation` 与
  `bind_generation` 校验：主 stage 提升不改变 generation，客户端保持有效。
- `tauri` `window/mod.rs` 菜单 `ohos_menu_client()`、`menu/mod.rs auto_refresh_menubar`、
  `tray/mod.rs` 单托盘、`muda`/`tray-icon` 缓存：会话存活即 `is_active()` true，无需懒重建。
- `wry` 每次调用经 `OpenHarmonyApp::bridge()` 解析活跃会话：会话存活即可继续操作存活窗口 webview。
- `tao` `spawn_set_app_theme` 用 `AppControlClient::new(app)`：会话存活可用；`PrepareToTerminate`
  仅主 Ability 触发（D1/D8 改为仅主窗口关闭，不退出）。

### D12 与方案 A 的关系

- 方案 A 的 `WindowManager.terminateIndependentAbilityWindows()` 扩展为
  `terminateAllAbilityWindows()`，仅在**显式退出**与**最后窗口退出链**使用。
- `NativeAbility.onDestroy` 不再调用 terminateIndependentAbilityWindows（普通主窗口关闭交接）；
  显式退出路径先终止所有 stage 再由最后销毁触发最终 teardown。
- PR #187 已关闭；本方案在 `multi-uiability-session-keepalive` 分支独立实现，不依赖方案 A
  未提交工作区改动（可复用其 terminate 实现思路，但按本设计改造）。

## 6. 改动清单（按仓库）

### 6.1 openharmony-ability — ArkTS

| 文件 | 改动 |
|---|---|
| `native_ability/src/main/ets/ability/NativeAbility.ets` | `onDestroy` 分流交接/最终 teardown；`destroyMainWindowStageForHandoff`（不 `disposeAllRenders`）；`onCreate` 活跃会话检测（D10）；移除无条件扫尾；`notifyBridgeLifecycle` 仅最终 teardown；`createBridgeBindings` 的 `createSubWindow` 改会话级静态分派（D7，强制）；`publishStorage` 交接时不清理共享 `bridgeSessionId` |
| `native_ability/src/main/ets/ability/NativeWindowAbility.ets` | `onDestroy`/`onWindowStageDestroy` 后调用 `SessionTeardown.maybeFinalize()`；primary 独立窗口销毁时触发 primary 重选；`onCreate` 检测活跃会话时走恢复路径（而非 `restoreApplication` 启动新主 Ability 形成重复实例？评估） |
| `native_ability/src/main/ets/bridge/BridgeHost.ets` | 新增 `rebindPrimary`、`getPrimaryWindowId`、`teardownSessionIfEmpty`/协调器；会话生命周期与会话参与者绑定；`dispose` 仅最终 teardown |
| `native_ability/src/main/ets/bridge/BridgeSessionHost.ets` | `abilityContext` 可变/主上下文 getter；`rebindPrimary`（windowStage + 插件 `window-stage-create` + ui-context 就绪）；`getWindowForPlugin` 回退 primary；`attachComponent/detachComponent` 与交接顺序配合 |
| `native_ability/src/main/ets/bridge/BridgeContexts.ets` | `BaseBridgePluginContext.abilityContext` 动态 getter；`getWindowStage()/getWindow()` 动态 |
| `native_ability/src/main/ets/window/AbilityStageRegistry.ets` | `primaryWindowId` 与 `getPrimary*`；`unregisterStage(0)` 提升存活已绑定独立 stage；primary 独立 stage 销毁时重选；`getStage/Context(0)` 语义保持 |
| `native_ability/src/main/ets/window/WindowManager.ets` | primary 访问器；`context` 随 primary 更新；`hasLiveUIAbilityWindows*`；`terminateAllAbilityWindows()`（替代/扩展 `terminateIndependentAbilityWindows`）；`getAbilityContext(0)` 回退 primary；`requestWindowClose`/拦截器会话过滤复核 |
| `native_ability/src/main/ets/window/ManagedWindowCreator.ets` | `launchContext`/`ownerStage` 取 primary 回退；`attachAbilityWindow`/独立窗口注册与 primary 提升兼容 |
| `native_ability/src/main/ets/ability/ProcessInitializer.ets` | `rebindPrimaryContext(module, context, stage)`；`forgetLifecycle` 仅最终 teardown 调用；`createSubWindowForModule` 用当前映射 |
| `native_ability/src/main/ets/components/DefaultXComponent.ets` | 主组件销毁/交接路径确认 `disposeRender` 只释放自身 renderOwner；不触发进程级清理 |
| `native_ability/src/main/ets/ability/type.ets` | `OhosWindowStageEventCallback`/`ApplicationLifecycle` 增加 `onPrimaryStagePromoted` 类型声明（若走 NAPI 回调） |
| `plugins/app-control/src/main/ets/AppControlPlugin.ets` | 新 `close-ability` action；`terminate` 改 terminateAll + primary terminateSelf；`restart/hide/show/set-color-mode` 用 primary context |
| `plugins/window/src/main/ets/WindowPlugin.ets` | 核对/调整 `context.abilityContext`/`getWindowStage()` 动态读取；`destroy-window` 0 号拒绝保持；session active 检查保持 |
| 其他插件（D11 逐项分诊） | `plugins/menu/MenuPlugin.ets` + `menu.ets`（primary 重绑 `bindWindow`、预定义动作不误杀存活窗）；`plugins/statusbar/StatusbarPlugin.ets` + `StatusBarUtils.ets`（动态 primary 重新 claim 状态栏项、点击恢复走主 Ability）；`plugins/files`、`plugins/notification`、`plugins/system-state`+`NowPlayingController`、`plugins/accessibility`、`plugins/account`、`plugins/resource`（重绑时重推 `resourceManager`）、`plugins/url`、`plugins/permission`、`plugins/updater`、`plugins/autostart`、`plugins/navigation`、`plugins/webview` 的动态 primary/primary 窗口回退；`clipboard`/`audio`/`fault-injection` 无需改 |
| `native_ability/src/test/LocalUnit.test.ets` | 更新/新增会话交接、primary 提升、最终 teardown、重启恢复、终止全部 stage 等单测（现有 1:1 独占语义测试按新模型调整） |

### 6.2 openharmony-ability — Rust

| 文件 | 改动 |
|---|---|
| `crates/ability/src/lifecycle.rs` | `OhosWindowStageEventCallback` 新增 `on_primary_stage_promoted(window_id, native_window_id)`；`on_window_stage_create` 鼠标观察参数化（或新函数内处理）；主 Ability 销毁不再无条件 `on_ability_destroy` 由 ArkTS 调用方决定（ArkTS 只在最终 teardown 调用） |
| `crates/ability/src/app/session.rs` | `dispatch_window_stage_destroyed`/`dispatch_plugin_lifecycle` 支持主 stage 提升：不关闭 runtime、不派发 `AbilityDestroyed`；`release_bridge_session` 仅最终 teardown/退出；`with_active_bridge_session`/`with_main_thread_bridge` 在交接期间保持可用 |
| `crates/ability/src/bridge/registry.rs` | 新增主 stage 提升事件/处理（readiness 重新就绪，不重置 `session_active`/插件激活历史按现有 `dispatch_lifecycle` 逻辑重放）；`dispatch_main_thread_event` 在交接后仍通过 readiness 检查 |
| `crates/ability/src/app/mod.rs` / `window/mod.rs` | 如需要：`AppControlExt`/`WindowExt` 增加 `close_ability`（close-ability action）API；`terminate` 语义更新注释 |
| `crates/plugin-app-control/src/lib.rs` + `plugins/app-control/...` | 新 `close-ability` 请求/响应类型与 `AppControlExt` 方法；`terminate` 文档/实现对齐 |
| `crates/plugin-window/src/lib.rs` + `plugins/window/...` | 如 close-ability 放 window 插件则在此；否则核对 window 插件主窗口假设 |
| Rust 单测 | registry 主 stage 提升 readiness、交接后 main-thread event 可用、最终 teardown 幂等、close-ability/terminate 请求 |

### 6.3 tauri（`.option-b-tauri`）

| 文件 | 改动 |
|---|---|
| `crates/tauri-runtime-wry/src/lib.rs` | `OhosCloseAction`/`ohos_close_action` 纯函数 + 单测；`ohos_dispatch_close_ohos` 三分支；`ohos_main_window_close_gate` 泛化到任意最后窗口；`ohos_destroy_message_ohos` 仅处理 `Message::Window(id, Destroy)`（系统销毁走 `on_close_requested_ohos`/`on_window_close_ohos`，`ohos_destroy_message_ohos` 不重复 gate）；`ohos_initiate_close_ability_ohos`（调用 close-ability 桥接）；`on_window_close_ohos`/`ohos_all_closed_exit_predicate` 复核；registry/store 清理；日志与错误处理 |
| `crates/tauri/src/window/mod.rs` | `close()`/`destroy()` OHOS 注释：主窗口有存活窗口时只关闭主 Ability；最后窗口关闭触发退出；`hide` 限制说明 |
| `crates/tauri/src/app.rs` | `ExitRequested`/`prevent_exit`/`AppHandle::exit` OHOS 文档更新（最后窗口退出语义、主窗口关闭不再必然 ExitRequested） |
| `crates/tauri/src/tray/mod.rs` | OHOS 默认 `QuickOperationConfig` 的 `module_name` 由 `Some("entry")` 改为 `None`（不写死入口模块名，由平台按 bundle 解析） |
| 单测 | `ohos_close_action` 决策表；gate 泛化；Destroyed 一次；prevent_exit 在最后窗口仍有效；主窗口关闭不设 exit_state/ControlFlow::Exit |

### 6.4 tao（`.option-b-tao`）

- 优先不改事件循环/退出链；Phase 2 视实现需要核对：
  - `event_loop.rs` `MainEvent::Input` 硬编码 window_id 0（主窗口销毁后输入事件路由是否受影响？
    独立窗口输入走 `SubWindowInput`，需确认）。
  - `handle_window_destroy` 注释/逻辑对主窗口 Destroyed 对的假设。
  - `app.terminate(&env,0)` 在 primary 非主 Ability 时的调用目标（仍经 AppControl 插件，无主线程
    env 问题；`OHOS_MAIN_THREAD_ENV` 进程级保留）。
  - `window.rs` `close()` 对 id 0 拒绝（保持；close-ability 是独立新动作，不走 destroy-window）。
- 调研核对（第三子 agent）：`tao` 的窗口操作已按 `window_id`/label 参数化，`WindowClient`/
  `bridge_client` 依赖活跃会话（方案 B 会话存活即可继续用）；`window.rs` 首个 UIAbility 窗口拿 id 0、
  后续独立窗口拿 id>0 不依赖 id 0 继续存在；`event_loop.rs:120` 焦点回退条件为
  `last == window_id || (last == NO_FOCUSED_WINDOW_ID && window_id == 0)`（仅当无任何聚焦窗口且
  目标为主窗口时把焦点给主窗口；主窗口不存在时该分支不会被独立窗口命中，Phase 2 设备 B-1/B-2
  复测存活独立窗口焦点）；
  `spawn_set_app_theme` 用 `AppControlClient::new(app)` 会话存活可用；`ControlFlow::Exit` →
  `app.terminate` 只在真正退出时触发（D8）。
- 若调研/实现确认无需改 tao，则 `.option-b-tao` 分支仅保留用于必要时改动，不提交无意义改动。

### 6.5 examples/api 与测试基建

- 复用 `create_ui_ability_window` / `create_ui_ability_windows_x3`；新增设备测试命令：
  - `close_main_ability_only`（触发主窗口关闭/主 Ability terminate，不退出）。
  - `close_last_window` / 关闭指定独立窗口。
  - `query_session_state`（返回活跃会话 id、primary windowId、存活 stage ids，便于断言）。
  - `explicit_exit`（触发 `app.exit`）。
- 手动套件/自动套件补用例（见 §7）。

## 7. 测试与验证计划

### 7.1 Phase 0 设备门禁（D2）

见 D2 实验矩阵 E1-E7；结果写入 §11；GO/CONDITIONAL 才进入 Phase 1。

### 7.2 单元测试

- **ArkTS LocalUnit.test.ets**：
  - 主 Ability 销毁且存活独立 stage → 会话未 closing、未 dispose、host 未释放、`primaryWindowId`
    切换、`abilityContext/windowStage` 重绑、插件收到 `window-stage-destroy` → `window-stage-create`
    顺序；`onWindowStageDestroy` 置 `handoffPending` 且不 enqueue `destroyWindowStageIfActive`，
    `onWindowStageDestroy(0)` 只调用一次（`handoffSession` 为唯一调用方）。
  - `rebindPrimary` 后 `uiContextReady=true`/`uiContextLifecycleReady=true`；迟到旧主组件
    `detachComponent` 因 epoch 不匹配为 no-op（不翻回 readiness、不通知 Rust）。
  - 最后 stage 销毁 → 最终 teardown 调用一次（幂等）；`releaseModuleBridges`/`dispose` 各一次。
  - 独立 stage 作为 primary 销毁且仍有其他 stage → primary 重选。
  - `terminateAllAbilityWindows` 终止顺序与超时处理；不重复终止；与 `close-ability` 共享
    `terminatingAbilityWindows` 守卫。
  - 活跃会话检测（D10）在 `publishStorage`/`WindowManager.init` 之前早退，不重复 `prepare`/`init`。
  - 现有 1:1 会话独占测试按新语义更新（保留「同会话模块唯一」断言）。
- **Rust（crates/ability）**：
  - `on_window_stage_destroy(0)` 后 `on_primary_stage_promoted(id)` → `PrimaryStagePromoted` 事件
    （或 `WindowStageCreated`+`UiContextReady` 序列）按 destroy → create → ui-context-ready 投递、
    readiness 恢复、`session_active` 保持、插件 `activated` 不因 `WindowStageDestroyed` 重置、
    `AbilityDestroyed` 未派发、`Event::Destroy` 未派发、`Event::WindowDestroy{0}` 派发一次。
  - 最终 `on_ability_destroy` → `AbilityDestroyed` + `Event::Destroy`，runtime 关闭。
  - `close-ability` / `terminate` 请求解析与响应。
  - registry 单测：主 stage 提升后插件 lifecycle 事件序列（destroy→create→ui-context-ready）、
    readiness 要求满足、`dispatch_main_thread_event` 在 ui-context-ready 前被拒。
- **tauri-runtime-wry**：
  - `ohos_close_action` 决策表（含 exit_in_flight、无其他窗口、主/独立/SubWindow；exit_in_flight
    只影响主窗口/最后窗口，非主窗口有其他存活窗口时仍 `DestroyWindow`）；
    `other_live_windows` 不计 Float/SubWindow 子窗口（主 + Float-only → `ExitGate`）。
  - 主窗口关闭+其他窗口：不派发 ExitRequested、不设 exit_state、不设 ControlFlow::Exit；
    close-ability 被调用；Destroyed 一次。
  - pending close 异步失败：`attempt_id`/截止时间（5s TTL）到期清除 pending；
    下一次用户关闭正常走新流程而非回环分支。
  - 最后窗口关闭（主或独立）：ExitRequested 可 prevent；prevent 后窗口保留；不 prevent 则
    Destroyed + exit_state + ControlFlow::Exit。
  - 系统 WindowDestroy 主窗口且其他存活：经 `on_close_requested_ohos`/`on_window_close_ohos`
    移除 store/registry、Destroyed、不退出。
  - 既有 `ohos_exit_gate_decision`/`ohos_all_closed_exit_predicate` 测试保持/扩展。

### 7.3 设备/集成验证（desktop 2in1 为主，mobile 回归）

| 用例 | 步骤 | 判据 |
|---|---|---|
| B-1 主窗口关闭+1 独立窗口 | 启动，建 1 独立 UIAbility 窗口，点主窗口 ✕ | 主窗口消失；独立窗口不白屏、可点击/输入/拖动；进程存活；无 ExitRequested 日志（按设计） |
| B-2 主窗口关闭+2 独立窗口 | 同上 2 个独立窗口 | 两个均存活可交互；主指针提升正确（插件 API 调用成功） |
| B-3 存活窗口新建/关闭窗口 | B-2 后从存活窗口创建 Float/独立窗口并关闭 | 新建成功；关闭成功；会话正常 |
| B-4 关闭非最后独立窗口 | 3 窗口（主+2 独立），关 1 独立 | 仅该窗口关闭，其余存活 |
| B-5 关闭最后独立窗口 | B-1 后关最后一个独立窗口 | 触发退出链（ExitRequested → Exit），进程退出，无残留 |
| B-6 prevent_exit 最后窗口 | 注册 prevent_exit，关最后窗口 | 窗口保留、不退出 |
| B-7 显式退出（app.exit/托盘退出） | 多窗口存活时显式退出 | 所有窗口关闭、进程退出、无 ~11min 残留 |
| B-8 重启恢复 | B-1 后再次启动应用（桌面图标/深链） | 不崩溃/不白屏；存活窗口被恢复聚焦；新主 Ability 自行结束；会话仍有效 |
| B-9 深链/新 want | B-1 后触发深链 | 不崩溃；URI 进入会话（或按 OQ 处理）；存活窗口可用 |
| B-10 插件能力 | B-1 后调用 window/app-control/menu/statusbar/tray 等 | 按 D11 预期工作或明确降级；无崩溃/无未处理异常 |
| B-11 系统终止（任务栏/Dock 关闭、AMS 回收） | 触发系统 prepare-terminate/回收 | 行为符合 D1/D3/D9；无进程残留 |
| B-12 长时间存活 | B-1 后存活窗口保持/交互 ≥20 分钟（Phase 0 门禁复验） | 窗口持续可交互（或记录平台回收条件） |
| B-13 回归 | 388 例 RunAll + 手动套件 + Float 子窗口 + 多 UIAbility 既有用例 | 全绿（无新增失败） |

### 7.4 构建/验证环境注意

- ArkTS 改动后清 `oh_modules` + CompileArkTS 缓存重建（既有 R6）。
- OHOS 构建环境显式 `DEVECO_HOME`；`OHOS_DEVICE_TYPE=desktop`；`TAURI_BUILD_FEATURES=devtools`
  按套件要求。
- 设备操作遵循 hdc 路径/退出码坑；子 agent 不读截图。

## 8. 风险与缓解

| # | 风险 | 影响 | 缓解 |
|---|---|---|---|
| R1 | **平台回收**（L5/L6）：主 Ability 销毁后存活独立实例被 AMS 回收（~11min 或更快） | 方案 B 不可用 | **Phase 0 门禁先行**（12-23 已完成：**GO**，存活 ≥20min34s，见 §11）；GO/CONDITIONAL 才实现；NO-GO 回产品决策 |
| R2 | 交接与最后窗口销毁竞态：存活窗口在交接过程中关闭，会话泄漏或重复 teardown | 白屏/崩溃/进程残留 | 单线程队列 + 幂等 `SessionTeardown.finalize`；交接前后 re-check；单测覆盖 |
| R3 | 主上下文/主 stage 转移遗漏（`ProcessInitializer`/`WindowManager.context`/插件快照） | 存活窗口新建窗口/插件调用失败 | D4/D5 集中 primary 访问器；grep 清单逐项替换；单测+设备用例 B-2/B-3/B-10 |
| R4 | `BridgeBindings` 闭包捕获旧 `NativeAbility` 实例（`acceptingLifecycle`/generation） | 交接后存活窗口 `createSubWindow` 被判 stale | D7 强制会话级静态分派（`BridgeHostRegistry` 按 sessionId 查活跃会话）；Phase 1 必做 |
| R5 | Rust 插件主窗口假设（window 0 / WindowStageCreated 无 window_id） | 主窗口关闭后进程级插件调用失败/报错 | D11 分诊；ArkTS 侧 0→primary 回退或降级；Rust 单测 |
| R6 | 主窗口关闭后 `ExitRequested` 不再触发，依赖「关主窗=退出」的既有应用行为变化 | 产品行为变化 | 设计文档/变更说明明确新语义；`app.exit`/托盘退出保持退出；`on_window_close` 回调可见 |
| R7 | 重启恢复路径与平台 `specified`/want 路由交互（新主 Ability 短暂显示窗口/白屏） | 用户体验 | 跳过 `loadWindowStageContent` 并尽快 `terminateSelf`；Phase 0 E4 验证；必要时先隐藏/最小化（平台限制下评估） |
| R8 | 清理 `disposeAllRenders` 后主窗口渲染根泄漏或独立窗口渲染被误清 | 泄漏/黑屏 | Rust 侧按 window 记录 render owner；`disposeRendersForWindow(0)`；设备用例 B-1/B-2 目视 + render 计数日志 |
| R9 | 显式退出顺序错误（先终止 primary 自身导致其他 stage 未终止） | 进程残留 | `terminateAllAbilityWindows` 先终止非 primary，再 terminateSelf；超时兜底；设备 B-7 |
| R10 | 回归面大（388 例 + 手动 + Float） | 既有功能破坏 | 分阶段验证；Phase 1 后先跑 LocalUnit/Rust/设备最小集；Phase 3/4 全量回归 |

## 9. 开放问题

| # | 问题 | 暂定处理 | 关闭条件 |
|---|---|---|---|
| OQ1 | 平台是否允许主 Ability 销毁后存活独立窗口长期运行（L5/L6） | Phase 0 真机门禁决定（12-23 结论：**GO**，存活 ≥20min34s，见 §11） | 已关闭（Phase 0） |
| OQ2 | 主窗口关闭后再次启动应用：恢复聚焦存活窗口 vs 接管为新主窗口 | Phase 1 采用恢复聚焦；接管后续增强 | 产品确认/Phase 4 |
| OQ3 | 深链/新 want 在主窗口关闭后的语义 | Phase 1 至少写入 `latestWantUri`，不丢；事件转发后续 | 产品确认 |
| OQ4 | 进程级插件（tray/menu/statusbar/global-shortcut）在无主 Ability 时的平台行为与降级 | D11 分诊 + 设备 B-10 实测（E6 基线实测：托盘随主会话移除，见 §11.7） | Phase 3 设备 B-10 |
| OQ5 | 系统主动终止主 Ability（非用户关窗）是否应扫尾独立窗口 | 暂定不扫尾（遵循单 Ability 语义）；E7 实测系统关单个 Ability 只影响该 Ability | 产品确认（Phase 3 B-11） |
| OQ6 | Rust 侧 `PluginLifecycleEvent` 是否增加 window_id 字段（替代 0→primary 回退） | Phase 1 先用 ArkTS 回退/降级；若 D11 显示需要则增加字段 | Phase 2 设计复核 |
| OQ7 | `createBridgeBindings` 闭包重绑在 Rust NAPI 层的可行机制 | **已关闭**：D7 定为会话级静态分派（`BridgeHostRegistry` 按 sessionId 查活跃会话，不依赖旧 Ability 闭包，不重跑 `module.init`） | Phase 1 实现 |
| OQ8 | 主窗口关闭后 `WindowManager.getWindow(0)`/`getStage(0)` 的公开行为（undefined vs 回退 primary） | 内部插件/框架用 `getPrimary*`；0 严格按主窗口；`getAbilityContext(0)` 回退 primary | Phase 1 复核调用方 |

## 10. 阶段划分

| Phase | 内容 | 交付/门禁 |
|---|---|---|
| **Phase 0** | 平台可行性真机实验（D2） | GO/CONDITIONAL/NO-GO 结论写入 §11；NO-GO 停止 |
| **Phase 1** | openharmony-ability ArkTS 会话交接/主指针/动态上下文/按窗口渲染/最终 teardown/显式退出扫尾 + Rust 主 stage 提升回调/registry；新增单测；最小设备验证（用临时命令触发主 Ability terminate） | LocalUnit/Rust 单测绿；设备 B-1/B-2/B-4/B-7（先不依赖 runtime close 改动，可通过临时命令验证会话存续） |
| **Phase 2** | tauri-runtime-wry 关窗/退出拆分（close-ability 动作 + gate 泛化 + destroy message + 单测） + tauri 文档；tao 按需 | runtime 单测绿；设备 B-1/B-4/B-5/B-6 完整走通 |
| **Phase 3** | 插件 D11 分诊实现（app-control/window/menu/statusbar/tray 等） + 重启恢复 D10 + 深链 | 设备 B-3/B-8/B-9/B-10 |
| **Phase 4** | 全量回归（RunAll 388 + 手动套件 + Float + 多 UIAbility 既有用例）、长时间存活 B-12、文档/已知限制更新 | 全绿；文档更新；用户验收 |

## 11. Phase 0 实测记录

### 11.1 环境与包

- 日期：2026-12-23；设备：2in1 `3QC0124C03000791`（API 26，display 3120x2080）。
- 包：`examples/api`（bundle `com.tauri.api`，`OHOS_DEVICE_TYPE=desktop`，`TAURI_BUILD_FEATURES="prod devtools"`，
  `VITE_AUTOTEST=false`），ArkTS HAR = 干净基线 ohdev-git `0a98450b`（**不含方案 A**）。
- Rust 依赖：本地 path 模式（临时切换，实验后还原）；`CARGO_NET_OFFLINE=true`。
- 实验手段：CDP（`window.__TAURI__.core.invoke('create_ui_ability_window', {windowId})` 建独立
  UIAbility 窗口、点击页面按钮、建托盘）；`uinput` 点标题栏 ✕/最小化；WMS dump
  （`hidumper -s WindowManagerService -a '-a'`）；app/sys hilog 后台流；`snapshot_display` 截图。
- 共 3 轮冷启动复测：第 1 轮 pid 36488（E1–E7 全量）；第 2 轮 pid 42481（E6 补测 + 健康态
  标题栏提升复测）；第 3 轮 pid 43597（E2 长时存活 + E7 复测）。

### 11.2 基线事实（E1，第 1 轮）

建 2 个独立 UIAbility 窗口 api1（WinId 9633）/ api2（WinId 9649）后点主窗 ✕（15:22:49）：

- app hilog：`tauritest: [wry] ExitRequested (main window close) should_prevent: false` →
  `[RunEvent] WindowEvent::Destroyed, label=main` → `AppControl: terminateSelf requested` →
  `WindowManager: UIAbility stage unregistered: id=0` → `onWindowStageDestroy` → `onDestroy` →
  `[TrayIcon] remove on drop error: ... Bridge session '...' is closing while a call is pending` →
  `[wry] pending evaluate_script failed: ... No bridge host for module 'api_lib'`。
- sys hilog：AMS `CloseUIAbility call: com.tauri.api/EntryAbility`、`Done:com.tauri.api/EntryAbility`；
  4 个 `com.tauri.api:render` 进程死亡后新起 1 个 render（白屏）。
- WMS：api0 消失；api1/api2 仍在（ZOrd 112/113）；进程 36488 存活。
- 截图：存活窗仅剩标题栏，内容区全白；CDP `/json` 返回 0 个 target。
- **结论**：基线（无方案 A）下主 Ability 销毁后独立 UIAbility 窗仍在、进程活，但渲染白屏、桥接会话
  已死、JS 不可达——即方案 B 要修复的缺陷面；平台本身不主动清理存活独立 stage。

### 11.3 E2：存活窗长时存活与回收条件

- 第 1 轮：主窗关闭 15:22:49 起每 30s 轮询；15:43:23（20min34s）进程 36488 / api1 / api2 仍在；
  sys hilog 全程无 AMS prepare-terminate / `ProcessMgr isLast` / 回收行。
- 第 3 轮：主窗关闭 15:52:24 起轮询 8 次（15:53:02→15:56:38）+ 15:57:54、16:07:42 复查，
  进程 43597/gpu/render 与 api1(9793)/api2(9809) 全程存活（≥15min）；无 AMS 回收行。
- **结论**：平台不会因主 Ability 销毁在 ~11 分钟内回收含存活独立 UIAbility 窗的进程（≥20min34s
  稳定）；此前“~11min 残留”仅在全部窗口已关/无存活窗时出现。**R1/OQ1 解除**。

### 11.4 E3：最小化 / 失焦 / 遮挡 / 恢复

- 最小化 api2（标题栏最小化按钮）→ WMS api2 ZOrd -1，Focus 回 api1；进程/窗口存活。
- 点任务栏 Tauri 图标 → dock 预览面板 2 张卡片；点卡片恢复 api2（ZOrd 113、Focus 9649）、
  再点聚焦 api1（Focus 9633）。
- 点桌面空白 → 应用整体失焦（Focus 113 系统窗），进程/窗口仍在。
- 第 2 轮健康态复测：点击被遮挡的 api1 标题栏（1000,420）→ api1 ZOrd 115、Focus 9713，提升正常。
  第 1 轮“点被遮挡标题栏无焦点切换”仅属死会话状态现象。
- **结论**：平台焦点/遮挡/最小化/恢复/任务栏前台化链路均正常，与方案 B 无冲突。

### 11.5 E4：主 Ability 已销毁时再次 `aa start`

- 15:45:55 `aa start -a EntryAbility -b com.tauri.api`：AMS 创建新 EntryAbility 实例
  （onCreate/onWindowStageCreate 正常），新窗 api3 WinId 9665；但应用层已坏：`NativeAbility.onCreate`
  新建会话 `bridge-1798011955176-2`（`Already initialized, refreshing context`）；tao 对存活窗
  报 `Bridge runtime has been closed. Re-obtain it during the next active NativeAbility...`；
  wry `WebView bridge session has been closed`；api3 白屏、CDP 0 target。
- **结论**：基线重启主 Ability 会新建实例与窗口，但进程级初始化与旧会话不可恢复 → **D10 必须实现**
  （活跃会话检测 + 恢复 primary，跳过重复初始化）。

### 11.6 E5：存活窗口 `restore()`/`showWindow()` 前台化

- 基线应用层不可达（CDP 0 target、会话已死），JS 无法调用 `restore()`/`showWindow()`。
- 平台层可行：任务栏 dock 预览卡片可把存活窗口前台化并聚焦（见 E3）。
- **结论**：前台化能力平台具备；应用层恢复依赖方案 B 的会话存活（Phase 2/3 设备用例 B-8 验证）。

### 11.7 E6：托盘 / 菜单栏 / 状态栏（第 2 轮补测）

- examples/api 启动时不创建托盘；健康态经 CDP `TrayIcon.new({id, menu, icon, tooltip})` 创建：
  `StatusbarManager: statusbar addToStatusBar succeed!`、`on. statusBarIconClick/rightMenuClick`；
  `Menu.setAsAppMenu()` 成功（标题栏下出现菜单栏）。托盘图标位于右下角溢出面板 `^` 内。
- 点托盘图标 → `handleRemoteMessageRequest eventId = statusBarIconClick`，主窗被前置/聚焦。
- 15:51:06 关主窗（主 Ability 销毁）后：托盘图标从溢出面板消失；日志
  `[TrayIcon] remove on drop error: GenericFailure, Error: Bridge session '...' is closing while a call is pending`
  → `StatusbarManager: removeFromStatusBar` → `statusbar removeFromStatusBar succeed!`
  （`getCurrentInstanceKey code 16000078 Multi-instance is not supported` 为常见噪音，创建时同样出现）。
- **结论**：基线托盘/状态栏图标绑定主 Ability 会话，主 Ability 销毁时随 Rust runtime drop 被移除
  （且移除调用在会话 closing 中报错）。方案 B 需保证会话存活时托盘不 drop/不误删；**D11 分诊
  tray-icon/muda/statusbar 动态 primary**；OQ4 待 Phase 3 设备 B-10 复测。

### 11.8 E7：存活窗口关闭拦截（`windowWillClose` / `onPrepareToTerminate`）

- 第 1 轮 15:46:36 点 api1(9633) ✕；第 3 轮 15:58:22 点 api2(9809) ✕、15:58:31 点 api1(9793) ✕：
  三次均为 WMSDecor `Close: id N will close` → `CloseDirectly: id N` → onWillBackground/onBackground/
  onDidBackground → `onWindowStageWillDestroy` → WMS `Destroy start` → `Unregister type windowWillClose
  success! callback map size: 0` → `WindowManager: Removing window N from all maps` →
  `onWindowStageDestroy` → `UIAbility stage unregistered: id=N` → `onDestroy`。
- 全程无 `onPrepareToTerminate`、无 `notifyWindowCloseRequested`/Rust `CloseRequested`/`tauritest`
  window 事件：死会话下存活窗 ✕ 关闭绕过 Rust 拦截（`windowWillClose` 监听随会话失效 → 返回 false
  → 系统 CloseDirectly）。仅目标窗关闭，其余窗口与进程不受影响。
- 第 3 轮关掉最后一个独立窗（api1）后进程 43597 退出（sys hilog 15:58:31.281 AMS
  `NotifyAppMgrRecordExitReasonCompability pid:43597`），无残留。
- 备注：死会话下顶部窗（api2）命中热区覆盖下方窗标题栏（点 api1 标题栏被 api2 接收为移动，无位移）；
  先关 api2 后 api1 可正常点 ✕。属死会话基线现象。
- **结论**：方案 B 必须保持会话存活以维持 `requestWindowClose` 拦截链（`NativeWindowAbility.ets:120-143`
  已委托 `requestWindowClose`，`WindowManager.registerEntryCloseListener` 注册 `windowWillClose`）；
  OQ5（系统主动终止主 Ability 不扫尾独立窗）与平台行为一致。

### 11.9 重复 3 轮一致性

三轮冷启动（E1–E7 / E6+健康态 / E2+E7）结论一致：平台层保留存活独立 UIAbility 窗口与进程（≥20min34s）；
焦点/遮挡/最小化/恢复/任务栏前台化正常；关掉最后一个 UIAbility 实例后进程正常退出；无平台级阻碍。

### 11.10 结论：**GO**

平台行为支持方案 B 语义（“一个 UIAbility 被关闭后，其他 UIAbility 实例继续存活”）；Phase 0 暴露的
4 个应用层缺陷面（白屏/会话死亡、重启不可恢复 E4、托盘随主会话移除 E6、死会话关闭绕过拦截 E7）
均已在 D3–D11 设计中覆盖。进入 Phase 1；R1/OQ1 关闭，OQ4/OQ5 待 Phase 3 设备用例 B-10/B-11 复测。

### 11.11 Phase 4 回填（2026-12-24）

- OQ4/OQ5 关闭：Phase 3 设备 B-10（D11 分诊 + 插件复测）与 Phase 4 设备 B-11 已复测——主窗口
  Alt+F4 与标题栏 ✕ 两种关闭路径均走 `PrepareToTerminate`（有存活独立窗时不置 `exit_state`、不派发
  `ExitRequested`）→ `CloseRequested` → close-ability(main) → 主 Ability `terminateSelf` → 主指针提升
  到存活 stage → `onDestroy` 交接会话；存活窗口保持可交互（物理点击/桥接调用成功）；最后一个窗口
  关闭时 `ExitRequested` → `Exit` → 最终 teardown，进程退出无残留。B-12 ≥20 分钟存活复验通过。
- 复核修复：Phase 4 独立复核确认全部 11 项修复（close-ability 显式目标、primary 提升排除终止中 stage、
  terminateAll 每步超时、recoverExistingSession 等待、BridgeHost.dispose 同步释放、propagatePrimaryPromotion、
  StatusbarPlugin 异步后复检、PrepareToTerminate 主交接、close-ability in-flight 忽略、tao SessionGone
  不锁死、Retry 有界）成立，无阻塞问题；非阻塞项记入已知限制。
- 回归证据：见 test-plan.md §4 与 `doc/OHOS窗口遗留问题.md` 问题九「验证」小节。
- RunAll 全量回归（4.1，12-24）：`Total: 388 | Pass: 376 | Fail: 0 | Skip: 12`，与基线一致。
  Option B 语义下独立 UIAbility 实例在主窗关闭后继续存活：3 个创建独立 UIAbility 窗口的用例
  （`window-ops.ts` 两个 + `core.ts` transparent 用例）不再在用例结束时关闭派生实例（跑完
  RunAll 后主窗 + 3 个实例保留，由人工逐个关闭）；`zombieCloseTests` 在 `allTests` 中前置
  （先于任何 UIAbility 派生），`ut_main_window_close_prevented_keeps_accounting` 在检测到残留
  派生实例时显式 skip，并在验证期间用 `__TAURI_TEST_EXIT_CONFIRM_SUPPRESS__` 抑制 demo 的
  确认退出弹窗（详见 test-plan.md §4）。
- 手动套件（4.2，12-24，2in1 `3QC0124C03000791`）：全量 230 例 `PASS 199 / FAIL 22 / INFRA 9`；
  31 条非绿复验全部 PASS（环境自愈：通知权限/定位授权/定位总开关/hilog 级别；M27-03 ③ 按 30 分钟
  兜底口径改判据；M04 夹具/侧栏判位修；M01-07 随 Quit 修复 PASS；M14-08 暴露的 Quit 白屏真缺陷已修
  ——进程级退出闩锁 `BridgeHostRegistry.markProcessExiting()`，18:35 HAP 3/4 PASS；重启前被平台侧
  SCB `AppClientNotifier` 表满 50 条僵尸 pid 阻塞的 3 条——M01-03 ④ 假红已改精确匹配、M01-09、
  M14-08 第 4 次——在设备重启后复验全 PASS：M01-03 48.0s、M01-09 21.5s、M14-08 连跑 3 轮
  23.6/23.9/23.5s）。debug 换装段 M15-02 三链全过。详见 test-plan.md §4 与
  `doc/OHOS窗口遗留问题.md` 问题九「验证」。
- 二轮全量复验（12-24 晚，设备重启后）：RunAll 388 仍 `376 过/0 失败/12 跳过`（`runall-demo-1224-phase4e.log`）；
  hypium 230 例全量 `PASS 229 / FAIL 0 / INFRA 1`（114.7 min，`hypium-runall-1224-r2.log`），唯一非绿
  M36-26 为装饰子窗落 (0,0,1140,760) 被全量轮主窗 rect 盖满采样区的基建错，单例复跑 PASS 22.4s；
  M15-02 三链全过。
