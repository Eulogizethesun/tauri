# Proposal — multi-uiability-session-keepalive（方案 B）

## Why

多 UIAbility 窗口（desktop/2in1）落地后，`NativeWindowAbility`（独立窗口，windowId > 0）与主
`NativeAbility`（主窗口，windowId = 0）在系统语义上都是平等的 UIAbility 实例：关闭一个实例只结束
它自己，其他实例继续存活。但当前 Tauri/openharmony-ability 实现仍是**主 Ability 独占桥接会话**的
单实例模型：

- 关闭主窗口 = 退出整个应用：`ohos_main_window_close_gate` → `ExitRequested` →
  `ControlFlow::Exit` → `AppControlPlugin` terminate → 主 Ability `terminateSelf()`。
- 主 `NativeAbility.onDestroy` 无条件 `beginClosing(sessionId)` → Rust `onAbilityDestroy`
  （`AbilityDestroyed` + `Event::Destroy`，关闭 bridge runtime）→ `releaseModuleBridges`
  （`disposeBridge` + `ProcessInitializer.forgetLifecycle`）→ `BridgeHostRegistry.dispose`。
  独立 UIAbility 窗口的 UIAbility 实例还活着，但共享桥接会话、插件实例、Rust 渲染根全部被销毁 →
  **白屏 + 无法交互**（`doc/OHOS窗口遗留问题.md` 问题九）。

方案 A（已实现、PR #187 已关闭）在主 Ability 销毁时把其他独立 UIAbility 窗口一并
`terminateSelf()`，即「关主窗 = 关全部」；这违背「一个 UIAbility 被关闭后其他 UIAbility 实例继续
存活」的平台/用户语义。本变更为**方案 B**：保持主窗口关闭只关闭主 Ability，其他独立窗口继续
存活、可交互，最后一个窗口关闭时才退出应用；显式退出应用（`app.exit` / 托盘退出等）仍结束全部。

## What Changes

- **openharmony-ability（ArkTS）**：
  - `NativeAbility.onDestroy` 拆分为「交接（handoff）」与「最终销毁（teardown）」两条路径：
    仍有存活的独立 UIAbility stage 时保留 `BridgeHostRegistry` 会话、插件实例、Rust bridge、
    `ProcessInitializer` 生命周期映射；只清主 Ability 自己的窗口/stage/监听器。
  - 主窗口渲染清理从进程级 `disposeAllRenders()` 改为按窗口/按 render owner 清理，避免误杀
    存活独立窗口的 Rust 渲染根。
  - 主上下文/主 WindowStage 改为**可转移的主指针**：`AbilityStageRegistry`/`WindowManager`
    记录 `primaryWindowId`，主 Ability 销毁时提升存活独立 stage 为主 stage；同步更新
    `BridgeSessionHost.abilityContext/windowStage`、`BaseBridgePluginContext`（改为动态读取）、
    `ProcessInitializer` 的 context/stage 映射、`WindowManager.context`。
  - `NativeWindowAbility` 在最后一个 stage 销毁时触发会话最终 teardown（通知 Rust
    `onAbilityDestroy`、`ability-destroy` 生命周期、释放模块桥接、清理存储、dispose 会话）。
  - 新增主 stage 提升 NAPI 回调（ArkTS → Rust），用于重新武装 Rust 插件 readiness、重新绑定窗口
    鼠标追踪，不触发 `Event::WindowCreate` / `Event::Destroy`。
  - 显式退出路径（`AppControlPlugin` terminate）把「只终止独立窗口」改为「终止全部存活 Ability
    窗口（含已提升的主 stage）+ 主/提升上下文 `terminateSelf()`」。
- **openharmony-ability（Rust）**：
  - `ActiveBridgeSession` 生命周期与会话参与者绑定：主 Ability 销毁但会话仍活跃时不调用
    `release_bridge_session` / `AbilityDestroyed` / `Event::Destroy`。
  - `BridgePluginRegistryState` 增加主 stage 提升处理：重放 `WindowStageCreated`/`UiContextReady`
    等 readiness 而不关闭 runtime；`on_window_stage_destroy(0)` 仍按现有路径清理 0 号窗口几何缓存
    并派发 `Event::WindowDestroy{0}`。
  - 新增 NAPI 生命周期函数 `on_primary_stage_promoted(window_id)`（或等价命名），并参数化窗口鼠标
    观察的 windowId。
  - `AppControlExt::terminate` / 插件 terminate 语义扩展为进程级退出（终止全部 Ability 实例）。
- **tauri-runtime-wry（+ tauri 文档/类型注释）**：
  - 拆分「关闭主窗口」与「退出应用」：`ohos_dispatch_close_ohos` 在主窗口（registry main 且
    OS window id == 0）关闭时，若还有其他存活窗口 → 走**只关闭主 Ability**分支（新桥接动作
    `close-ability`，插入 pending close，不派发 `ExitRequested`、不置 `exit_state`、不设
    `ControlFlow::Exit`）；只有最后一个窗口关闭才走退出 gate。
  - 「最后一个窗口」退出 gate 泛化到任意窗口类型（含独立 UIAbility 窗口作为最后窗口），保持
    `prevent_exit` 语义。
  - `ohos_destroy_message_ohos` / `on_window_close_ohos` 区分「系统销毁主窗口但还有存活窗口」
    （移除主窗口条目、派发 Destroyed、保持运行）与「最后窗口销毁」（退出）。
  - 更新 `tauri/src/window/mod.rs`、`tauri/src/app.rs` 中 OHOS 主窗口 close/destroy/exit 注释与文档。
- **tao**：
  - 视 Phase 0/2 结果决定是否改动：`MainEvent::Input` 硬编码 window_id 0、`handle_window_destroy`
    注释、`app.terminate(&env,0)` 在无主 Ability 场景的调用目标；优先保持事件循环/退出链不变，
    仅修正发现的主窗口假设。
- **插件层**：依赖 `context.abilityContext` / `getWindowStage()` / 主窗口 id 0 的插件（menu、
  statusbar、tray、app-control、window-state、deep-link 等）改为使用动态主上下文/主 stage 或
  在主窗口不存在时降级/回退到提升后的主窗口（详见 design.md 插件分诊表）。
- **重新启动策略**：主窗口关闭后用户再次启动应用（新的主 `NativeAbility` 实例）时，检测到已有
  活跃会话 → 不重复 `prepare`/`init`，恢复/聚焦存活的提升主窗口，然后新主 Ability
  `terminateSelf()`（Phase 1 策略；「新主 Ability 接管为主窗口」作为后续可选增强）。
- **验证基建**：examples/api 复用 `create_ui_ability_window` / `create_ui_ability_windows_x3`，
  新增「只关主 Ability」「关最后一个独立窗口」「显式退出」「重新启动」设备用例；补
  LocalUnit/Rust/runtime-wry 单测。

## Capabilities

### New Capabilities
- `ohos-multi-uiability-session-keepalive`: 单 UIAbility 关闭后其他 UIAbility 实例继续存活的
  跨层支持——ArkTS 会话交接/主指针提升/按窗口渲染清理、Rust 会话与 readiness 保持、tauri 运行时
  关窗与退出语义拆分、插件动态上下文绑定、重启恢复策略。

### Modified Capabilities
- `ohos-multi-uiability-windows`: 补充「单实例关闭语义 / 最后窗口退出 / 主 Ability 销毁后会话
  存续」规格；原 D12 join 模型仅保留「重启恢复」路径所需的最小行为。
- `ohos-platform-limitations`: 记录主 Ability 销毁后独立实例被系统回收时限（问题八实测 ~11 分钟）
  的 Phase 0 真机复核结论与最终限制。

## Impact

- **代码面**：openharmony-ability（ArkTS `NativeAbility`/`NativeWindowAbility`/
  `BridgeHostRegistry`/`BridgeSessionHost`/`BridgeContexts`/`WindowManager`/
  `AbilityStageRegistry`/`ProcessInitializer`/`DefaultXComponent`；Rust `lifecycle.rs`/
  `session.rs`/`registry.rs`/`plugin-app-control`/`plugin-window`），tauri（`tauri-runtime-wry`
  close/exit 路径 + 文档），tao（少量假设修正），插件（按分诊表）。
- **风险等级：High**：
  - **平台可行性风险（最高）**：问题八实测主 Ability 销毁后，存活独立 UIAbility 实例约 11 分钟后
    被 AMS 回收；问题九白屏窗口同样只存活约 11 分钟。方案 B 必须先通过 **Phase 0 真机门禁**
    证明「主 Ability 正常 `terminateSelf` 后，存活独立窗口在前台/可见状态下能持续交互且进程不被
    立即回收」；若平台会立即/短时回收，方案 B 在 2in1 无可行形态，需回到产品决策（保留方案 A 或
    拒绝关闭主窗口）。
  - 生命周期时序竞态（主销毁与独立窗口销毁/新建并发）、主上下文/主 stage 转移遗漏导致插件调用失败
    或白屏。
  - 插件层主窗口假设（menu/statusbar/tray 等）在无主窗口时的降级/回退行为。
  - 回归面：现有 388 例 RunAll、手动套件、多 UIAbility 设备用例、Float 子窗口路径。
- **明确不做**：不改 mobile（无独立 UIAbility 窗口，维持 singleton）；不把进程级插件 per-ability
  化；不做每 Ability 多 Runtime；不实现「新主 Ability 接管为新主窗口」（仅恢复聚焦存活窗口，
  接管列为后续增强）；不改变退出码恒 0；不引入主线程 `block_on`/`recv_timeout`。

## Relationship to Option A / multi-uiability-windows

- 方案 A（`WindowManager.terminateIndependentAbilityWindows()` + `NativeAbility.onDestroy`/
  `AppControlPlugin` 调用，PR #187 已关闭）在本方案中**只保留用于显式退出应用**：主窗口普通关闭
  不再调用它；显式退出改为终止全部存活 Ability 窗口。
- 与既有 `multi-uiability-windows` 变更的关系：本方案沿用其多实例窗口/窗口 id 分配/`specified`
  路由/`BridgeHostRegistry` 单会话模型，不恢复旧版 per-window Rust 会话 join 模型；仅在重启恢复
  路径复用「检测已有活跃会话」的最小逻辑。
