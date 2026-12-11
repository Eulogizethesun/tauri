# Spec Delta

## MODIFIED Requirements

### Requirement: Creation-time window attributes SHALL seed and replay via pending ops

窗口创建时 `WindowAttributes` 中的创建期参数 SHALL 在 build() 尾经既有 setter 通道接入(dispatch_or_queue:窗口未就绪时入 PENDING_WINDOW_OPS 队列,握手后由 drain_ready_pending_window_ops 补发):

- **播种**:`always_on_top` 与 `decoration_flags` 与默认值存在差异时调用既有 setter——**OHOS UIAbility 主窗的 minimizable/maximizable/closable 三钮除外**(系统无主窗逐钮控制,seed warn+忽略、不阻断创建,见本 delta ADDED 需求;子窗照常播种);
- **补发**:`fullscreen`/`maximized` 两参数按 attrs 存在性一次性补发；`focused` SHALL NOT 进入补发清单(创建期忽略,窗口保持可聚焦,见 `ohos-window-focus-state` 与 `ohos-platform-limitations`)。

禁止绕过队列直接调用未就绪的 bridge;默认值不产生多余命令。几何类 attrs(位置/尺寸)已由既有创建通道处理,不在本 requirement 范围。主窗 decorations 的既有 apply 通道(8dd79f77)与 SubWindow create params 传递不受影响。

#### Scenario: always_on_top seeds before ready
- **WHEN** 窗口以 `with_always_on_top(true)` 创建且 bridge client 尚未就绪
- **THEN** build() 尾调用的 set_always_on_top SHALL 入 pending 队列
- **AND** 握手完成后补发,窗口最终置顶生效

#### Scenario: fullscreen attr replays after handshake
- **WHEN** 窗口以 `with_fullscreen(true)`(或等价 attrs)创建且创建时 bridge 未就绪
- **THEN** build() 尾的补发调用 SHALL 入 pending 队列,握手后重放
- **AND** 窗口最终进入 fullscreen 态

#### Scenario: already-ready window applies immediately
- **WHEN** build() 尾 setter 执行时窗口已就绪
- **THEN** SHALL 立即下发而非排队(与运行期同名 setter 语义一致)

#### Scenario: default attributes produce no extra traffic
- **WHEN** 窗口创建未设置 always_on_top/fullscreen/maximized 且 decoration_flags 为 FLAG_ALL 默认值
- **THEN** build() 尾 SHALL 不发多余命令(仅与默认值存在差异的参数才播种/补发)

#### Scenario: OHOS main-window three-button seeds are skipped
- **WHEN** OHOS UIAbility 主窗以 `minimizable(false)`(或 maximizable/closable)attrs 创建
- **THEN** 三钮 seed SHALL warn+忽略(不入 pending 队列、不调 setter),创建不被阻断;子窗不受此排除影响

#### Scenario: focused=false creation queues no focus op
- **WHEN** 窗口以 `focused:false` 创建且 bridge client 尚未就绪
- **THEN** PENDING_WINDOW_OPS 中 SHALL NOT 出现该窗口的焦点相关条目
- **AND** 握手后补发过程中同样不产生 `set_focusable`/`set_focus()` 调用
