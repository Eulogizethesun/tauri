# OHOS 窗口遗留问题

> 本文记录 Tauri OHOS 适配中尚未解决的遗留问题。各问题相互独立,按主题分章,内部小节结构对齐(现象 → 机制 → 后果 → 修复 → 验证)。
>
> **已收录问题**:
> - **问题一**:窗口事件路由架构债 —— ZST WindowId + MainEvent 无载荷导致的关窗旁路与多窗口事件路由错乱
> - **问题二**:inner_size / outer_size 语义错位 —— 读路径分离正确,写路径 `set_inner_size` 实际改的是外尺寸
> - **问题三**:hide_window 语义错位与 OHOS API 限制 —— hideAbility 仅 UIAbility 可用且需状态栏前置条件,Float 无真正 hide,当前用 minimize 冒充致语义不符;show/hide 不对称
> - **问题四**:set_minimizable/set_maximizable/set_closable 语义错位 —— 名义控制"窗口能否最小化/最大化/关闭",实际只控制装饰按钮显隐,不拦截编程式 API,与应有语义无关
> - **问题五**:Window 大量 Atomic 镜像位与 ArkTS 真实状态不同步 —— 单向写不回读、maximized/minimized 为僵尸字段、系统状态变化不回灌,导致 is_* 查询与实际状态脱节
> - **问题六**:set_cursor_visible / set_ignore_cursor_events / set_cursor_icon / set_always_on_top 尚未测试 —— 前三者已 dispatch 到系统 API 但行为未验证,always_on_top 为 no-op 无 z-order API
> - **问题七**(已修复 2026-09-17):spawned UIAbility 窗口创建期属性竞态 —— tao 侧 `PENDING_WINDOW_OPS` 队列至 stage 注册后回放,真机六项判据全过、299 例回归持平;连带发现的 Float 创建期同类竞态亦已修复并真机验证(2026-09-18,warn 23→0、300 例持平,见该节附注)
> - **问题八**(已修复 2026-11-04):单主窗口应用 close 僵尸态 —— 根窗关窗被当作普通子窗走"先摘账后派发"路径,桥按设计拒绝 id 0,窗口存活而记账消失、全部窗口命令静默死亡;修复=主窗 ExitRequested 门+#100 终止链、子窗确认驱动记账(外部缺陷报告 TAURI-OHOS-BUG-MAIN-WINDOW-CLOSE-ZOMBIE)
> - **问题九**(已修复 2026-12-23 方案 A / 2026-12-24 方案 B):主窗口关闭后同进程独立 WindowAbility 实例白屏 —— 主 Ability 销毁只 dispose 自己的桥接会话,不终止其他 UIAbility 实例。方案 A(openharmony-ability `ohdev-git`):应用退出前先收编同进程独立 UIAbility 窗口(`WindowManager.terminateIndependentAbilityWindows`,AppControlPlugin `terminate` 与 `NativeAbility.onDestroy` 两处挂钩),manual_tests §37.5 三条全过;方案 B(分支 `multi-uiability-session-keepalive`):桥接会话与主 Ability 生命周期解耦,主 Ability 销毁时若有存活独立窗口则把会话与主指针交接给存活窗口(主窗关、应用活),最后一个窗口关闭才最终 teardown 并退出
>
> **姊妹文档**:[多窗口特性实现文档.md](多窗口特性实现文档.md) 描述多窗口的正向实现(创建/路由/竞态);本文档专门记录正向文档未覆盖的遗留问题。

---

## 问题一:窗口事件路由架构债

> **状态**:中期重构级技术债,非紧急。~~单窗口应用完全不受影响~~ **已证伪(2026-11-04)**:单窗口应用的主窗 close 恰是本债最先暴露的受害路径——关窗侧记账先于销毁确认、根窗销毁请求被桥按设计拒绝,整个应用落入"窗口活着、记账没了"的僵尸态(问题八,已修复);多窗口关窗已临时补偿;多窗口其他事件类型的路由正确性是持续渗血点。
>
> **关联代码**:
> - [tao `MainEvent::WindowDestroy`](../../tao/src/platform_impl/ohos/mod.rs) — 已改为 no-op
> - [openharmony-ability `drain_pending_window_closes`](../../openharmony-ability/crates/ability/src/app.rs) — OHOS 唯一关窗通道
> - [runtime-wry drain 调用点](../crates/tauri-runtime-wry/src/lib.rs) — 在 `match event` 之前 drain

### 现象与量级

Tauri OHOS 适配在多窗口场景下,窗口关闭事件的派发路径与其他平台存在结构性差异。这不是适配者的疏忽,而是 **OHOS 窗口模型与 tao/winit 设计假设之间的模型不匹配**,由此产生了一系列补偿性旁路(ZST 占位、drain 旁路、no-op 屏蔽)。

- **不是 bug**:当前代码在它支持的场景下能跑通(7-anchor 测试 PASS)。
- **是架构债**:多窗口下用 ad-hoc 旁路绕过了 tao 的设计假设,债务随功能演进暴露。
- **紧急度**:中期重构级,非紧急。~~单窗口不受影响~~已证伪——主窗 close 僵尸态(问题八)正是单窗口路径,2026-11-04 修复;多窗口关窗已补偿;多窗口其他事件路由是持续渗血点。

**为什么"现在还能跑":**
- 单窗口下 ZST 无害——只有一个窗口,覆盖不覆盖都一样。早期 OHOS 只支持单窗口,ZST 是省事占位,无后果。(此"无害"仅限 WindowId 碰撞维度;关窗时序维度单窗口应用同样被本债命中,见问题八。)
- 多窗口是 2026-06 才加的(openspec `ohos-window-lifecycle`、`ohos-predefined-multi-window` 归档)。债务随多窗口功能才显现。
- drain 补偿了最痛的关窗场景——关错窗口会直接导致主窗口 webview 被移除,是最先暴露、最痛的点,所以最先被补。

### 两个接口谁在用

#### `MainEvent::WindowDestroy`(无主事件)

**产生端(ArkTS → Rust):**
```
OHOS 系统 onWindowStageDestroy 回调
  → NativeAbility.ets: onWindowStageDestroy()
    → forEachLifecycle → windowStageEventCallback.onWindowStageDestroy()
      → Rust NAPI 闭包 (lifecycle.rs: on_window_stage_destroy)
        → h(Event::WindowDestroy)  // 塞进 event loop 的 mpsc channel
```

**消费端(Rust):** 整个代码库**只有一处**消费 `MainEvent::WindowDestroy` —— tao 的 `EventLoop::run` match 分支。该分支当前已是 **no-op(空操作)**,只保留注释。

**致命缺陷:不携带窗口身份。**
```rust
// openharmony-ability/crates/ability/src/event.rs
pub enum Event<'a> {
    WindowCreate,       // 无载荷
    WindowDestroy,      // 无载荷 ← 问题根源
    WindowResize(IntervalInfo),  // 有载荷
    ...
}
```
ArkTS 端 `onWindowStageDestroy` 其实**知道**自己销毁的是哪个窗口(`this.readWindowId()`),但这个值只用于 `unregisterUIAbilityStage`,**没有随 `WindowDestroy` 事件传给 Rust**。所以它天生是个"无主"事件——只能告诉你"某个 windowStage 销毁了",却说不出是谁。

#### `drain_pending_window_closes`(唯一关窗通道)

这是 OHOS 上**真正携带窗口身份**的关窗通道。

**产生端(ArkTS → Rust 全局队列):** ArkTS 在真正销毁窗口之前,同步调 NAPI `notifyWindowClose(windowId: i32)`,把**真实的 `i32` windowId** 压进全局 `PENDING_WINDOW_CLOSES: Mutex<Vec<i32>>` 队列。调用点(全部在 `destroyWindow` 之前):

| 调用点 | 文件 | 场景 |
|---|---|---|
| FloatPage 编程式关闭 | `native_ability/.../components/FloatPage.ets` | Float 子窗口关闭按钮 onClick |
| FloatPage `aboutToDisappear` | 同上 | Float 子窗口系统关闭(组件销毁) |
| ArkHelper `onCloseWindow` | `native_ability/.../ability/ArkHelper.ets` | UIAbility onCloseWindow 回调 |
| menu 子窗口关闭 | `native_ability/.../helper/menu.ets` | 菜单触发关闭子窗口 |

**消费端(Rust):** 整个代码库**只有一处**调用 `drain_pending_window_closes` —— runtime-wry 事件循环每轮迭代的最开头(`match event` 之前):
```rust
// crates/tauri-runtime-wry/src/lib.rs
#[cfg(target_env = "ohos")]
{
  let pending_closes = tao::platform::ohos::ability::drain_pending_window_closes();
  for ohos_win_id in pending_closes {           // ← 真实 i32 windowId
    let matching_id = windows.0.borrow().iter().find_map(|(id, wrapper)| {
      wrapper.inner.as_ref()
        .and_then(|w| w.window_id())            // ← tao Window 持有的 i64
        .and_then(|wid| if wid == ohos_win_id as i64 { Some(*id) } else { None })
    });
    if let Some(window_id) = matching_id {
      on_close_requested(callback, window_id, windows.clone(), exit_state.clone());
    }
  }
}
```
它用真实 `i32` windowId 去 `WindowsStore` 精确匹配,找到对应的 Tauri `WindowId`,再走 `on_close_requested` → `on_window_close` → 派发 `CloseRequested` + `Destroyed`(带正确 label)。

#### "最终用户"是谁

关窗的三类发起者,全部汇聚到 `on_close_requested` / `on_window_close`:

| 发起者 | 路径 | OHOS 如何到达 `on_close_requested` |
|---|---|---|
| 前端 JS 调 `getCurrent().close()` | `webview_window.rs` → runtime-wry `close()` → `proxy.send_event(Message::Window(id, WindowMessage::Close))` → `Message::Window` match 分支直接调 `on_close_requested` | **不走 drain**(已有 Tauri windowId) |
| 用户点窗口关闭按钮/菜单 | ArkTS 检测到 → `notifyWindowClose(ohosId)` 入队 | **走 drain** |
| 系统发起的销毁(返回键、划任务、内存回收) | ArkTS `onWindowStageDestroy` → `MainEvent::WindowDestroy` | **走 no-op**(当前实现) |

所以 **drain 的最终用户 = "OHOS 上点关闭按钮的用户"**,经由 ArkTS → NAPI 队列 → runtime-wry 事件循环 → `on_close_requested`。前端 JS 主动调 `close()` 不走 drain(它已有 Tauri windowId,直接走 `Message::Window` 通道)。

### 为什么像"两个事件循环"

关键澄清:**不是两个事件循环,是三个层次的循环,但只有一个是真正的"事件循环"**。

```
┌─────────────────────────────────────────────────────────┐
│ 第 1 层:OHOS 系统 UIAbility 生命周期(不是循环,是回调)  │
│   onWindowStageCreate / onWindowStageDestroy / ...      │
│   → openharmony-ability 把回调包成 MainEvent,          │
│     塞进 mpsc channel                                   │
└──────────────────────┬──────────────────────────────────┘
                       ↓ channel.send
┌──────────────────────┴──────────────────────────────────┐
│ 第 2 层:tao 的事件循环(真正的循环)                     │
│   EventLoop::run → 循环 channel.recv()                  │
│   match MainEvent { WindowCreate / WindowDestroy / ... } │
│   ← 这一层在 OHOS 上"残缺":不处理关窗(tao 无 close 实现)│
└──────────────────────┬──────────────────────────────────┘
                       ↓ tao 把 Event 转发
┌──────────────────────┴──────────────────────────────────┐
│ 第 3 层:runtime-wry 的事件回调(每轮迭代调一次)         │
│   window_event_callback 里:先 drain,再 match event     │
│   ← OHOS 关窗真正在这一层处理                            │
└─────────────────────────────────────────────────────────┘
```

tao 和 runtime-wry 的职责在 OHOS 上被强行分工:
- **tao 第 2 层**:只把 OHOS 系统 MainEvent 翻译成 tao `Event`。但它**没有 OHOS 关窗能力**——`platform_impl/ohos/mod.rs` 里根本没有 `close`/`CloseRequested`/`Destroyed` 的实现,`WindowId` 还是 ZST。
- **runtime-wry 第 3 层**:补上了 tao 缺的关窗逻辑。它绕过 tao 的事件通道,直接用 `drain_pending_window_closes` + `WindowsStore` 自己匹配窗口、自己调 `on_close_requested`。

"两个事件循环"错觉的根源:**tao 的循环还在转,但 OHOS 关窗这件事被 runtime-wry 截胡在 tao 之前处理了**(drain 在 `match event` 之前)。

### 其他平台对照

其他平台**只有一条路径,天然带 windowId,不需要 drain**:

| 平台 | 关窗信号源 | windowId 来源 | tao 是否处理关窗 | runtime-wry 是否需要 drain |
|---|---|---|---|---|
| Windows | `WM_CLOSE` 消息 | HWND(`WindowId(isize)`) | ✅ | ❌ |
| macOS | `windowShouldClose:` delegate | WindowState(每 NSWindow 一 delegate) | ✅ | ❌ |
| Linux | GTK `delete_event` | X11 id(`WindowId(u32)`) | ✅ | ❌ |
| **OHOS** | `onWindowStageDestroy` / `aboutToDisappear` | **无**(MainEvent 无载荷) | **❌**(tao 无实现) | **✅**(唯一通道) |

**共同模式**:系统原生 API 把"关哪个窗口"作为参数直接传给 tao,tao 用原生 ID 构造 `WindowId`,派发 `CloseRequested`。runtime-wry 只是被动接收 `TaoWindowEvent::CloseRequested` 再调 `on_close_requested`,不需要 drain。

**OHOS 为何不同**:OHOS 窗口系统是 UIAbility + ArkUI,关闭信号挂在 Ability 生命周期回调上,**不带窗口 id 给 Rust**;ArkTS 管理的 Float 子窗口关闭走 `aboutToDisappear`,也没法直接塞进 tao 的 Event 通道。所以只能"曲线救国":ArkTS 把 windowId 压进一个 Rust 全局队列,让 runtime-wry 每轮去 drain。

### 根因:模型不匹配

tao/winit 的设计假设:**窗口 = 事件源,WindowId = 路由 key,系统 API 按窗口分发事件**。Windows 的 HWND、Linux 的 X11 id、macOS 的 NSWindow delegate 都天然满足。

OHOS 的窗口模型是 **UIAbility + ArkUI 生命周期回调**:
- 事件源是 Ability 级别(`onWindowStageDestroy`),不是窗口级别;
- 回调不带窗口 id 给 Rust(`MainEvent::WindowDestroy` 无载荷);
- 一个进程多个 UIAbility 实例,全挤进同一个 tao event loop,却用同一个 ZST WindowId。

这是**两种世界观的冲突**。适配者面对的不是"没写好",而是"OHOS 模型和 tao 假设根本对不上",于是只能打补丁:ZST 占位、drain 旁路、no-op 屏蔽。每个补丁单独看都合理,叠起来就是当前这副样子。

### 更广影响:ZST WindowId 不只影响关窗

ZST WindowId 的影响**远不止关窗**。`window_id_map.get(&ZST)` 出现在 runtime-wry 的每个窗口事件路由点:

| 路由点 | runtime-wry 位置 | 多窗口下的后果 |
|---|---|---|
| `RedrawRequested` | `window_event_callback` match `RedrawRequested` | 重绘请求路由到错误窗口 |
| `WindowEvent`(Resized/Focused/键盘/鼠标) | `window_event_callback` match `WindowEvent` | **所有**窗口事件路由到最后插入的窗口 |
| `CloseRequested`/`Destroyed` | `window_event_callback` match 两个事件 | 关错窗口(已被 drain 补偿) |

也就是说:**OHOS 上只要存在多个窗口,非最后创建的窗口的几乎所有事件都会路由错误或丢失**。drain 只对"关窗"这一个点做了补偿,其他事件类型目前完全裸奔。

> **待验证**:Float 子窗口的输入事件(鼠标/键盘/触摸)可能走了独立 NAPI 通道直接送达,不经 tao `WindowEvent` 派发——若如此,则这些事件不受 ZST 影响。需运行时验证多窗口下第二个窗口的交互是否正常。若不正常,此问题优先级需上调。

### 根治路径(按代价从小到大)

**路径 1:给 `MainEvent::WindowDestroy` 加 `i32` 载荷(最小改动)**
ArkTS 的 `onWindowStageDestroy` 已有 `readWindowId()`,只需把这个值传给 Rust。把 `Event::WindowDestroy` 改成 `Event::WindowDestroy(i32)`。
- **收益**:覆盖系统销毁兜底路径(返回键、划任务、内存回收),用真实 windowId 精确派发 `Destroyed`,消除当前 no-op 导致的"系统直接销毁路径丢失 Destroyed"风险。
- **局限**:只解决关窗兜底,不解决 ZST 导致的其他事件路由问题。

**路径 2:让 tao 的 `WindowId` 携带真实 OHOS `i64`(治本)**
把 `platform_impl::WindowId` 从 ZST 改成 `struct WindowId(i64)`,让 `window_id_map` 能正确路由。
- **收益**:同时解决关窗和**所有其他事件类型**的路由问题(上节列出的全部路由点)。
- **代价**:改动面较大,需审计 tao OHOS 层所有 `window::WindowId(WindowId)` 构造点(都要传入真实 id)。

**路径 3:让 tao OHOS 层实现 `CloseRequested`/`Destroyed`(收尾)**
补齐其他平台都有的关窗事件实现,消除 runtime-wry 的 drain 旁路,让 OHOS 走和其他平台一样的单路径。
- **前提**:依赖路径 2(WindowId 带身份)才能正确派发。

**推荐顺序**:路径 2 是关键——它同时解决关窗和所有其他事件的路由问题。建议短期先做路径 1(低成本兜底,消除 no-op 风险),中期做路径 2 + 路径 3(根治,统一事件路由模型)。

### 当前正确性边界

在根治完成前,当前 `MainEvent::WindowDestroy` no-op + drain 组合的正确性边界:

| 销毁路径 | 是否派发 Destroyed | 说明 |
|---|---|---|
| 前端 JS `close()` | ✅ | 走 `Message::Window` → `on_close_requested` |
| Float 子窗口关闭按钮/菜单 | ✅ | 走 `notifyWindowClose` → drain |
| Float 子窗口系统关闭(`aboutToDisappear`) | ✅ | 同上 |
| UIAbility `onCloseWindow` | ✅ | 同上 |
| 系统返回键/划任务(主窗口) | ❌ | 走 `MainEvent::WindowDestroy` no-op,由 `LoopDestroyed` 兜底发 `ExitRequested` |
| 系统内存回收杀进程 | ❌ | 同上,进程退出兜底 |

旧代码(派发 CloseRequested+Destroyed)在这些路径上同样不可靠——因 ZST 碰撞会命中错误窗口。故当前 no-op 是净改进:消除"错误窗口被 Destroyed"的确定 bug,代价是极端路径下可能丢失"正确窗口的 Destroyed",而正确窗口的销毁本就由 drain 在 `notifyWindowClose` 触发时处理。

### 验证清单(根治前)

重构前需运行时验证以下场景,以校准上节"待验证"项的优先级:

- [ ] 多窗口下,非最后创建的 Float 子窗口:鼠标点击/拖拽是否生效
- [ ] 多窗口下,非最后创建的 Float 子窗口:键盘输入是否到达正确窗口
- [ ] 多窗口下,非最后创建的 Float 子窗口:resize 事件是否影响错误窗口
- [ ] 多窗口下,关闭非最后创建的窗口:主窗口 webview 是否被误移除(已由 drain 补偿,验证补偿有效性)
- [ ] 系统返回键关闭主窗口:`ExitRequested` 是否由 `LoopDestroyed` 正确兜底

---

## 问题二:inner_size / outer_size 语义错位

> **状态**:语义缺陷,与问题一无关。inner 与 outer 的读路径分离正确,但写路径 `set_inner_size` 实际改的是外尺寸,导致 inner/outer 语义错位、save→restore 不幂等。
>
> **关联代码**:
> - [tao `inner_size` / `outer_size` / `set_inner_size`](../../tao/src/platform_impl/ohos/mod.rs)

### 现象

`inner_size()` 与 `outer_size()` 的**读取**正确分离,但 `set_inner_size()` 的**写入**走的是改外尺寸的 API,名实不符:

| 操作 | 名义语义 | 实际行为 | 是否一致 |
|---|---|---|---|
| `inner_size()` 读 | 内容区尺寸 | 返回 XComponent rect(内容区) | ✅ 一致 |
| `outer_size()` 读 | 窗口外尺寸 | 返回 window_rect(OS 窗口含装饰) | ✅ 一致 |
| `set_inner_size()` 写 | 设置内容区尺寸 | 调 `win.resize` 设的是**外尺寸** | ❌ **不一致** |

### 数据来源:两个独立的 Rect

openharmony-ability 的 `AppInner` 维护两个矩形,由不同的 ArkTS 回调更新:

| 字段 | 更新来源 | 含义 |
|---|---|---|
| `rect` | XComponent 的 `on_surface_created` / `on_surface_changed` 回调 | XComponent 的 size + offset(WebView 渲染表面) |
| `window_rect` | OHOS `window.on("windowRectChange")` 回调 | OS 窗口的 rect(含标题栏等装饰) |

```
OHOS 层次: Screen → Window(window_rect) → Container → XComponent(rect)
                                   ↑ outer                  ↑ inner
```

### 实现详解

**`inner_size()`(读)**:
```rust
pub fn inner_size(&self) -> PhysicalSize<u32> {
  let rect = self.app.content_rect();   // ← XComponent 的 rect
  PhysicalSize::new(rect.width as _, rect.height as _)
}
```
返回 XComponent(WebView 渲染表面)尺寸——窗口内容区,不含标题栏/装饰。这是 OHOS 能提供的最接近"inner size"的值。

**`outer_size()`(读)**:
```rust
pub fn outer_size(&self) -> PhysicalSize<u32> {
  let window = self.app.window_rect();   // ← OS window rect
  if window.width > 0 && window.height > 0 {
    PhysicalSize::new(window.width as _, window.height as _)
  } else {
    let content = self.app.content_rect();   // 未初始化时回退
    PhysicalSize::new(content.width as _, content.height as _)
  }
}
```
返回 OS 窗口尺寸(含装饰);回退到 content_rect 是因为 `windowRectChange` 回调可能尚未触发(初始化竞态)。

**`set_inner_size()`(写)**:
```rust
pub fn set_inner_size(&self, size: Size) {
  let s = size.to_physical::<u32>(self.scale_factor());
  let _ = resize_window(self.ohos_win_id(), s.width as i64, s.height as i64);
}
```
→ ArkTS `WindowManager.resizeWindow` → OHOS `win.resize(width, height)`。

**关键错位**:OHOS 的 `win.resize(w, h)` 设置的是**整个 OS 窗口的外尺寸**(含标题栏),不是 inner。所以 `set_inner_size` 传进去的"inner"值被当成 outer 用了——传入 800×600,窗口外尺寸变 800×600,实际内容区 = 800×(600 − 标题栏高度)。

### 后果:save→restore 不幂等

旧代码(已被本 PR 改掉)曾让 `inner_size()` 也返回 window_rect(外尺寸),目的是让 save→resize 幂等:
```
旧: save inner_size(=outer) → resize(outer) → outer 不变 ✅ 幂等
```

新代码把 `inner_size()` 读改成正确的 content_rect(inner),写仍走 `win.resize`(outer),**save→restore 不再幂等**:
```
新: save inner_size(=content, 不含标题栏)
    → resize(content)              // win.resize 把 content 当外尺寸
    → 窗口外尺寸 = content
    → 实际内容区 = content − 标题栏 < 原值
```

**每次 save→restore 循环,窗口缩小一个标题栏高度。**

### 主窗口的特殊情况

主窗口(windowId=0,UIAbility)的 `win.resize` / `moveWindowTo` 返回 1300002("window state is abnormal")——UIAbility 主窗口系统管理。故 `set_inner_size` 对主窗口是静默 no-op(报错被 `.catch` 吞掉)。只有 Float 子窗口的 `set_inner_size` 真正生效,且承受上节的缩水问题。

### 正确做法

inner 就该对 inner,outer 就该对 outer。修复方向:

- **`set_inner_size` 应补偿标题栏高度**:在调 `win.resize` 前,把传入的 inner 尺寸加上装饰区高度(可从 avoid_area / window_rect − content_rect 推算),使 resize 后的内容区等于传入值。
- 或**openharmony-ability 提供 inner-aware 的 resize 封装**:由 ArkTS 侧读取标题栏高度后调 `win.resize(inner.w + decoration, inner.h + decoration)`,Rust 侧只传 inner 意图。
- `set_outer_size`(若暴露)则保持直接调 `win.resize`。

### 验证清单

- [ ] Float 子窗口:`set_inner_size(800,600)` 后,`inner_size()` 是否返回 800×600(而非更小)
- [ ] save→restore 循环 3 次:窗口是否逐次缩小(复现上节后果)
- [ ] 主窗口:`set_inner_size` 是否真的静默 no-op(不报错给上层)
- [ ] `outer_size()` 在 `windowRectChange` 未触发时回退 content_rect:是否导致 outer < 实际外尺寸

---

## 问题三:hide_window 语义错位与 OHOS API 限制

> **状态**:语义缺陷 + OHOS API 固有限制,与问题一、二无关。OHOS 没有通用的窗口级 hide API,`hideAbility` 仅 UIAbility 可用且带前置条件,Float 子窗口无真正 hide,当前用 `minimize` 冒充,行为不符预期;且 show/hide 不对称。
>
> **关联代码**:
> - [tao `set_visible`](../../tao/src/platform_impl/ohos/mod.rs) — 调 `hide_window` / `show_window`
> - [openharmony-ability Rust `hide_window`](../../openharmony-ability/crates/ability/src/window/mod.rs) — NAPI 转发到 ArkTS `hideWindow`
> - [ArkTS `WindowManager.hideWindow` / `hideAbility`](../../openharmony-ability/native_ability/src/main/ets/window/WindowManager.ets) — 按窗口类型分流

### 现象

`set_visible(false)` 在 OHOS 上没有统一的 hide 实现,按窗口类型分流到两个语义不同的 API:

| 窗口类型 | hide 实现 | OHOS API | 行为 |
|---|---|---|---|
| UIAbility 主窗口 | `hideAbility()` | `context.hideAbility()` | 整个 Ability 切后台,所有窗口不可见,进程存活 |
| Float 子窗口 | `win.minimize()` | `window.minimize()` | **能生效,但语义不符**:变成最小化态而非隐藏 |

### OHOS API 限制(根因)

#### 限制一:hideAbility 仅 UIAbility 可用

`context.hideAbility()` 是 `UIAbilityContext` 的方法,**只在 UIAbility 上下文里存在**。Float 子窗口是系统窗口(`createSubWindow` 创建),没有 UIAbilityContext,无法调用 hideAbility。代码里 `hideWindow` 的分流正是基于此([WindowManager.ets:413-423](../../openharmony-ability/native_ability/src/main/ets/window/WindowManager.ets)):

```typescript
hideWindow(windowId: number): void {
  if (this.isUIAbilityMainWindow(windowId)) {
    this.hideAbility();   // ← 仅 UIAbility 有 context
    return;
  }
  // Float 子窗口:无 hideAbility 可用,退而用 minimize
  const win = this.getWindow(windowId);
  win.minimize().catch(...);   // ← 冒充 hide
}
```

#### 限制二:hideAbility 需状态栏前置条件

`hideAbility` 不是无条件可用——应用必须预先在状态栏(StatusBar)注册/添加后,hideAbility 才能正常生效。未满足该前置条件时,hideAbility 无法正确隐藏(行为不可靠或无效)。

> 此限制来自实际开发验证,非代码注释。状态栏注册的具体方式与 module.json5 配置相关,后续需补充官方文档链接与精确配置说明。

#### 限制三:Float 子窗口无真正的 hide API

OHOS 系统窗口(`TYPE_FLOAT` 等)没有独立的 hideWindow API。当前用 `win.minimize()` 冒充,但 minimize 的语义是"最小化"(窗口进入最小化态、`getWindowStatus()` 返回 MINIMIZE),不是"隐藏"。运行时已确认:**Float 调 minimize 能生效,但行为不符 hide 预期**——`is_minimized()` 会误报 true(与 Windows/macOS 的 hide 不同,后者不改变最小化状态)。

### 实现详解

**① tao 层**([tao/mod.rs:1073-1077](../../tao/src/platform_impl/ohos/mod.rs)):
```rust
pub fn set_visible(&self, visibility: bool) {
  self.visible.store(visibility, Ordering::Release);   // 镜像状态
  let id = self.ohos_win_id();
  let _ = if visibility { show_window(id) } else { hide_window(id) };
}
```

**② openharmony-ability Rust**([window/mod.rs:493-501](../../openharmony-ability/crates/ability/src/window/mod.rs)):
```rust
/// `set_visible(false)` → main window hideAbility; sub-window minimize
/// (OHOS has no standalone hide API).
pub fn hide_window(window_id: i64) -> napi_ohos::Result<()> {
    // ... NAPI 调 ArkTS hideWindow(windowId)
}
```

**③ ArkTS 分流**([WindowManager.ets:413-423](../../openharmony-ability/native_ability/src/main/ets/window/WindowManager.ets)):
- UIAbility 主窗口 → `hideAbility()` → `context.hideAbility()`(整 Ability 后台)
- Float 子窗口 → `win.minimize()`(冒充 hide,语义不符)

### 后果一:Float hide 语义不符

Float 子窗口 `set_visible(false)` 后:
- 窗口确实不可见(minimize 生效);
- 但 `getWindowStatus()` 返回 MINIMIZE,`is_minimized()` 误报 true;
- 与其他平台 hide 语义不一致(其他平台 hide 不改变最小化状态)。

旧代码注释(本 PR 已删)曾说明此副作用:
> OHOS has no direct window-hide API, so set_visible(false) uses minimize as a
> workaround. Side effect: getWindowStatus() returns MINIMIZE afterwards, so
> is_minimized() returns true (unlike Windows/macOS hide).

### 后果二:show/hide 不对称

`hide_window` 与 `show_window` 的语义不对称,这是 OHOS 限制的直接体现:

| 操作 | 主窗口 | 子窗口 |
|---|---|---|
| `hide_window` | `hideAbility()`(整 Ability 后台) | `win.minimize()` |
| `show_window` | `win.showWindow()` | `win.showWindow()` |

Rust 侧注释明确([window/mod.rs:419](../../openharmony-ability/crates/ability/src/window/mod.rs)):
> `showWindow only restores hidden subwindows, not minimized main windows.`

- **子窗口**:hide=minimize,show=showWindow,minimize→showWindow 能恢复,**对称**。
- **主窗口**:hide=hideAbility(切后台),show=showWindow(只显示窗口,不恢复 Ability 到前台)。**hide 后用 show 无法真正恢复**——Ability 在后台时 `showWindow` 不把它拉回前台,需要 `context.startAbility` 或用户点任务卡片。

### 正确做法

hide 就该对 hide,show 就该对 show。修复方向:

- **Float 子窗口**:无真正 hide API,只能用 minimize 冒充。应在 `set_visible` 文档/返回值明确告知"Float hide 实为 minimize,`is_minimized` 会变 true",让上层有预期;或上层对 Float 用 `destroy` + 重建代替 hide。
- **UIAbility 主窗口**:
  - hide 前确保状态栏前置条件已满足(应用已注册到状态栏),否则 hideAbility 不可靠。
  - show 路径不能只用 `showWindow`,需 `context.startAbility` 把 Ability 拉回前台,与 hideAbility 对称。
- **长期**:推动 openharmony-ability 封装统一的 hide/show 语义,内部按窗口类型正确分流,对外只暴露一致的 `hide_window` / `show_window`。

### 验证清单

- [ ] UIAbility 主窗口 `set_visible(false)`:未注册状态栏时 hideAbility 是否失效
- [ ] UIAbility 主窗口 hide 后 `set_visible(true)`:showWindow 能否恢复(预期不能,需 startAbility)
- [ ] Float 子窗口 `set_visible(false)` 后 `is_minimized()`:是否误报 true
- [ ] Float 子窗口 hide(minimize)后 show(showWindow):能否正确恢复
- [ ] 状态栏前置条件的精确配置(module.json5 字段)待补充官方文档链接

---

## 问题四:set_minimizable / set_maximizable / set_closable 语义错位

> **状态**:语义缺陷,与问题一~三无关。这三个 setter 名义上是"控制窗口能否被最小化/最大化/关闭",实际只控制装饰按钮的显隐,完全不拦截编程式 API,与应有语义是两回事。
>
> **关联代码**:
> - [tao `set_minimizable` / `set_maximizable` / `set_closable` / `set_resizable`](../../tao/src/platform_impl/ohos/mod.rs) — 位域打包,派发到 ArkTS
> - [ArkTS `WindowManager.setDecorationFlags`](../../openharmony-ability/native_ability/src/main/ets/window/WindowManager.ets) — 写 LocalStorage
> - [FloatPage `@LocalStorageProp`](../../openharmony-ability/native_ability/src/main/ets/components/FloatPage.ets) — 仅用于按钮显隐

### 现象

三个 setter 的应有语义是"控制窗口**能否**执行某操作"(最小化/最大化/关闭),与其他平台一致——例如 Windows 上 `set_minimizable(false)` 应让系统拦截最小化。但 OHOS 实现实际只控制装饰按钮的**显隐**,与应有语义无关:

| setter 名义语义 | 实际行为 | 是否一致 |
|---|---|---|
| `set_minimizable(false)` | 隐藏 FloatPage 最小化按钮 | ❌ 仅 UI,不拦截 `set_minimized(true)` |
| `set_maximizable(false)` | 隐藏 FloatPage 最大化按钮 | ❌ 仅 UI,不拦截 `set_maximized(true)` |
| `set_closable(false)` | 隐藏 FloatPage 关闭按钮 | ❌ 仅 UI,不拦截 `close()` / `destroy_window()` |
| `set_resizable(false)` | 隐藏 resize handle | ❌ 仅 UI,不拦截 `set_inner_size()` |

### 实现详解

**① tao 层**([tao/mod.rs:1099-1121](../../tao/src/platform_impl/ohos/mod.rs))—— 位域打包:
```rust
const FLAG_CLOSABLE: u8 = 1;      // bit0
const FLAG_MAXIMIZABLE: u8 = 2;   // bit1
const FLAG_MINIMIZABLE: u8 = 4;   // bit2
const FLAG_RESIZABLE: u8 = 8;     // bit3

pub fn set_minimizable(&self, minimizable: bool) {
  self.set_decoration_flag(FLAG_MINIMIZABLE, minimizable);
}
// set_maximizable / set_closable / set_resizable 同理

fn set_decoration_flag(&self, flag: u8, on: bool) {
  let mut flags = self.decoration_flags.load(Ordering::Acquire);
  if on { flags |= flag; } else { flags &= !flag; }
  self.decoration_flags.store(flags, Ordering::Release);   // 本地镜像
  let _ = set_window_decoration_flags(self.ohos_win_id(), flags);  // 派发到 ArkTS
}
```

**② ArkTS 层**([WindowManager.ets:474-488](../../openharmony-ability/native_ability/src/main/ets/window/WindowManager.ets))—— 写 LocalStorage:
```typescript
setDecorationFlags(windowId, flags) {
  if (this.isUIAbilityMainWindow(windowId)) { return; }  // 主窗口 no-op
  entry.storage.setOrCreate('closable', (flags & 1) !== 0);
  entry.storage.setOrCreate('maximizable', (flags & 2) !== 0);
  entry.storage.setOrCreate('minimizable', (flags & 4) !== 0);
  entry.storage.setOrCreate('resizable', (flags & 8) !== 0);
}
```

**③ FloatPage 消费**([FloatPage.ets:155, 221](../../openharmony-ability/native_ability/src/main/ets/components/FloatPage.ets))—— **仅用于按钮显隐**:
```typescript
if (this.decorations && this.closable) {   // ← 关闭按钮显隐
  Button() { Image($r('sys.media.ohos_ic_public_cancel')) ... }
}
if (this.isDesktop && this.windowClass && this.resizable) {   // ← resize handle 显隐
  // Right edge resize handle ...
}
```

整条链路里**没有任何一处**检查这些 flag 来拦截 `set_minimized` / `set_maximized` / `close` / `set_inner_size`。

### 后果

1. **`set_minimizable(false)` 后仍可最小化**:`set_minimized(true)` 不检查 `decoration_flags`,窗口照样最小化。按钮隐藏只是视觉欺骗,不构成能力限制。
2. **`set_closable(false)` 后仍可关闭**:`close()` / `destroy_window()` 不检查 flag,窗口照样关闭。
3. **`is_minimizable()` 等查询返回假承诺**:tao 从本地 `AtomicU8` 位域读([mod.rs:1200-1214](../../tao/src/platform_impl/ohos/mod.rs)),返回"true"只表示"按钮可见",不表示"系统允许最小化"。上层据此判断会误判。
4. **主窗口完全 no-op**:UIAbility 主窗口的装饰由系统提供,`setDecorationFlags` 直接 return,这些 setter 对主窗口无任何效果(连按钮显隐都做不到)。

### 正确做法

这三个 setter 应真正控制"能否"而非"按钮显隐"。修复方向:

- **拦截编程式 API**:`set_minimized` / `set_maximized` / `close` / `set_inner_size` 在 tao 层执行前先检查对应 `decoration_flags` 位,为 0 时直接 return(或返回 Err)。
- **FloatPage 按钮显隐保留**:UI 层的 `@LocalStorageProp` 消费可继续保留(视觉一致性),但拦截逻辑必须放在 API 执行路径,而非 UI 层。
- **主窗口**:UIAbility 主窗口装饰系统管理,这些 setter 本就应 no-op 或文档说明"主窗口不支持"。

### 验证清单

- [ ] `set_minimizable(false)` 后调 `set_minimized(true)`:窗口是否仍最小化(预期仍最小化 = bug)
- [ ] `set_closable(false)` 后调 `close()`:窗口是否仍关闭(预期仍关闭 = bug)
- [ ] `set_resizable(false)` 后调 `set_inner_size()`:窗口是否仍 resize(预期仍 resize = bug)
- [ ] `is_minimizable()` 在 `set_minimizable(false)` 后返回 false,但实际仍能最小化——确认查询与行为不符

---

## 问题五:Window Atomic 镜像位与 ArkTS 真实状态不同步

> **状态**:系统性缺陷,横跨问题一~四。tao `Window` 结构体堆砌了大量 `AtomicBool`/`AtomicU8` 镜像位,用于在 Rust 侧快速读窗口状态,但这些位与 ArkTS 侧的真实状态缺乏双向同步机制,极易脱节。
>
> **5.2/5.3 已实现(方案 A:事件回灌,2026-08-14)**:补 `windowStatusChange` 事件回灌链路,让 `visible`/`fullscreen` 镜像位由系统回灌维护;theme 改全局 `APP_THEME_OVERRIDE` + `app.config().color_mode`(`onConfigurationUpdated` 已自动刷新)。已全量编译通过(`cargo tauri ohos build --device-type desktop --features prod`),NAPI `notifyWindowStatus` 导出已生成。真机验证清单见下文。实现详见 [memory: ohos-window-status-readback-fix]。
>
> **关联代码**:
> - [tao `Window` 结构体 Atomic 字段](../../tao/src/platform_impl/ohos/mod.rs) — 8 个镜像位
> - [tao 各 `is_*` 查询方法](../../tao/src/platform_impl/ohos/mod.rs) — 读源不一致(部分读本地,部分查系统)

### 现象

`Window` 结构体维护 8 个 Atomic 镜像位:

| 字段 | 类型 | 读源(`is_*`/`fullscreen`) | 写源(`set_*`) | 同步情况 |
|---|---|---|---|---|
| `theme` | AtomicU8 | 本地 | `set_theme` store | 单向,系统主题变化不回灌 |
| `decorations` | AtomicBool | 本地(`is_decorated`) | `set_decorations` store | 单向 |
| `transparent` | bool(非 Atomic) | 本地 | 构造时定,不可变 | ✅ 正确(immutable) |
| `maximized` | AtomicBool | **查系统**(`is_maximized`→`is_window_maximized`) | **从不 store** | ❌ **僵尸字段** |
| `minimized` | AtomicBool | **查系统**(`is_minimized`→`is_window_minimized`) | **从不 store** | ❌ **僵尸字段** |
| `visible` | AtomicBool | 本地(`is_visible`) | `set_visible` store | 单向 |
| `fullscreen` | AtomicBool | 本地(`fullscreen()`) | `set_fullscreen` store | 单向 |
| `always_on_top` | AtomicBool | 本地(`is_always_on_top`) | `set_always_on_top` store | 单向(且 OHOS 无 API 执行,纯意图) |
| `decoration_flags` | AtomicU8 | 本地(`is_resizable` 等) | `set_decoration_flag` store | 单向(见问题四) |

### 三类问题

#### 问题 5.1:maximized / minimized 是僵尸字段

`maximized` 和 `minimized` 两个字段在初始化时设为 false([mod.rs:972-973](../../tao/src/platform_impl/ohos/mod.rs)),之后**既无 store 也无 load**(全代码库零匹配)。`is_maximized`/`is_minimized` 实际查的是 OHOS 系统 API:

```rust
pub fn is_maximized(&self) -> bool {
  let id = self.ohos_win_id();
  is_window_maximized(id).unwrap_or_else(|e| { ...; false })   // ← 查系统,不读 self.maximized
}
pub fn is_minimized(&self) -> bool {
  is_window_minimized(id).unwrap_or_else(...)                   // ← 同上
}
```

这两个字段是**纯死代码**——占内存、误导维护者以为有镜像,实际从未使用。`set_maximized`/`set_minimized` 也不更新它们。

#### 问题 5.2:单向写不回读(visible / fullscreen / decorations / always_on_top / theme / decoration_flags)

这 6 个字段在 `set_*` 时 store 到本地,`is_*`/`fullscreen()` 从本地读。但 **OHOS 系统侧的状态变化不会回灌**:

- 用户点系统最大化按钮 → OHOS 窗口进入最大化态 → tao 的 `maximized`(即便它被用)仍是 false。
- 系统因内存压力最小化窗口 → tao 的 `visible` 仍是 true。
- 系统全屏状态被外部改变 → tao 的 `fullscreen` 仍是旧值。

`is_visible()` 返回本地 `visible`,**不反映系统真实可见性**。上层据此判断"窗口是否可见"会误判。

> 注:`maximized`/`minimized` 若按 5.1 描述查系统,反而是这堆字段里**唯一读源正确**的——但它们本身的僵尸状态仍是冗余。

#### 问题 5.3:无系统状态回灌机制

根因是 OHOS 侧的窗口状态变化事件(`windowStageEvent`、`windowSizeChange` 等)没有回灌到 tao 的这些 Atomic 位。ArkTS 的 `windowStageEvent` 回调([NativeAbility.ets](../../openharmony-ability/native_ability/src/main/ets/ability/NativeAbility.ets))只 forward 到 `MainEvent::ContentRectChange` 等,不更新 tao Window 的 `maximized`/`minimized`/`visible`/`fullscreen`。

> **回灌主信号选型(已定)**:用 `window.on("windowStatusChange")` + `win.getWindowStatus()`(API 11+,`SystemCapability.WindowManager.WindowManager.Core`),`WindowStatusType` 枚举 `FULL_SCREEN=1 / MAXIMIZE=2 / MINIMIZE=3 / FLOATING=4 / SPLIT_SCREEN=5` 恰好覆盖。**不是** `windowRectChange`:`RectChangeReason`(API 12+)的 `MAXIMIZE` 把 maximize 与 fullscreen 合并、且**无 MINIMIZE** 态,无法表达最小化,故不能作主信号。`windowStageEvent` 的 `MINIMIZED` 等是 ability 级生命周期、粒度粗,亦不取。

对比其他平台:Windows 的 `WM_SIZE`/`WM_SHOWWINDOW`、macOS 的 `windowDidMiniaturize:` 等NSEvent 都会同步更新 tao 的窗口状态字段。OHOS 缺这条回灌链路。

### 后果

1. **`is_visible()` 不可信**:系统最小化/隐藏窗口后,`is_visible()` 仍返回本地 store 的 true。
2. **`fullscreen()` 不可信**:系统全屏态变化不回灌,`fullscreen()` 返回旧值。
3. **僵尸字段误导**:`maximized`/`minimized` 字段存在但无用,维护者可能误以为已镜像、据此写代码,埋下隐患。
4. **与问题四叠加**:`is_resizable` 等读 `decoration_flags` 本地镜像,而该位只被 `set_*` 更新、不被系统回灌,查询结果与系统实际装饰状态可能脱节。

### 正确做法

- **删除僵尸字段**:`maximized`/`minimized` 既不被读也不被写,直接删除,避免误导。`is_maximized`/`is_minimized` 已查系统,不依赖它们。
- **统一读源策略**:每个状态要么"始终查系统"(如 maximized/minimized,准确但慢),要么"本地镜像 + 系统回灌"(如 visible/fullscreen,快但需同步)。不可"本地写、不回灌"。
- **补系统状态回灌(已实现)**:用 `window.on("windowStatusChange")` + `win.getWindowStatus()` seed 初始态,经 NAPI `notifyWindowStatus(windowId, status)` → `PENDING_WINDOW_STATUS` 队列 → `drain_pending_window_status()` → wry 用真实 windowId 路由到对应 tao Window 调 `apply_window_status(status)` 更新 `visible`/`fullscreen` 镜像。链路复制自 `notify_window_close`/`drain_pending_window_closes`,**不依赖 tao ZST WindowId**,多窗口下正确(与问题一治本解耦)。两个注册点:UIAbility 主窗口([NativeAbility.ets](../../openharmony-ability/native_ability/src/main/ets/ability/NativeAbility.ets))、Float 子窗口([FloatPage.ets](../../openharmony-ability/native_ability/src/main/ets/components/FloatPage.ets)),均 try/catch 静默降级。
- **`always_on_top`** 因 OHOS 无 API,本质是纯意图标志(无系统态可同步),可保留本地镜像但文档说明"仅意图,不反映系统"。
- **theme(已实现)**:删 per-window `theme` 字段,改全局 `APP_THEME_OVERRIDE`(`Light`/`Dark`/`Follow`);`Follow` 时 `theme()` 回退 `app.config().color_mode`(由 `onConfigurationUpdated` 自动刷新),无需新通道。`set_theme` 写 `APP_THEME_OVERRIDE` + dispatch `setColorMode`。

### 验证清单(2026-08-14 真机人工验证,设备 HAD-W32 API23 desktop)

> 验证方法:临时给 `notify_window_status`/`apply_window_status`/`ConfigChanged`/`theme()` 四处加 `log::info!` 诊断日志 → 重编装设备 → 操作设备抓 hilog → 验证后撤回诊断日志(源码已恢复正式态)。日志 tag `tauritest`(Rust,domain 0xA00000)+ `NativeAbility`/`FloatPage`(ArkTS,domain 0x1999)。

- [x] `maximized`/`minimized` 字段全代码库零 store/零 load(确认僵尸)
- [x] `windowStageEvent` 回调是否回灌到 tao Window 的任何 Atomic 字段(已实现 — 改走 `windowStatusChange` 回灌 `visible`/`fullscreen`)
- [x] 系统最大化窗口后 `is_maximized()`:返回 true(autotest `maximize then is_maximized reflects state` 通过;日志 status=2 → apply)
- [x] 系统最小化窗口后回灌:日志 status=3(MINIMIZE)→ `apply_window_status` visible=false(操作设备亲见)
- [x] 最大化→还原:status=2(MAXIMIZE)→ 4(FLOATING),系统 Recover 动画 + rect 回复(亲见)
- [x] `set_fullscreen(true)`→系统退出全屏:status=1(FULL_SCREEN)→apply fullscreen=true;退出 status=4→apply fullscreen=false(亲见)
- [x] 深浅色切换 → `theme()` 反映系统:系统设置切深↔浅,`ConfigChanged recv: color_mode=Light`(09:53:20)/`=Dark`(09:53:22),`theme()` FOLLOW 分支读此值(亲见)
- [x] 多窗口不串扰(UIAbility 子窗口):开 Window A/B,日志 `notify_window_status recv` window_id=0(主)/12/13 各自独立,`apply_window_status` 全命中无 `no matching`(亲见)
- [x] Float TYPE_FLOAT 子窗口:开 borderless Float 窗口 14/15,FloatPage.aboutToAppear 注册 + seed status=4 触发,window_id=14/15 路由命中(亲见)。seed 恒 FLOATING(4);minimize/maximize 的 status 变化未单独点测(非核心)
- [x] 回灌链路端到端:`notify_window_status recv` + `apply_window_status applied` 成对出现,真实 windowId 路由,wry drain 无 `no matching Tauri window` 警告
- [x] 回归(autotest):257 passed / 4 failed(连跑两遍一致),4 个失败均与改动无关(#33 Resumed 生命周期、#86 clipboard write_text 不支持、#122 websocket 连接拒绝、#144 maximize innerSize 受 avoid-area 影响——均改动前既有)
- [ ] 手机端(mobile 构建):`windowStatusChange` 注册 try/catch 不崩;`is_maximized`/`is_minimized` 恒 false 符合预期 — 需 `OHOS_DEVICE_TYPE=mobile` 构建,未测(消极验证:不崩即过)

---

## 问题六:set_cursor_visible / set_ignore_cursor_events / set_cursor_icon / set_always_on_top 尚未测试

> **状态**:待测试。四个函数中三个已真实 dispatch 到 OHOS 系统 API 但运行时行为未经真机验证;`set_always_on_top` 是 no-op(根因是 OHOS 无 z-order 公开 API,已在问题五镜像位表中列出)。此处聚焦"未测试"这一遗留项,不复述 no-op 本身。
>
> **关联代码**:
> - [tao `set_cursor_visible` / `set_cursor_icon` / `set_ignore_cursor_events` / `set_always_on_top`](../../tao/src/platform_impl/ohos/mod.rs) — 四个函数实现
> - [openharmony-ability `set_pointer_visible` / `set_pointer_style` / `set_window_touchable`](../../openharmony-ability/crates/ability/src/window/mod.rs) — 桥接层
> - [ArkTS `setPointerVisible` / `setPointerStyle` / `setWindowTouchable`](../../openharmony-ability/native_ability/src/main/ets/window/WindowManager.ets) — 系统调用落点

### 现象

这四个光标/置顶相关接口在 OHOS 适配中已有实现,但**从未在真机测试中覆盖**(autotest 无对应用例,manual_tests 无对应手动步骤)。代码静态检视显示前三者确实调到了系统 API,但"调到了"不等于"行为符合 tao 语义"——OHOS 各系统 API 的实际效果、前置条件、副作用需真机验证。

### 四个函数的实现现状

| 函数 | tao 实现 | 桥接层 | ArkTS 系统调用 | 性质 |
|------|---------|--------|---------------|------|
| `set_cursor_visible(visible)` | dispatch | `set_pointer_visible` | `pointer.setPointerVisible` | **全局**光标显隐,非窗口级 |
| `set_ignore_cursor_events(ignore)` | dispatch,`touchable=!ignore` 翻转 | `set_window_touchable` | `win.setWindowTouchable` | 窗口级点击穿透 |
| `set_cursor_icon(icon)` | dispatch,经 `ohos_pointer_style` 映射 | `set_pointer_style` | `pointer.setPointerStyleSync` | 按 windowId 设光标样式 |
| `set_always_on_top(b)` | **no-op** + warn,仅 `always_on_top.store` | 无 | 无 | OHOS 无 z-order API(见问题五) |

前三者代码路径完整,问题在于**未验证**;第四者代码已诚实标注 no-op,问题在于**无 API 可接**。

### 待验证的语义风险点(前三者)

1. **`set_cursor_visible` 作用域**:tao 语义是窗口级光标显隐,OHOS `pointer.setPointerVisible` 是**全局**光标显隐(影响整个设备所有窗口,非当前窗口)。多窗口下隐藏 A 窗口光标会连带隐藏 B 窗口——与 tao 语义不符。需真机确认作用域。
2. **`set_ignore_cursor_events` 的 touchable 翻转**:tao `ignore=true` = 忽略光标事件(点击穿透);OHOS `setWindowTouchable(true)` = 可触摸、`false` = 穿透。当前代码 `touchable = !ignore` 方向正确,但需验证:
   - 穿透模式下窗口是否仍可见但不响应触摸;
   - 穿透事件是否落到下层窗口(Float 子窗口穿透到主窗口的预期行为);
   - `setWindowTouchable` 在主 UIAbility 窗口与 Float 子窗口上行为是否一致。
3. **`set_cursor_icon` 的 style 映射**:`ohos_pointer_style` 把 tao `CursorIcon` 枚举映射到 OHOS `PointerStyle` 整数。需验证:
   - 映射表是否覆盖 tao 全部变体(漏映射会落到默认箭头);
   - `setPointerStyleSync` 在触摸态设备(无光标显示)上是否报错或静默无效;
   - 按 windowId 设置是否对 Float 子窗口生效(PointerStyle 是否区分窗口)。
4. **`set_always_on_top` 的 no-op 影响**:Float 子窗口天然浮于主窗口之上(系统行为),故 Float 上调 `set_always_on_top(true)` 看似"生效"但实为系统默认;主窗口上调则完全不生效,仅 store 本地镜像位(问题五已记)。需验证用户是否依赖此 API 做 z-order 排列。

### 后果

1. **静默失效风险**:前三者若 dispatch 失败,仅 `log::warn!` 记录,不返回 `Err`(`set_ignore_cursor_events` 甚至直接 `Ok(())`)。调用方无法感知失败,会以为已生效。
2. **多窗口语义错位**:`set_cursor_visible` 全局作用域与 tao 窗口语义不符,多窗口下产生意外连带效果(已记于上表第 1 点)。
3. **`is_always_on_top()` 不可信**:读本地镜像,而 `set_always_on_top` 是 no-op,镜像与系统真实 z-order 无任何关系(问题五镜像位表已列)。
4. **无测试兜底**:autotest 无覆盖,后续重构这些函数时无回归保障,容易改坏而不自知。

### 正确做法

- **补测试(首要)**:为前三者补真机手动用例与(可行的)autotest 用例。验证清单见下。`set_always_on_top` 因无 API,测试重点改为"确认 no-op 行为符合预期 + warn 日志产出"。
- **`set_cursor_visible` 作用域确认**:真机验证后,若确为全局作用域且 OHOS 无窗口级光标显隐 API,在文档与 tao 注释中明确标注"OHOS 为全局光标显隐,非窗口级",避免调用方误用;若存在窗口级 API(需查 SDK 更新),改用窗口级。
- **`set_always_on_top` 根治路径**:依赖 OHOS 后续开放 `setWindowType` / z-level API。开放前保留 no-op + warn,不引入本地镜像位的虚假"已置顶"假象——可考虑不再 store(与问题五"删僵尸/单向写"方向一致)。

### 验证清单(待真机执行)

- [ ] `set_cursor_visible(false)`:当前窗口光标是否隐藏;**其他窗口**光标是否也被隐藏(验证全局 vs 窗口级)
- [ ] `set_cursor_visible(true)` 恢复:光标是否恢复显示
- [ ] `set_ignore_cursor_events(true)`:当前窗口是否可穿透(可见但点击落到下层);`false` 恢复后是否重新响应触摸
- [ ] `set_ignore_cursor_events` 在主 UIAbility 窗口与 Float 子窗口上行为是否一致
- [ ] `set_cursor_icon(各变体)`:逐一验证光标样式是否正确切换;映射表是否有漏映射变体(漏者落默认箭头)
- [ ] `set_cursor_icon` 在触摸态设备(无光标显示)上:是否报错或静默无效
- [ ] `set_cursor_icon` 对 Float 子窗口是否生效(PointerStyle 是否区分窗口)
- [ ] `set_always_on_top(true)` 主窗口:warn 日志是否产出;`is_always_on_top()` 返回值(预期 true,但为本地镜像非系统态)
- [ ] `set_always_on_top(true)` Float 子窗口:是否因系统默认浮于主窗口而看似"生效"
- [ ] autotest / manual_tests 是否有对应用例(预期否,待补)

---

## 问题七:spawned UIAbility 窗口创建期属性竞态 —— 创建期属性下发先于新实例 stage 注册,属性静默丢失

> **状态**:已修复并真机验证(2026-09-17)。修复=方案 A(tao 侧排队):`PENDING_WINDOW_OPS` 全局队列 + `dispatch_or_queue`/`spawn_or_queue` 门控 + 事件循环 drain 回放 + `Window::drop` 清理,26 处窗口属性分发点全部收编,**零 openharmony-ability 改动**(`is_ui_ability_stage_ready` 已导出于 crate root)。真机六项判据全过、299 例回归持平。连带发现 Float 创建期同类竞态(set_visible/set_focus,已于 2026-09-18 修复并真机验证,见本节附注)。
>
> **关联代码**:
> - [tao `PENDING_WINDOW_OPS` / `dispatch_or_queue` / `spawn_or_queue`](../../tao/src/platform_impl/ohos/window.rs) —— 修复主体:排队 + push-then-check TOCTOU 门控 + `drain_ready_pending_window_ops`/`drop_pending_window_ops`
> - [tao 事件循环 drain 调用点](../../tao/src/platform_impl/ohos/event_loop.rs) —— 每轮 MainEvent 分发头部回放(D7 waker 唤醒后)
> - [tao `Window::new` 创建期属性下发](../../tao/src/platform_impl/ohos/window.rs) —— `apply_window_limits`(创建期 min/max 下发)与 `set_window_decorations`(创建期 decorations 下发),均已走队列
> - [openharmony-ability `register_pending_ui_ability` / `is_ui_ability_stage_ready`](../../openharmony-ability/crates/ability/src/window/mod.rs) —— D7 握手注册端与就绪判据(未知 id 恒 true:主窗/Float/僵尸走快路径)
> - [ArkTS `requireWindow`](../../openharmony-ability/plugins/window/src/main/ets/WindowPlugin.ets) —— 查不到 id 时 `throw new Error("Unknown OS sub-window '<id>' ...")`
> - [wry `pending_ops` 排队先例](../../wry/src/ohos/mod.rs) —— 同构先例,本修复对照实现

### 现象

以 `.ohos_window_kind(OHOSWindowKind::UIAbility)` 创建第二个及以后的 UIAbility 窗口,且 builder 带 `.decorations(false)` 或 `.min_inner_size()` / `.max_inner_size()` 时,这些属性不生效:窗口带系统默认标题栏出现、无尺寸约束。调用方拿到 `Ok(())`,无任何报错,唯一痕迹是 hilog 一条 warn(`Unknown OS sub-window '<id>'`)。对 spawn 窗口接近必现——`startAbility` 拉起一个新 Ability 实例的链路(几十~几百 ms)远慢于属性调用的派发。

### 机制(时序)

- **主窗口 id 0 无竞态**:进程启动即由系统拉起,`onWindowStageCreate` 早于 Rust runtime 初始化,任何 Rust 侧调用到达时注册表保证已有 id 0。
- **spawned 窗口 id>0 有竞态**:`Window::new` 调 `start_ui_ability`(系统异步拉起新 EntryAbility 实例,几十~几百 ms 后才 `onWindowStageCreate` 并注册 id),**不等握手即返回**(设计 D7 刻意如此,避免阻塞);同一个 `Window::new` 内紧随其后把 builder 属性立刻派发出去。ArkTS 侧 `requireWindow` 查注册表,无此 id → throw → Rust 侧仅 `log::warn!`,属性丢失。
- **保护缺口是结构性的**:wry 的 webview 操作有 `pending_ops` 按 window_id 排队至握手的保护(同一 D7 机制),窗口属性操作没有同等门控。
- **泛化形态**:`build()` 返回后**立刻**对该窗口 id 的任何属性下发(如紧接着调 `set_decorations()`)都暴露在同一窗口期;注册落地后再调(运行时路径)完全正常。

**来源考古(2026-09-17 git 实证)**:decorations 半(rebase 前本地分支 mod.rs 已泛化到真实窗口 id)先于 rebase 存在,出生自多 UIAbility 专项;min/max 半(`apply_window_limits` 创建期下发)系 rebase 把 upstream #84 修复(upstream 树内安全——其无 spawn 路径,UIAbility 恒为 0)拼入带 spawn 路径的本地树后新增。两半指向同一缺口:spawn 路径缺注册握手门控。

### 后果

1. **无回归**:decorations 半与 rebase 前行为一致;min/max 半 rebase 前本就不下发(upstream #84 修复在 spawn 窗口上未兑现,但也不比原来差)。主窗 id 0 与默认 Float 路径(不调 `ohos_window_kind` 的后续窗口)均不受影响。
2. **触发面窄**:须显式 `.ohos_window_kind(UIAbility)`(多 UIAbility 专项新 API)加创建期 decorations(false)/min-max;当前唯一调用方 examples/api 多实例测试不带这些属性。
3. **静默失败**:调用方拿到 `Ok(())`,排查链路长——hilog warn 是唯一线索。
4. **有 workaround**:注册落地后(窗口可见后)再调 `set_decorations()` / `set_min_inner_size()` 走运行时路径,完全正常。

### 真机复现(2026-09-17,修复前)

examples/api 新增自动用例 `window.createUIAbilityWindowRacyAttrs`(#286,`create_ui_ability_window_racy_attrs` 命令):`.ohos_window_kind(UIAbility)` + `.decorations(false)` + `.min_inner_size(400,300)` + build 后立即 `set_decorations(false)`。hilog 实证(id=13):5 路下发(创建期 decorations、restore/show、set_focus、build 后 set_decorations 等)全部落在注册完成前约 40ms 窗口内,`Unknown OS sub-window '13'` × 5;下限探针 setSize(300×200) 未被夹持(min_inner_size 丢失)。两点连带证实:①竞态泛化到套件中每个 spawned UIAbility 窗口(11/12/13)创建期的 3~5 路下发;②`set-limits`(WindowPlugin.ets)不走 `requireWindow`,对未知 id **静默 no-op**(连 warn 都没有)——这解释了为何 min/max 丢失连日志痕迹都没有。

### 修复(方案 A,2026-09-17 实现,纯 tao 侧)

- **队列**:`PENDING_WINDOW_OPS: LazyLock<Mutex<HashMap<i64, Vec<PendingWindowOp>>>>`(键=OHOS 窗口 id,值=boxed `FnOnce` 闭包 FIFO),对照 wry `pending_ops` 同构。
- **门控**:`Window::dispatch_or_queue(op)` —— `is_ui_ability_stage_ready(id)` 为 true 直接执行;false 则**先 push 后复查**(TOCTOU:注册恰在检查与 push 之间落地时,D7 waker 已发过、不会再有唤醒,必须当场 drain 该 id;条目可能已有更早排队的操作,故整条 FIFO 回放)。就绪判据对未知 id 恒 true(主窗 id 0、Float、僵尸 id 全走快路径,行为与修前逐字一致),只有 pending spawned UIAbility 握手期读到 false。
- **回放**:事件循环每轮 `MainEvent` 分发头部 `drain_ready_pending_window_ops()`——就绪 id 收集于队列锁内、回放于锁外;触发链=注册翻转→D7 waker(锁外)→TSFN NonBlocking→`MainEvent::UserEvent`。
- **收编点**:26 处 `runtime.spawn` 窗口属性分发改走 `spawn_or_queue`(future 未 poll 即惰性,调用时参数已捕获);`set_inner_size` UIAbility 路径的 decor-watch `tx.send` 亦以 boxed 闭包入队。**刻意不改**的 3 处:`start_ui_ability` 派发本身(入队即死锁——队列等注册、注册等派发)、decor watcher 任务启动(本地任务自举)、`set_cursor_visible`(全局光标,无窗口 id)。
- **清理**:`Window::drop` 调 `drop_pending_window_ops(id)`,丢弃未回放操作(与修前"派发失败即丢"等义,不泄漏)。
- **零 openharmony-ability 改动**:就绪判据 `is_ui_ability_stage_ready` 已导出于 crate root;锁序单向(tao 队列锁→ability 注册表锁,ability 侧从不回调 tao),注册翻转与唤醒分置锁内外,无死锁面。
- **happens-before 保证**:ArkTS 主线程先插 `uiAbilityStages` 再调 NAPI `registerUiAbilityStage` 翻转就绪 → 回放的 bridge 调用到达 ArkTS 时注册必已可见,`requireWindow` 必命中。
- 方案 B(ArkTS 侧缓冲)废弃:须区分"正在出生"与"僵尸 id"且掩盖真错误;A 完胜。

### 验证(2026-09-17,HAD-W32 真机)

- [x] `.ohos_window_kind(UIAbility)` + `.decorations(false)` build:无边框——outer==inner(760×570,无标题栏 inset),零 warn
- [x] 同上 + `.min_inner_size(400,300)`:下限夹持——setSize(300×200 逻辑) 被夹至 759×569 物理(scale≈1.9);连带定论 setWindowLimits **对编程式 resize 有夹持**
- [x] `build()` 后立即 `set_decorations(false)`:生效(入队回放,零 warn)
- [x] 主窗 id 0 不回归:全量套件 299✅/0❌/2⏭(301 例)持平修前基线
- [x] Float 窗口不回归:快路径行为不变,warn 集合与修前逐条一致(见附注);D11 Float 用例 ✅
- [x] 全量回归:299✅/0❌/2⏭;#286 已硬化为 3 条硬断言(setSize 必须生效、400×300 逻辑下限夹持、outer==inner)——修前该用例"通过"是因竞态静默失败(仅 hilog warn),硬断言后任何复发直接红

真机证据(修后 hilog):window 13 register_pending→注册 67ms 窗口内**零** warn(修前同窗 5 条);spawned 窗口 11/12/13 全部零丢失;`[issue7-diag] scale=1.9 setSize(300×200) → outer 760×570 / inner 760×570 (floor 759×569 ENFORCED, borderless OK)`。

### 附注:Float 创建期同类竞态(修复中发现,已修复并真机验证 2026-09-18)

验证中推翻了本节"后果 1"里"默认 Float 路径不受影响"的旧判断——对 Float 的**创建后立即下发**确实也撞同类竞态。机制不同:Float 子窗口经 `create_os_window`(TSFN fire-and-forget)创建,Rust 侧同步拿到 id 即返回,而 ArkTS createSubWindow+插件注册表登记异步完成;tauri 创建管线紧随的 `set_visible(true)`/`set_focus()` 到达时注册表尚无此 id。证据:每轮套件固定 22 条 warn(windows 1-10、14 各 2 条,均无 `register_pending` 记录=非 spawn 路径,系套件默认 Float 测试窗)。影响低:Float 创建即可见(丢失的 `set_visible(true)` 幂等),`set_focus` 仅失焦一次不丢功能,创建期属性(尺寸/位置/decorations)经 `WindowCreateParams` 同步传递不受影响。

**修复设计(2026-09-17 定稿,子 agent 对抗复核通过;2026-09-18 按此实施)**:机制前提——Float 的窗口 id 由 Rust 侧预分配(`create_os_window` crates/ability/src/window/mod.rs:88 `NEXT_WINDOW_ID`),与 UIAbility 的 `next_window_id()` 同构,故可镜像 D7 pending 注册表模式。方案:①ability 仓新增 `PENDING_FLOAT_WINDOWS` 注册表(PendingFloat{waker};**条目存在=待定,settle 即移除**——有意偏离 PendingAbility 的"翻转 registered 标志后条目滞留",Float 无后续 join 语义,移除使注册表自洁),`create_os_window` 在 **tsfn lookup 之后、tsfn.call 之前** `register_pending_float(id)`(先注册后派发,TSFN 未初始化早退不泄漏);②新 NAPI `notify_float_window_registered`(锁内移除+取 waker、锁外 wake);③**能力握手(复核 V1,必改)**:新 NAPI `enable_float_pending_tracking()`,ProcessInitializer 注册 TSFN 前调用,`create_os_window` 仅在标志置位时才 register——防版本偏斜:新 .so+陈旧 HAR(ohpm 缓存陷阱场景)下无 notify 会致全量 Float 永久门控、严格劣于现状;握手使旧 HAR 行为与今天完全一致(新 HAR+旧 .so 时 ArkTS `typeof` 探测跳过 notify,亦安全);④tao Float 分支 `set_float_window_waker(id, waker)`,且**对 unknown id 仍 wake()**(复核 V2,必改——有意偏离 `set_ui_ability_waker` 的丢 waker 语义:WindowManager 同步前置 throw 会让 notify-fail 抢在 waker 设置前到达,PENDING_WINDOW_OPS 是真实消费者,不唤醒则空闲 park 的 loop 永不回放);⑤`dispatch_or_queue`/drain 判据换组合 `is_window_ready = is_ui_ability_stage_ready && is_float_ready`(双表 unknown→true,主窗 0/僵尸/UIAbility id 快路径不变);⑥ArkTS 侧 ProcessInitializer TSFN 回调包 `.then(notify).catch(notify-fail)`,notify 挂 **promise 末端**(复核 V10:若 windows.set 后立即 notify,回放 op 与 create 链残余 resize/moveWindowTo/showWindow 无序竞跑,会复活"几何被默认值覆盖"类缺陷)。**wry 零改动**(复核确认:Float webview 操作按 webview id 字符串寻址走 `WebviewSurface.entries`,create 经 `onComponentRootRegistered` 拉模式 defer,不碰 requireWindow,无此竞态)。已排除:死锁(锁序单向,wake 均锁外)、双表 id 冲突(单调计数器一次定格用途,条目集不相交)、其他创建调用点(单点收口 tao window.rs:522;WindowPlugin create-os-window bridge action 为死代码,且其注册键是系统窗口 id 另一 id 空间)。**实施偏差(有意)**:V4 超龄 pending warn 未实现(promise 挂死仅剩 register 单行可观测,容忍);tao replay/drop 日志由 debug 提为 info(证据三联 register→notify→replay 需在 hilog 默认 INFO 级可见);`enable_float_pending_tracking` 的 Rust 日志行实际不可见(ProcessInitializer 期 log→hilog 桥未初始化,握手生效以 `register_pending_float` 出现为判据,无害)。**附带发现(既有,非本竞态引入)**:loadContentByName 失败时 FloatPage 永不 aboutToAppear → componentRoot 永不注册 → wry 侧 deferred create 与 pending_ops 永久滞留(独立低概率泄漏,待观察)。

**实施落点(2026-09-18)**:ability 仓 `crates/ability/src/window/mod.rs`(注册表+`register/unregister_pending_float`/`set_float_window_waker`/`is_float_window_ready`/`is_window_ready`/`notify_float_window_registered`/`enable_float_pending_tracking` NAPI×2+5 条单测);ArkTS `native_ability/.../type.ets`(Module 增可选成员×2)+`ProcessInitializer.ets`(握手调用+TSFN 回调 promise 末端 settle,成功失败均 notify);tao `window.rs`(Float 分支挂 waker、`dispatch_or_queue`/drain 判据换 `is_window_ready`、`Drop` 补 `unregister_pending_float`);examples/api 新增 `create_float_window_racy_attrs` 命令(四处注册:cmd.rs/lib.rs/build.rs/run-app.json)+ window-ops.ts 硬断言用例(#287,Rust 侧 build 后立即 `set_size(260×180 逻辑)`,settle 后读回 outerSize 双断言:①必须脱离构造尺寸 500×400(防 resize 整体失效假绿)②必须≈260×180×scale(竞态丢失即红))。

**真机验证(2026-09-18,HAD-W32,四层判据全过)**:
- **RED 先行证明**(旧 har+新 .so,即 V1 版本偏斜组合):用例真实命中竞态而非环境问题——`| 287 | ... | ❌ | 3008ms | window stuck at builder size: outer 950×760 |`(=500×400×1.9,立即 set_size 被丢),hilog 同毫秒链:`[create_float_window_racy_attrs] ... →(+5ms) resize_window failed for window 14: Unknown OS sub-window '14'`;唯一 ❌=本用例,299 基线无回归。
- **V1 降级语义**:陈旧 ArkTS 下握手 0 次(`enable_float_pending_tracking` 从未武装)、warn 23 条与修前逐字同量、Float 窗全部可用、299✅——新 .so+旧 har 不产生任何门控挂死,行为与修复前完全一致。
- **GREEN 终验**(新 har+新 .so):套件 **300✅/0❌/2⏭**(299 基线+新用例);`Unknown OS sub-window` warn **23→0**;证据三联毫秒级闭环:`register_pending_float: id=14(.881) → notify_float_window_registered: id=14 registered=true(.920) → replaying 3 queued window op(s) for window 14(.931)`(3=竞态 set_size+2 管线 ops);全程 15 条 replay(每个 Float 窗 2-3 个排队 op 全回放);console `[float-race-diag] outer 494×342 physical = 260×180 logical REPLAYED, builder 500×400 overridden`(494=260×1.9);UIAbility #285/#286(issue-7 守卫)在 300 内保持 ✅。
- **单测(设备侧执行,2026-09-18)**:注册表语义 5 条(gate/settle/unknown-ready/幂等 unregister+晚 notify no-op/UIAbility pending 同样门控组合判据)逐条 ok;ability 全量 **80✅/0❌**、tao 全量 **71✅/0❌**(hdc 推送手工配方;`--lib` 门控——tao examples 未 cfg 门控 OHOS 属存量问题)。**未注入失败路径**(无廉价注入点):notify(false) 走 ArkTS `.catch` 同一 settle 调用+单测覆盖语义,V5 drop 竞态由 info 级 drop 日志留观测。

证据文件(examples/api/):`hilog-float-red-green1.log`(RED 两轮+首 GREEN)、`hilog-float-final.log`(终验)、`float-race-run1-report.md`(ACL 挡板轮)/`float-race-red-report.md`(RED)/`float-race-green-report.md`+`float-race-final-report.md`(GREEN×2);UT 日志:`openharmony-ability/ut-ability-device.log`、`tao/ut-tao-device.log`。

---

## 问题八:单主窗口应用 close 僵尸态 —— 关窗侧"先摘账后派发"遇上根窗不可销毁,窗口活、记账死

> **状态**:已修复并真机验证(2026-11-04)。外部应用方(artcraft)缺陷报告 `TAURI-OHOS-BUG-MAIN-WINDOW-CLOSE-ZOMBIE.md`(2026-11-03,两轮独立复现、复现率 100%,报告位于 `D:\xuqiu\craft\artcraft\`)证实本债最先暴露的受害路径恰是单窗口应用的主窗 close——此前"单窗口应用完全不受影响"的判断被直接证伪(问题一节内已同步修正)。修复=主窗 `ExitRequested` 门 + #100 终止链 + 子窗确认驱动记账,openspec change `ohos-main-window-close-zombie`,真机 326✅/9⏭/0❌ 零回归 + 五步判据链全指纹。
>
> **关联代码**:
> - [tauri-runtime-wry 主窗门/确认执行器](../crates/tauri-runtime-wry/src/lib.rs) —— 修复主体:`OhosCloseCtx` + `ohos_main_window_close_gate`(ExitRequested 门,registry 真且 OS 窗 id==0 双判别)/`on_close_requested_ohos`(在途守卫)/`on_window_close_ohos`(确认执行器,幂等)/`ohos_initiate_destroy_ohos`(发起侧只派发不摘账)/`ohos_destroy_message_ohos`(Message::Destroy 路由)
> - [tao 销毁确认事件回传](../../tao/src/platform_impl/ohos/window.rs) —— `DESTROY_CONFIRMATIONS` 全局队列 + `close()` Ok 臂 enqueue + waker 唤醒((a) 兜底确认通道)
> - [tao 事件循环 drain 合成 Destroyed](../../tao/src/platform_impl/ohos/event_loop.rs) —— dispatch 头部回灌销毁确认
> - [openharmony-ability `destroy-window` ArkTS 守卫](../../openharmony-ability/plugins/window/src/main/ets/WindowPlugin.ets) —— `windowId===0` throw 保留为平台语义守卫(主 UIAbility 窗不可当 sub-window 销毁),本修复零改动
> - [examples/api 设备用例](../examples/api/src/lib/tests/zombie-close.ts) —— 8 条:主窗 prevent 臂 + 子窗 6 auto + drain manual
> - 依赖的既有能力(零新增):`ohos_main_window_registry` 主窗判别(#238/#247)、tao pending-exit→terminate 链(#100)、AppControl graceful terminateSelf

### 现象

单主窗应用前端 `getCurrent().close()` 触发主窗关闭后:OS 窗口不关闭、进程存活,但 Rust 侧 `WindowsStore` 记账已被无条件摘除——此后全部窗口命令(getter 与 min/max/close alike)静默失效,窗口进入"僵尸态",只能 force-stop 恢复。伴随症状:关窗即收到假 `WindowEvent::Destroyed`(窗口实际活着),app 侧状态机被误导,报告方观察到每秒 4 条 persist 错误心跳。

### 机制(缺陷链六点,2026-11-04 行号级核对)

1. `on_window_close_ohos` 无条件先摘 store(destroy 之前、不看结果)
2. destroy 为 fire-and-forget、失败仅 log 无回滚
3. `WindowEvent::Destroyed` 在窗口实际还活着时无条件派发
4. all-closed 臂不设 `ControlFlow::Exit`,赌系统 LoopDestroyed(主窗 destroy 失败时永不兑现)→ 进程永活
5. ArkTS `destroy-window` 对 `windowId===0` 直接 throw(平台语义正确,非缺陷——主 UIAbility 窗不可当 sub-window 销毁)
6. 主窗 close 未接任何终止能力(close 链零 terminate 接线)

合流成僵尸:根窗 close 走普通子窗路径 → 摘账(第 1 点)→ 桥拒 id 0(第 5 点)→ 摘账无回滚(第 2 点)→ 假 Destroyed(第 3 点)→ 无退出(第 4/6 点)。相邻已修件构成修复前提:AppControl `terminate` 已是 graceful `terminateSelf`;`app.exit()` 链已接 `ControlFlow::Exit → tao pending-exit → LoopDestroyed → RunEvent::Exit → terminate(env,0)`(#100)——缺口纯在 close 链未接此成熟链路。

### 后果

1. **单窗口应用 100% 命中**:主窗是唯一窗口,close 即触发;多窗口应用此前靠"多窗关窗临时补偿"掩住了主路径(问题一)。
2. **僵尸态不可自愈**:记账消失后全部窗口命令静默失败,无任何报错,只能 force-stop。
3. **假 Destroyed 污染 app 状态机**:上层按"窗口已关"进入清理/持久化流程,而窗口还活着——报告方每秒 4 条 persist 错误即此。
4. **进程永活**:无退出接线,close 后进程成为纯僵尸。

### 真机复现(报告方,2026-11-03)

artcraft 应用(单主窗)前端 `getCurrent().close()`,两轮独立复现、复现率 100%,症状与上述机制逐条对上(报告 `D:\xuqiu\craft\artcraft\TAURI-OHOS-BUG-MAIN-WINDOW-CLOSE-ZOMBIE.md` §1-§6)。

### 修复(2026-11-04,change `ohos-main-window-close-zombie`)

- **主窗门**(`ohos_main_window_close_gate`,design D1/D5):判别=registry 真且 OS 窗 id==0 **双条件**——`ohos_record_main_window` 对每个 UIAbility-kind 窗都记 true(spawned 实例含),单 registry 判别会把 spawned UIAbility 关窗误当主窗关、误杀全应用(多 UIAbility 回归);只有 id 0 根窗的关闭等价于应用终止。门行为:先问 `RunEvent::ExitRequested`(app 可 `prevent_exit`);prevent → 取消、零记账触碰(按钮继续可用,僵尸态正是本臂要消灭的);未 prevent → 摘 store+registry → 派发一次真 Destroyed → `exit_state=true` + `ControlFlow::Exit` 接 #100 终止链(`terminateSelf`)。**绝不调桥 destroy-window**(其对 id 0 按设计拒绝)。
- **子窗确认驱动记账**(design D2/D3):发起侧(`on_close_requested_ohos` 未 prevent / `ohos_initiate_destroy_ohos` / `Message::Destroy` 路由)只派发销毁指令并登记在途集合,不摘账、不派发 Destroyed;**销毁确认到达**(`on_window_close_ohos` 确认执行器)才摘 store/registry、派发 Destroyed;destroy 失败(真失败)沉默留账,后续窗口命令继续应答。幂等:已摘账的重复确认早退。
- **双确认通道幂等合流**(Task 1.1 判据):(b) ArkTS aboutToDisappear→`notifyWindowClose` 回环为主通道但**非必达**(已销毁窗=幂等 ack 无新 aboutToDisappear;失败=静默),(a) tao `close()` Ok-resolve 补发确认事件(`DESTROY_CONFIRMATIONS` + drain 合成 Destroyed)为兜底——两通道经在途守卫(`ohos_pending_close`)幂等合流,每窗恰一次 Destroyed。
- **在途回环识别**(spec 场景):Rust 发起销毁后的回环 CloseRequested = 确认信号,不再向 app 重复派发 `CloseRequested`(app 每次用户 close 恰收一次),直接驱动确认摘账。
- **all-closed 出口谓词**(仅子窗臂,design D6):子窗全确认关闭且未 prevent → `SetExit` 接终止链;主窗臂不消费此谓词(主窗关闭无条件终止)。
- **tao 侧**(4.4):`close()` Ok 臂 push `DESTROY_CONFIRMATIONS` + waker 唤醒;事件循环 dispatch 头部 drain 合成 `WindowEvent::Destroyed`。
- **零 openharmony-ability 改动**;upstream 非 OHOS 路径零触碰(`#[cfg(target_env = "ohos")]` 隔离)。

### 验证(2026-11-04,3QC0124C11000038,HAD-W32)

- **套件零回归**:std 形态 326✅/9⏭/0❌(1030 基线 327 例 319✅/8⏭/0❌ 无一翻转;+7 zombie 用例 6✅+1⏭ 预期 skip+1 #244 新例✅);进程形态(`VITE_PROCESS_TESTS`,真主窗关闭相位)326✅/9⏭/0❌ 同口径。
- **五步判据链**(进程形态 11:15:56.555 真主窗 close):`[wry] ExitRequested (main window close) should_prevent: false` → `Destroyed, label=main` → `[RunEvent] Exit` → **terminateSelf 真调起**(`[AppControl] terminateSelf requested` ×2 + `async terminate self` ×2)→ sceneboard 2ms 后拆 root session(pidof 空)。
- **反指纹四条全零**(旧代码形态,捕获窗内零命中):`destroy_window ohos_id=Some(0)` / `Error persisting window size` 心跳 / 主窗 close 后桥 `destroy-window` 调用 / 假 `ExitRequested (all windows closed)` 发射。
- **prevent 臂三形态三发**(10:33:04 std / 11:15:48 进程形态 / 10:41:16 std 重启):`should_prevent: true` 全 veto,记账完整、主窗存活、`getByLabel('main')` 在。
- **子窗回环确认链**:33 次零重复(每窗恰一次 Destroyed)。
- **失败注入(D3 沉默留账)**:fault-injection 构建(`prod,fault-injection`,无插桩)行 335 ⏭→✅(327✅/8⏭/0❌):注入 `destroy-window` 失败(1300004,恰 1 发)→ Destroyed delta=0、`getByLabel` 仍在、`isVisible` true、后续窗口命令继续应答——destroy 真失败时记账零触碰。
- **变异红臂**(修后必挂):①主窗门路由摘除(双判别两处 `false &&`)→ prevent 用例红(325✅/**1❌**/9⏭,失败消息逐字命中 `confirm-exit-requested not received after main-window close in confirm mode`),旧 bug 签名同步回归(`close: destroy_window failed for window 0: "Cannot destroy the main Ability window (id 0)"`)——红后字节级还原(pristine 快照 diff 零差)重绿;②记账先行还原(发起侧先摘后发,变异恰 10 行纯插入)→ 失败注入用例红(326✅/**1❌**/8⏭,`destroy FAILED but accounting was torn down (Destroyed delta 1)`,行 329-334 全绿零附带破坏,注入失败签名 1300004 同发)——红后字节级还原(diff 零差)重绿(绿证据=失败注入构建行 335 ✅)。

### 已知限制(多 UIAbility 形态,Non-Goals 划走)

- `terminateSelf` 只终结**调用方**(root)ability。进程内 spawned UIAbility 实例(多 UIAbility 专项用例留下)会保活进程,直至系统后台回收(实测 ~11 分钟:AMS prepare-terminate 拆三实例,`ProcessMgr isLast:0/0/1`,root 死后 660s);期间 exit path 每次唤醒重试 terminate、每条 `Synchronous bridge is not ready` warn(桥会话随 root 死)。**单实例(报告场景)terminateSelf → 唯一 ability → isLast:1 即死**——std 套件 exit 族(app.exit 同链)17 分钟内多次进程重启零拖延为实证。
- 主窗关闭的"全应用终止"语义对 spawned UIAbility 实例**不扩散**(双判别防误杀的反面):spawned 实例的窗关闭走子窗臂、进程存活是当前形态;多 UIAbility 终止收编 = `multi-uiability-windows` change 另行。(2026-12-23 问题九修复后:主 Ability 退出前先收编同进程独立 WindowAbility 实例,不再残留 ~11 分钟;见问题九。2026-12-24 方案 B 后:多 UIAbility 形态下主窗关闭不再终止应用,而是把桥接会话交接给存活独立窗口,最后一个窗口关闭才最终 teardown 并退出——问题八的单主窗 close 语义仅对"无其他存活 UIAbility 窗口"的单窗口/最后窗口成立)
- 双判别在本事件反向验证:系统拆 spawned 实例时,我们的代码正确按子窗臂处理其窗(destroy 19/18/13),零误杀。

---

## 问题九:主窗口关闭后独立 WindowAbility 实例白屏 —— 主 Ability 销毁只 dispose 自己会话,不终止同进程其他 UIAbility 实例

> **状态**:已修复并真机验证通过。方案 A(2026-12-23,openharmony-ability `ohdev-git` 本地工作区)已落地;方案 B(2026-12-24,分支 `multi-uiability-session-keepalive`,openharmony-ability + tauri + tao 三仓,会话与主 Ability 生命周期解耦)已实现并验证,见下文"修复方案 B"。本问题即问题八"已知限制(多 UIAbility 形态)"里"多 UIAbility 终止收编另行"的具体化,并补上此前未写明的白屏症状。
>
> **背景**:旧 Eulogizethesun/ohdev(2026-10-15 PR #53 合入 dfb09929 起,至 2026-12-18 PR #162 `8db0232c` 重置前)带有 join 会话模型(`joinedExistingSession`/`activeSessionForModules`,spawned 实例加入主实例的桥接会话);12-18 该树被整体重置为 harmony-contrib main `d723ff89`(#93 `6f918c93` 的 `NativeWindowAbility` + #145 `9dcb506d` 的独立窗模型,均无 join),12-22 同步进 ohdev-git 后本问题形态成立。
>
> **关联代码**:
> - [openharmony-ability `NativeAbility.onDestroy`](../../openharmony-ability/native_ability/src/main/ets/ability/NativeAbility.ets) —— 无条件 `BridgeHostRegistry.beginClosing(sessionId)` → `notifyBridgeLifecycle ability-destroy` → `releaseModuleBridges` → `dispose(sessionId)`,全程不看同进程是否还有别的 UIAbility 窗口
> - [openharmony-ability `NativeWindowAbility`](../../openharmony-ability/native_ability/src/main/ets/ability/NativeWindowAbility.ets) —— `launchType: multiton` 的独立窗宿主;`onCreate` 认领 `INDEPENDENT_WINDOW_ID_PARAMETER`;不跑插件生命周期("the process-wide initializer and the main EntryAbility session own that")
> - [openharmony-ability `AppControlPlugin`](../../openharmony-ability/plugins/app-control/src/main/ets/AppControlPlugin.ets) —— `terminate` 分支只调主 `context.abilityContext.terminateSelf()`(只终结调用方 Ability)
> - [openharmony-ability `WindowManager`](../../openharmony-ability/native_ability/src/main/ets/window/WindowManager.ets) —— `terminateAbilityWindow(wid, cleanupAfter)` 是独立窗自己关闭的正常路径;`isWindowDestroying` 对 UIAbility 窗恒 false
> - [tauri-runtime-wry `ohos_dispatch_close_ohos` / `ohos_main_window_close_gate`](../crates/tauri-runtime-wry/src/lib.rs) —— 主窗判别 = registry 真且 OS 窗 id==0;未 prevent 即 `ControlFlow::Exit` → tao `app.terminate(&env, 0)`
> - [tao `run_return` / `window.rs`](../../tao/src/platform_impl/ohos/) —— `ControlFlow::Exit` → `p.exit.set(true)` → `dispatch_loop_destroyed_once` + `app.terminate`

### 现象

桌面 2in1 形态,应用同时有主窗口和用 `OHOSWindowKind::UIAbility` / `create_ui_ability_window` 建的独立窗口(多实例 `WindowAbility extends NativeWindowAbility`)时:主窗口点 ✕ 确认退出 → 独立窗口**变白屏**、不再响应;主 Ability 的桥接会话已随其销毁,进程残留约 11 分钟才被系统回收(与问题八已知限制的 ~11 分钟实测一致,但当时只记了"保活进程",没记白屏)。

**不命中范围**:默认 `WebviewWindowBuilder` 额外窗是 `OHOSWindowKind::SubWindow`(主 WindowStage 的子窗),随主窗一起销毁,不受影响;移动端形态本身拒绝额外 UIAbility 窗口;独立窗自己点 ✕ 走 `WindowManager.terminateAbilityWindow(wid, true)`,行为正常。

### 机制

1. 主窗 ✕ → `windowWillClose`(WindowManager.ets `registerEntryCloseListener`)→ `requestWindowClose` → `WindowPlugin.invokeCloseRequested` → Rust `dispatch_window_close_requested` → `ohos_dispatch_close_ohos` → `ohos_main_window_close_gate` → `ExitRequested` → `ohos_exit_gate_decision`(未 prevent 即 `TeardownAndExit`)→ `ControlFlow::Exit` → tao `app.terminate(&env, 0)` → AppControlPlugin `terminate` 分支 `setTimeout(() => ctx.terminateSelf(), 0)`。
2. 主 `NativeAbility.onDestroy` 无条件 `beginClosing(sessionId)` → `notifyBridgeLifecycle ability-destroy` → `releaseModuleBridges`(含 `ProcessInitializer.forgetLifecycle`)→ `dispose(sessionId)`。全程不检查 `AbilityStageRegistry.getStageIds()` 里是否还有 id > 0 的独立 Ability stage,也不终止它们。
3. 其他 `WindowAbility` 实例仍活着,但 `BridgeHostRegistry` 的会话与模块归属已清,页面白屏;`ProcessInitializer.initialized` 永不重置,后续 `startAbility` 走 stale 分支自终止。
4. `terminateSelf` 只终结调用方(主 Ability);`NativeWindowAbility` 不跑插件生命周期,也没有任何"主窗退出时收编独立窗"的代码。

### 后果

1. 独立窗口白屏残留、不可操作,直到系统回收(实测 ~11 分钟)。
2. 用户看到"关了一半"的应用:主窗没了,独立窗还挂在任务栏/桌面。
3. 若后续重新拉起同包名(冷启动),`ProcessInitializer.initialized` 已为 true,旧进程里的残留实例与新建窗口的 `pendingAbilityWindows` 归属可能错位(独立窗创建超时/回滚)。

### 平台限制(为什么不能做"主窗关而应用活")

1. **主窗 id 0 不可由应用销毁**:`WindowPlugin.ets` `destroy-window` 对 `windowId === 0` 直接 throw `Cannot destroy the main Ability window (id 0)`;menu.ets 注释"WindowStage 会失效"。
2. **UIAbility 类窗口没有窗口级隐藏 API**:tao `window.rs` `set_visible(false)` 对 UIAbility 窗只打日志不生效(注释明言 covers id-0 bootstrap main window and spawned instances)。
3. **`hideAbility()` 在 PC/2in1 被拒**:`The StartOptions check failed`(manual_tests.md §MenuBar Predefined Hide,2026-11-05 口径 SKIP PC/2in1)。
4. **让系统自己关主窗 = 进程直死**:主窗不注册处理器时系统走 ClearSession 强杀,零 ExitRequested、Exit Confirm 弹窗不出现(manual_tests.md 2026-12-15 修订)。系统快捷键/任务栏关窗走 `NativeAbility.onPrepareToTerminate` → `requestWindowClose(0)` → 同一道门。

### 修复方案 A(已实施 2026-12-23,只改 openharmony-ability)

1. `WindowManager.ets` 新增幂等 `terminateIndependentAbilityWindows(): Promise<void>`:
   - 先 `this.creator.releaseWindowIntakeRange(1, 2147483647)` 取消在途/延迟的独立窗创建(窗口 id 为 int32,`1..2147483647` 即全部独立窗);
   - 遍历 `this.stages.getStageIds().filter(id => id > 0)` 逐个 `terminateAbilityWindow(wid, true)`(`Promise.allSettled` + 单窗 catch/log,整体 1500 ms 超时兜底,超时打 warn 不阻塞退出);
   - `terminatingAbilityWindows: Set<number>` 记录正在收编的窗口,`isWindowDestroying(wid)` 对其返回 true,避免 `NativeWindowAbility.onWindowStageDestroy` 在 `terminateSelf` 触发时再 `notifyWindowCloseRequested` 重入派发;`clearWindowState` 时清掉该记录,失败时也从集合移除以便重试;
   - 缓存 in-flight promise(`terminatingAbilityWindowsPromise`),并发调用共享同一次收编;完成后清空。
2. `AppControlPlugin.ets` `terminate` 分支 `setTimeout` 内改 async:先 `WindowManager.tryGetInstance()` 存在则 `await terminateIndependentAbilityWindows()`(try/catch 只 warn),再 `await ctx.terminateSelf()`(失败按 `BusinessError` code/message 记 error);`WindowManager` 从 `"@ohos-rs/ability"` 导入(menu/files/window 插件同款)。同步响应 `BridgeAcknowledgement(true)` 不变。
3. `NativeAbility.onDestroy` 的 `ability-destroy` 异步 op 内、`destroyWindowStageIfActive()` 之后、`notifyBridgeLifecycle`/`dispose(sessionId)` 之前再 `await WindowManager.tryGetInstance()?.terminateIndependentAbilityWindows()` 兜底(覆盖不经 AppControlPlugin 的系统侧销毁)。
4. 文档:openharmony-ability 根 `CHANGELOG.md`、`native_ability/CHANGELOG.md`、`plugins/app-control/CHANGELOG.md` 均已补 Unreleased 条目;`tauri/doc/manual_tests.md` 新增手动用例(见下)。

**本机静态验证**:三文件 `oxk lint` 仅存量 warning、`oxk format` 通过;`demo` `hvigorw assembleHap`(debug)`CompileArkTS` 通过(先 `ohpm-rs install --all` 在 `demo` 目录把 `@ohos-rs/ability*` 链到 workspace 源目录,编译日志路径即 `native_ability/` 与 `plugins/app-control/` 源文件,零编译错误;后续 `SignHap` 因 demo `build-profile.json5` 签名配置指向不存在的 macOS 路径而失败,与本次改动无关;构建产生的 `BuildProfile.ets`/lockfile churn 已还原)。

**真机验证(2026-12-23,2in1 桌面,`manual_tests.md` §37.5 三条用例全过)**:
1. T1 Exit Confirm 取消:主窗 ✕ → 弹「确认退出?」→ 点 No(`dialog result: No`、`[wry] main window close cancelled by ExitRequested veto`)→ 两 Ability(EntryAbility + WindowAbility)与两窗均存活,实例窗计数器 0→1 可交互,无窗被提前关闭。
2. T1 主窗存活时关独立窗:点实例窗标题栏 ✕ → 仅 WindowAbility mission 消失,主窗与进程存活;主窗点按钮正常执行(`getCurrentWindow() → label="main"`),页面无重载(无 Page Begin 日志、滚动位置与控制台内容不变)。
3. T0 主窗 ✕ 收编:主窗 ✕ → 确认 → hilog 依次 `AppControl: terminateSelf requested` → `WindowManager: Terminating 1 independent UIAbility window(s)` → `Removing window 2 from all maps` → `UIAbility stage unregistered: id=2`(独立窗)→ `id=0`(主窗)→ 约 70ms 后 `process died, bundleName: com.tauri.api`;`ps -ef` 无残留进程、`aa dump` 无 mission、桌面无白屏残留窗;`aa start` 冷启动正常。

### 验证清单(方案 A 实施后)

- 主窗 + 1–2 个独立 UIAbility 窗,主窗 ✕ → 确认 → 全部窗口同时关闭、进程退出,无白屏残留。
- Exit Confirm 取消时:全部窗口完好、独立窗仍可操作。
- 主窗开着时关独立窗:只关该窗,主窗与其余窗口不受影响。
- 主窗 + SubWindow 额外窗:照旧随主窗关闭。
- 退出瞬间恰有独立窗创建在途:不复活、不超时报错。
- 系统快捷键/任务栏关主窗(onPrepareToTerminate 路径):与 ✕ 同效。
- 独立窗关闭仍走 `terminateAbilityWindow` 原路径,不触发 `terminateIndependentAbilityWindows`。

### 修复方案 B(已实施 2026-12-24,分支 `multi-uiability-session-keepalive`)

**语义**:保持"一个 UIAbility 被关闭后,其他 UIAbility 实例继续存活"——主 Ability 销毁时若同进程仍有存活的独立 UIAbility 窗口,桥接会话**交接**给存活窗口继续存活(主窗关、应用活、页面不白屏);最后一个 UIAbility 窗口关闭时才做最终 teardown 并退出应用。显式退出(`app.exit()` / 退出确认)仍终止全部 UIAbility 实例。与方案 A 的关系:方案 A 的 `terminateIndependentAbilityWindows` 思路扩展为 `terminateAllAbilityWindows`,仅在显式退出与最后窗口退出链使用;`NativeAbility.onDestroy` 普通主窗关闭不再扫尾,改为交接。设计全文见 `openspec/changes/multi-uiability-session-keepalive/design.md`。

**openharmony-ability(ArkTS)**:
- 动态主指针:`AbilityStageRegistry` 维护 `primaryWindowId`,主 stage(id 0)销毁时把主指针提升到存活已绑定独立 stage;`WindowManager`/`BridgeSessionHost`/`BridgeHostRegistry` 的 primary 访问器与 `rebindPrimary` 随提升更新。
- 主 Ability `onDestroy` 分流:同进程还有存活独立 UIAbility 窗口 → `handoffSession`(不 `beginClosing`/不 `dispose`/不 `disposeAllRenders`/不清理共享 `bridgeSessionId`);无存活窗口 → 最终 teardown。
- 主指针提升传播:`NativeWindowAbility.onWindowStageDestroy` → `WindowManager.unregisterUIAbilityStage` 返回新 primary → `SessionTeardown.propagatePrimaryPromotion`(`rebindPrimary` + `ProcessInitializer.rebindPrimaryContext` + `notifyPrimaryStagePromoted`),Rust 侧 `PluginLifecycleEvent::PrimaryStagePromoted` 通知各插件重绑。
- 最终 teardown:`SessionTeardown.maybeFinalize()` 在最后一个 UIAbility stage 注销后触发,幂等(`finalizing`/`finalized` 集合);`onAbilityDestroy`/桥 `ability-destroy`/`disposeBridge`/`forgetLifecycle`/`dispose(sessionId)` 仅在此发生。
- 关单窗:`AppControlPlugin` 新增 `close-ability` action(可显式指定 `windowId` 或 `primary`;stage 0 已不存在时不再回退到已提升的 primary);`WindowManager.closeAbility(targetWindowId?)` 只关闭目标 Ability,不连带其他实例。
- 重启恢复(D10):`NativeAbility.onCreate` 检测到同模块已有活跃会话且仍有存活独立窗口 → 不再新建/覆盖会话,`recoverExistingSession` 恢复存活主窗口并 `terminateSelf` 退出本次重复启动。
- 插件动态 primary(D11):menu/statusbar/tray/muda/webview/files/notification 等按需改用 primary 上下文与动态 `windowStage`/`window`,statusbar 重绑时校验所有权。

**openharmony-ability(Rust 桥接)**:`crates/ability` + `crates/derive` 新增主 stage 提升通路:`PluginLifecycleEvent::PrimaryStagePromoted`、N-API 回调 `on_primary_stage_promoted`(同时为新 primary 窗口启动物理鼠标观察 `observe_window_mouse`)、注册表就绪判定把提升视为 `WindowStageCreated` + `UiContextReady` 且不重置会话/插件激活状态;另加 `dispose_window_render`(按窗口释放渲染根)。「主 stage 销毁不再无条件关闭 runtime、不派发 `AbilityDestroyed`;`with_active_bridge_session`/`with_main_thread_bridge` 在交接期间保持可用;`release_bridge_session` 仅在最终 teardown/退出时执行」由 ArkTS `NativeAbility.onDestroy` 门控实现:有存活独立 UIAbility 窗口时走 `handoffSession`,不调 `notifyBridgeLifecycle ability-destroy`/`notifyRuntimesDestroy`/`BridgeHostRegistry.dispose`;只有无存活窗口的最终 teardown 才调这三者(`crates/ability` 本 PR 未改会话生命周期行为,`session.rs` 无改动)。

**tauri-runtime-wry**:关窗决策抽为纯函数 `ohos_close_action` → `OhosCloseAction { ExitGate, CloseAbilityOnly, DestroyWindow }`:主窗口关闭且存在其他存活 UIAbility 窗口 → `CloseAbilityOnly`(经 `close-ability` 只关主 Ability,不退出、不设 `exit_state`);最后一个窗口关闭 → `ExitGate`(接既有退出链);退出进行中只对主窗口/最后窗口改走 `ExitGate`(主窗口并入已在进行中的 teardown),非主窗口且仍有其他存活窗口时仍走 `DestroyWindow`(基线行为,避免未确认的退出探测让关子窗变成整进程退出)。系统 `PrepareToTerminate` 对主 Ability 且存在存活独立窗口时(`ohos_prepare_to_terminate_main_handoff`)不探测 `ExitRequested`、不锁 `exit_state`,交给后续 `CloseRequested` 走 `CloseAbilityOnly` 交接。`close-ability` 在途期间重复到达的 `CloseRequested` 被忽略,以系统销毁回环的 `Destroyed` 确认。

**tao**:`TerminateAttempt { Done, SessionGone, Retry, RetriesExhausted }`——会话已释放(`SessionGone`)时不再锁死 `terminated`、不清进程级 Env,保留 `p.exit`,新 Ability 会话接入后在下一次 MainEvent 完成退出;`Retry` 预算按桥接会话代际(`BridgeRuntime::session_generation`)计数,上限 10 次(`MAX_TERMINATE_RETRIES`),新会话接入即重置预算;某代际预算用尽后返回 `RetriesExhausted`(跳过 `app.terminate`、不锁 `terminated`、不清 Env,保留 `p.exit`),告警一次,后续新会话代际或会话释放仍可继续走退出链。

**已知限制(方案 B)**:
- mobile 形态没有独立 UIAbility 窗口路径,行为不变;桌面形态默认 `WebviewWindowBuilder` 额外窗仍为 `SubWindow`(随主窗销毁),只有 `OHOSWindowKind::UIAbility` / `create_ui_ability_window` 建的独立窗口参与会话交接。
- 平台四条限制不变(主窗 id 0 不可由应用销毁、UIAbility 类窗口无窗口级隐藏 API、`hideAbility` 在 PC/2in1 被拒、系统自己关主窗=进程直死);系统快捷键/任务栏关主窗经 `NativeAbility.onPrepareToTerminate` 拦截后走 `close-ability` 交接。
- demo 退出确认模式(`set_exit_confirmation(true)`,测试辅助开关)在"确认模式开着且主窗已按方案 B 交接关闭"时没有页面接收 `confirm-exit-requested`,随后关最后一个窗口会被静默否决(窗口保留不退出);仅 demo 测试开关,非框架语义。
- 已知待改进:`webview-sync` 的 `liveControllersById` 仍按跨模块键值;statusbar 重绑时未刷新 `lastAddedOpts`;`SessionTeardown.finalized` 集合与 `nextModuleIndex` 不回收;tao 把 `with_active_bridge_session().is_err()` 的锁中毒等其他错误与 `SessionGone` 合并处理;`restoreWindow` 的 focus 参数当前为 no-op;本分支 tauri 的 `Cargo.toml` 用 path 依赖指向本地 `openharmony-ability`(含 `plugin-app-control` 的 `close_ability`),已注册 `AppControlBridgePlugin`;另一条分发分支 `ohdev-git` 的 git 依赖尚无 `close_ability`,仅该分支待同步方案 B 的桥接改动。

**验证(2026-12-24,2in1 `3QC0124C03000791`)**:
- 单元测试:openharmony-ability ArkTS LocalUnit 62/62 通过;tauri-runtime-wry host 单测通过(含 `ohos_close_action` 决策表与 `ohos_prepare_to_terminate_main_handoff` 用例);`cargo check -p tauri-runtime-wry --target aarch64-unknown-linux-ohos` 零警告。
- 设备用例:交接/多窗口/最后窗口退出/显式退出/重复启动恢复/系统终止(B-11)/长时存活(B-12 ≥20min)全部通过;Float 子窗口 + 多 UIAbility 既有用例(M37-01..06)全部通过;全量 RunAll 388 例与基线一致(`376 过/0 失败/12 跳过`)。手动套件(hypium,230 例):全量轮 `199 过/22 失败/9 基建错`;31 条非绿复验全部通过(环境自愈:通知权限、定位授权、系统定位总开关、hilog 级别;判据按 30 分钟兜底口径更新;`test.db` 夹具与目录选择器侧栏判位修正;Quit 退出白屏真缺陷已修——托盘菜单 Quit 时 SCB 对 `com.tauri.api` 发起的 `startAbility` 会在旧主 Ability 退出后于同一进程交付新 EntryAbility,新增进程级退出闩锁 `BridgeHostRegistry.markProcessExiting()` 后新启动直接结束,18:35 包上 3/4 次通过;重启前被平台侧 SCB `AppClientNotifier` 表满 50 条僵尸 pid 阻塞的 3 条 M01-03/M01-09/M14-08 在设备重启后复验全过:M01-03 48.0s、M01-09 21.5s、M14-08 连跑 3 轮 23.6/23.9/23.5s)。设备重启后二轮全量复验:RunAll 仍 `376 过/0 失败/12 跳过`;手动套件 230 例 `229 过/0 失败/1 基建错`(唯一非绿 M36-26 为装饰子窗落 (0,0,1140,760) 被全量轮主窗 rect 盖满采样区的基建错,单例复跑 PASS 22.4s),M15-02 三链全过。详见 `openspec/changes/multi-uiability-session-keepalive/test-plan.md` §4。

