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
`ControlFlow::Exit` → tao `run_return` 末尾 `app.terminate(&env, 0)` → Rust
`AppControlExt::terminate` → `AppControlPlugin.ets` terminate（方案 A 会先
`WindowManager.terminateIndependentAbilityWindows()`）→ `ctx.terminateSelf()`（主 Ability）。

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
| 最后一个窗口关闭（任意类型） | 退出 gate → `ExitRequested`（可被 `prevent_exit` 否决）→ 退出链终止全部 | 会话最终 teardown，进程退出 | `ExitRequested` → `ControlFlow::Exit` → `Exit` → `LoopDestroyed` |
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
6. 若 `terminateSelf` 失败（窗口仍在）：清除 pending close 并记录日志（错误不吞；下一次关闭可重试）。

**最后窗口关闭流程**：复用现有 gate 决策，但「last window」判定泛化到任意窗口类型（D8）。若最后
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

**`handoffSession(sessionId)` 步骤（按序）**：
1. 选择提升目标 `survivor`：优先当前聚焦且存活的独立 stage；否则按 windowId 升序第一个存活 stage
   （确定性）。`WindowManager.promotePrimaryStage(survivorId)`（D4）。
2. 只清主窗口 stage（不进程级清渲染，D6）：
   - 主组件 `DefaultXComponent` 正常销毁（ArkUI 回收页面时 `releaseAttachment` →
     `disposeRender(mainRenderOwner)` + `BridgeHostRegistry.detachComponent`）；兜底按 window 0
     清理 render owner（D6）。
   - `BridgeHostRegistry.clearWindowStage(sessionId, module)`（向 ArkTS 插件投递
     `ui-context-destroy` + `window-stage-destroy`；不置 `closing`）。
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
    模式未走 `attachComponent`），ArkTS 侧将 `uiContextReady` 置 true 并在
    `rebindPrimary` 中投递 `ui-context-ready` 生命周期（或保持语义等价的
    `window-stage-create` + `ui-context-ready` 序列），确保 `requires: ["ui-context"]` 插件可继续
    被调用；Rust 侧对应 `on_primary_stage_promoted`（D7）。
  - `attachComponent`/`detachComponent`：主组件销毁（`detachComponent`）触发
    `ui-context-destroy` + Rust `notifyRustLifecycle("ui-context-destroy")`；在交接序列中，此事件
    先于 promotion 发生，随后 promotion 重新置 ready，顺序不可颠倒（由 `lifecycleQueue` 串行化）。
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
  `Event::WindowDestroy{0}`）。注意 Rust `dispatch_lifecycle(WindowStageDestroyed)` 会清
  `readiness.window_stage/ui_context` 并投递给 Rust 插件；这是可接受且必要的「主窗口已销毁」信号。
- **新增 NAPI 生命周期回调** `on_primary_stage_promoted(window_id: i64, native_window_id: Option<i32>) -> bool`
  （`lifecycle.rs` 的 `OhosWindowStageEventCallback` 增加字段，ArkTS `ApplicationLifecycle` 类型
  同步）：
  - 调用 `dispatch_plugin_lifecycle(PluginLifecycleEvent::WindowStageCreated)` 并重新置
    ui_context 就绪（或在 registry 增加 `PrimaryStagePromoted` 事件，等价于
    `UiContextReady` + `WindowStageCreated`，不合成 `AbilityCreated`，不重置 `session_active`/
    `session_claimed`/插件激活历史；Rust 插件若已因 `WindowStageDestroyed` 失活则按
    `dispatch_lifecycle` 现有逻辑在 readiness 满足后重放 `lifecycle_history` 激活）。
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
  存活窗口新建 Float/独立窗口继续使用（`NativeModuleLoader` 缓存 module 对象仍在，但
  `createBridgeBindings` 的闭包属于旧 `NativeAbility` 实例——见风险 R4：交接后新建窗口的
  `createSubWindow` 绑定必须改由会话级 coordinator 提供，而非旧 Ability 实例）。
  **必须修正**：`BridgeBindings.createSubWindow` 当前闭包检查
  `this.acceptingLifecycle / this.bridgeSessionId / this.abilityGeneration`；主 Ability 销毁后
  该闭包失效 → 存活窗口调用 `createSubWindow` 会被判 stale。方案：把 createSubWindow 绑定移到
  `BridgeHostRegistry`/会话级（sessionId + moduleName + windowIdBase 不变，生命周期检查改为
  「session active」），`NativeAbility` 仅负责初始化与 teardown；或交接时通过新 API
  `BridgeHostRegistry.rebindBindings(sessionId, ...)` 更新模块持有的回调（Rust 侧持有的是
  NAPI 函数引用，需确认是否可更新；若不可更新，Rust 回调应改为经静态/会话注册表分派而非捕获
  旧 Ability 闭包——列入改动清单）。

### D8 tauri-runtime-wry 关窗/退出拆分

**状态**：`windows: HashMap<WindowId, Window>`, `ohos_main_window_registry: HashMap<WindowId,bool>`
（bool=UIAbility kind）, `ohos_pending_close: HashSet<WindowId>`, `exit_state: AtomicBool`,
`control_flow`。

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
- `exit_in_flight == true` → `ExitGate`（沿用现有 `ProceedTeardown` 语义，不重复 ExitRequested）。
- `!other_live_windows` → `ExitGate`（最后窗口：泛化 gate 到任意窗口，保持 `prevent_exit`）。
- `other_live_windows && registry_says_main && os_window_id == Some(0)` → `CloseAbilityOnly`
  （主 Ability `terminateSelf`，不退出）。
- 其余（独立 UIAbility / SubWindow，非最后窗口）→ `DestroyWindow`（现有
  `ohos_initiate_destroy_ohos`）。

**`ohos_dispatch_close_ohos`**：
- 若 `CloseAbilityOnly`：
  - 若 `ohos_pending_close_take(window_id)` 已有 → 说明已发起关闭，直接返回/或按回环处理。
  - 插入 `ohos_pending_close(window_id)`，调用新桥接动作 `close-ability`（D9）——目标：主
    Ability 的 `UIAbilityContext.terminateSelf()`（经 `WindowPlugin`/`AppControl` 新 action；
    fire-and-forget，避免主线程 block）。
  - 不派发 `ExitRequested`，不改 `exit_state`/`control_flow`，不派发 `Destroyed`（等系统
    WindowDestroy(0) 回环）。
  - 失败回退：若桥接调用同步失败（如会话不可用），移除 pending close 并记录 warn（窗口保持）。
- 若 `ExitGate`：
  - `ohos_main_window_close_gate` 泛化：不再硬编码 `registry_says_main && os == Some(0)` 条件
    进入；对任意最后窗口生效。决策：
    - `Cancel`（prevent_exit）→ 什么都不动（现有行为）。
    - `ProceedTeardown`/`TeardownAndExit` → 移除该窗口 store/registry、派发 Destroyed、
      `exit_state=true`、`ControlFlow::Exit`。随后 tao 退出链 `app.terminate` → terminate 全部
      （D9）。注意：若最后窗口是独立 UIAbility 窗口，其 Ability 此时尚未终止；退出链的
      AppControl terminate 必须能终止它（见 D9）。
- 若 `DestroyWindow` → 现有 `ohos_initiate_destroy_ohos`。

**`ohos_destroy_message_ohos`（`WindowMessage::Destroy` / 系统驱动销毁）**：
- 现有对 main 根走 `ohos_main_window_close_gate` 的逻辑改为先走 `ohos_close_action`：
  - `CloseAbilityOnly` 场景下，系统已决定销毁主窗口（例如我们发起 terminateSelf 后的回环，或
    系统关闭主窗口）：插入 pending close 并走 `on_window_close_ohos` 风格收尾（移除 store/
    registry、派发 Destroyed、`all_closed` 判定；其他窗口存活 → Noop）。
  - `ExitGate` 场景保持现有 gate。
  - `DestroyWindow` 场景保持现有 initiate destroy。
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
- `AppControlPlugin.ets` 的 `terminate` action 改为**终止全部存活 UIAbility 窗口**：
  1. `await WindowManager.terminateAllAbilityWindows()`（新方法：枚举 `stages.getStageIds()`
     所有存活 stage，逐一 `terminateAbilityWindow(wid, true)`，`Promise.allSettled` + 超时；
     等价于方案 A 的 `terminateIndependentAbilityWindows()` 但包含 0 号主 stage 与提升后的
     primary；实现时注意不要提前终止调用者自己的 context 导致 `terminateSelf` 失败——顺序：
     先终止除「当前 primary」外的所有 stage，再对 primary context `terminateSelf()`）。
  2. `await ctx.terminateSelf()`（`ctx` = 当前 primary context；若 primary 已不存在则直接返回）。
- `NativeAbility.onDestroy`：移除无条件 `terminateIndependentAbilityWindows()`（方案 A 的
  `NativeAbility` 兜底只应在「系统主动销毁主 Ability 且我们决定退出应用」时触发；普通主窗口
  关闭走交接）。若系统 `onPrepareToTerminate` 未被阻止导致主 Ability 销毁，是否扫尾存活独立
  窗口？决策：**不扫尾**——系统终止主 Ability 不等于用户关闭主窗口，存活独立窗口继续存活；若
  系统随后终止它们，各自走独立销毁/最终 teardown（符合语义；需真机验证系统 prepare-terminate
  是否只针对主 Ability，若系统意在整 app 会继续回收其他实例）。
- 退出链（`ControlFlow::Exit` → tao `app.terminate` → AppControl terminate）在无主 Ability 时：
  `context.abilityContext` 已绑定提升后的 primary context，`terminateAllAbilityWindows()` 会终止
  所有存活 stage（包括 primary 自身按顺序）；若 primary 已无存活 context，仍有其他 stage 时按
  `WindowManager.getPrimaryContext()` 或枚举 stages 逐个 terminateSelf；全部终止后进程自然退出。
  Rust `app.terminate` 的返回值/重试逻辑（`terminated=true` 后不再重试）保持；若进程在
  terminate 前已被系统结束，`RunEvent::Exit` 可能未派发——记录为平台边界（Phase 0 E2/E7 验证）。
- `cleanup_before_exit` / `RunEvent::Exit`：最后窗口退出经 gate 时 `ExitRequested` 先于
  `Destroyed`? 现有顺序：gate 内先派发 `Destroyed` 再 `ControlFlow::Exit`；`LoopDestroyed` 后
  `RunEvent::Exit`。保持顺序。

### D10 重启恢复策略

**触发**：主窗口已关闭（会话存活、primary 为独立窗口）后，用户点击桌面图标/托盘恢复/深链等
启动主 Ability → 新 `NativeAbility` 实例 `onCreate`。

**检测**：`NativeAbility.onCreate` 在 `initializeSession` 之前检查
`ProcessInitializer.isInitialized()` 且存在活跃会话（`BridgeHostRegistry.findActiveSessionIdForModule(
requestedModules[0])` 存在，或 `WindowManager` 有存活 UIAbility stage）。注意 `ProcessInitializer.
isInitialized()` 在进程存活期间恒 true。

**策略（Phase 1）**：
- 若检测到活跃会话：本 Ability 不调用 `ProcessInitializer.initialize`/`BridgeHostRegistry.prepare`
  /`module.init`；设置 `deferredToExistingSession = true`；在 `onWindowStageCreate` 或 `onCreate`
  末尾（`setTimeout(0)`）调用 `WindowManager.restorePrimaryWindow()`（对 primary 独立窗口
  `win.restore()`/`restoreWindow(primaryId, {focus:true})`），随后 `this.context.terminateSelf()`。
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
| `native_ability/src/main/ets/ability/NativeAbility.ets` | `onDestroy` 分流交接/最终 teardown；`destroyMainWindowStageForHandoff`（不 `disposeAllRenders`）；`onCreate` 活跃会话检测（D10）；移除无条件扫尾；`notifyBridgeLifecycle` 仅最终 teardown；`createBridgeBindings` 的 `createSubWindow` 生命周期检查会话化/重绑（R4）；`publishStorage` 交接时不清理共享 `bridgeSessionId` |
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
| `crates/tauri-runtime-wry/src/lib.rs` | `OhosCloseAction`/`ohos_close_action` 纯函数 + 单测；`ohos_dispatch_close_ohos` 三分支；`ohos_main_window_close_gate` 泛化到任意最后窗口；`ohos_destroy_message_ohos` 区分单窗销毁/退出；`ohos_initiate_close_ability_ohos`（调用 close-ability 桥接）；`on_window_close_ohos`/`ohos_all_closed_exit_predicate` 复核；registry/store 清理；日志与错误处理 |
| `crates/tauri/src/window/mod.rs` | `close()`/`destroy()` OHOS 注释：主窗口有存活窗口时只关闭主 Ability；最后窗口关闭触发退出；`hide` 限制说明 |
| `crates/tauri/src/app.rs` | `ExitRequested`/`prevent_exit`/`AppHandle::exit` OHOS 文档更新（最后窗口退出语义、主窗口关闭不再必然 ExitRequested） |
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
  后续独立窗口拿 id>0 不依赖 id 0 继续存在；`event_loop.rs` 焦点路由 `NO_FOCUSED_WINDOW_ID=-1`
  仅 `last == 0` 时回退主窗口（主窗口不存在时需 Phase 2 核对是否影响存活独立窗口焦点）；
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
    顺序。
  - 最后 stage 销毁 → 最终 teardown 调用一次（幂等）；`releaseModuleBridges`/`dispose` 各一次。
  - 独立 stage 作为 primary 销毁且仍有其他 stage → primary 重选。
  - `terminateAllAbilityWindows` 终止顺序与超时处理；不重复终止。
  - 活跃会话检测（D10）不重复 `prepare`/`init`。
  - 现有 1:1 会话独占测试按新语义更新（保留「同会话模块唯一」断言）。
- **Rust（crates/ability）**：
  - `on_window_stage_destroy(0)` 后 `on_primary_stage_promoted(id)` → readiness 恢复、`session_active`
    保持、`AbilityDestroyed` 未派发、`Event::Destroy` 未派发、`Event::WindowDestroy{0}` 派发一次。
  - 最终 `on_ability_destroy` → `AbilityDestroyed` + `Event::Destroy`，runtime 关闭。
  - `close-ability` / `terminate` 请求解析与响应。
  - registry 单测：主 stage 提升后插件 lifecycle 事件序列（destroy→create）、readiness 要求满足。
- **tauri-runtime-wry**：
  - `ohos_close_action` 决策表（含 exit_in_flight、无其他窗口、主/独立/SubWindow）。
  - 主窗口关闭+其他窗口：不派发 ExitRequested、不设 exit_state、不设 ControlFlow::Exit；
    close-ability 被调用；Destroyed 一次。
  - 最后窗口关闭（主或独立）：ExitRequested 可 prevent；prevent 后窗口保留；不 prevent 则
    Destroyed + exit_state + ControlFlow::Exit。
  - 系统 WindowDestroy 主窗口且其他存活：移除 store/registry、Destroyed、不退出。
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
| R1 | **平台回收**（L5/L6）：主 Ability 销毁后存活独立实例被 AMS 回收（~11min 或更快） | 方案 B 不可用 | **Phase 0 门禁先行**；GO/CONDITIONAL 才实现；NO-GO 回产品决策 |
| R2 | 交接与最后窗口销毁竞态：存活窗口在交接过程中关闭，会话泄漏或重复 teardown | 白屏/崩溃/进程残留 | 单线程队列 + 幂等 `SessionTeardown.finalize`；交接前后 re-check；单测覆盖 |
| R3 | 主上下文/主 stage 转移遗漏（`ProcessInitializer`/`WindowManager.context`/插件快照） | 存活窗口新建窗口/插件调用失败 | D4/D5 集中 primary 访问器；grep 清单逐项替换；单测+设备用例 B-2/B-3/B-10 |
| R4 | `BridgeBindings` 闭包捕获旧 `NativeAbility` 实例（`acceptingLifecycle`/generation） | 交接后存活窗口 `createSubWindow` 被判 stale | 会话级绑定/重绑（D7）；确认 Rust 侧 NAPI 函数引用更新机制；否则改为静态会话分派 |
| R5 | Rust 插件主窗口假设（window 0 / WindowStageCreated 无 window_id） | 主窗口关闭后进程级插件调用失败/报错 | D11 分诊；ArkTS 侧 0→primary 回退或降级；Rust 单测 |
| R6 | 主窗口关闭后 `ExitRequested` 不再触发，依赖「关主窗=退出」的既有应用行为变化 | 产品行为变化 | 设计文档/变更说明明确新语义；`app.exit`/托盘退出保持退出；`on_window_close` 回调可见 |
| R7 | 重启恢复路径与平台 `specified`/want 路由交互（新主 Ability 短暂显示窗口/白屏） | 用户体验 | 跳过 `loadWindowStageContent` 并尽快 `terminateSelf`；Phase 0 E4 验证；必要时先隐藏/最小化（平台限制下评估） |
| R8 | 清理 `disposeAllRenders` 后主窗口渲染根泄漏或独立窗口渲染被误清 | 泄漏/黑屏 | Rust 侧按 window 记录 render owner；`disposeRendersForWindow(0)`；设备用例 B-1/B-2 目视 + render 计数日志 |
| R9 | 显式退出顺序错误（先终止 primary 自身导致其他 stage 未终止） | 进程残留 | `terminateAllAbilityWindows` 先终止非 primary，再 terminateSelf；超时兜底；设备 B-7 |
| R10 | 回归面大（388 例 + 手动 + Float） | 既有功能破坏 | 分阶段验证；Phase 1 后先跑 LocalUnit/Rust/设备最小集；Phase 3/4 全量回归 |

## 9. 开放问题

| # | 问题 | 暂定处理 | 关闭条件 |
|---|---|---|---|
| OQ1 | 平台是否允许主 Ability 销毁后存活独立窗口长期运行（L5/L6） | Phase 0 真机门禁决定 | Phase 0 结论 |
| OQ2 | 主窗口关闭后再次启动应用：恢复聚焦存活窗口 vs 接管为新主窗口 | Phase 1 采用恢复聚焦；接管后续增强 | 产品确认/Phase 4 |
| OQ3 | 深链/新 want 在主窗口关闭后的语义 | Phase 1 至少写入 `latestWantUri`，不丢；事件转发后续 | 产品确认 |
| OQ4 | 进程级插件（tray/menu/statusbar/global-shortcut）在无主 Ability 时的平台行为与降级 | D11 分诊 + 设备 B-10 实测 | Phase 0 E6/Phase 3 |
| OQ5 | 系统主动终止主 Ability（非用户关窗）是否应扫尾独立窗口 | 暂定不扫尾（遵循单 Ability 语义） | Phase 0 E7/产品确认 |
| OQ6 | Rust 侧 `PluginLifecycleEvent` 是否增加 window_id 字段（替代 0→primary 回退） | Phase 1 先用 ArkTS 回退/降级；若 D11 显示需要则增加字段 | Phase 2 设计复核 |
| OQ7 | `createBridgeBindings` 闭包重绑在 Rust NAPI 层的可行机制 | 实现 Phase 1 时验证；必要时改为会话级静态分派 | Phase 1 实现 |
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

> 待真机实验后填写（日期、设备、包版本、E1-E7 结果、hilog 摘录、结论 GO/CONDITIONAL/NO-GO）。
