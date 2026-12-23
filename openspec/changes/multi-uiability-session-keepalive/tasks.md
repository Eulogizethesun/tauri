# Implementation Tasks — multi-uiability-session-keepalive（方案 B）

按 design.md 五阶段交付。**Phase 0 门禁未 GO/CONDITIONAL 前不写产品代码**。
每阶段先跑单测/最小设备用例再进下一阶段；Phase 4 全量回归。
ArkTS 改动后一律清 `oh_modules` + CompileArkTS 缓存重建（R6）。
分支：`.option-b-ability` / `.option-b-tauri` / `.option-b-tao`（均 `multi-uiability-session-keepalive`）。

## 0. Phase 0 — 平台可行性真机门禁（Go/No-Go）

- [ ] 0.1 在 `ohdev-git` 基线（或最小临时调试命令，不入库）构建 desktop 包并安装到 2in1 真机
- [ ] 0.2 启动主窗口 + 创建 2 个独立 UIAbility 窗口；确认当前多实例基线正常
- [ ] 0.3 仅对主 `UIAbilityContext` 调用 `terminateSelf()`（不扫尾独立窗口）
- [ ] 0.4 E1：记录主 Ability `onDestroy`、存活窗口白屏/可点击/可拖动/可输入/插件调用表现
- [ ] 0.5 E2：存活窗口前台可见 ≥ 20 分钟，记录进程存活、AMS prepare-terminate/ProcessMgr 日志、
      被回收准确时间与触发条件（失焦/最小化/锁屏/切后台/静置）
- [ ] 0.6 E3：存活窗口最小化/失焦/遮挡后恢复行为
- [ ] 0.7 E4：主 Ability 已销毁时再次 `startAbility` 主 Ability（桌面图标/深链）→ 新实例行为、
      want 参数、`onPrepareToTerminate`
- [ ] 0.8 E5：存活独立窗口 `win.restore()`/`showWindow()` 前台化能力
- [ ] 0.9 E6：托盘/菜单栏/状态栏在无主 Ability 时系统表现
- [ ] 0.10 E7：存活窗口 `windowWillClose`/`onPrepareToTerminate` 是否正常触发
- [ ] 0.11 重复 3 次（含冷启动）记录最小存活时长；把结果与 hilog 摘录写入 design.md §11
- [ ] 0.12 给出结论 GO / CONDITIONAL / NO-GO；NO-GO 停止并回报用户做产品决策
- [ ] 0.13 还原 0.1 的任何临时调试改动（如有）

## 1. Phase 1 — openharmony-ability 会话交接 + Rust 主 stage 提升

### 1.1 ArkTS 会话与主指针

- [ ] 1.1 `AbilityStageRegistry`：新增 `primaryWindowId` 与 `getPrimaryWindowId/Stage/Context/Window`；
      `unregisterStage(0, ...)` 提升存活已绑定独立 stage（优先聚焦，否则最小 id）；
      primary 独立 stage 销毁时重选；`getStage/Context(0)` 语义保持
- [ ] 1.2 `WindowManager`：primary 访问器；`context` 随 primary 更新；
      `hasLiveUIAbilityWindows()`/`hasLiveUIAbilityWindowsExcluding(id)`/`promotePrimaryStage(id)`；
      `getAbilityContext(0)` 回退 primary；`getPrimaryWindow()`；`registerUIAbilityStage(0,...)` 重置
      primary=0
- [ ] 1.3 `ProcessInitializer`：`rebindPrimaryContext(module, context, stage)`；
      `createSubWindowForModule` 使用当前映射；交接时不清 `lifecycleByModule`
- [ ] 1.4 `ManagedWindowCreator`：`launchContext`/`ownerStage` 取 `ownerContext ?? primaryContext ??
      getStageContext(0) ?? fallback`
- [ ] 1.5 `BridgeHostRegistry`：`rebindPrimary(sessionId, windowId, context, stage)`、
      `getPrimaryWindowId`；`beginClosing` 仅最终 teardown/显式退出调用；
      `teardownSessionIfEmpty`/协调器（幂等）
- [ ] 1.6 `BridgeSessionHost`：`abilityContext` 可变/getter；`rebindPrimary`（更新 context +
      windowStage，按序投递 `window-stage-create` / `ui-context-ready`）；
      `getWindowForPlugin` 无组件时回退 `WindowManager.getPrimaryWindow()`；
      `getWindowStageForPlugin` 返回当前 primary stage
- [ ] 1.7 `BridgeContexts`：`BaseBridgePluginContext.abilityContext` 动态 getter（委托 host）；
      `getWindowStage()`/`getWindow()` 动态
- [ ] 1.8 `NativeAbility.onDestroy`：`hasSurvivors` 判定（入队前 + 执行时各一次）；
      交接路径 `handoffSession`（清主 stage → rebindPrimary → 通知 Rust promote → 只清本实例字段）；
      最终 teardown 路径保持现有语义；移除无条件 `terminateIndependentAbilityWindows`
- [ ] 1.9 `NativeAbility.destroyMainWindowStageForHandoff`：`clearWindowStage` +
      `onWindowStageDestroy(0)`，不调 `disposeAllRenders`
- [ ] 1.10 `DefaultXComponent`/derive：新增 `dispose_window_render(window_id)` NAPI；交接兜底调
      `dispose_window_render(0)`；确认主组件 `releaseAttachment` 只释放自身 renderOwner
- [ ] 1.11 `NativeWindowAbility`：`onDestroy`/`onWindowStageDestroy` 后调用
      `SessionTeardown.maybeFinalize()`（无存活 stage 时最终 teardown：`onAbilityDestroy` +
      `ability-destroy` + `releaseModuleBridges` + `forgetLifecycle` + 清 storage + dispose）；
      primary 独立 stage 销毁时重选 primary
- [ ] 1.12 `createBridgeBindings` 的 `createSubWindow` 生命周期检查会话化/重绑（design R4）：
      确认 Rust 侧 NAPI 函数引用是否可更新；不可更新则改为会话级分派
- [ ] 1.13 `type.ets`：`OhosWindowStageEventCallback` 增加 `onPrimaryStagePromoted` 类型
- [ ] 1.14 `AppControlPlugin`：新增 `close-ability` action（目标主/primary context，setTimeout(0)
      `terminateSelf`，不扫尾）；`terminate` 改 `terminateAllAbilityWindows()` + primary
      `terminateSelf`；`restart/hide/show/set-color-mode` 使用 primary context
- [ ] 1.15 `WindowManager.terminateAllAbilityWindows()`：先终止非 primary stage，再 terminateSelf
      primary；超时/失败日志；复用方案 A 的 `terminatingAbilityWindows` 防重入思路

### 1.2 Rust（crates/ability / derive / plugin-app-control）

- [ ] 1.16 `lifecycle.rs`：新增 `on_primary_stage_promoted(window_id, native_window_id) -> bool`；
      重新武装 readiness（`WindowStageCreated` + `UiContextReady` 等价语义，不重置
      `session_active`/`session_claimed`，不 emit `Event::WindowCreate`/`Event::Destroy`）；
      鼠标观察绑定到 `window_id`；核对 `on_window_stage_create` 的 `observe_window_mouse(0, ...)`
      是否需要参数化
- [ ] 1.17 `session.rs`/`registry.rs`：确认主 Ability 销毁交接不触发 `release_bridge_session`/
      `AbilityDestroyed`/`close_active_bridge_runtime`；`dispatch_lifecycle` 在
      `WindowStageDestroyed` 后由 promotion 重新激活插件并满足 readiness；
      `dispatch_main_thread_event` 交接后可用
- [ ] 1.18 `plugin-app-control`：`close-ability` 请求/响应类型与 `AppControlExt` 方法；
      `terminate` 语义/文档更新（进程级退出）
- [ ] 1.19 derive：`dispose_window_render(window_id)` 生成函数（按 `ROOT_NODES` window_id 释放 +
      `release_render(owner)`）
- [ ] 1.20 Rust 单测：promotion 后 readiness/session_active/事件序列；最终 teardown 幂等；
      close-ability/terminate 请求；`dispose_window_render` 只删目标窗口
- [ ] 1.21 ArkTS LocalUnit 单测：交接保留会话、primary 切换/重选、动态 context/stage、最终
      teardown 幂等、terminateAll 顺序、重启检测；更新既有 1:1 独占测试
- [ ] 1.22 最小设备验证（可用临时命令触发主 Ability terminate）：B-1/B-2/B-4/B-7 的会话存续面
      （白屏/交互/新建窗口/显式退出）

## 2. Phase 2 — tauri-runtime-wry 关窗/退出拆分 + tao 按需

- [ ] 2.1 `tauri-runtime-wry`：`OhosCloseAction`/`ohos_close_action` 纯函数（含单测）
- [ ] 2.2 `ohos_dispatch_close_ohos`：`CloseAbilityOnly` 分支（pending close + 调用 close-ability
      桥接，不 ExitRequested/exit_state/ControlFlow::Exit）；`ExitGate` 泛化到任意最后窗口；
      `DestroyWindow` 保持
- [ ] 2.3 `ohos_main_window_close_gate` 泛化（最后窗口=任意类型），保持 prevent_exit 语义与
      `Destroyed` 顺序
- [ ] 2.4 `ohos_initiate_close_ability_ohos`：调用 `AppControlExt::close_ability`（经
      `OpenHarmonyApp`）；同步失败清 pending + warn
- [ ] 2.5 `ohos_destroy_message_ohos`：区分「系统销毁主窗口且其他存活」（移除 store/registry、
      派发 Destroyed、不退出）与「最后窗口/退出中」（gate/现有）
- [ ] 2.6 `on_window_close_ohos`/`ohos_all_closed_exit_predicate` 复核：主窗口 pending 回环支持、
      不重复 ExitRequested、`windows` 空兜底
- [ ] 2.7 runtime-wry 单测：决策表、主窗口关+存活不退出、最后窗口（主/独立）退出/prevent、
      系统销毁主窗口+存活、Destroyed 一次
- [ ] 2.8 `tauri/src/window/mod.rs`、`tauri/src/app.rs`：OHOS close/destroy/exit/ExitRequested/
      prevent_exit 文档与注释更新
- [ ] 2.9 tao 核对（`.option-b-tao`）：`MainEvent::Input` window 0 假设、`handle_window_destroy`、
      `app.terminate` 目标；仅在确认需要时改，附单测/设备验证
- [ ] 2.10 设备验证：B-1/B-4/B-5/B-6 完整走通（含 prevent_exit）

## 3. Phase 3 — 插件分诊实现 + 重启恢复 + 深链

- [ ] 3.1 按 design D11 清单逐项处理 ArkTS 插件：menu（`MenuPlugin`/`menu.ets` primary 重绑与
      预定义动作）、statusbar（`StatusbarPlugin`/`StatusBarUtils` 重新 claim 与点击恢复）、
      files/notification/system-state+NowPlaying/accessibility/account/resource/url/permission/
      updater/autostart/navigation/webview 的动态 primary 或 primary 窗口回退；clipboard/audio/
      fault-injection 核对无需改
- [ ] 3.2 Rust 侧插件主窗口假设核对（menu/statusbar/app-control/window/files 客户端
      `session_generation`/`is_active()` 在交接后保持有效；`tao` 焦点路由主窗口假设）
- [ ] 3.3 `NativeAbility.onCreate` 活跃会话检测（D10）：不重复 `prepare/init`；跳过
      `loadWindowStageContent`；`restorePrimaryWindow()` + `terminateSelf()`
- [ ] 3.4 深链/want：恢复路径写入 `latestWantUri`（或按 OQ3 处理）；不丢 URI
- [ ] 3.5 `NativeWindowAbility` 恢复路径与活跃会话的交互核对
- [ ] 3.6 设备验证：B-3/B-8/B-9/B-10

## 4. Phase 4 — 全量回归、文档与验收

- [ ] 4.1 388 例 RunAll 全量回归（head 对比）
- [ ] 4.2 手动套件（hypium）回归
- [ ] 4.3 Float 子窗口 + 多 UIAbility 既有设备用例回归
- [ ] 4.4 B-11 系统终止、B-12 长时间存活（≥20min）复验
- [ ] 4.5 mobile 形态回归（确认无独立 UIAbility 窗口路径不受影响）
- [ ] 4.6 文档：`doc/OHOS窗口遗留问题.md` 问题八/问题九更新（方案 B 实现与已知限制）、
      design.md §11 Phase 0 记录、openspec specs 同步
- [ ] 4.7 代码审查 + 独立复核；用户验收
- [ ] 4.8 汇总改动到分支（不 push / 不开 PR，除非用户明确要求）
