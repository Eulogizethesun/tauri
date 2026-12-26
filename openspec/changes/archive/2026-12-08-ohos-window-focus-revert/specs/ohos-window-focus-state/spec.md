# Spec Delta

## REMOVED Requirements

### Requirement: Creation-time focus intent SHALL map to persistent focusability (p3 修复变体 m1)

**Reason**: 该映射把 upstream 的"创建时不聚焦"语义翻译成 gtk `accept_focus(false)` 式的持久不可聚焦(OHOS 无等价表达),导致以 `focused:false` 创建的预热/子窗永久不接收键盘事件、不绑定输入法(cbe44271 引入、#174 扩到所有窗口),属行为回归;真机与 2026-09-01 发布点(`4c4f3075`)对比已证实旧行为为忽略该属性。

**Migration**: 需要持久不可聚焦的应用改为在窗口创建后显式调用运行期 `set_focusable(false)`(公开 API 与 deferred 补发语义不变);仅需"创建时不抢焦点"的应用删除 `focused(false)`/配置 `focus` 即可,重建后窗口默认恢复可聚焦。

## ADDED Requirements

### Requirement: Creation-time focus intent SHALL NOT alter window focusability

builder `focused:false` SHALL NOT 改变窗口创建后的可聚焦性:OHOS 后端 SHALL 忽略创建期 `focused` 属性,窗口保持系统默认可聚焦(可绑定输入法、接收键盘事件),创建过程中 SHALL NOT 派发 `set_focusable` 或 `set_focus()`。`focused` 属性默认 `true`;tauri 窗口 config 的 `focus`(默认 true,可设 false)经 runtime-wry 透传进 attributes,`false` 值与 builder 形态走同一忽略路径。显式运行期 `set_focusable`(含桥未就绪时的 pending 补发)不受本行为影响,仍是控制持久可聚焦性的唯一入口。

#### Scenario: Builder focused false leaves window focusable

- **WHEN** 窗口以 `with_focused(false)` 创建
- **THEN** 创建期 SHALL NOT 产生 `set_focusable`/`set_focus()` 调度
- **AND** 窗口保持系统默认可聚焦(不改变输入法绑定与键盘事件接收)

#### Scenario: Config focus false follows the same ignore path

- **WHEN** tauri config 窗口条目设 `focus: false`(config.rs 默认 true)
- **THEN** runtime-wry SHALL 透传 `attributes.focused=false`,与 builder 形态同样被忽略
- **AND** SHALL NOT 产生焦点相关命令

#### Scenario: Default and explicit-true stay no-ops

- **WHEN** 窗口以默认 attributes 或 `focused: true` 创建
- **THEN** 创建期 SHALL 为零焦点调度(不派发焦点相关命令)

#### Scenario: Runtime set_focusable remains authoritative

- **WHEN** 应用在窗口创建后显式调用 `set_focusable(false)`(桥未就绪时经 pending 队列补发)
- **THEN** 该命令 SHALL 照常派发并生效
- **AND** 创建期 `focused` 的忽略不影响该显式路径
