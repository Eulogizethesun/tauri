# ohos-window-close-exit Specification

> **验证证据归属（2026-12-18 更新）**：本 spec 记录的关闭链修复与真机复验（2026-12-15/16，device 3QC0124C11000038）对应的改动均已提交：tauri#267（ohdev）的 `crates/tauri-runtime-wry` 提交 `547ae7ad6`（Destroyed 去重）与 `08eaf732c`（Destroyed 派发至已注册监听器）；tao#33（ohdev）的关闭请求订阅（`src/platform_impl/ohos/window.rs` 的 `WINDOW_CLOSE_SUBSCRIPTIONS`）；openharmony-ability#63 的会话/窗口创建状态接口（原 `crates/ability/src/app.rs` 已拆分为 `crates/ability/src/app/{mod,session}.rs`）。

## Purpose
TBD - created by archiving change ohos-main-window-close-zombie. Update Purpose after archive.

## Requirements

### Requirement: 主窗关闭优雅退出

单 UIAbility 主窗(Registry `is_ui_ability_main`)的前端 close 在 CloseRequested 与 ExitRequested 两级 veto 均未 prevent 时,应用 SHALL 经 app-control 桥优雅终止(terminateSelf),进程退出,不残留"窗口活着但记账已删"的僵尸态。

#### Scenario: 主窗 close 全链未 prevent

- **WHEN** 前端对主窗调用 `getCurrent().close()` 且两级 veto 均未 prevent
- **THEN** 进程退出(hilog 出现 terminateSelf 终止链,app 进程消亡);RunEvent 级与窗口监听器级(`Window::on_window_event`)的 `WindowEvent::Destroyed` 均在终止派发前恰派发一次;不存在窗口命令静默失效的窗口期

#### Scenario: 主窗 close 被 ExitRequested prevent

- **WHEN** 前端 close 主窗且 app 在 ExitRequested 回调中 prevent
- **THEN** 关闭整体取消:OS 窗口保持可见,store/registry 记账不变,后续窗口命令(getter 与 min/max/close alike)继续应答;再次 close 可重入同一门

#### Scenario: 主窗 close 不触达 destroy-window 桥命令

- **WHEN** 主窗走 close 链
- **THEN** 零 `ohos.window/destroy-window` 桥调用派发(主窗 id=0 必拒的调用不再产生)

### Requirement: 全窗关闭退出出口统一

任何路径(主窗门或子窗销毁确认)摘除最后一个 store 条目且 ExitRequested 未 prevent 时,事件循环 SHALL 设置退出控制流,进程经 app-control 桥 terminate 退出;ExitRequested 派发与退出控制流设置均恰一次(exit_state 去重)。

#### Scenario: 最后一个窗口经子窗确认路径关闭

- **WHEN** 销毁确认后 store 变空且 ExitRequested 未 prevent
- **THEN** 进程经与主窗相同的终止链退出(显式设置循环退出,非依赖系统 LoopDestroyed 兜底)

#### Scenario: 退出出口去重

- **WHEN** ExitRequested 已派发过(exit_state 已置)后再次到达摘除最后条目的路径
- **THEN** 不重复派发 ExitRequested,退出控制流设置恰一次

### Requirement: 文档证伪修正

`doc/OHOS窗口遗留问题.md` 问题一的"单窗口应用完全不受影响"陈述 SHALL 按外部报告证伪修正,并收录主窗关闭僵尸问题条目(引用报告与修复语义)。

#### Scenario: 文档修正后检索

- **WHEN** 在该文档中检索问题一相关陈述
- **THEN** "单窗口应用完全不受影响"原句已修正,新条目含报告路径引用与修复语义描述

## Known Limitations

1. **OHOS 主窗 `Destroyed` 的派发时点是确认关闭后、退出请求提交前**：主窗 gate 在确认关闭（ExitRequested 未 veto）后、设置退出控制流之前派发 `RunEvent::WindowEvent(Destroyed)` 并投递给该窗口的 Rust 监听器（`Window::on_window_event`）；`terminateSelf` 随后才在循环销毁阶段执行。子窗口则在 OS 销毁确认后才派发。派发时窗口的 webview 已随 `manager.on_window_close` 从管理器摘除（主窗与子窗口相同），因此 JS 侧 `tauri://destroyed` 不会触发（无 webview 可送达），仅 Rust 监听器可见。实现过程中曾出现监听表同线程自锁（`on_close_requested_ohos` 的守卫跨越整个关闭链，gate 内再次 lock 即死锁；真机 3QC0124C11000038 表现为回调后主线程冻结、AAFwk 报 `THREAD_BLOCK_3S`），已通过收窄守卫作用域修复；2026-12-15 在主窗注册了 3 个窗口事件监听器（框架内建 per-window、window-state 插件、示例 app 的 on_window_event 各一）的调试构建上真机复验（同设备）：CloseRequested(main) 恰一次、ExitRequested code=None 恰一次、`[wry] WindowEvent::Destroyed dispatched to N window event listener(s)`，N = 派发时已注册的 Rust 监听器数（当前示例树为 3：`manager/window.rs:95` attach_window + window-state `on_window_ready` + `examples/api` lib.rs:795 `on_window_event`；12-15 复验日志为 2 是当时构建少注册了一个监听器，非“注册时序”机制）、terminateSelf 发出、进程 0.3s 内消亡、本应用零条 `THREAD_BLOCK`（同窗口期设备缓冲另有 5 条冻结报告属其他应用 com.richerfu.texune，按行内 bundleName 排除）。附带一处与桌面的顺序差异：OHOS 在派发 `Destroyed` 之前已把该窗口从 wry 内部的窗口存储（`WindowsStore`）摘除，桌面通用路径则先派发监听器、之后才摘除；因此 OHOS 上 Destroyed 监听器此刻调用窗口 getter（经 runtime 命令回查 wry 存储）会得到 Err，桌面在同一阶段仍能解析。tauri 管理器层的 window/webview 记账在回调阶段即被 `manager.on_window_close` 移除（两平台相同）；window-state 插件在 CloseRequested 阶段保存，不受影响。

