# Test Plan — multi-uiability-session-keepalive（方案 B）

> 与 design.md §7 / tasks.md 对应。Phase 0 门禁先于所有实现；每阶段先单测再设备最小集，
> Phase 4 全量回归。

## 0. 环境

- 设备：2in1 desktop 真机（与问题八/问题九同型号优先，便于对比 ~11 分钟数据）；mobile 设备仅做回归。
- 构建：`OHOS_DEVICE_TYPE=desktop`；`DEVECO_HOME` 显式 export；ArkTS 改动清 `oh_modules` +
  CompileArkTS 缓存；测试包按套件要求带 devtools feature。
- 观测：`hdc shell hilog` 稳定抓取（line-buffered 后台）；需要时 `hilog -b D`。
- 子 agent 不读截图；设备截图由主线程读取。

## 1. Phase 0 门禁用例（临时调试，不入产品代码）

| ID | 步骤 | 记录/判据 |
|---|---|---|
| P0-1 | 启动主窗口 + 2 独立 UIAbility 窗口，确认基线正常 | 3 窗口可交互 |
| P0-2 | 仅主 `UIAbilityContext.terminateSelf()` | 主 Ability `onDestroy` 触发；存活窗口是否白屏/可点击/可拖动/可输入 |
| P0-3 | 存活窗口前台保持 ≥20 分钟 | 进程存活？AMS prepare-terminate/`ProcessMgr isLast` 时间与触发条件 |
| P0-4 | 存活窗口最小化/失焦/遮挡/切后台后恢复 | 是否被回收；恢复是否可用 |
| P0-5 | 主已销毁时再次 `startAbility` 主 Ability | 新实例是否创建、want 参数、`onPrepareToTerminate` |
| P0-6 | 存活独立窗口 `win.restore()`/`showWindow()` | 能否前台化 |
| P0-7 | 无主 Ability 时托盘/菜单栏/状态栏 | 系统表现记录 |
| P0-8 | 存活窗口 `windowWillClose`/`onPrepareToTerminate` | 是否仍触发 |
| P0-9 | 重复 3 次（含冷启动） | 最小存活时长；结论 GO/CONDITIONAL/NO-GO 写入 design §11 |

> 2026-12-23 已执行（2in1 3QC0124C03000791，API 26，3 轮冷启动）：结论 **GO**，P0-1..P0-9 结果与
> hilog 摘录见 design.md §11。

## 2. 单元测试矩阵

| 层 | 文件/模块 | 用例 |
|---|---|---|
| ArkTS | `native_ability/src/test/LocalUnit.test.ets` | 主销毁+存活 stage → 会话未 closing/dispose、primary 提升、context/stage 重绑、插件生命周期 destroy→create 顺序；`onWindowStageDestroy` 置 `handoffPending` 不 enqueue `destroyWindowStageIfActive`、`onWindowStageDestroy(0)` 只调一次；`rebindPrimary` 后 `uiContextReady`/`uiContextLifecycleReady` 恢复、迟到 `detachComponent` 因 epoch 为 no-op；最后 stage 销毁 → 最终 teardown 一次（幂等）；primary 独立 stage 销毁 → primary 重选；terminateAll 顺序与超时、与 `close-ability` 共享守卫；活跃会话检测在 `publishStorage`/`WindowManager.init` 前早退、不重复 prepare/init；既有独占测试更新 |
| Rust | `crates/ability`（registry/session/lifecycle/derive） | `on_primary_stage_promoted` → `PrimaryStagePromoted`（destroy→create→ui-context-ready）恢复 readiness、`session_active` 保持、`WindowStageDestroyed` 不重置插件 `activated`、不派发 `AbilityDestroyed`/`Event::Destroy`、`Event::WindowDestroy{0}` 一次；最终 `on_ability_destroy` 关闭 runtime；`dispose_window_render(0)` 只删 window 0；close-ability/terminate 请求解析；registry 生命周期重放；`createSubWindow` 会话级静态分派（旧 Ability 实例销毁后仍可用） |
| tauri | `crates/tauri-runtime-wry` | `ohos_close_action` 决策表；`other_live_windows` 不计 Float/SubWindow（主+Float-only → `ExitGate`）；主窗口关+其他窗口：无 ExitRequested/exit_state/ControlFlow::Exit、close-ability 调用、Destroyed 一次；pending 异步失败按 `attempt_id`/截止时间/`close-ability-failed` 清除；最后窗口（主/独立）ExitRequested + prevent_exit；系统 WindowDestroy 主窗口+其他窗口经 `on_close_requested_ohos`/`on_window_close_ohos`：移除 store/registry、Destroyed、不退出；`ohos_all_closed_exit_predicate` 兜底 |

## 3. 设备集成用例

| ID | 前置/步骤 | 判据 | Phase |
|---|---|---|---|
| B-1 | 主窗口 + 1 独立窗口；点主窗口 ✕ | 主窗消失；独立窗不白屏、可点击/输入/拖动；进程存活；无 ExitRequested | 1/2 |
| B-2 | 主窗口 + 2 独立窗口；关主窗口 | 两个独立窗均存活可交互；primary 提升正确（插件调用成功） | 1/2 |
| B-3 | B-2 后从存活窗口新建 Float 与独立窗口并关闭 | 创建/关闭成功；会话正常 | 1/3 |
| B-4 | 主 + 2 独立；关 1 个独立窗口 | 仅该窗口关闭，其余存活；无 ExitRequested | 1/2 |
| B-5 | B-1 后关最后独立窗口 | ExitRequested → Exit；进程退出；无残留 | 2 |
| B-6 | 注册 prevent_exit；关最后窗口 | 窗口保留不退出；会话不清 | 2 |
| B-7 | 多窗口存活时 `app.exit`/托盘退出 | 全部窗口关闭；进程退出；无 ~11min 残留 | 1/2 |
| B-8 | B-1 后桌面图标/启动入口再启动 | 不崩溃/不白屏；存活窗恢复聚焦；新主 Ability 结束；会话有效 | 3 |
| B-9 | B-1 后触发深链 | 不崩溃；URI 进入会话（或按 OQ3 记录）；存活窗可用 | 3 |
| B-10 | B-1 后调用 window/app-control/menu/statusbar/tray 等插件 | 按 D11 预期工作或明确降级；无崩溃/未处理异常 | 3 |
| B-11 | 任务栏/Dock 关闭、AMS 回收 | 行为符合 D1/D3/D9；无残留 | 4 |
| B-12 | B-1 后存活窗口保持/交互 ≥20 分钟 | 持续可交互（或记录平台回收条件） | 4 |
| B-13 | 388 例 RunAll + 手动套件 + Float + 多 UIAbility 既有用例 | 全绿 | 4 |

## 4. 回归与证据

- RunAll：记录 head 与总数/通过/失败/跳过对比（基线 388 = 376✅/0❌/12⏭）。
- 手动套件：hypium 手动套件基线回归。
- 证据：hilog 关键日志（session id、primary 提升、onDestroy、on_primary_stage_promoted、
  close-ability、terminateAll、ExitRequested）、设备截图（主线程读取）、必要时 `aa dump`。
- 文档：`doc/OHOS窗口遗留问题.md` 问题八/问题九更新；design.md §11 回填 Phase 0 数据。
