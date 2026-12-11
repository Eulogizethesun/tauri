# Spec Delta

## MODIFIED Requirements

### Requirement: Creation-time visual attributes SHALL be disclosed as not applied

创建期 attrs 中 `visible`、`window_icon`、`preferred_theme` 三项在 OHOS 后端 SHALL 维持不生效现状并落披露:OHOS 侧窗口初始可见性由创建通道与 ArkTS 布局决定(无独立等价 setter 语义)、图标无窗口级 API、主题经既有 onConfigurationUpdate 链运行期生效。facade 文档 SHALL 携带 OHOS 平台专属行;`always_on_top`/`decoration_flags`(播种)与 `fullscreen`/`maximized`(补发)已由 pending-ops 机制覆盖,不在披露范围;`focused` 创建期忽略语义见本 delta ADDED 需求。

#### Scenario: Facade documents unapplied attributes

- **WHEN** 开发者以 `with_visible(false)`/`with_window_icon(...)`/`with_theme(...)` 在 OHOS 创建窗口
- **THEN** 行为 SHALL 维持现状(参数不生效),文档披露该限制
- **AND** 不产生 panic 或错误返回

## ADDED Requirements

### Requirement: Creation-time focused intent SHALL be disclosed as ignored on OHOS

OHOS 后端 SHALL 忽略创建期 `focused` 属性:窗口保持系统默认可聚焦(可绑定输入法、接收键盘事件),`focused:false` 不产生持久不可聚焦效果。tauri facade 与 tao `WindowAttributes` 的 focused/focusable 平台文档 SHALL 携带 OHOS 行披露该语义并给出适配说明;创建期请求 `focused:false` 时 SHALL 输出一次带 `[tao-ohos]` 可检索前缀与 window id 的诊断日志。

#### Scenario: Facade documents the ignored creation-time focus

- **WHEN** 阅读 `WebviewWindowBuilder::focused`、`WindowBuilder::focused`(含 deprecated `focus`)与窗口配置 `focus` 的 Platform-specific 段
- **THEN** 各存在 OHOS 行声明:创建期 `focused` 被忽略、窗口保持可聚焦
- **AND** 行内指引需要持久不可聚焦的应用在创建后调用运行期 `set_focusable(false)`

#### Scenario: focusable docs point to the runtime API

- **WHEN** 阅读 `focused`/`focusable` 的 facade 文档与配置 `focusable` 字段文档
- **THEN** OHOS 行声明:`focusable` 创建期不生效(OHOS 未消费该属性),运行期 `set_focusable` 才是可用控制面

#### Scenario: tao attributes carry the same disclosure

- **WHEN** 阅读 tao `WindowAttributes::focused` 与 `WindowAttributes::focusable` 的 Platform-specific 段
- **THEN** 存在 OHOS 行,语义与 facade 文档一致

#### Scenario: Diagnostic log guides adaptation exactly once

- **WHEN** 应用在 OHOS 以 `focused:false` 创建窗口
- **THEN** SHALL 输出一条 info 日志,含 window id、该属性被忽略的说明,以及创建后调用 `set_focusable(false)` 的替代指引
- **AND** 桥未就绪走 pending 补发时日志不重复输出

#### Scenario: Adaptation recipe is reproducible

- **WHEN** 应用需要"创建时不抢焦点"或"持久不可聚焦"
- **THEN** 披露内容 SHALL 给出两条配方:(a) 删除 `focused(false)`/配置 `focus` 恢复默认 true;(b) 需要持久不可聚焦时创建后调用 `set_focusable(false)`
- **AND** 披露 `set_focus()` 不能替代子窗输入焦点转移(子窗仅置顶)
