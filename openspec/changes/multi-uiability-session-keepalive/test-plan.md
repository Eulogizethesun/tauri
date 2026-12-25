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
| tauri | `crates/tauri-runtime-wry` | `ohos_close_action` 决策表；`other_live_windows` 不计 Float/SubWindow（主+Float-only → `ExitGate`）；主窗口关+其他窗口：无 ExitRequested/exit_state/ControlFlow::Exit、close-ability 调用、Destroyed 一次；pending 异步失败按 `attempt_id`/截止时间（5s TTL）清除；最后窗口（主/独立）ExitRequested + prevent_exit；系统 WindowDestroy 主窗口+其他窗口经 `on_close_requested_ohos`/`on_window_close_ohos`：移除 store/registry、Destroyed、不退出；`ohos_all_closed_exit_predicate` 兜底 |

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

- RunAll（4.1，2026-12-24，2in1 `3QC0124C03000791`，Phase 4 分支工作树 = `fd13595cf` +
  Phase 4 未提交改动，HAP 15:12 构建，`runall-demo-1224-phase4d.log`）：
  - 结果：`Total: 388 | Pass: 376 | Fail: 0 | Skip: 12`，与基线 388 = 376✅/0❌/12⏭
    （`e877382d8`）一致；12 条 skip 均为既有限制类（READ_PASTEBOARD、notification 权限、
    NFC 硬件、fault-injection 未启用等）。
  - Option B 下的测试编排（非产品行为改动）：独立 UIAbility 实例在主窗关闭后继续存活，
    因此 std 套件中创建独立 UIAbility 窗口的 3 个用例（`window-ops.ts` 的
    `window.createUIAbilityWindow` / `createUIAbilityWindowRacyAttrs`、`core.ts` 的
    `transparent UIAbility window`）不再在用例结束时关闭派生实例——跑完 RunAll 后
    主窗口 + 3 个独立实例保留在桌面上，由人工逐个关闭（同时作为方案 B 语义的现场演示：
    关主窗 → 其余实例存活；逐个关实例 → 关最后一个时应用退出）。
  - `zombieCloseTests` 在 `TestRunner.svelte` 的 `allTests` 中排到最前（先于任何 UIAbility
    派生用例）：`ut_main_window_close_prevented_keeps_accounting` 的前提是“主窗是最后一个
    存活 UIAbility 根窗口”，此时关主窗走 `ExitRequested` 否决臂；若在派生实例存活时重跑，
    该用例通过 `getAllWindows()` 检测到残留独立 UIAbility 窗口（标签前缀
    `test-uiability-*` / `test-uia-racy-*` / `test-x3-*` / `uia_*` / `uia3_*` /
    `test-transparent-*`，但 `test-transparent-borderless-*` 是 SubWindow 不算根窗口，排除）时显式
    skip，不误判为失败。
  - 该用例会临时打开退出确认模式（`set_exit_confirmation(true)`）以触发
    `confirm-exit-requested`；demo 页面 `App.svelte` 同时监听该事件并弹出“退出应用 / 确认退出？”
    对话框。用例在打开确认模式前设置 `window.__TAURI_TEST_EXIT_CONFIRM_SUPPRESS__`
    （`finally` 复位），`App.svelte` 监听器见此标记直接返回，测试自身的监听与断言不受影响；
    跑完 RunAll 后屏幕上不残留对话框（否则误点 Yes 会调 `plugin:process|exit` 显式退出，
    连带关闭保留的独立实例）。
  - 关键日志确认：`ut_main_window_close_prevented_keeps_accounting` 走
    `ExitRequested → main window close cancelled by ExitRequested veto`，无 close-ability
    分派；`aa dump -l` 显示跑完后主 `EntryAbility` + 3 个 `WindowAbility` 实例并存。
- 手动套件（4.2，hypium，2in1 `3QC0124C03000791`，release HAP `phase4-demo.hap` 18:35 构建 /
  debug HAP `phase4-debug-demo-devtools.hap` 19:05 构建）：
  - 全量轮（12-24，230 例）：`PASS 199 / FAIL 22 / INFRA 9`（INFRA = exit2 基建错，非判据红）。
  - 31 条非绿复验：全部 31 条复跑 PASS（28 条重启前复跑，3 条重启设备清平台表后复验，见下）。
    - 环境自愈（`run_all.py` 跑前 + 例前守卫）：通知权限被翻关 → `ensure_notification_granted()`
      （已允许 no-op；denied 则卸载重装 + 弹窗授予）；hilog 全局级别残留 D → 跑前复原 I；
      LOCATION 授权 → `ensure_location_granted()`；系统定位总开关 OFF → `ensure_location_switch_on()`
      （Tests 页点权限按钮进设置定位页 → dumpLayout 读总开关 → OFF 点开 → 复核 → 关设置）。
      据此复跑 PASS：M30-01/02、M32-03/04、M36-26/34、M09-02/05/06、M10-01/02、M11-03、
      M19-04、M20-02/03、M23-03、M26-02/03/04、M28-01、M30-04、M31-04、M32-02、M33-01。
    - M01-07：Quit 退出白屏缺陷修复（见下）后复跑 PASS（19.4s）；根因 = `TestRunner.svelte` 调
      `tray.setQuickOperation` 未传 `moduleName`，ArkTS 回退 `abilityInfo.moduleName`。
    - M27-03 ③：判据按 30 分钟兜底口径更新（wry `PRINT_TEMP_DIALOG_BACKSTOP_SECS = 30*60`，
      对话框 ✕ 关闭不发终态打印事件 → 判临时 PDF 在盘且关框后 130s 保留），复跑 PASS（149.1s）。
    - M04-01/02/03：`test.db` 夹具补到设备桌面（`/storage/media/100/local/files/Docs/Desktop/test.db`）；
      目录选择器侧栏无「主页」项且「个人」在 y≈1132 → 判位改 x<1200；复跑 PASS。
    - Quit 退出白屏（M14-08 暴露的真缺陷）：托盘菜单 Quit 时 SCB 点击瞬间对 `com.tauri.api` 发
      `startAbility`，旧主 Ability `terminateSelf` 后 AMS 在同一 pid 交付新 EntryAbility（Rust runtime
      已退出）→ 白窗 + 进程不退。修 = 进程级退出闩锁 `BridgeHostRegistry.markProcessExiting()`/
      `isProcessExiting()`：`terminateAllAbilityWindows()` 入口、`SessionTeardown.finalize()`、
      `NativeAbility.onDestroy` 最终 teardown 分支、`finalizeSessionNow()` 置位，`onCreate` 顶部与
      `recoverExistingSession` 检查后 `terminateLaunchInExitingProcess()`。LocalUnit 62/62；18:35 HAP
      上 M14-08 连续 3/4 次 PASS。
  - 平台侧 SCB `AppClientNotifier.clientProxyMap` 饱和（上限 50 条僵尸 pid 不回收，托盘图标点击/
    右键菜单回调到不了应用，`Register client pid fail: out of range`；卸载重装不清表，恢复需重启设备；
    非本次回归）：重启前复跑时阻塞的 3 条在设备重启后全部 PASS——
    - M01-03：④「菜单未关闭」为假红（子串匹配 `Cut` 命中桌面图标标签 `Cutrune`）→ 已改精确文本匹配
      `config.menu_key_present()`（m01.py / m14.py）；19:31 重启后复验 PASS 48.0s（①②③④ 全过）。
    - M01-09：② 托盘图标点击回调被 SCB 拒绝；19:32 重启后复验 PASS 21.5s（①② 全过）。
    - M14-08：新 HAP 上重启前 3/4 次 PASS（第 4 次失败 = SCB 饱和）；19:32–19:33 重启后连跑 3 轮
      全 PASS（23.6 / 23.9 / 23.5s，gone=True，ExitRequested + Kill Reason 全在）。
  - debug 换装段（M15-02）：19:05 debug HAP 三链全过（绿 PASS / 红臂 FAIL(expected) exit=1 / 绿2 PASS）。
- 二轮全量复验（12-24 晚，设备重启后，2in1 `3QC0124C03000791`，同一 HAP）：
  - RunAll（4.1，`runall-demo-1224-phase4e.log`）：`Total: 388 | Pass: 376 | Fail: 0 | Skip: 12`，
    elapsed 182s，`DRIVE-EXIT=0`，与基线一致；跑完 4 个 UIAbility 实例（主 + 3 独立）已 `aa force-stop` 清掉。
  - 手动套件（4.2，`hypium-runall-1224-r2.log`，114.7 min，`results/regression-1224.jsonl` 第 244 行起）：
    全量 230 例 `PASS 229 / FAIL 0 / INFRA 1`（环境自愈全部生效，通知权限/定位授权/定位总开关/hilog 级别
    均未再造成环境红）。唯一非绿 M36-26（基建错 exit=2）：装饰子窗落 (0,0,1140,760)，全量轮主窗 rect
    (76,76,2166,1470) 盖满子窗内「主窗 rect 外」候选采样区（pts=0），与首轮同一签名；单例复跑
    **PASS 22.4s**（三判据全过）。debug 换装段 M15-02 三链全过（绿 PASS / 红臂 FAIL(expected) exit=1 /
    绿2 PASS），跑完已还原 release 包。
- 证据：hilog 关键日志（session id、primary 提升、onDestroy、on_primary_stage_promoted、
  close-ability、terminateAll、ExitRequested）、设备截图（主线程读取）、必要时 `aa dump`。
- 文档：`doc/OHOS窗口遗留问题.md` 问题八/问题九更新；design.md §11 回填 Phase 0 数据。
