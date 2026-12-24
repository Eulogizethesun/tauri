# ohos-multi-uiability-session-keepalive Specification

## Purpose
定义多 UIAbility 会话保活（方案 B）：单个 UIAbility 关闭不终止同进程其他 UIAbility 实例，桥接会话与主 Ability 生命周期解耦；主 Ability 销毁时若有存活独立 UIAbility 窗口则交接会话并提升主指针；仅最后一个 UIAbility 根窗口关闭时退出应用；显式退出终止全部实例；会话最终 teardown 幂等；主窗口关闭后重新启动恢复存活主窗口。

## Requirements
### Requirement: 单个 UIAbility 关闭不终止其他 UIAbility 实例
应用包含主 UIAbility（windowId = 0）与一个或多个独立 UIAbility 窗口（windowId > 0）时，关闭任意一个窗口 SHALL 只结束该窗口对应的 UIAbility 实例；其他窗口 SHALL 保持显示、可交互、可继续使用 bridge/插件 API。共享桥接会话（ArkTS `BridgeHostRegistry` 会话与 Rust `ActiveBridgeSession`）、插件实例、Rust 渲染根与进程级生命周期映射 SHALL 在仍有存活 UIAbility stage 时保持有效，不得因主 Ability 销毁而销毁会话或调用进程级渲染清理。

#### Scenario: 关闭主窗口且存在独立窗口
- **WHEN** 主窗口（windowId = 0）被关闭，且至少存在一个存活的独立 UIAbility 窗口
- **THEN** 主 Ability SHALL 通过 `terminateSelf()` 正常结束（不绕过关闭拦截器）
- **AND** 独立 UIAbility 窗口 SHALL 不白屏，且可点击、输入、拖动、新建/关闭窗口、调用插件 API
- **AND** 运行时 SHALL NOT 派发 `ExitRequested`、SHALL NOT 设置 `exit_state` 或 `ControlFlow::Exit`
- **AND** 主窗口 SHALL 派发一次 `Destroyed` 事件

#### Scenario: 主窗口关闭后的主指针提升
- **WHEN** 主 Ability 销毁且存在存活独立 UIAbility stage
- **THEN** `WindowManager`/`AbilityStageRegistry` SHALL 将 primary 指针提升到一个存活独立 stage（优先聚焦，否则最小 windowId）
- **AND** `BridgeSessionHost` 的 abilityContext/windowStage、插件上下文、`ProcessInitializer` 的 context/stage 映射与 `WindowManager.context` SHALL 更新为该存活 Ability 的 context/stage
- **AND** Rust 插件 readiness SHALL 通过主 stage 提升回调重新武装，`session_active` SHALL 保持 true
- **AND** Rust SHALL NOT 派发 `AbilityDestroyed`、`Event::Destroy` 或关闭 bridge runtime

#### Scenario: 主窗口关闭后新建窗口
- **WHEN** 主 Ability 已销毁，存活独立窗口创建 Float 子窗口或新独立 UIAbility 窗口
- **THEN** 创建流程 SHALL 使用当前 primary 的存活 context/stage（而非已销毁主 Ability 的 context）
- **AND** 创建 SHALL 成功且新窗口可正常关闭

### Requirement: 最后一个窗口关闭时退出应用
仅当最后一个存活的 UIAbility 根窗口关闭时，应用 SHALL 进入退出流程；该规则适用于主窗口与独立 UIAbility 窗口（Float/SubWindow 子窗口是所属 UIAbility 的附属，不计入存活性判定；所属 UIAbility 终止时系统一并销毁其子窗口，每个子窗口各自收到 `WindowDestroy` 并派发一次 `Destroyed`；仅剩主窗口 + Float 子窗口时关闭主窗口即视为最后一个根窗口关闭）。

#### Scenario: 关闭最后一个窗口
- **WHEN** 最后一个存活窗口被关闭且未被 `prevent_exit` 阻止
- **THEN** 运行时 SHALL 派发 `ExitRequested` 并进入退出链（`exit_state=true`、`ControlFlow::Exit`）
- **AND** 应用 SHALL 终止所有存活 UIAbility 实例并退出，不留下约 11 分钟的进程残留

#### Scenario: prevent_exit 阻止最后一个窗口关闭
- **WHEN** 应用注册了 `prevent_exit` 且最后一个窗口被关闭
- **THEN** 窗口 SHALL 保留，应用 SHALL NOT 退出，会话与状态 SHALL 不被清理

#### Scenario: 非最后窗口关闭
- **WHEN** 存在多个存活窗口且关闭其中一个非主窗口
- **THEN** 仅该窗口对应的 UIAbility 实例结束，其他窗口与会话保持，SHALL NOT 触发 `ExitRequested`

### Requirement: 显式退出应用终止全部 UIAbility 实例
`app.exit()`、`request_exit()`、托盘/菜单退出等显式退出 SHALL 终止全部存活 UIAbility 实例（含已提升的 primary stage）并退出进程；不得只结束调用者而留下其他实例。

#### Scenario: 多窗口存活时显式退出
- **WHEN** 主窗口与多个独立窗口存活，应用调用显式退出
- **THEN** 退出链 SHALL 终止所有存活 UIAbility stage（先非 primary，再 primary）
- **AND** 进程 SHALL 退出且无窗口/进程残留

#### Scenario: 主窗口已关闭时显式退出
- **WHEN** 主 Ability 已销毁、独立窗口存活，应用调用显式退出
- **THEN** 退出链 SHALL 通过提升后的 primary context 终止所有存活实例并退出

### Requirement: 会话最终 teardown 幂等
当最后一个存活 UIAbility stage 销毁时，会话 SHALL 执行最终 teardown：通知 Rust `onAbilityDestroy`（`AbilityDestroyed` + `Event::Destroy`）、派发 `ability-destroy` 生命周期、释放模块桥接、清理存储并 `BridgeHostRegistry.dispose`。该 teardown SHALL 幂等，可由主 `NativeAbility` 或最后一个 `NativeWindowAbility` 任一路径触发。

#### Scenario: 最后一个独立窗口销毁触发最终 teardown
- **WHEN** 主 Ability 已销毁，最后一个独立 UIAbility 窗口销毁
- **THEN** 最终 teardown SHALL 执行一次且仅一次
- **AND** Rust bridge session SHALL 被释放，进程 SHALL 按退出链退出

#### Scenario: 交接期间存活窗口并发关闭
- **WHEN** 主 Ability 交接过程中最后一个存活窗口也进入销毁
- **THEN** 会话 SHALL 收敛到最终 teardown 且不重复释放/不泄漏
- **AND** 不得出现白屏崩溃或僵尸会话

### Requirement: 主窗口关闭后重新启动应用恢复存活主窗口
主窗口关闭且会话仍存活时，用户再次启动应用 SHALL NOT 重复初始化会话或产生重复主窗口；新主 Ability SHALL 恢复并聚焦当前 primary 存活窗口后自行结束。

#### Scenario: 主窗口关闭后再次启动
- **WHEN** 主 Ability 已销毁且存在存活独立窗口，用户通过桌面图标/启动入口再次启动应用
- **THEN** 新主 `NativeAbility` SHALL 检测到活跃会话，不调用 `prepare`/`module.init`
- **AND** SHALL 恢复/聚焦 primary 存活窗口，然后 `terminateSelf()` 结束自身
- **AND** 存活窗口与会话 SHALL 不受影响；应用 SHALL NOT 崩溃或白屏

#### Scenario: 无活跃会话时正常启动
- **WHEN** 进程内无活跃会话（冷启动或上次会话已 teardown）
- **THEN** 启动路径 SHALL 保持现有初始化流程不变
