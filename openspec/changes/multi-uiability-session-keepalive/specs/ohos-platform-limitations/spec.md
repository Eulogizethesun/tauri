## ADDED Requirements

### Requirement: 主 Ability 销毁后独立 UIAbility 实例存活的平台边界
方案 B（`multi-uiability-session-keepalive`）以「单个 UIAbility 关闭后其他 UIAbility 实例继续存活」为目标。实现 SHALL 遵守以下平台限制并经 Phase 0 真机门禁验证：① 主窗口（windowId = 0）不能被应用通过 `destroyWindow` 销毁，主窗口关闭只能通过主 Ability `terminateSelf()`；② UIAbility 类型窗口无窗口级隐藏 API，PC/2in1 上 `hideAbility()` 被拒；③ 绕过关闭拦截器让系统直接关闭主窗口会 ClearSession 直接杀进程；④ 历史实测（问题八/问题九）主 Ability 销毁后存活独立 UIAbility 实例约 11 分钟被 AMS 回收。若 Phase 0 判定为 NO-GO，方案 B 在 2in1 无可行形态，须回到产品决策（保留方案 A 或拒绝关闭主窗口）。

#### Scenario: 主 Ability 销毁后存活窗口的前台存活
- **WHEN** 主 Ability 经 `terminateSelf()` 销毁且独立 UIAbility 窗口存活并处于前台/可见
- **THEN** Phase 0 真机实验 SHALL 记录存活窗口的可交互性、进程存活时长、AMS 回收触发条件与准确时间
- **AND** 结论（GO / CONDITIONAL / NO-GO）与证据 SHALL 写入 design.md §11

#### Scenario: Phase 0 判定 NO-GO
- **WHEN** 真机实验证明存活窗口被立即或分钟级回收/无法交互
- **THEN** SHALL NOT 合入方案 B 产品代码，并 SHALL 向用户回报以重新决策

#### Scenario: 主窗口关闭的可行路径
- **WHEN** 应用需要关闭主窗口且保留其他独立窗口
- **THEN** 关闭 SHALL 继续经过 `requestWindowClose` 拦截链并最终由主 Ability `terminateSelf()` 完成
- **AND** SHALL NOT 调用 `destroyWindow(0)` 或绕过拦截器直接关闭主窗口
