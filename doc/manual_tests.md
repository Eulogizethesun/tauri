# Tauri OHOS 适配手动测试用例清单

> **生成日期**: 2026-06-01
>
> **测试入口**: `examples/api` 应用
>
> **级别说明**: T0 = 冒烟必测（核心功能/主流程）；T1 = 重要回归（辅助功能/边界场景）
>
> **用途**: 本文档归档 Tauri OHOS 适配的所有手动测试用例，涵盖各模块的必测场景。新模块适配完成后将用例追加至对应章节。
>
> **旧名注记（2026-10-29，Round-16 F4）**: 本文件无 OHOSWindowKind 更名兜底注记，特此补一条——`OHOSWindowKind::Float` 已于 ec1a47233（#240）更名为 `OHOSWindowKind::SubWindow`（应用子窗口，经 `windowStage.createSubWindow`，非 OS 级 `WindowType.TYPE_FLOAT`）；活行与章节说明里的「Float 子窗口」「Float 子窗」「Float 窗口」「Float overlay」「float-window」等字样按现名阅读；现行 ArkTS 路由名 `FloatWindow`（openharmony-ability `SubWindowPage.ets` 的 `RouteName`）为活标识符，非改名残留；带日期的根因/修法/仲裁/验证记录块（如 §九/§十九/§二十八/§三十七 各 dated 段）按当时口径保留不动。

> **旧文件名注记（2026-12-18）**: 带日期的历史记录中出现的 `WebviewPlugin.ets` 是 openharmony-ability #63 拆分前的单一插件文件；拆分后 Web 组件构建与缩放属性位于 `openharmony-ability` 的 `plugins/webview/src/main/ets/WebviewBuilder.ets`（当前 `zoomControlAccess(false)` 在 API 22+ 分支，约 870 行），其余方法与行号仅为当日记录，按当时口径阅读。

---

## 一、Tray（系统托盘）手动用例

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | tray | 创建与图标 | Full Test Tray — 创建托盘与图标显示 | **T0** | 应用已启动，进入 Tray 页面 | 1. 点击 "Full Test Tray" 按钮 2. 确认状态栏出现托盘图标 3. 左键点击托盘图标 | ① UI 输出 `Full test tray created` ② 状态栏显示托盘图标（32×32 默认图标） ③ 左键点击弹出 QuickOperation 系统面板，标题 "Tauri API"（QuickOp 面板拦截左键点击；验证 TrayIconEvent 输出需清空 abilityName，见 icon-click 用例 L308） | QuickOperation 配置：title="Tauri API"，height=300，abilityName="TestTrayAbility" |
| core | tray | 右键菜单显示 | Full Test Tray — 右键菜单结构与项类型 | **T0** | 已创建 Full Test Tray | 1. 右键点击（或长按）状态栏托盘图标 2. 检查菜单整体结构 3. 逐项检查各类型菜单项显示 | ① 弹出上下文菜单 ② 自定义项正确显示：Normal Item（普通文字）、Check Item（未勾选状态）、Icon Item（带图标+文字）、Another Normal（普通文字） ③ 分隔符正确渲染为分隔线 ④ 预定义项正确显示：Copy/Cut/SelectAll/Undo/Redo/Minimize/Maximize/Fullscreen/CloseWindow/Hide/Quit | 菜单共含 4 个自定义项 + 4 个分隔符 + 11 个预定义项（不含 Paste 和 3 个分隔符预定义项） |
| core | tray | 菜单项点击事件 | Full Test Tray — 自定义菜单项点击 | **T0** | 已创建 Full Test Tray；已右键打开菜单 | 1. 点击菜单中的 "Normal Item" 2. 重新打开菜单，点击 "Check Item" 3. 重新打开菜单，点击 "Icon Item" | ① 点击 Normal Item → Menu Event Log 输出 `[menu-event #N lid=1] global:normal-item at <时间>` ② 点击 Check Item → 输出 `[menu-event #N lid=1] global:check-item at <时间>` ③ 点击 Icon Item → 输出 `[menu-event #N lid=1] global:icon-item at <时间>` ④ 每次点击后菜单自动关闭 | 验证自定义 MenuItem action 回调 + Rust 全局事件转发 |
| core | tray | 预定义菜单项功能 | Full Test Tray — 预定义菜单项操作验证 | **T0** | 已创建 Full Test Tray；输入框有文本可用于剪贴板测试 | 1. 在输入框中选中一段文本 2. 右键打开托盘菜单，点击 Copy → 在另一处粘贴，验证复制成功 3. 重新选中输入框文本 4. 打开菜单，点击 Cut → 粘贴验证剪切成功 5. 打开菜单，点击 Minimize → 窗口最小化到任务栏，点击任务栏图标恢复窗口 6. 打开菜单，点击 Maximize → 窗口铺满全屏 7. 打开菜单，点击 Fullscreen → 进入沉浸式全屏，按 Esc 退出 8. 打开菜单，点击 Hide → 窗口隐藏，打开菜单点击Show All恢复 9. 打开菜单，点击 CloseWindow → 窗口关闭 | ① Copy：文本被复制到剪贴板，Menu Event Log 输出 `global:copy` ② Cut：文本从输入框消失且被复制到剪贴板，输出 `global:cut` ③ Minimize：窗口最小化到任务栏，无闪烁（窗口不弹回前台） ④ Maximize：窗口铺满全屏 ⑤ Fullscreen：进入沉浸式全屏，菜单栏隐藏，Esc 恢复 ⑥ Hide：窗口隐藏，从任务栏点击可恢复 ⑦ CloseWindow：窗口关闭 ⑧ 每个操作 Menu Event Log 均有对应 id 输出 | **不测试 Paste**（OHOS 剪贴板读权限限制）；Quit 会退出应用，建议最后测试；Minimize 验证 minimizeWithRestoreGuard 已恢复（WINDOW_ACTIVE 竞态保护，hilog 标记 `minimizeWithRestoreGuard: minimizing (settled)`） |
| core | tray | 托盘创建 | Tray Page — 自定义参数创建托盘 | **T1** | 应用已启动，进入 Tray 页面 | 1. 填写 Title/Tooltip/Icon 等参数 2. 点击 "Create tray" 按钮 | 托盘图标按配置参数创建成功；状态栏显示对应图标；悬停显示 tooltip | 会先移除已有的 tray-1 和 manual-tray；OHOS 有 500ms 延迟 |
| core | tray | 托盘清理 | Tray Page — Remove All Trays | **T1** | 已创建过托盘图标 | 1. 点击 "Remove All Trays" 按钮 | 所有托盘图标（tray-1、manual-tray、full-test-tray）从状态栏消失 | 验证批量移除能力 |
| core | tray | QuickOperation | Enable QuickOp — 启用快速操作面板 | **T1** | 重启应用；tray-1 已创建（Tray 页 "Create tray"）；TestTrayAbility 已在 module.json5 注册 | 1. 在 TestRunner 页 Manual Tests 区域点击 "Enable QuickOp" 按钮 2. 左键点击状态栏托盘图标 | 系统弹出快速操作面板，标题 "Test Panel"，高度 250vp | **仅 OHOS 平台**；需预注册 abilityName；按钮内部 `getById('tray-1')`，只对 tray-1 生效 |
| core | tray | QuickOperation | Update QuickOp — 更新快速操作参数 | **T1** | QuickOperation 已启用 | 1. 点击 "Update QuickOp" 按钮 2. 左键点击托盘图标 | 弹出面板标题变为 "Updated Title"，高度变为 400vp | **仅 OHOS 平台** |
| core | tray | QuickOperation | Disable QuickOp — 禁用快速操作 | **T1** | QuickOperation 已启用 | 1. 点击 "Disable QuickOp" 按钮 2. 左键点击托盘图标 | 不再弹出面板，仅触发点击事件 | **仅 OHOS 平台**；setQuickOperation(null) |
| core | tray | icon_as_template | Icon as Template — template 模式下深色/浅色壁纸适配 | **T0** | 应用已启动，进入 Manual Tests 区域 | 1. 点击 "Icon as Template (check wallpaper)" 按钮 2. 确认状态栏出现托盘图标 3. 切换系统深色/浅色壁纸 4. 观察状态栏图标颜色变化 | ① 托盘图标创建成功（iconAsTemplate=true） ② 深色壁纸下图标为白色版本（保持可见） ③ 浅色壁纸下图标为黑色版本（保持可见） ④ 切换后图标颜色自动适配，无需重建托盘 | **仅 OHOS 平台**；验证 `to_monochrome()` 生成的白/黑双色 PixelMap 正确工作 |
| core | tray | icon_as_template | White Icon NO Template — 非 template 模式对比验证 | **T1** | 应用已启动，进入 Manual Tests 区域 | 1. 点击 "White Icon NO Template (compare)" 按钮 2. 确认状态栏出现纯白托盘图标 3. 切换系统深色/浅色壁纸 4. 观察图标是否有变化 | ① 托盘图标创建成功（32×32 纯白 PNG，iconAsTemplate=false） ② 切换壁纸后图标**不变**，始终保持纯白色 ③ 与 "Icon as Template" 对比：template 模式图标会变，非 template 不变 | 验证系统**不会**自动对非 template 图标做色反；确认 `icon_as_template` 功能的必要性 |

> **⚠️ 平台坑：托盘菜单/图标点击全部无反应（2026-08-27 定论）**
>
> **症状**: 右键菜单能正常弹出、显示完全正常，但点击任何菜单项或图标都无反应；app 侧日志无任何报错（onNewWant 触发但参数为空）。
>
> **根因**: SCB（com.ohos.sceneboard）`AppClientNotifier.handleClientRegistration` 的 `clientProxyMap` 容量为 50，进程死后条目不自动清理。开发期反复 deploy/force-stop 会用僵尸 pid 把 50 个坑占满，新 app 的 receiver 代理注册被拒 → 点击降级为无载荷 startAbility。**属平台缺陷，app 侧无法自救。**
>
> **识别**: SCB 日志出现 `Register client pid fail: out of range`（hilog 默认 INFO 级即可看到；正常应为 `Register client pid success: <pid>`）。
>
> **恢复**: `hdc shell "kill <sceneboard_pid>"` 杀掉 SCB（约 30 秒后自动重生，clientProxyMap 清空）或重启设备，然后重启 app。正常 force-stop / install -r 不泄漏，日常开发不会复现。

> **✅ 已修复（2026-08-29 真机验证 PASS）：已有托盘注册时替换图标需点两次才生效**
>
> **症状**: Remove All Trays → Tests 页创建 "Icon as Template" 托盘 → Tray 页点击 "Full Test Tray"，第一次点击图标无变化，第二次点击才变成新图标。
>
> **根因**: tray-icon OHOS 后端对 `new`/`set_title`/`set_quick_operation`/`set_icon_as_template` 都是 remove+add 连发；`StatusbarPlugin.ets` 的 remove/add 原先在**同步返回**时就向 Rust 应答，`block_on(client.remove())` 得到的只是"ArkTS 收到了"而非"SCB 做完了"，add 的 SCB 处理与 remove 的异步拆除交错 → 状态栏渲染损坏（每层日志都报成功）。注意官方文档明确 `addToStatusBar` **重复添加无效**（同 app 仅一个图标、静默空操作），所以必须保证 remove 真正完成后才 add，不能省掉 remove。
>
> **修复**: `StatusbarPlugin.ets` 的 `remove`/`add` action 改用 AsyncCallback 重载并 `await` 回调触发后才返回应答（错误也回传 Rust），Rust worker 的 remove→add 顺序即由系统完成回调保证，无任何时延猜测。
>
> **⚠️ 部署坑**: 改 `openharmony-ability` ArkTS 插件源码后必须先在仓库根跑 `pack.bat` 重打 `ability.har` 再 build——应用依赖的是预构建 HAR（file: 依赖 + ohpm 内容哈希缓存），不重打则改动不会进 HAP。

---

## 二、Menu（菜单）手动用例

### 2.1 菜单栏（MenuBar）

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | menu | menubar/基础 | MenuBar Visible — 菜单栏可见性 | **T0** | 应用已启动 | 1. 点击 "MenuBar Visible" 按钮 | `is_menu_visible()` 返回 `true`；菜单栏在窗口顶部可见 | 应用启动时已自带默认菜单栏 |
| core | menu | menubar/基础 | MenuBar Dropdown — 菜单栏下拉菜单 | **T0** | 应用已启动 | 1. 点击 "MenuBar Dropdown" 按钮 2. 点击菜单栏 "Click Me" | 下拉菜单显示 "Item A" 和 "Item B" 两个选项 | 验证基本下拉功能 |
| core | menu | menubar/基础 | MenuBar Hide — 隐藏菜单栏 | **T0** | 应用已启动 | 1. 点击 "MenuBar Hide" 按钮 | 菜单栏从窗口顶部消失；`is_menu_visible()` 返回 `false` | 调用 `plugin:app-menu\|hide_menu` |
| core | menu | menubar/基础 | MenuBar Show — 显示菜单栏 | **T0** | 菜单栏已隐藏 | 1. 点击 "MenuBar Show" 按钮 | 菜单栏重新出现（恢复默认 File/Edit/Window/Help）；`is_menu_visible()` 返回 `true` | 调用 `plugin:app-menu\|show_menu`；会先恢复默认菜单 |
| core | menu | menubar/快捷键 | MenuBar Accelerator Ctrl+O — 自定义快捷键 ✅ | **T0** | 应用已启动；设备连接物理键盘 | 1. 点击 "MenuBar Accelerator Ctrl+O" 按钮（挂载 Accel → Accel Test，Ctrl+O） 2. 点击主窗口标题栏确保主窗聚焦 3. 按下 Ctrl+O 4. 对照：点击菜单栏 Accel → Accel Test | ① action 回调触发，结果区显示 `Accelerator Ctrl+O FIRED! id=<id>` ② Menu Event Log 输出 `[menu-event #N lid=N] global:<同一 id> at <时间>`（普通项触发后同时发全局事件） | 验证完整触发链：`setAccelerator('Ctrl+O')` + `setAsWindowMenu` 挂载 → onKeyPreIme 拦截 → accelerator matcher → menuClickHandler → action 回调 + 全局 menu-event。**2026-09-07 验证 PASS**（3QC0124C11000038，desktop）：host 侧 uinput 注入 Ctrl+K（与物理键盘同一输入管线，键事件签名一致）全链实测——hilog 菜单送达 matcher（`[Menubar] items=1`）→ `[Accelerator] combo="ctrl+k"` 命中 → `menuClickHandler invoked` → menu-event payload `global:{id}` 含菜单项 id；09-09 于 com.tauri.api 包复验菜单送达正常。predefined 项（Ctrl+C/Ctrl+M）走预定义动作不经 menu-event（Ctrl+M minimize 见「Key Repeat Detection」章）。焦点前提：主窗须聚焦（失焦时按键进入其他窗口的空 matcher）——步骤 2 保证。原自动用例（host 注入 Ctrl+K）2026-09-09 迁档并入本用例：需 host 侧注入配合才能 PASS，不符自动套件自包含原则 |
| core | menu | menubar/事件 | MenuBar Action Event — 菜单项点击事件 | **T0** | 应用已启动 | 1. 点击 "MenuBar Action Event" 按钮 2. 点击 EventTest → Click Me | 结果区显示 `action callback fired! id=menu-event-test`；Menu Event Log 输出 `[menu-event #N lid=1] global:menu-event-test at <时间>` | 验证 JS action 回调 + Rust 全局事件同时触发 |
| core | menu | menubar/预定义项 | Menu Edit→Copy — 预定义复制 | **T0** | 应用已启动；输入框有文本 | 1. 点击 "Menu Edit→Copy" 按钮 2. 选中输入框文本 3. 点击 Edit → Copy | 选中文本被复制到剪贴板 | 验证 PredefinedMenuItem Copy 功能 |
| core | menu | menubar/点击交互 | MenuBar Check Item — 勾选菜单项点击切换 | **T0** | 应用已启动 | 1. 点击 "MenuBar Auto Refresh Checked" 按钮 2. 展开 "Refresh" 下拉菜单 3. 点击 "Check Me" 项 | ① 初始状态未勾选，500ms 后自动变为勾选 ✓ ② 点击后勾选状态切换 ③ Menu Event Log 输出 `[menu-event #N lid=1] global:check_me at <时间>` | 验证 CheckMenuItem 点击行为 |
| core | menu | menubar/点击交互 | MenuBar Fullscreen — 预定义全屏窗口操作 | **T0** | 应用已启动 | 1. 点击 "MenuBar Fullscreen" 按钮 2. 展开 "View" 下拉菜单 3. 点击 Fullscreen 项 4. 按 Esc 退出全屏 | ① 窗口进入全屏，菜单栏隐藏 ② Menu Event Log 输出 `[menu-event #N lid=1] global:fullscreen at <时间>` ③ 按 Esc 退出全屏，菜单栏恢复显示 | 验证预定义项执行原生窗口操作 |
| core | menu | menubar/基础 | MenuBar Remove — 移除菜单栏 | **T1** | 应用已启动 | 1. 点击 "MenuBar Remove Menu" 按钮 | 菜单栏消失（设置空菜单） | `Menu.new({ items: [] })` + `setAsWindowMenu()` |
| core | menu | menubar/基础 | MenuBar is_menu_visible — 可见性查询 | **T1** | 菜单栏处于已知状态 | 1. 点击 "MenuBar is_menu_visible" 按钮 | 返回当前菜单可见性布尔值；默认 `true`，Hide 后 `false` | 验证 API 返回值与实际状态一致 |
| core | menu | menubar/嵌套 | MenuBar Nested Submenu — 嵌套子菜单 | **T1** | 应用已启动 | 1. 点击 "MenuBar Nested Submenu" 按钮 2. 点击 "Outer" → 悬停 "Inner" | 级联菜单：Outer 下拉显示 "Top Item" + "Inner"；悬停 Inner 展开显示 "Deep Item" | 验证多层嵌套菜单展开 |
| core | menu | menubar/交互 | MenuBar Hover — 菜单项悬停效果 | **T1** | 应用已启动 | 1. 点击 "MenuBar Hover" 按钮 2. 鼠标悬停到 "HoverTest" | 悬停时背景色高亮变化；鼠标移开后恢复正常 | 验证 UI 交互反馈 |
| core | menu | menubar/图标 | MenuBar Bar-Level Icon — 菜单栏级图标 | **T1** | 应用已启动 | 1. 点击 "MenuBar Bar-Level Icon" 按钮 | "IconMenu" 在菜单栏级别文字旁显示一个小图标 | MB_TEST_ICON 为 1×1 绿色PNG |
| core | menu | menubar/状态 | MenuBar Disabled Item — 禁用菜单项 | **T1** | 应用已启动 | 1. 点击 "MenuBar Disabled Item" 按钮 2. 点击 "DisTest" 下拉 | "Disabled" 项灰显/半透明且不可点击；"Normal" 项全色可点击 | 验证 `enabled: false` 的视觉表现 |
| core | menu | menubar/快捷键 | MenuBar Accelerator Ctrl+C — 预定义复制快捷键 ✅ | **T1** | 应用已启动；有可选择的文本 | 1. 点击 "MenuBar Accelerator Ctrl+C" 按钮 2. 在输入框输入文本并选中 3. 按 Ctrl+C | 选中文本被复制到剪贴板；粘贴可验证 | 使用 PredefinedMenuItem Copy。2026-08-29 PASS（默认值翻转修复后）。回归根因：ohos-webview-flag-clipboard 初版把 wry `clipboard` 默认 `false` 映射为键盘拦截（`MainPage.ets` onKeyPreIme 吞 Ctrl+C），所有默认配置窗口中招；修复：`tauri-runtime`/`wry` 的 `WebViewAttributes::default().clipboard` OHOS 下为 `true` + 新增 `disable_clipboard_access()` 显式关闭，见 spec `ohos-webview-flag-clipboard` 2026-08-28 修订 |
| core | menu | menubar/自动刷新 | MenuBar Auto Refresh Text — 文本自动刷新 | **T1** | 应用已启动 | 1. 点击 "MenuBar Auto Refresh Text" 按钮 2. 展开 "Refresh" 下拉菜单 | 下拉菜单显示 "Updated!" 而非 "Original" | 先创建 text='Original'，500ms 后 setText('Updated!')；验证 auto_refresh 机制 |
| core | menu | menubar/自动刷新 | MenuBar Auto Refresh Checked — 勾选状态自动刷新 | **T1** | 应用已启动 | 1. 点击 "MenuBar Auto Refresh Checked" 按钮 2. **不点击**，等待 500ms 3. 展开 "Refresh" 下拉菜单 | "Check Me" 项前自动出现勾选标记 ✓（无需手动点击） | 验证 auto_refresh 机制在 500ms 后自动推送 checked 状态变更到原生菜单栏 |
| core | menu | menubar/预定义项 | MenuBar Predefined Hide — 预定义隐藏窗口 | **T1** | 应用已启动 | 1. 点击 "MenuBar Predefined Hide" 按钮 2. 点击 Window → Hide | 窗口最小化；从任务栏恢复后窗口重新出现 | PredefinedMenuItem 'Hide'。**2026-11-05 起口径改为平台限制 SKIP（PC/2in1）**：派发链全达（onClick→menuClickHandler→handleItemClick `predefinedType=hide`→hideWithRestoreGuard），末端 `context.hideAbility()` 平台拒绝 `Error: The StartOptions check failed.`（与 #237 归档注释同错；鼠标 3 击 + Ctrl+H 加速键 4 次全同错）→ 点击无视觉效果。**裁定不引入 minimize 降级**：#237"诚实契约"检视已删窗口 API 路径的同源降级门面（hideWindow→win.minimize，267fe12），预定义路径同理不做 minimize 假装，参照 Edit→Paste 平台限制口径收口。托盘菜单 Hide 不受影响（SCB 系统侧原生执行，不走 app executor）；上游 Windows 为真实现（SW_HIDE），非 macOS-only 项 |
| core | menu | menubar/事件 | MenuBar Popup Regression — popup 回归测试 | **T1** | 应用已启动 | 1. 点击 "MenuBar Popup Regression" 按钮 | 光标位置弹出上下文菜单，显示 "Popup Test" | 验证 AppStorage key 重命名后 `menu.popup()` 仍正常工作 |
| core | menu | menubar/NativeIcon | MenuBar NativeIcon Symbols — 原生图标映射 | **T1** ✅ | 应用已启动 | 1. 点击 "MenuBar NativeIcon Symbols" 按钮 2. 分别展开 "Mapped" 和 "Unmapped" 子菜单 | Mapped 组：Add→＋、LockLocked→🔒、Network→📶、Folder→📁 显示对应系统图标；Unmapped 组：Home/Share 等**同样显示系统图标**（**2026-09-11 #112 起 56 变体全量映射，NativeIcon 枚举已无未映射项，原"仅显示文字"预期作废**） | **仅 OHOS 平台**有映射效果；符号名以 SDK `sysResource.js` symbol 段为准（`folder` 无 `ohos_` 前缀）。muda `native_icon_to_ohos`（90113dc，#112）扩为全量映射并带 tripwire 测试（新变体缺映射编译失败）；Add 占位符 ohos_star 已换 sys.symbol.plus（显示 ＋）；Unmapped 组现映射：Home→house、Share→share、User→person、Refresh→arrow_clockwise、GoLeft/GoRight→chevron、Bluetooth→bluetooth、Computer→monitor_fill、TrashEmpty→ohos_trash；测试按钮 "unmapped" 标签为 #112 前旧数据，待更新。2026-11-05 真机复验 PASS（两组均显示图标） |
| core | menu | menubar/预定义项 | Menu Edit→Paste — 预定义粘贴 | **T1** | 应用已启动；剪贴板有内容 | 1. 点击 "Menu Edit→Paste" 按钮 2. 在外部复制文本 3. 聚焦输入框 4. 点击 Edit → Paste | 剪贴板内容被粘贴到输入框中 | OHOS 剪贴板读权限限制，当前无法验证 |
| core | menu | menubar/预定义项 | Menu Edit→Cut — 预定义剪切 | **T1** | 应用已启动；输入框有选中文本 | 1. 点击 "Menu Edit→Cut" 按钮 2. 选中输入框文本 3. 点击 Edit → Cut | 选中文本从输入框消失，同时被复制到剪贴板 | 验证 PredefinedMenuItem Cut 功能 |
| core | menu | menubar/预定义项 | ✅ About Dialog — 预定义关于对话框 | **T1** | 应用已启动；菜单栏可用（无则先点 "MenuBar Show" 恢复默认菜单） | 1. 点击 "MenuBar Show" 按钮（挂载默认 File/Edit/Window/Help 菜单栏） 2. 点击菜单栏 Help 3. 点击其中的 About 项 4. 观察弹窗，点击 OK | ① 弹出系统 AlertDialog，标题 = About 元数据应用名（MenuBar Show 恢复的默认菜单为 "Tauri API Validation"；name 缺省回退 "About"） ② 点击 OK 对话框关闭 ③ 关闭后菜单栏与窗口交互正常 | PredefinedMenuItem About（S5M-034）：点击链 menuClickHandler → execute-predefined('about') → ArkTS showAboutFn（NativeAbility.ets:703）→ uiContext.showAlertDialog（title=name，正文含 Version:/Authors: 等元数据行；本按钮恢复的菜单 name-only 故正文仅应用名行）。menu.ts about_exec_auto 已断构造+popup+items（side-effect），本行补点击后人验臂——P0-3 孤儿标记 about_exec 落名分（2026-11-10 追加）。2026-11-10 第 5 轮真机（18:43:00）判读：hilog 点击链完整（menuClickHandler id=226 → handleItemClick predefinedType=about → executor 执行、无 "Show about dialog failed" 失败日志=成功路径静默）+ 用户确认弹窗出现（②③ 无异常报告）→ PASS 归一 |

### 2.2 弹出菜单（PopupMenu）

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | menu | popupmenu/基础 | Menu Page — Popup 弹出菜单 | **T0** | 应用已启动，进入 Menu 页面 | 1. 在 MenuBuilder 中配置菜单项 2. 点击 "Popup" 按钮 | 光标位置弹出上下文菜单，显示配置的所有菜单项 | `menu.popup()` 弹出 |
| core | menu | popupmenu/点击交互 | Popup Click Item — 弹出菜单点击菜单项 | **T0** | 应用已启动，进入 Menu 页面 | 1. 在 MenuBuilder 中添加一个 Normal 项（如 "Test Item"） 2. 点击 "Popup" 按钮 3. 在弹出菜单中点击 "Test Item" | ① 光标位置弹出上下文菜单 ② 点击后菜单消失 ③ UI 输出 `Item Test Item clicked` | 验证 MenuItem action 回调 |
| core | menu | popupmenu/点击交互 | Popup Predefined Copy — 弹出菜单预定义复制 | **T0** | 应用已启动，进入 Menu 页面；输入框有文本 | 1. 在 MenuBuilder 中添加一个 Predefined Copy 项 2. 选中输入框文本 3. 点击 "Popup" 按钮 4. 在弹出菜单中点击 Copy | 选中文本被复制到剪贴板；UI 输出 `Item Copy clicked` | 验证弹出菜单中预定义项的原生操作 |
| core | menu | popupmenu/图标 | Menu Page — Create menu with NativeIcon | **T1** ✅ | 应用已启动，进入 Menu 页面 | 1. 点击 "Create menu with NativeIcon" 按钮 | 菜单栏显示带 NativeIcon.Folder 图标的子菜单 | 验证 Submenu 级别的 NativeIcon。2026-08-29 真机 PASS：补 `Folder → sys.symbol.folder` 映射（muda `native_icon_to_ohos`）+ ArkTS 符号表 case + MenuBarRow 顶层 SymbolGlyph 渲染（顶层此前只渲染位图）。注意 folder 符号无 `ohos_` 前缀，符号名以 SDK `sysResource.js` symbol 段为准 |
| core | menu | popupmenu/图标 | Menu Page — Create menu with Image icon | **T1** | 应用已启动，进入 Menu 页面 | 1. 点击 "Create menu with Image icon" 按钮 | 菜单栏显示带 defaultWindowIcon 图标的子菜单 | 使用 `defaultWindowIcon()` 获取应用窗口图标 |
| core | menu | popupmenu/基础 | Menu Page — Create menu 创建应用菜单 | **T1** | 应用已启动，进入 Menu 页面；MenuBuilder 已配置菜单项 | 1. 在 MenuBuilder 中选择菜单项类型并创建 2. 点击 "Create menu" 按钮 | 窗口菜单栏出现 "app" 子菜单，包含所有配置的菜单项 | macOS 设为 AppMenu，其他平台设为 WindowMenu |

---

## 三、Clipboard（剪贴板）手动用例

### 3.1 writeImage 全参数类型

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | clipboard | writeImage/rgba | writeImage(rgba) — { rgba, width, height } 对象 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "writeImage(rgba)" 按钮 2. 切换到备忘录或其他应用 3. 粘贴 | ① Console 输出 `writeImage({ rgba: … }) OK` ② 粘贴后出现 1×1 红色图像 | 验证 visit_map → JsImage::Rgba 路径 |
| core | clipboard | writeImage/data-uri | writeImage(data-uri) — data URI 字符串 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "writeImage(data-uri)" 按钮 2. 切换到其他应用 3. 粘贴 | ① Console 输出 `writeImage(dataUri) OK` ② 粘贴后出现图像 | 验证 visit_str → JsImage::DataUri 路径 |
| core | clipboard | writeImage/rid | writeImage(Image rid) — Image 资源对象 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "writeImage(Image rid)" 按钮 2. 切换到其他应用 3. 粘贴 | ① Console 输出 `writeImage(Image rid=N) OK` ② 粘贴后出现 1×1 红色图像 | 验证 duck-type rid → JsImage::Resource 路径 |
| core | clipboard | writeImage/bytes | writeImage(Uint8Array) — PNG 字节数组 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "writeImage(Uint8Array)" 按钮 2. 切换到其他应用 3. 粘贴 | ① Console 输出 `writeImage(Uint8Array) OK` ② 粘贴后出现 1×1 红色图像 | 验证 visit_seq → JsImage::Bytes 路径 |
| core | clipboard | writeImage/path | writeImage(filePath) — 文件路径字符串 | **T1** | 应用已启动，进入 Tests 页面 | 1. 点击 "writeImage(filePath)" 按钮 2. 切换到其他应用 3. 粘贴 | ① Console 输出 `writeImage(filePath) OK` + 路径信息 ② 粘贴后出现 1×1 红色图像 | 验证 visit_str → JsImage::Path 路径；使用 fs plugin + path API 写临时文件 |
| core | clipboard | writeImage/number-array | writeImage(number[]) — 数字数组 | **T1** | 应用已启动，进入 Tests 页面 | 1. 点击 "writeImage(number[])" 按钮 2. 切换到其他应用 3. 粘贴 | ① Console 输出 `writeImage(number[]) OK` ② 粘贴后出现 1×1 红色图像 | 验证 visit_seq → JsImage::Bytes 路径（OHOS IPC：Array → sequence） |
| core | clipboard | writeImage/arraybuffer | writeImage(ArrayBuffer) — ArrayBuffer | **T1** | 应用已启动，进入 Tests 页面 | 1. 点击 "writeImage(ArrayBuffer)" 按钮 2. 切换到其他应用 3. 粘贴 | ① Console 输出 `writeImage(ArrayBuffer) OK` ② 粘贴后出现 1×1 红色图像 | 验证 visit_seq → JsImage::Bytes 路径（OHOS IPC：buffer → sequence） |

---

## 四、Dialog（对话框）手动用例

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | dialog | open/基础 | Dialog.open (single) — 单文件选择 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Dialog.open (single)" 按钮 2. 在弹出的文件选择器中选择一个文件 3. 点击确认 | ① 弹出系统文件选择器 ② 选择文件后 UI 显示所选文件路径（字符串） ③ 路径非空 | `open({ multiple: false })` |
| plugin | dialog | open/多选 | Dialog.open (multiple) — 多文件选择 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Dialog.open (multiple)" 按钮 2. 在选择器中选择多个文件 3. 点击确认 | ① 弹出系统文件选择器 ② UI 显示所有选中文件的路径列表（字符串数组） ③ 数组长度 ≥ 2 | `open({ multiple: true })` |
| plugin | dialog | open/目录 | Dialog.open (directory) — 目录选择（OHOS） | **T0** | 应用已启动；TestRunner『Dialog.open (directory)』按钮可用（DevTools 控制台亦可触发：chrome://inspect；demo `withGlobalTauri: true`） | 1. 点击 TestRunner 手动区的『Dialog.open (directory)』按钮（或 DevTools 控制台执行 `await window.__TAURI__.dialog.open({ directory: true })`） 2. 在弹出的选择器中选择一个文件夹 3. 点击确认 4. 查看 manualResult 判定输出 | ① 2in1（desktop 形态）弹出 MIXED 选择器（文件/文件夹混排可选）；Phone（API 26+）弹出 FOLDER 选择器 ② 确认后返回所选文件夹路径（字符串，非空）③ 不再返回 `Folder picker is not implemented on mobile` 错误 | issue Eulogizethesun/tauri#99（plugins#33）：`directory: true` 映射到 DocumentViewPicker `DocumentSelectOptions.selectMode`——2in1 唯一可用 MIXED，Phone API 26+ 用 FOLDER（更老版本明确报错而非静默空结果）；mobile 端此前一律 reject `Folder picker is not implemented on mobile`。与 plugins.ts 占位用例 `@tauri-apps/plugin-dialog.open (directory, OHOS)` 对应（该用例 fn 仅作指针——manual 类 fn 不会被 harness 执行，真验证=TestRunner『Dialog.open (directory)』按钮，自判定 null/非空 string）；所选路径自动加入 fs scope（allow_directory） |
| plugin | dialog | save/基础 | Dialog.save — 保存文件对话框 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Dialog.save" 按钮 2. 在保存对话框中输入文件名 3. 点击保存 | ① 弹出系统保存文件对话框 ② 默认文件名为 `test.txt` ③ 确认后 UI 显示所选保存路径 | `save({ defaultPath: 'test.txt' })` |
| plugin | dialog | confirm/基础 | Dialog.confirm — Ok/Cancel 确认 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Dialog.confirm" 按钮 2. 分别点击 OK 和 Cancel | ① 弹出对话框，标题 "Confirm Action"，warning 图标 ② 包含 OK/Cancel 两个按钮 ③ 点击 OK → 返回 `true` ④ 点击 Cancel → 返回 `false` | `confirm('...', { title: 'Confirm Action', kind: 'warning' })` |
| plugin | dialog | message/info | Dialog.message (info) — 信息对话框 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Dialog.message (info)" 按钮 2. 查看弹出的对话框 3. 点击 OK | ① 弹出消息对话框 ② 标题为 "Info Dialog" ③ 显示 info 类型图标 ④ 包含 "OK" 按钮 ⑤ 点击 OK 后对话框关闭 | `message('...', { title: 'Info Dialog', kind: 'info' })` |
| plugin | dialog | message/warning | Dialog.message (warning) — 警告对话框 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Dialog.message (warning)" 按钮 2. 查看弹出的对话框 3. 点击 OK | ① 弹出消息对话框 ② 标题为 "Warning Dialog" ③ 显示 warning 类型图标 ④ 包含 "OK" 按钮 ⑤ 点击 OK 后对话框关闭 | `message('...', { title: 'Warning Dialog', kind: 'warning' })` |
| plugin | dialog | message/error | Dialog.message (error) — 错误对话框 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Dialog.message (error)" 按钮 2. 查看弹出的对话框 3. 点击 OK | ① 弹出消息对话框 ② 标题为 "Error Dialog" ③ 显示 error 类型图标 ④ 包含 "OK" 按钮 ⑤ 点击 OK 后对话框关闭 | `message('...', { title: 'Error Dialog', kind: 'error' })` |

---

## 五、plugin-os（平台检测）手动用例

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | os | platform/基础 | platform() — 平台标识返回值 | **T0** | 应用已启动，进入 OS/Platform 页面或控制台 | 1. 点击`OS info(platform/type/version)`按钮 2. 调用 `platform()` API | ① `platform()` 返回 `"ohos"`（非 `"linux"`） ② 前端 TypeScript 类型包含 `'ohos'` | 编译期通过 `cfg(target_env = "ohos")` 覆盖 `std::env::consts::OS` |
| plugin | os | type/基础 | type() — OS 类型返回值 | **T0** | 应用已启动 | 1. 调用 `type()` API 2. 观察返回值 | ① `type()` 返回 `"ohos"`（非 `"linux"`） ② 前端 TypeScript `OsType` 类型包含 `'ohos'` | `OsType::Ohos` 在 `cfg(target_env = "ohos")` 下优先于 Linux 分支 |
| plugin | os | version/基础 | version() — 版本号返回值 | **T1** | 应用已启动 | 1. 调用 `version()` API 2. 观察返回值 | ① `version()` 返回非空版本字符串 ② OHOS 上为真实系统版本（major>0，任务1 `version::init` 已落地）③ 不崩溃、不报错 | OHOS 曾因 `os_info` 不支持用 `Version::Semantic(0,0,0)` 占位；任务1落地后返回真实版本，std 断言已收紧（若回落到占位值则诚实 skip，不误报红） |
| plugin | os | family/基础 | family() — 系统家族返回值 | **T1** | 应用已启动 | 1. 调用 `family()` API | `family()` 返回 `"unix"` | OHOS 属于 unix 家族，无需覆盖 |
| plugin | os | arch/基础 | arch() — 架构返回值 | **T1** | 应用已启动 | 1. 调用 `arch()` API | `arch()` 返回 `"aarch64"` | OHOS 目标为 aarch64，无需覆盖 |
| plugin | os | eol/基础 | eol() — 行尾标记返回值 | **T1** | 应用已启动 | 1. 调用 `eol()` API | `eol()` 返回 `"\n"` | OHOS 非 Windows，使用 POSIX 行尾 |

---

## 六、Autostart（开机自启动）手动用例

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | autostart | enable/跳转设置 | enable() — 跳转到应用启动管理页面 | **T0** | 应用已启动，进入 Tests 页面，滚动到 Manual Tests 区域 | 1. 找到 "Autostart Manual Tests" 分组 2. 点击 "enable() (opens settings)" 按钮 3. 观察应用是否跳转到系统设置页面 4. 在系统设置页面中找到当前应用（com.tauri.api） 5. 确认该应用旁有"自启动"开关 | ① 点击按钮后，应用无报错，Console 区输出 `enable() called. On OHOS: System "App launch management" settings page should open now.` ② 系统自动跳转到"应用启动管理"设置页面（bundleName: `com.huawei.hmos.settings`，URI: `pc_app_setup_settings`） ③ 设置页面中可见当前应用名称及其自启动开关 ④ 应用未崩溃、未卡死 | OHOS 平台限制：普通应用无法程序化开启自启动，只能引导用户到设置页面手动操作 |
| core | autostart | isEnabled/状态查询 | isEnabled() — 查询自启动状态 | **T0** | 应用已启动，进入 Tests 页面；设备 API ≥ 21 | 1. 找到 "Autostart Manual Tests" 分组 2. 点击 "isEnabled()" 按钮 3. 观察 Console 输出结果（应为 `false` 或 `true`，取决于当前设置） 4. 切换到系统设置 → 应用启动管理 → 找到当前应用 5. 手动开启自启动开关 6. 返回应用，再次点击 "isEnabled()" 按钮 7. 再次切换到系统设置，手动关闭自启动开关 8. 返回应用，第三次点击 "isEnabled()" 按钮 | ① 步骤 2 后 Console 输出 `isEnabled() → <布尔值>`，并提示 `Verify: Go to Settings → App launch management` ② 步骤 6 后 Console 输出 `isEnabled() → true`（与步骤 5 手动开启一致） ③ 步骤 8 后 Console 输出 `isEnabled() → false`（与步骤 7 手动关闭一致） ④ 每次调用无报错、无超时（5s 内返回） | 需要 API 21+ 支持 `autoStartupManager.getAutoStartupStatusForSelf()`；API < 21 设备始终返回 `false` |
| core | autostart | disable/跳转设置 | disable() — 跳转到应用启动管理页面 | **T1** | 应用已启动，进入 Tests 页面 | 1. 找到 "Autostart Manual Tests" 分组 2. 点击 "disable() (opens settings)" 按钮 3. 观察应用是否跳转到系统设置页面 4. 确认设置页面中可见当前应用及其自启动开关 | ① 点击按钮后，应用无报错，Console 区输出 `disable() called. On OHOS: System "App launch management" settings page should open now.` ② 系统自动跳转到"应用启动管理"设置页面（与 enable() 相同的目标页面） ③ 设置页面中可见当前应用名称及其自启动开关（可手动关闭） | OHOS 平台限制：disable() 与 enable() 行为一致，都是跳转到设置页面，由用户手动操作 |
| core | autostart | 完整流程 | enable → 手动开启 → isEnabled → disable → 手动关闭 → isEnabled | **T1** | 应用已启动，进入 Tests 页面；设备 API ≥ 21 | 1. 点击 "enable() (opens settings)" 按钮 2. 系统跳转到设置页面，手动开启当前应用的自启动开关 3. 返回应用，点击 "isEnabled()" 按钮 4. 点击 "disable() (opens settings)" 按钮 5. 系统跳转到设置页面，手动关闭当前应用的自启动开关 6. 返回应用，点击 "isEnabled()" 按钮 | ① 步骤 3 Console 输出 `isEnabled() → true`（与步骤 2 手动开启一致） ② 步骤 6 Console 输出 `isEnabled() → false`（与步骤 5 手动关闭一致） ③ 整个 enable→check→disable→check 流程无报错、无崩溃 ④ 每次操作均在 5s 内完成 | 验证完整的用户操作流程：引导设置 → 手动操作 → 状态查询一致性 |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Autostart | 2 | 2 | **4** |

---

## 七、Webview（WebView）手动用例

### 7.1 createPdf（PDF 生成）

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | webview | createPdf/默认 | Create PDF A4 — 默认 A4 尺寸生成 PDF | **T0** | 应用已启动；WebView 已加载页面 | 1. 滚动到 "Create PDF Manual Test" 区域 2. 点击 "Create PDF A4 (default)" 按钮 | ① 页面显示 `SUCCESS ✅` ② 应用内 `/data/storage/el2/base/cache/test.pdf` 生成（**hdc 拉取须用宿主侧路径**：`hdc file recv /data/app/el2/100/base/com.tauri.api/cache/test.pdf <本地路径>`——`/data/storage/el2/...` 是应用沙箱挂载视图，hdc shell/file recv 不可直达，同一路径在宿主侧映射为 `/data/app/el2/100/base/<bundle>/...`） ③ 拉取后可打开查看，内容为 A4 尺寸 | 默认配置: 8.27×11.69in, 无边距, 含背景 |
| core | webview | createPdf/自定义 | Create PDF Square — 正方形自定义尺寸 | **T1** | 应用已启动；WebView 已加载页面 | 1. 滚动到 "Create PDF Manual Test" 区域 2. 点击 "Create PDF Square (8.27×8.27)" 按钮 | ① 页面显示 `SUCCESS ✅` ② 应用内 `/data/storage/el2/base/cache/test-square.pdf` 生成（hdc 拉取同上须用宿主侧路径 `hdc file recv /data/app/el2/100/base/com.tauri.api/cache/test-square.pdf <本地路径>`） ③ 拉取后打开，页面为正方形尺寸 | **2026-11-05 复验 PASS（含③，正方形尺寸正常）**——08-28 根因（管道未打通）**已修复**：wry `create_pdf` 现接收 `config: Option<PdfConfig>` 并映射 `WebviewPdfConfig` 传入桥（`wry/src/ohos/mod.rs:1934-1960`），桥 `WebviewPrintRequest` 带 pdf_config 字段，ArkTS `DEFAULT_PDF_CONFIG` 降为逐字段 fallback、调用方 `pdfConfig` 逐字段覆盖（`WebviewPlugin.ets:2808` 起，#233 另转发 scale）。08-28 历史（③不满足/A4 硬编码/五处修法清单）见当日归档 |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Webview — createPdf | 1 | 1 | **2** |

### 7.2 Cookie（Cookie 管理真实生效）

> **背景**: 自动用例（cookie_test）只验证 WebCookieManager API 契约（configCookieSync 写入 → fetchCookieSync 读回）。本手动用例补全"set_cookie 写入的 cookie 真实随请求发送到服务端"的真实浏览行为。
>
> **日志监控命令**: `hdc shell hilog | grep tauritest`

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | webview | cookie/真实生效 | Cookie Live (httpbin echo) — set_cookie 后服务端收到 | **T0** | 应用已启动；设备可访问 `https://httpbin.org` | 1. 滚动到 "webview.cookie Manual Tests" 区域 2. 点击 "Cookie Live (httpbin echo)" 按钮 3. 观察弹出的子窗口中 `https://httpbin.org/cookies` 的 JSON 响应 | ① 子窗口成功打开并加载 `https://httpbin.org/cookies` ② JSON 响应包含 `"tauri_test_cookie": "ManualTest123"`（证明 `set_cookie` 写入的 cookie 真实发送到服务端） | 验证 `set_cookie`（`WebCookieManager.configCookieSync`）端到端真实生效；cookie 域 `httpbin.org`、Path `/`、值 `ManualTest123` 由 `cookie_manual_test` 命令预设。注：子窗口为外部页（无 Tauri 工具栏），仅验证首次加载的 cookie 回显，不做刷新/持久化验证 |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Webview — Cookie | 1 | 0 | **1** |

### 7.3 DevTools（调试访问开关）

> **背景**: wry OHOS 的 `open_devtools`/`close_devtools` 映射为 `WebviewController.setWebDebuggingAccess` 全局开关，`is_devtools_open` 返回 ArkTS 侧自跟踪状态（OHOS 无 getter）。三方法受 `#[cfg(any(debug_assertions, feature="devtools"))]` 门控，**仅在 devtools feature 构建可测**（标准 release 不编译）。本用例在 devtools 构建下验证 open→true、close→false 的 toggle 行为。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | webview | devtools/toggle | DevTools (open/is_open/close) — 调试访问开关 toggle | **T1** | **任一开门路径即可**：① **debug 构建（当前 run-tests.sh 部署形态）天然开门**——`devtools_test` 门控为 `#[cfg(any(debug_assertions, feature="devtools"))]`（cmd.rs:2530），`debug_assertions=true` 即编译三方法且真调 `setWebDebuggingAccess`，无需额外构建；② release 构建须临时把 `examples/api/src-tauri/Cargo.toml` 的 `prod` 数组加 `"devtools"`（或 build-ohos.sh 加 `--features prod,devtools`），跑 `run-tests.sh` 部署；验证后回退 ③ 设备屏幕已唤醒（`hdc shell "power-shell setmode 602"`）| 1. 打开 app，进入 Tests 页 2. 滚动到 "webview.devtools Manual Test" 区域——**三个按钮**：`DevTools (toggle test)` = 用例本体（一条命令内 open→is_open→close→is_open 四连自判定）；`DevTools Open` / `DevTools Close` = CDP 配套辅助（open_only/close_only，建/拆域套接给 devtools.bat + chrome://inspect 用），**非本用例断言**，先点它们会把 initial 置 false 3. 点击 `DevTools (toggle test)` 按钮 | 屏幕显示如下即成功：`devtools_test: PASS ✅` 换行 `initial=<true|false>, after_open=true, after_close=false`。关键判定：`after_open=true`（open_devtools 后调试访问开）且 `after_close=false`（close_devtools 后关）。若显示 `FAIL ❌` 或 `devtools feature not enabled` 则失败 | `initial` **有状态、非判定项**：`webDebuggingEnabled` 是进程级全局变量，跨调用持久——首次调用（app 刚启动无 open/close 历史）反映 init 标志（tauri 默认 devtools=true → 通常 true）；若之前已跑过 close_devtools（先点了 `DevTools Close` 按钮，或自动用例 test 53 先跑）则 initial=false。判定只看 after_open/after_close；标准 release 构建（未加 devtools feature）点击提示 "devtools feature not enabled"，属预期（dormant）。**2026-11-05 真机实测（debug 构建）PASS**：`PASS ✅ initial=false, after_open=true, after_close=false`（hilog 11:44:20.961；initial=false 系 1.7s 前点过 `DevTools Close`，与"进程级持久"备注吻合）|

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Webview — DevTools | 0 | 1 | **1** |

### 7.4 全屏无黑边（set_bounds resize 传播回归防护）

> **背景**: 修复了主 webview `set_bounds` 全屏黑边问题。根因是 tao 不传播 `ContentRectChange` 为 `Resized` 事件 + `WindowIdStore` 的 ZST key 被子窗口覆盖。修复后 set_bounds 在每次窗口 resize 时被正确调用，Web 组件按新尺寸重渲染。本用例防护此回归。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | webview | fullscreen/no-black-bars | Fullscreen No Black Bars — 全屏无黑边 | **T0** | 应用已启动 | 1. 将应用窗口最大化或全屏 2. 观察屏幕四个方向是否有黑边 3. 恢复窗口化 4. 再次观察 | ① 全屏时 Web 内容填满整个窗口，四方向无黑边 ② 窗口化时 Web 内容填满窗口，无黑边 ③ 若出现黑边说明 tao ContentRectChange 传播 / WindowIdStore or_insert / wry set_bounds 链断裂 | 防护三修复链：tao 传播 ContentRectChange→Resized + tauri-runtime-wry or_insert + wry set_bounds 移除 cache-only |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Webview — Fullscreen | 1 | 0 | **1** |

---

## 八、WebView User-Agent 自定义 手动用例

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | webview | userAgent/custom | 自定义 User-Agent 设置验证 | **T0** | 应用已启动，进入 Tests 页面 | 1. 滚动到 "WebView User-Agent" 测试分组 2. 点击 "userAgent (custom)" 按钮 3. 观察新打开的窗口中 useragent-test.html 页面显示结果 | ① 新窗口成功打开并加载 `useragent-test.html` 页面 ② 页面显示绿色 "✓ PASS: Custom UA detected" ③ `navigator.userAgent` 包含 `MyApp/1.0 Tauri/2.0` | OHOS 平台通过 `WebviewController.setCustomUserAgent()` 实现；在 `onControllerAttached` 回调中设置；Rust 侧通过 `eval_with_callback` 将 UA 输出到 hilog（**注意时序竞态**：eval 在非阻塞 `build()` 后立即执行、早于 setCustomUserAgent 传播到页面上下文，UA-TEST hilog 行可能仍是系统默认 UA——**判据以页面自身渲染为准**，hilog 行仅作窗口打开旁证，详见多窗口用例备注）。2026-11-05 真机实测 PASS（页面绿 ✓，用户确认）|
| core | webview | userAgent/default | 默认 User-Agent 验证 | **T1** | 应用已启动，进入 Tests 页面 | 1. 滚动到 "WebView User-Agent" 测试分组 2. 点击 "userAgent (default)" 按钮 3. 观察新打开的窗口中 useragent-test.html 页面显示结果 | ① 新窗口成功打开并加载 `useragent-test.html` 页面 ② 页面显示蓝色 "ℹ System default UA (no custom UA set)" ③ `navigator.userAgent` 为系统默认值（如 `Mozilla/5.0 (Phone; OpenHarmony 5.0) AppleWebKit/537.36 ...`） | 未提供自定义 User-Agent 时，WebView 使用系统默认值 |
| core | webview | userAgent/多窗口隔离 | 多窗口 User-Agent 隔离验证 | **T1** | 应用已启动，进入 Tests 页面 | 1. 点击 "userAgent (multi-window)" 按钮 2. 观察两个新打开的窗口中 useragent-test.html 页面分别显示的结果 3. 可通过 `hdc shell "hilog \| grep UA-TEST"` 查看 Rust 侧日志 | ① 两个新窗口成功打开 ② 窗口 A 页面显示 "Multi-window UA detected" ③ 窗口 B 页面显示 "Multi-window UA detected" ④ ~~hilog 中两个窗口的 `navigator.userAgent` 值分别包含各自的自定义标识~~（**2026-11-05 勘误：判据改为页面渲染**，见备注——当前 harness 下 UA-TEST hilog 行产不出该证据） | 验证 OHOS 平台上多个 WebView 实例的 User-Agent 设置互不干扰。**2026-11-05 真机实测 PASS（用户确认双窗各自渲染正确）**；harness 勘误：①UA-TEST hilog 行有 eval 时序竞态——`create_window_with_custom_ua` 的 `eval_with_callback` 在非阻塞 `build()` 后立即执行（实测 +28ms），抢在 `setCustomUserAgent` 生效前，三组用例 UA-TEST 行恒为系统默认 UA（含 custom 窗口）——**产品无缺陷**（useragent-test.html 页面运行时自读 UA 含各自标识、渲染判绿），修法方向=eval 延后到页面加载完成后；② 断言②③字面"Multi-window UA detected"为旧文案，页面实际显示 `✓ PASS: Expected UA "App-A/1.0" detected` |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| WebView User-Agent | 1 | 2 | **3** |

---

## 九、RunEvent（生命周期事件）手动用例

> **背景**: 修复了 `ExitRequested`/`Exit` 在 `LoopDestroyed` 路径上的触发；修复了子窗口 `Destroyed` 事件缺失和 `WindowsStore` 清理问题。
>
> **日志监控命令**: `hdc shell hilog | grep tauritest`

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | runevent | ExitRequested/LoopDestroyed | 系统关闭应用 — ExitRequested + prevent_exit | **T0** | 应用已启动；可通过 DevEco Studio 或 `hdc shell hilog -x \| grep tauritest` 观察日志；未开启 Exit Confirm（`EXIT_CONFIRM_MODE` 默认 false；2026-09-28 起 TestRunner 提供开关按钮，开启时 ✕ 弹确认框不再直接关闭——本用例前置须开关为关） | 1. 关闭应用（任一路径：主窗口关闭按钮 / 托盘 Quit / 最近任务关闭） 2. 观察日志输出 | ① PC 系统关闭路径（标题栏 ✕ / 任务栏关闭）走窗口级关闭请求链（ArkTS `windowWillClose` 拦截 → `requestWindowClose` 段无 hilog，可检索链自 Rust 侧起）：日志依次出现 `[RunEvent] WindowEvent::CloseRequested, label=main` → `[RunEvent] ExitRequested, code=None` → `[wry] ExitRequested (main window close) should_prevent: false` → `[RunEvent] WindowEvent::Destroyed, label=main` → `[RunEvent] Exit`；demo 的 prevent_exit 日志**默认不出现**（ExitRequested handler 仅在 `PREVENT_IMPLICIT_EXIT` 开启且 code.is_none() 时才调 prevent_exit，默认关）② 应用正常退出（默认态关闭闸门未阻止）；`prevent_exit()` 无法阻止退出**仅对 LoopDestroyed 强杀路径**（系统已开始销毁，如最近任务 ClearSession 硬杀）成立——窗口级关闭请求路径上 prevent_exit 真实可取消系统关闭（开启态验证见下一条用例）③ 每条关闭路径 `ExitRequested` 恰好一次（未阻止时置 exit_state 去重，teardown/LoopDestroyed 不再重复派发）+ `Exit` 仍发 | 验证：探针在 teardown 前派发 ExitRequested，未阻止时置 exit_state 去重（后续 window-close / LoopDestroyed 路径只补发 `Exit`）；LoopDestroyed 兜底路径（探针未触达时）prevent_exit 仅通知清理、无法阻止退出（tauri-runtime-wry 在该路径丢弃 prevent 请求）。注：原预期中的 `LoopDestroyed received` 字面日志不存在于任何源码，已订正为实际字面量（examples/api lib.rs）；2026-08-31 修复 NativeAbility.onDestroy 将 onAbilityDestroy 同步前置（此前排在 async 队列尾部、系统 ~12ms ClearSession 强杀前跑不完，系统关闭路径零日志），关闭按钮路径修复前即正常。**2026-09 修订（#103 预关闭探针落地，PR#117）**：PC/2in1 系统关闭改走 `onPrepareToTerminateAsync` → tao `Event::PrepareToTerminate` → runtime-wry 探针臂在 teardown 前派发 ExitRequested，prevent_exit 首次真正可取消系统关闭（开启态见下一条用例）——旧判据①的 `prevent_exit() called` 行默认不再出现属预期新行为（字面量也已改为 `(implicit exit path)`，仅开启态出现），判据②"应用仍然退出"在开启态反转为应用存活；托盘 Quit（terminateSelf）与最近任务关闭（ClearSession 硬杀）是否触发探针为真机分辨点，未触发则保持旧 window-close/LoopDestroyed 链（判据③的去重保证对各路径通用）。**2026-08-31 复验 PASS（上库前终验；探针落地前历史形态，保留备查）**（MateBook Pro）：三路径全验——① 最近任务关闭（pid 12663，ClearSession 强杀）：`onWindowStageDestroy → CloseRequested/Destroyed(main) → ExitRequested, code=None → prevent_exit() called → Exit`（15:42:07.890-.895，Exit 早于 ClearSession kill 18ms，修复前此路径零日志）；② 托盘 Quit（pid 12217，15:40:22.681-.822）：`execute-predefined 'quit'` → 退出链全出 → `Kill Reason:app exit` 优雅退出；③ 主窗口关闭按钮（pid 3600，15:23:58）：退出链全出（修复前即正常）。应用均仍然退出（当时 prevent_exit 尚不可取消关闭）。2026-11-05 复验 PASS（HAD-W32 pid 62693）：默认态（关开关直关）臂五段探针链逐字全中（14:09:36.539-.714），ExitRequested 恰一次、Exit×3=teardown 多窗销毁补发预期噪音。**2026-12-15 修订（API 15 起 ✕ 由窗口关闭拦截器接管）**：系统 ✕ 先触发 ArkTS `windowWillClose`（SDK API ≥15）→ `requestWindowClose` 经 `close-requested` 询问 Rust 关闭处理器。窗口未注册处理器时该请求按拒绝处理，系统走 ClearSession 直接强杀——表现为 ✕ 后零 ExitRequested、Exit Confirm 弹窗不出现、进程直死；修复：tao 在窗口创建时注册窗口级延迟关闭处理器（收到请求即同步派发 `CloseRequested` 并返回“延迟销毁”），由运行时关闭闸门继续判定（默认放行 → `ExitRequested, code=None`；confirm 开启 → prevent_exit + 页面弹窗）。✕ 路径不再经过 `onPrepareToTerminateAsync`（其旧探针行 `asking Rust lifecycles`/`prevent=false` 已不存在，勿再作判据）；系统快捷键/任务栏关闭等绕过 `windowWillClose` 的路径仍经该探针委派到同一 `requestWindowClose`。2026-12-15 真机复验 PASS：`[RunEvent] WindowEvent::CloseRequested, label=main` → `[RunEvent] ExitRequested, code=None` → `[wry] ExitRequested (main window close) should_prevent: false` → `[RunEvent] WindowEvent::Destroyed, label=main` → `[RunEvent] Exit`，ExitRequested 恰一次、进程随即退出（ArkTS `windowWillClose`/`requestWindowClose` 段无 hilog） |
| core | runevent | ExitRequested/确认退出 | 应用层退出确认 — Exit Confirm 弹窗（#103 之上的应用 UX） | **T1** | PC/2in1（desktop 形态）**2026-09-28 起新构建**（Exit Confirm 按钮随 TestRunner 上线）；应用已启动；`hdc shell hilog -x \| grep tauritest` 可观察 | 1. Tests 页点 "Exit Confirm: OFF → 点击开启"（Content Protection 按钮旁） 2. 点窗口右上角 ✕ 3. 弹窗中点「取消」 4. 再点 ✕，这次点「确定」 5. 关闭开关后点 ✕ | ① ✕ 后弹出系统对话框「确认退出？」（plugin:dialog ask；按钮文案跟随系统语言——英文环境显示 yes/no，对应「取消/确定」，2026-10-08 HAD-W32 实测） ② 「取消」→ 窗口保留、应用存活；hilog `[RunEvent] ExitRequested: confirm mode — preventing + asking page`（每次 ✕ 一条） ③ 「确定」→ 应用真实退出：显式退出链 `[RunEvent] ExitRequested, code=Some(0)` → `Exit`（teardown 期多窗销毁会补发多条 `Exit`，属预期噪音；判据以 ExitRequested 语义正确为准） ④ 关闭开关后 ✕ 直接关闭（回到默认态链） | 实现：`EXIT_CONFIRM_MODE`（`set_exit_confirmation` 命令，TestRunner 按钮开关）→ ExitRequested(implicit) 分支 prevent + emit `confirm-exit-requested` → App.svelte 主窗监听 → `ask('确认退出？')` → 确定走 `plugin:process\|exit`（显式退出永不被拦，无需放行标志）。底层链路（2026-12-15 起，✕ 走窗口级链）：ArkTS `windowWillClose` → `requestWindowClose` → Rust 窗口级关闭处理器派发 `CloseRequested` → runtime-wry 关闭闸门派发 `ExitRequested(code=None)`，confirm 开启时 prevent_exit 取消销毁并提示页面弹窗；系统快捷键/任务栏关闭等绕过 `windowWillClose` 的路径仍经 UIAbility.onPrepareToTerminateAsync → tao `Event::PrepareToTerminate` 委派到同一闸门（issue Eulogizethesun/tauri#103，PR#117；`ohos.permission.PREPARE_APP_TERMINATE` 由 cli 模板 module.json5 声明、demo 经 gen/ 再生生效，仅该探针路径需要）。**本用例取代原 `test_set_prevent_exit` 控制台开关用例**（裸拦截层测试，2026-09-28 移除——按钮化后无需单独存在）。新命令四处登记：cmd.rs（命令定义）/ lib.rs invoke_handler / build.rs AppManifest（权限注入）/ capabilities/run-app.json（allow-set-exit-confirmation 授权）。**2026-10-08 复验 PASS（HAD-W32，四判据全过）+ 两个前置坑修复**：① 包内缺 `ohos.permission.PREPARE_APP_TERMINATE` 时系统**不调用**探针（`onPrepareToTerminateAsync` 零日志，✕ 直接关且 confirm 开关无效）——该权限在 cli 模板 module.json5（405dadbe1 起）但本地 gen/ 手工维护会漂移丢失，装机前须核对 `bm dump` 权限清单；② spawned 实例（id≠0）关闭也会触发探询，其放行会消耗 runtime-wry 进程级 `exit_state` 去重标志（#117 既有 bug）→ 主窗 prevent_exit 被静默短路——已修（openharmony-ability 15277ca：ArkTS 侧 gate spawned 实例直接放行，仅主实例 id=0 询问 Rust；实测 4 次 spawned 探针直通后主窗探针链完整）。2026-11-05 复验 PASS（四判据全过，pid 62693/36827）：③确定臂补跑——✕→confirm mode→弹框→1.5s 后确定→14:21:51.895 `ExitRequested, code=Some(0)`→`Exit`→teardown→进程真实退出。2026-12-15 真机复验 PASS（API 15 窗口级关闭链）：四判据全过——✕ 弹「退出应用/确认退出？」→「No」应用存活且 `confirm mode` 每次一条 →「Yes」`ExitRequested, code=Some(0)`→`Exit`+`Kill Reason:app exit` → 关开关后 ✕ 直接关（code=None 恰一次、无 confirm） |
| core | runevent | ExitRequested/防重复 | ✅ ExitRequested 防重复触发 | **T1** | 应用已启动，可通过 `hdc shell hilog -x \| grep tauritest` 观察日志；已创建多个子窗口 | 1. 逐个关闭子窗口（每个观察日志） 2. 关闭最后一个窗口（主窗口） 3. 统计 `ExitRequested` 出现次数 | ① 每个子窗口关闭时：`CloseRequested` → `Destroyed` ② 最后一个窗口关闭时：`ExitRequested` **仅一次** ③ 随后 LoopDestroyed 时**不再重复** ExitRequested，直接发送 `Exit` | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 14376）：3 个子窗口逐一关闭（borderless-test / transparent-borderless / decorated，15:44:43.269-15:44:45.997）各出 `CloseRequested → Destroyed`、均无 ExitRequested；主窗口关闭（15:44:51.857）出 `ExitRequested, code=None` 恰好一次 → `Exit`（12ms 后）无重复。验证 `ExitState(AtomicBool)` 防重复机制。2026-11-05 复验 PASS（pid 37010）：4 个 borderless-test 子窗逐关各出 `CloseRequested→Destroyed`（14:22:30-33.880，期间零 ExitRequested）；主窗最后关 14:22:35.484 `ExitRequested, code=None` 恰一次→`Exit`×3 无重复 |
| core | runevent | Opened/深度链接 | ✅ Opened 事件 — 深度链接触发 | **T1** | 应用已启动；可通过 `hdc shell hilog -x \| grep tauritest` 观察日志 | 1. 执行 `hdc shell aa start -a EntryAbility -b com.tauri.api -U myapp://test/path` 2. 观察日志输出和 UI 响应 | ① 日志出现 `[RunEvent] Opened, urls=[Url { scheme: "myapp", ..., host: Some(Domain("test")), path: "/path", ... }]`（Url 结构体 Debug 格式，scheme/host/path 与所传 URI 对应） | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 14376）：hilog `[RunEvent] Opened, urls=[Url { scheme: "myapp", host: Some(Domain("test")), path: "/path", ... }]` + `opened urls:` 同步输出（15:43:40.467）。验证：OHOS 平台 Opened 事件已启用，通过深度链接触发。注：原预期 `urls=["myapp://test/path"]` 为简化写法，实际为 Url 结构体 Debug 格式，已订正。2026-11-05 复验 PASS：14:13:26.034 `Opened`+`opened urls:` 双输出，Url Debug 字段全对应 |
| core | runevent | ExitRequested/app.exit | danger-mode exit — app.exit(0) 真实退出（#100） | **T0** | 真机 + hdc 可用；自动测试套件已随启动运行（+90s 触发设计即等套件跑完） | 1. 启动前写入一次性触发文件：`hdc shell "echo -n exit > /data/storage/el2/base/cache/danger-mode"` 2. 启动 app，确认 hilog 出现 `[danger-mode] 'exit' scheduled at +90s`（文件读取后即删除，正常启动不触发） 3. 等待约 90 秒 4. 观察应用与日志 | ① +90s hilog 依次出现 `[danger-mode] firing app.exit(0)` → `[RunEvent] ExitRequested, code=Some(0)`（显式退出，demo 不调 prevent_exit）→ `[RunEvent] Exit` ② 进程真实退出（09-10 真机实测 ~37ms 后 AMS 确认 application is dead；修复前 app.exit 在 OHOS 是 no-op，进程存活）③ faultlogger 零新增（无 cppcrash/appfreeze） | issue Eulogizethesun/tauri#100：runtime-wry `Message::RequestExit` 删除 not(ohos) 门控，`app.exit()` 在 OHOS 设置 ControlFlow::Exit 走完事件循环后退出；前置 AppControlBridgePlugin 已注册（缺失时桥调用报 not installed）。danger-mode 钩子对自动套件过于破坏性（app 会被杀），故经 cache 一次性文件在套件跑完后触发；长流程测试前清残留：`hdc shell "rm /data/storage/el2/base/cache/danger-mode"`。**hdc 写触发文件须用物理路径**（手册内 `/data/storage/el2/base/cache/` 是 app 沙箱内部视角，hdc shell 下不可达）：`hdc shell "echo -n exit > /data/app/el2/100/base/com.tauri.api/cache/danger-mode"`（写后 `od -c` 验内容、启动 8s 内确认 `[danger-mode] scheduled` 日志，失败即中止）——2026-10-08 HAD-W32 实测踩坑。2026-11-05 复验 PASS（pid 34615）：+90s 14:15:22.510 firing→`ExitRequested, code=Some(0)`→`Exit`，进程亡+`Kill Reason:app exit` 优雅+faultlogger 零新增 |
| core | runevent | request_restart | danger-mode restart — request_restart 杀进程重启拉起（#101） | **T0** | 同上；建议与上例分两轮启动各写各的触发文件（文件一次性消费） | 1. 启动前写入：`hdc shell "echo -n restart > /data/storage/el2/base/cache/danger-mode"` 2. 启动 app，确认 hilog 出现 `[danger-mode] 'restart' scheduled at +90s` 3. **保持应用前台**，等待约 90 秒 4. 观察旧进程退出与新实例拉起 | ① +90s hilog 出现 `[danger-mode] firing app.request_restart()` → restartApp 桥接（系统侧 ABMS14445 RestartApp → KillApplicationSelf）→ 旧进程被杀、新进程完整拉起（09-10 真机实测 ~1.2s 新进程 onCreate、启动链重新走一遍；修复前 exit(0) 兜底死透不拉起）② 桥失败兜底路径：hilog 出现 `[tauri] OHOS restartApp failed: ... — falling back to process exit`（回落 exit(0)） | issue Eulogizethesun/tauri#101：`process::restart` OHOS 臂经 app-control MainThreadSync 桥调官方 `ApplicationContext.restartApp`（API 12+，杀掉应用全部进程并重新拉起当前 UIAbility）；裸 `exit(0)` 在 OHOS 不会重启（真机证伪，仅作桥失败兜底）。真机注意：应用不在前台时 restartApp 报 16000053、3 秒内重复调用报 16000064——验证时保持前台。2026-11-05 复验 PASS（pid 35205→36827，全程前台）：firing→AMS RestartApp→KillApplicationSelf→旧进程被杀（~1s）→新实例 1.2s 完整拉起（启动链重走）；旧进程自身先出 `ExitRequested, code=Some(2147483647)`→`Exit`；兜底臂（restartApp failed→fallback）未触发=主路径成功 |
| core | runevent | close-drain/子窗✕ | ✅ In-flight Close Drain — 子窗 ✕ 关闭排水 | **T1** | 应用已启动（2in1 desktop 形态）；`hdc shell hilog -x \| grep "\[wry\]"` 可观察 | 1. Window 页点 "Create Decorated Window"（decorated 子窗带标题栏 ✕） 2. 点击该子窗标题栏 ✕ 3. 观察 hilog 与窗口页列表 4. 再建一个同型子窗，对其 ✕ 快速连点两次 | ① 该子窗 app 侧 `CloseRequested` 恰一次（veto 机会只给一次） ② 恰一条 `dispatching destroy_window ohos_id=<n>` + `Destroyed` 恰一次，窗口页列表移除该窗 ③ 快速连点不产生第二条 CloseRequested/Destroyed（in-flight 排水去重） | ut_pending_close_drain_confirms_removal 占位回流（zombie-close.ts:384，P0-3 孤儿消解，2026-11-10 追加）：2026-11-04 变更验证时曾以 uinput 实机驱动此流程；套件内 loopback 臂只盖 drain 执行器侧，本行补 ArkTS ✕ 入口人验臂。S3-021 ExitRequested 防重复=主窗进程级同族，本行=子窗排水级。2026-11-10 第 5 轮真机判读 PASS：两窗各恰一条 CloseRequested + 一条 dispatching destroy_window + 一条 Destroyed；第二窗快速连点未产生第二条链（去重实证） |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| RunEvent（生命周期事件） | 3 | 4 | **7** |

---

## 十、Transparent（透明窗口）手动用例

> **背景**: OHOS 平台 Web 引擎渲染表面不支持透明穿透，主窗口设置 `transparent: true` 后 Web 内容区仍不透明（详见 `doc/ohos-main-window-transparent-analysis.md`）。仅 Float 子窗口（`transparent: true` + `decorations: false`）可实现完整穿透效果。
>
> **测试入口**: `examples/api` 应用 → TransparencyTest 页面

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | transparent | float-window/透明+无边框 | 创建透明无边框 Float 子窗口 | **T0** | 应用已启动，进入 TransparencyTest 页面 | 1. 点击 "创建透明无边框窗口" 按钮 2. 观察新弹出的子窗口外观 3. 验证窗口是否可穿透看到桌面内容 4. 点击窗口内关闭链接关闭子窗口 | ① 新窗口弹出，无标题栏（`decorations: false`） ② 窗口背景透明，可穿透看到桌面内容（`transparent: true`） ③ 窗口内显示半透明黑色卡片，标题 "✨ Transparent + Borderless"，文字 `decorations: false + transparent: true` ④ 窗口底部状态栏显示 `isDecorated: false` ⑤ 点击关闭链接后窗口正常关闭 | SubWindow 应用子窗口（`ohos_window_kind(OHOSWindowKind::SubWindow)`，经 `createSubWindow`）；builder 链 `transparent(true)` + `decorations(false)`（`create_transparent_borderless_window`，cmd.rs）；label（前端 windowId 参数）= `transparency_test_<timestamp>`（`'transparency_test_' + Date.now()`） |
| core | transparent | float-window/仅透明有边框 | 创建透明有边框 Float 子窗口 | **T1** | 应用已启动，进入 TransparencyTest 页面 | 1. 点击 "创建透明有边框窗口" 按钮 2. 观察新弹出的子窗口外观 3. 确认窗口有标题栏、背景透明效果可见 4. 点击窗口内关闭链接关闭子窗口 | ① 子窗口有标题栏（`decorations: true` 默认） ② 窗口内容区背景透明，可穿透看到桌面 ③ 窗口内显示 "🪟 Transparent Window" 卡片，底部状态栏显示 `isDecorated: true` ④ 点击关闭链接后窗口正常关闭 | 验证 `transparent: true` 单独使用（不加 `decorations: false`）时 OHOS 表现；标题栏由系统渲染不受 transparent 影响 |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Transparent（透明窗口） | 1 | 1 | **2** |

---

## 十一、on_new_window（新窗口拦截）手动用例

> **背景**: OHOS 平台通过 ArkWeb `onWindowNew` 事件拦截 `window.open()` / `target="_blank"` 等新窗口请求，Rust 侧 `on_new_window` handler 可返回 Allow（弹出 dialog）或 Deny（阻止）。
>
> **测试入口**: `examples/api` 应用 → Tests 页面 → Manual Tests 区域

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | on_new_window | Allow/弹窗关闭 | Allow dialog 关闭按钮验证 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "on_new_window: Allow dialog has close button (manual)" 2. 观察弹窗外观 3. 点击标题栏 ✕ 按钮 | ① 弹出非模态对话框，标题栏显示目标 URL ② 标题栏右上角有 ✕ 关闭按钮 ③ 点击 ✕ 对话框关闭（hilog `NewWindowDialog: Close button clicked`）④ 对话框内嵌 `Web` 组件**直接加载目标 URL**（`src: params.url`，非空白页） | `openNewWindowDialog` → `openCustomDialog`；Allow 分支先 `setWebController(null)` 取消 ArkWeb 自有弹窗（避免无宿主 controller 阻塞 UI 线程），再由独立 dialog 的 `Web` 加载 targetUrl。注：对话框内嵌 `Web` 占满 90%×80% 区域并消费点击，点外部区域不触发 autoCancel 关闭——须用标题栏 ✕ 关闭 |
| core | on_new_window | Deny/无弹窗 | Deny 模式阻止弹窗验证 | **T1** | 应用已启动，进入 Tests 页面 | 1. 点击 "on_new_window: Deny prevents dialog (manual)" 2. 观察屏幕 | ① 不弹出任何对话框 ② 页面保持不变，无导航跳转 ③ hilog 可见 `DENY` 日志 | `setWebController(null)` 阻止新窗口 |
| core | on_new_window | Create/真窗口 | Create real OS window 验证 | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Create (real OS window)" 2. 观察 3. 用 SubWindowPage 标题栏 ✕ 关闭子窗口  | ① 弹出独立 OS 子窗口（非页内对话框，SubWindow 类型，挂载 SubWindowPage 自绘标题栏）② 窗口加载目标 URL ③ 关闭子窗口不影响主应用 ④ hilog 可见 `on_new_window: CREATE real OS window` + `response: Create`  ⑥ 关闭时 destroy-window bridge 返回成功（`receiver.await returned`），**无** `destroy_window failed: Unknown OS sub-window` 噪音日志（#2 幂等修复）⑦ 可重复点击创建多个独立子窗口 | `NewWindowResponse::Create` → `WebviewWindowBuilder::build()` → `createOSWindow` → Float 子窗口；OHOS 子窗口无系统装饰，`decorations` 控制的是 SubWindowPage 内自绘 ✕/最小化/最大化按钮渲染；每次点击创建新窗口（非"不弹对话框"） |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| on_new_window（新窗口拦截） | 2 | 1 | **3** |

---

## 十二、Notification（通知）手动用例

> **测试入口**: `examples/api` 应用 → Tests 页面 → **Notification Manual Tests** 区域
>
> **自动测试已覆盖**: `isPermissionGranted`、`createChannel+channels`、`removeChannel`、`cancel+cancelAll`、`pending+active`、`sendNotification`、`sendWithChannel` 共 7 个自动测试已在 `plugins.ts` 中，每次构建自动运行。
>
> **以下 3 个用例需要人眼确认通知中心的视觉显示**，已集成为 Tests 页面的按钮：

| 一级场景 | 二级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | notification | Send Notification — 通知中心视觉确认 | **T0** | 应用已启动，通知权限已授予 | 1. 进入 Tests 页面，滚动到 "Notification Manual Tests" 区域 2. 点击 **"Send Notification"** 按钮 3. 点击屏幕右上角系统通知图标，打开通知中心 | ① 结果区域显示 `sendNotification() 调用成功` ② 系统通知中心（屏幕右下角系统托盘🔔图标）出现通知，标题 "Tauri 手动测试"，内容 "如果你在通知中心看到这条消息，测试通过！" ③ 点击通知后通知消失 | 自动测试只验证 API 不报错，通知是否真正显示必须人眼确认 |
| plugin | notification | Send With Channel — 渠道通知视觉确认 | **T1** | 应用已启动，通知权限已授予 | 1. 点击 **"Send With Channel"** 按钮 2. 打开系统通知中心 | ① 结果区域显示 `createChannel() + sendNotification(channelId) 调用成功` ② 屏幕右下角出现通知，标题 "渠道通知测试"| 按钮自动创建渠道 `manual-test-ch` 并通过该渠道发送 |
| plugin | notification | Request Permission — 系统弹窗确认 | **T1** | **需卸载重装应用**（权限弹窗仅首次弹出） | 1. 卸载应用：`hdc shell bm uninstall -n com.tauri.api`（首次执行不用） 2. 重新构建安装 3. 点击 **"Request Permission"** 按钮 | ① 系统弹出通知权限授权对话框 ② 点击"允许"后结果区域显示 `requestPermission() → "granted"` ③ 再次点击不再弹窗 | 此测试需要干净环境，日常回归可跳过 |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Notification manual（手动测试） | 1 | 2 | **3** |

---

## 十三、Single-Instance（单实例）手动用例

> **前置条件**: example app 已集成 `tauri-plugin-single-instance`，callback 中通过 `log::info!("[single-instance] callback fired! args={:?}, cwd={:?}", args, cwd)` 输出日志。
>
> **验证方法**: 在宿主机执行 `hdc shell` 命令触发二次启动，通过 `hilog` 观察 callback 是否触发。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | single-instance | 首次启动 | ✅ App Normal Launch — 首次启动不触发 callback | **T0** | 设备已连接；app 未运行 | 1. `hdc shell hilog -r`（清空日志） 2. 启动 app（点击图标或 `hdc shell aa start -a EntryAbility -b com.tauri.api`） 3. `hdc shell "hilog -x \| grep single-instance"` | hilog 中**无** `[single-instance] callback fired` 日志输出；app 正常启动显示主界面 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 12217）：清日志后 `aa start` 启动，grep single-instance 零命中；tauritest 启动链日志正常（OHOS log initialized → deep-link init → global-shortcut setup）。首次启动走 `onCreate` 路径，不触发 `onNewWant`。2026-11-05 复验 PASS（pid 62693，force-stop 后冷启动）：grep 零命中 + 完整初始化链（OHOS log initialized 12:06:35.331 → `init_deep_link` → global-shortcut ready → 7 插件注册 → create_tray done → 窗口 id 0 + AvoidAreaChange×4） |
| core | single-instance | 二次启动 | ✅ Second Launch Callback — 再次启动触发 callback | **T0** | app 已在运行 | 1. `hdc shell hilog -r`（清空日志） 2. `hdc shell "aa start -a EntryAbility -b com.tauri.api -U 'tauri://test'"` 3. `hdc shell "hilog -x \| grep single-instance"` | ① hilog 输出 `[single-instance] callback fired! args=["tauri://test", "{...}"], cwd=""` ② app 回到前台 ③ 不会创建新的 app 实例 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 12217）：hilog `[single-instance] callback fired! args=["tauri://test", "{...系统注入 parameters...}"], cwd=""`（15:38:25.075）；pid 保持 12217 无新实例。OHOS 默认 `launchType: singleton`，OS 层面阻止新实例。2026-11-05 复验 PASS（pid 24241 前后不变）：12:05:55.622 `callback fired! args=["tauri://test", "{...}"], cwd=""` + onNewWant 送达（13ms） |
| core | single-instance | 参数传递 | ✅ Want Parameters — 二次启动携带 URI | **T0** | app 已在运行 | 1. `hdc shell hilog -r` 2. `hdc shell "aa start -a EntryAbility -b com.tauri.api -U 'myapp://action?key=value'"` 3. `hdc shell "hilog -x \| grep single-instance"` | ① args 第一个元素为 `"myapp://action?key=value"`（want.uri） ② args 第二个元素为 JSON 字符串，包含系统注入的 want.parameters（具体字段因 API 版本和设备而异，验证重点为非空 JSON 字符串） ③ cwd 为空字符串 `""` | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 12217）：args[0]=`"myapp://action?key=value"`（完整含查询串）、args[1] 为非空 JSON（callerNativeName=_hdcd/callerPid/callerToken 等系统注入字段）、cwd=`""`（15:38:34.848）；pid 不变。`aa start -U` 仅设置 want.uri，want.parameters 由系统自动注入。2026-11-05 复验 PASS：12:06:05.680 args[0] 完整含 `?key=value` 查询串、args[1] 非空 JSON（callerNativeName=_hdcd 等）、cwd=`""`、pid 不变 |
| core | single-instance | 无 URI 启动 | ✅ Second Launch Without URI — 无 URI 二次启动 | **T1** | app 已在运行 | 1. `hdc shell hilog -r` 2. `hdc shell "aa start -a EntryAbility -b com.tauri.api"` 3. `hdc shell "hilog -x \| grep NativeAbility"` 4. `hdc shell "hilog -x \| grep single-instance"` | ① `hilog \| grep NativeAbility` 有 `onNewWant - uri: , parametersJson.length: <N>` 日志（URI 为空，length > 0） ② `hilog \| grep single-instance` 有 `[single-instance] callback fired!` 日志，args 仅包含系统注入的 want.parameters JSON（空 URI 被过滤） | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 12217）：`onNewWant - uri: , parametersJson.length: 397`（URI 空、length>0）+ `[single-instance] callback fired! args=["{...仅系统参数 JSON...}"], cwd=""`（15:38:50.677，空 URI 已过滤）。与 macOS/Windows 行为对齐：第二次启动无论有无参数，callback 均触发。2026-11-05 复验 PASS：12:06:16.253 `callback fired! args=["{仅系统参数 JSON}"]`（空 URI 过滤后 args 单元素）+ 12:06:16.252 `onNewWant - uri: , parametersJson.length: 397` |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Single-Instance（单实例） | 3 | 1 | **4** |

---

## 十四、Predefined Multi-Window（预定义操作多窗口支持）手动用例

> **背景**: 修复 predefined menu 操作在多窗口场景下的目标窗口解析：hide/close/minimize 语义修正、showAll/bringAllToFront 恢复应用、剪贴板/编辑操作使用目标窗口 webview controller、onTouch 迁移到页面根容器。
>
> **测试入口**: `examples/api` 应用，需创建 Full Test Tray 后操作。涉及左键点击托盘图标的用例需先清空 QuickOperation abilityName。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | predefined-multi-window | clipboard/copy | ✅ Tray Copy 子窗口 — 复制子窗口选中文本 | **T0** | 应用已启动；已创建子窗口（如 Hello World）；子窗口有可选择的文本 | 1. 在子窗口中选中一段文本 2. 右键点击状态栏托盘图标打开菜单 3. 点击 Copy 4. 在主窗口或其他位置粘贴验证 | ① 复制目标为子窗口选中文本（OHOS 剪贴板读限制下以 hilog 判据验证） ② 不是主窗口的文本 ③ hilog 无 `Clipboard copy failed` 错误 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 41390）：hilog `Using lastUserInteractedWindow: id=1` → `execute-predefined 'copy' resolvedWindowId=1` → `getTargetController windowId=1 wmHit=true fallbackToExecutor=false`（使用子窗口 controller）→ `copy textLen=16` 成功，无 Clipboard copy failed。验证：剪贴板操作使用目标窗口的 webview controller |
| core | predefined-multi-window | clipboard/cut | ✅ Tray Cut 子窗口 — 剪切子窗口选中文本 | **T1** | 应用已启动；已创建子窗口；子窗口有可编辑的文本输入框 | 1. 在子窗口的输入框中选中一段文本 2. 右键点击托盘图标打开菜单 3. 点击 Cut 4. 观察子窗口输入框 5. 在其他位置粘贴验证 | ① 子窗口输入框中选中的文本被删除 ② 剪切到的文本为子窗口选中文本（OHOS 剪贴板读限制下以 hilog 判据验证） | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 41390）：hilog `execute-predefined 'cut' resolvedWindowId=1` → `getTargetController windowId=1 wmHit=true` → `T5cut rawLen=18`（选中文本获取成功）；用户目视确认子窗口输入框选中文本被删除。验证 Cut 操作在目标窗口 webview 上执行 JS |
| core | predefined-multi-window | clipboard/selectAll | ✅ Tray SelectAll 子窗口 — 全选子窗口内容 | **T1** | 应用已启动；已创建子窗口；子窗口有文本内容 | 1. 确保子窗口有焦点 2. 右键点击托盘图标打开菜单 3. 点击 SelectAll 4. 观察子窗口文本选中状态 | ① 子窗口中所有文本被选中 ② 主窗口的文本未被选中 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 41390）：hilog `execute-predefined 'selectAll' resolvedWindowId=1` → `T5selAll invoked`；用户目视确认子窗口文本全选且主窗口文本未受影响。验证 SelectAll 操作在目标窗口 webview 上执行 |
| core | predefined-multi-window | clipboard/copy | ✅ Tray Copy 主窗口 — 复制主窗口选中文本 | **T1** | 应用已启动；主窗口有可选择的文本 | 1. 点击主窗口使其成为焦点 2. 在主窗口中选中一段文本 3. 右键点击托盘图标打开菜单 4. 点击 Copy 5. 在其他位置粘贴验证 | ① 复制目标为主窗口选中文本（OHOS 剪贴板读限制下以 hilog 判据验证） | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 41390）：hilog `execute-predefined 'copy' resolvedWindowId=0` → `getTargetController windowId=0 wmHit=false fallbackToExecutor=true` → `copy textLen=24` 成功——主窗口走 executor controller fallback 路径。验证 fallback 到主窗口 controller 仍然正常工作 |
| core | predefined-multi-window | hide-restore | ✅ Menu Hide → 托盘左键恢复 | **T0** | 应用已启动；已创建 Full Test Tray；QuickOperation 的 abilityName 已清空（点击 "Disable QuickOp" 或将 abilityName 置空），确保左键点击托盘图标触发 icon click 事件 | 1. 右键点击托盘图标打开菜单 2. 点击 Hide 3. 确认应用隐藏到后台 4. 左键点击状态栏托盘图标 | ① 步骤 3 应用隐藏，所有窗口不可见 ② 步骤 4 应用恢复到前台，窗口重新可见 ③ hilog 输出 `startAbility succeeded` | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 41390）：hilog `execute-predefined 'hide' resolvedWindowId=0`（14:40:37.669，应用隐藏）→ 左键 `iconClickHandler fired` → `forwarding clickType=leftClick` → `startAbility succeeded`（14:40:40.321，恢复前台）；用户目视确认隐藏与恢复。验证：hide → hideAbility() + 托盘 startAbility() 恢复；QuickOperation abilityName 必须清空，否则左键点击打开 QuickOp 面板而非触发恢复 |
| core | predefined-multi-window | hide-restore | ✅ Menu Close 主窗口 → 托盘左键恢复 | **T0** | 应用已启动；已创建 Full Test Tray；QuickOperation 的 abilityName 已清空 | 1. 点击主窗口使其成为焦点 2. 右键点击托盘图标打开菜单 3. 点击 CloseWindow 4. 确认应用隐藏到后台 5. 左键点击状态栏托盘图标 | ① 步骤 4 应用隐藏（主窗口 close 等价于 hideAbility），所有窗口不可见 ② 步骤 5 应用恢复到前台 ③ hilog 无 crash 或 freeze | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 41390）：hilog `execute-predefined 'close' resolvedWindowId=0`（14:40:47.330，应用隐藏）→ 左键 `iconClickHandler fired` → `startAbility succeeded`（14:40:50.702，恢复前台）；进程存活、无 crash/freeze 日志；用户目视确认隐藏与恢复。验证：closeWindow(id=0) → hideAbility()；主窗口不可 destroyWindow（WindowStage 会失效） |
| core | predefined-multi-window | window-lifecycle | ✅ Menu Minimize — 最小化到最近任务 | **T1** | 应用已启动 | 1. 右键点击托盘图标打开菜单 2. 点击 Minimize | ① 窗口最小化到最近任务列表 ② 从最近任务列表点击可恢复应用 ③ 行为与修改前一致（未回归） | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 41390）：hilog `execute-predefined 'minimize'` → `minimizeWithRestoreGuard: waiting for WINDOW_ACTIVE (50ms fallback)` → `minimizeWithRestoreGuard: minimizing (settled)` + 系统 `WMSPc: OnMinimize Window [704] minimize end, ret=0`；用户目视确认最小化与恢复。验证：minimize 行为不变 |
| core | predefined-multi-window | window-lifecycle | ✅ Menu Quit — 应用退出 | **T1** | 应用已启动 | 1. 右键点击托盘图标打开菜单 2. 点击 Quit | ① 应用完全退出 ② 不在最近任务列表中 ③ 行为与修改前一致（未回归） | **2026-08-31 复验 PASS（上库前终验，含修复）**（MateBook Pro）：修复前（pid 61367）quit 走 Rust `std::process::exit(0)`，appspawn 拦截直接 exit 调用转 SIGABRT（faultlog `LastFatalMessage: Unexpected call: exit(0)`），每次 Quit 在 faultlogger 留一条 cppcrash 记录；已修（tray-icon event.rs 删 exit(0) 特判，quit 并入 execute-predefined bridge 分发臂）→ ArkTS `execute-predefined 'quit'` → PredefinedActionExecutor case 'quit' → `context.terminateSelf()` 优雅终止。修复后复验（pid 12217，15:40:22）：`menuClickHandler forwarding menuCode=17` → `execute-predefined 'quit'` → `[RunEvent] ExitRequested, code=None → Exit` 退出链全出 → `Kill Reason:app exit`（优雅退出），faultlogger **零新增** cppcrash；应用退出且不在最近任务（用户目视确认） |
| core | predefined-multi-window | icon-click | ✅ 前台点击托盘图标 — 无副作用 | **T1** | 应用已启动且在前台；已创建 Full Test Tray；QuickOperation 的 abilityName 已清空 | 1. 确保应用在前台显示 2. 左键点击状态栏托盘图标 | ① 应用保持在前台，无闪烁或抖动 ② Tray 页面消息输出 `tray event: {"type":"click",...,"button":"Left","buttonState":"Up"}`（TrayIconEvent 已转发到前端） ③ hilog 无错误日志 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 61367）：hilog `statusBarIconClick` → `iconClickHandler fired` → `iconClickHandler forwarding clickType=leftClick` → `forwarded clickType=leftClick ok`（15:19:48.979-982，主线程 tid=pid）；用户目视确认应用无闪烁、Tray 页面输出 tray event 消息。验证：startAbility() 幂等安全 + iconClickHandler → bridge icon-click → Rust TrayIconEvent 事件链完整 |
| core | predefined-multi-window | restore | ✅ Tray ShowAll — 隐藏后恢复应用 | **T0** | 应用已启动；已创建 Full Test Tray（含 ShowAll 菜单项） | 1. 右键点击托盘图标打开菜单 2. 点击 Hide 3. 确认应用隐藏 4. 右键点击托盘图标打开菜单 5. 点击 ShowAll | ① 步骤 3 应用隐藏到后台 ② 步骤 5 应用恢复到前台 ③ 所有窗口可见 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 61367）：hilog `execute-predefined 'hide'`（15:12:33.288，应用隐藏）→ `execute-predefined 'showAll'`（15:12:37.824，恢复前台）；用户目视确认。验证：showAll → showAbility() + 遍历窗口 showWindow()；修复记录：tray-icon event.rs 曾缺 showAll/bringAllToFront 分发臂（log `unsupported predefined action`），已补 |
| core | predefined-multi-window | restore | ✅ Tray BringAllToFront — 隐藏后恢复应用 | **T0** | 应用已启动；已创建 Full Test Tray（含 BringAllToFront 菜单项） | 1. 右键点击托盘图标打开菜单 2. 点击 Hide 3. 确认应用隐藏 4. 右键点击托盘图标打开菜单 5. 点击 BringAllToFront | ① 步骤 3 应用隐藏到后台 ② 步骤 5 应用恢复到前台 ③ 所有窗口可见 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 61367）：hilog `execute-predefined 'hide'`（15:14:48.564）→ `execute-predefined 'bringAllToFront'`（15:14:52.346，恢复前台）；用户目视确认。验证：bringAllToFront 在 OHOS 上等价于 showAll（无跨应用置顶权限） |
| core | predefined-multi-window | restore | ✅ BringAllToFront 子窗口恢复 | **T1** | 应用已启动；已创建子窗口；子窗口处于最小化状态 | 1. 确保主窗口可见 2. 右键点击托盘图标打开菜单 3. 点击 BringAllToFront | ① 主窗口保持可见 ② 被最小化的子窗口恢复显示 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 61367）：hilog `execute-predefined 'bringAllToFront'` ×2（15:13:17.524 / 15:13:44.856）→ 子窗口恢复显示（用户目视确认）；此前缺陷：修复前该点击仅打出 `[TrayIcon] unsupported predefined action: showAll`（tray-icon/src/platform_impl/ohos/event.rs execute_predefined_action match 缺臂），ArkTS 收不到请求、子窗口不恢复，SCB 主窗口自动 Show reason:4 副作用曾遮蔽主窗口场景；已修（match 臂补 showAll/bringAllToFront）并重建验证。验证：遍历 WindowManager 所有窗口调用 showWindow() 可恢复最小化子窗口 |
| core | predefined-multi-window | restore | ✅ 前台点击 ShowAll — 无副作用 | **T1** | 应用已启动且在前台；已创建 Full Test Tray（含 ShowAll 菜单项） | 1. 确保应用在前台，所有窗口可见 2. 右键点击托盘图标打开菜单 3. 点击 ShowAll | ① 应用保持在前台，无闪烁或异常 ② 所有窗口保持可见 ③ hilog 无错误 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 61367）：hilog `execute-predefined 'showAll'`（15:15:17.199）正常分发、无 error/unsupported 日志；用户目视确认无闪烁错位。验证：showAbility() 幂等安全，showWindow() 对已可见窗口不产生副作用 |
| core | predefined-multi-window | clipboard/copy | ✅ MenuBar Copy 主窗口 — 通过 MenuBar 触发 Copy | **T0** | 应用已启动；主窗口有可选择的文本 | 1. 点击主窗口 MenuBar 打开菜单 2. 点击 Edit → Copy 3. 在其他位置粘贴验证 | ① 复制目标为主窗口选中文本（OHOS 剪贴板读限制下以 hilog 判据验证） ② 操作目标为主窗口 webview | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 41390）：hilog `MenuBar: menuItem onClick id=13 windowId=0 handler=found` → `Menu: handleItemClick ENTER id=13 type=predefined predefinedType=copy` → `[TrayCopyDiag] T1 execute type=copy targetWindowIdParam=0 resolvedWindowId=0`（targetWindowId 有值，直接操作菜单所属窗口）→ `copy textLen=94` 成功。验证：Window Menu Bar 路径 targetWindowId 有值，直接操作菜单所属窗口 |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Predefined Multi-Window（预定义操作多窗口支持） | 6 | 8 | **14** |

---

## 十五、Sentry（错误追踪）手动用例

> **测试应用**: `examples/api`（主测试应用）
>
> **前提**: sentry 插件已注册（`tauri_plugin_sentry::init`），DSN 已配置；设备已联网
>
> **测试入口**: TestRunner.svelte → "Sentry (错误追踪) Manual Tests" 区域
>
> **验证方式**: 优先通过自动测试报告 + 设备日志判断，Sentry 仪表盘为可选增强验证

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | sentry | JS Error 捕获 | ✅ JS Error Capture — WebView JS 异常捕获 | **T0** | 应用已启动；点击 "JS Error Capture" 按钮 | 1. 打开 DevEco Studio 检查日志 2. 点击 "JS Error Capture" 按钮 | ① 日志 输出 `[Sentry Test] Caught error: Error: OHOS test error from examples/api` ② `[ManualTest] Completed: sentryJsError` 确认测试完成 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 41059）：hilog ARKWEB-CONSOLE `[Sentry Test] Caught error: Error: OHOS test error from examples/api` + `[ManualTest] Completed: sentryJsError in 1 ms`；且 app 启动时 Sentry JS SDK 全套 Integration 注入日志可见（LinkedErrors/Dedupe/HttpContext/InboundFilters/Breadcrumbs/GlobalHandlers 等，Global Handler attached: onerror/onunhandledrejection），证明 js_init_script 注入成功。若 js_init_script 未注入，JS error 仍会被 WebView console.error 记录；注入验证：在 WebView 中执行 `typeof Sentry !== 'undefined'` |
| core | sentry | Rust Panic 捕获 | ✅ Rust Panic Capture — Rust panic 导致 app 崩溃 | **T1** | 应用已启动；点击 "Rust Panic (may crash)" 按钮 | 1.1. 打开 DevEco Studio 检查日志 2. 点击 "Rust Panic (may crash)" 按钮 3. 等待 2 秒，app 崩溃退出 4. 查看crash日志 | ① app 崩溃退出（预期行为，SIGABRT） ② cppcrash 日志 `Reason` 行包含 `Signal:SIGABRT(SI_TKILL)` ③ 栈回溯中 `libapi_lib.so` 出现在顶层帧（Rust panic → abort） ④ 崩溃时间与按钮点击时间吻合 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, release 包，两次复现）：第一次 pid 52915 点击 14:18:55.312（`Starting: sentryRustPanic`，内含 2s 延迟）→ 崩溃 14:18:57.375；第二次 pid 41059（release 包重启后复测）崩溃 14:32:49.853。两份 cppcrash 均 `Reason:Signal:SIGABRT(SI_TKILL)` + 故障线程 #02 起连续多帧 `libapi_lib.so`；设备 panic.log 均记录 `PANIC: panicked at examples\api\src-tauri\src\cmd.rs:1359:3: sentry test panic from examples/api`（OHOS 链式 panic hook：先写 panic.log 再调 sentry hook）。**模式定性（2026-08-31 修订）**：`sentry_test_panic` 与 sentry init/panic hook 均无 debug 门控，release 同样触发崩溃与本地捕获；远端上报需编译期 `SENTRY_DSN` 非空（当前为空 → 仅本地捕获）。TestRunner.svelte 中"only compiled in debug builds"注释为过时描述。panic 导致进程退出需重启应用；breadcrumb/envelope/rust_breadcrumb 的 IPC 通路由自动测试 #74-#76 覆盖 |
| core | sentry | Rust Panic 捕获（release） | Rust Panic Capture — release 形态 dormant 契约 | **T1** | 应用已启动；**release 构建**的 HAP（debug 构建形态见上行） | 1. 点击 "Rust Panic (may crash)" 按钮 2. 观察 manualResult 与进程状态 | ① release 构建：invoke `sentry_test_panic` 报 command not found（命令被 `#[cfg(debug_assertions)]` 门控，cmd.rs 的 sentry_test_panic 命令）→ **dormant 契约 PASS** ② app 不崩溃 ③ TestRunner 按钮注释与本行为同步（2026-11-10 修正） | SOW §六 S6-155「测试Sentry崩溃」C2 批新增（2026-11-10）。**修订上行 2026-08-31 定性**：上行备注「均无 debug 门控」与 TestRunner 旧注释为过时描述——现行源码 `sentry_test_panic` 已挂 `#[cfg(debug_assertions)]` 门（sentry_test_panic 命令，门在命令定义处）：debug 构建=真实崩溃+本地捕获（上行判据）；release 构建=命令不存在→invoke 拒绝（本行判据）。既有行零改动，修订以本行备注承载 |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Sentry（错误追踪） | 1 | 2 | **3** |

---

## 十六、Unstable Feature（窗口与 Webview 解耦）手动用例

> **背景**: 补齐 wry OHOS `set_bounds`/`set_visible`/`bounds` 实现 + ProxyJsHelper pending path 修复；添加 Reparent OHOS 安全返回防死锁；移除 `add_child` 的 OHOS 排除。
>
> **测试入口**: TestRunner.svelte → "Unstable Feature (窗口与 Webview 解耦) Manual Tests" 区域

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | unstable | phase2/reparent | ✅ webview.reparent returns error — 防死锁验证 | **T0** | 应用已启动，进入 TestRunner 页面 | 1. 找到 `reparent returns error (no deadlock)` 2. 点击运行 3. 观察测试是否在 5 秒内完成 | ① 测试状态 PASS ② 查看日志 `webview.reparent(window)` 返回 Error ③ 不卡住（无 timeout） | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 52915）：hilog `Webview reparent is not supported on OHOS (BuilderNode is bound to UIContext)` → 控制台 `reparent() returned error (expected): runtime error: failed to send message to the webview`，40ms 完成无卡死。验证：`#[cfg(target_env = "ohos")]` Reparent handler 调用 `tx.send(Err(...))` 解除 `rx.recv()` 阻塞 |
| core | unstable | phase2/reparent | ✅ webview operations after failed reparent — 无级联死锁 | **T1** | 应用已启动 | 1. 找到 `reparent cascade check` 2. 点击运行 | ① 测试状态 PASS ② 查看日志 `webview.size()` 正常返回非零值 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 52915）：hilog `After failed reparent, webview.size() = (380,380)`（非零）+ `Mutex released, no cascade deadlock: PASS ✅`，46ms 完成。验证 reparent 失败后 `current_window_id` Mutex 锁被释放 |
| core | unstable | phase3/multi-webview | ✅ webview.create_webview — multi-webview 创建验证 | **T0** | 应用已启动；**Cargo.toml 需启用 `unstable` feature** | 1. 找到 `create_webview (multi-webview)` 2. 点击运行 3. 观察子 webview 出现 4. 等待 1 秒后子 webview 自动关闭 | ① 测试状态 PASS ② 子 webview 出现，显示 "Child Webview"（浅灰背景），1 秒后关闭 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 52915）：hilog `create: id=test-child-1788156803705 windowId=0 isSubWindow=false` → HTML 解析 "Child Webview" → Page Begin/End → `Child webview closed`，全程 1281ms；用户目视确认出现与关闭。 |

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| **合计** | **2** | **1** | **3** |

---

## 十七、Global Shortcut（全局快捷键）手动用例

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | global-shortcut | 注册与触发 | ✅ Register Shortcut — 注册快捷键并物理键盘触发 | **T0** | 应用已启动；设备连接物理键盘；进入 Tests 页面底部 Global Shortcut Manual Tests 区域 | 1. 点击 "Register Ctrl+Shift+T" 按钮 2. 确认状态显示 "Registered: CommandOrControl+Shift+T" 3. 用物理键盘按下 Ctrl+Shift+T | ① 状态变为 "Triggered! id=xxx, state=Pressed" ② 控制台输出 `[global-shortcut] Shortcut triggered: id=xxx, state=Pressed`（2026-11-05 起按 issue C71 后契约只派发 Pressed、不合成 Released，见备注） | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 52915）：hilog `GlobalShortcut: Registered hotkey id=4183485263 key=T modifiers=Control+Shift` + 系统 `KeyShortcutManager: Register global key [No.2019](0x6,2036,SESSION:52915)`（inputConsumer 系统级注册成功）；按键后 `hotkeyChange callback fired id=4183485263` + `Pressed event dispatched` → 控制台 `Shortcut triggered: id=4183485263, state=Pressed` 与 `state=Released` 双行。OHOS 使用 inputConsumer API（API 14+），仅在 key-down 时触发 Pressed 回调；代码合成 Released 事件以匹配 global-hotkey 合约，UI 最终显示 Released；最多支持 2 个修饰键（注：Released 合成已被 issue C71 移除，见 2026-11-05 复验）。**2026-11-05 复验 PASS**（3QC0124C11000038，pid 48544）：注册链 hilog `GlobalShortcut: register ENTER id=4183485263 key=T modifiers=[Control,Shift] generation=5` → `Registered hotkey id=4183485263 key=T modifiers=Control+Shift`，系统 `KeyShortcutManager: Register global key [No.468](0x<private>,<private>,SESSION:48544)`（SESSION 与应用 pid 对账成立；本机键码字段被隐私掩码，与 08-31 的 0x6,2036 同源字段）；物理键盘两次触发（15:14:11/15:14:44）`hotkeyChange callback fired id=4183485263` → `Pressed event dispatched id=4183485263` → 前端 console `[global-shortcut] Shortcut triggered: id=4183485263, state=Pressed`（hilog ARKWEB-CONSOLE 实时流与 console-log.txt 落盘双源，时间戳逐条对上）；UI 人眼确认 `Triggered! id=4183485263, state=Pressed`，重复触发稳定。**契约修正**：issue C71 后插件只派发 Pressed、永不合成 Released（GlobalShortcutPlugin.ets:365-371 注释明示），预期结果栏已同步从 state=Released 改为 state=Pressed；上方案例夹带的 `openUrl(...)` console 行为 manualResult 残留（前端既有小瑕疵，与本用例无关） |
| plugin | global-shortcut | 注销验证 | ✅ Unregister All — 注销后快捷键不再触发 | **T0** | 已注册 Ctrl+Shift+T 且已验证触发成功 | 1. 点击 "Unregister All" 按钮 2. 确认状态显示 "All shortcuts unregistered" 3. 用物理键盘再次按下 Ctrl+Shift+T | ① 状态不再变为 "Triggered" ② 快捷键已被注销，系统不再拦截该组合键 | **2026-08-31 复验 PASS（上库前终验）**（MateBook Pro, pid 52915）：hilog `GlobalShortcut: unregister-all` + 系统 `KeyShortcutManager: Unregister global key(0x6,2036,SESSION:52915)`（inputConsumer.off 精确注销）→ 控制台 `All shortcuts unregistered`；其后再次按键无任何 `hotkeyChange`/`Shortcut triggered` 日志，验证 inputConsumer.off() 精确注销，不影响其他应用的快捷键。**2026-11-05 复验 PASS**（3QC0124C11000038，pid 48544）：15:16:01 注销链 hilog `GlobalShortcut: unregister-all generation=6` + `Unregistered hotkey id=4183485263` + 系统 `KeyShortcutManager: Unregister global key(0x<private>,<private>,SESSION:48544)` → 前端 console `[global-shortcut] All shortcuts unregistered`（hilog ARKWEB-CONSOLE + console-log.txt 双源）；注销后按键静默判据——15:16:01 后零 `hotkeyChange`/零 `Pressed event dispatched`/零 `Shortcut triggered`（注销日志在场证明抓取链路存活，其后静默即真不触发），UI 保持 `All shortcuts unregistered.`（用户人眼确认）；附加幂等验证：15:16:27 二次点击 Unregister All `unregister-all generation=7` 无 per-id/系统注销行（已无可清） |

---

## 十八、Window Focus（窗口聚焦）手动用例

> **背景**: 窗口聚焦（set_focus）需要人眼确认的手动测试。
>
> **测试入口**: `examples/api` 应用 → Tests 页面 → **Window Focus + Hotkey Zoom Manual Tests** 区域

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | 窗口聚焦 | 多窗口层级 | Window Focus 多窗口层级验证 ✅ | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Window Focus" 创建子窗口 2. 手动将其他子窗口拖到该窗口上方 3. 再次点击 "Window Focus" | ① 首次点击创建 Float 子窗口 ② 再次点击调用 `setFocus()` → `raiseToAppTop()` ③ 窗口回到所有 Float 窗口最上方 | **2026-08-31 验证 PASS（上库前终验）**（3QC0124C11000038，pid 52915）：11:57:21/11:57:54 两次 `[WRY] set_focus → RaiseToAppTop: id:699 [focus-test-window] zorder raise success`，窗口回顶层（用户确认）。注：按钮流程为"创建→等 2s→setFocus"，首次创建点击的 setFocus 偶发 `Unknown OS sub-window '9'`（窗口注册表异步未就绪的时序竞态，hilog 11:57:19 实录），再次点击即成功——与本用例"再次点击聚焦"步骤吻合，良性；与 [[ohos-window-plugin-registry-gap]] 同族。`Message::Task` 派发到主线程 → `focus_window(id)` → NAPI → `WindowManager.focusWindow` → `win.raiseToAppTop()` |

---

## 十九、Vibrancy（窗口模糊）手动用例

> 自动用例 2 个（side-effect）：
> 1. `window.setEffects(Blur/Acrylic) + clearEffects` 不抛错（运行时 setEffects，AttributeUpdater 刷新 backdropBlur/backgroundColor；Mica/Tabbed 系列在 OHOS 上为 no-op 跳过）
> 2. `create_transparent_window(effect=Blur)` build 时 effects 不抛错（WindowBuilder::effects，registerController inject）
>
> 以下为手动用例，通过 Tests 视图的手动按钮触发。vibrancy 窗口用 create_transparent_window（`OHOSWindowKind::SubWindow` 应用子窗口；旧注「避开 UIAbility singleton 冲突」为失效口径——tao 现无单例约束，唯一约束为首窗必须 UIAbility，见 doc/多窗口特性实现文档.md 勘误注记）。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | vibrancy | Blur | Blur effect visible ✅ | **T0** | 应用已启动，进入 Tests 视图 | 1. 点击 "vibrancy: Blur effect visible" 手动测试按钮 2. 观察弹出的透明窗口 | 窗口背景呈磨砂模糊（backdropBlur(25)），能透出背后内容且带模糊 | **2026-08-31 验证 PASS（上库前终验）**（3QC0124C11000038，pid 52915）：11:49:44 `[vibrancy] applied effect Blur to window_id 1` + `blur refresh: id=manual-vibrancy-Blur radius=25`，毛玻璃现象用户确认。窗口加载 vibrancy.html 透明页，Effect::Blur radius=25 |
| core | vibrancy | Acrylic | Acrylic effect visible ✅ | **T1** | 应用已启动，进入 Tests 视图 | 1. 点击 "vibrancy: Acrylic effect visible" 手动测试按钮 2. 观察弹出的透明窗口 | 窗口背景呈模糊 + 半透明深色 tint（blur + color） | **2026-08-31 验证 PASS（上库前终验）**（3QC0124C11000038，pid 52915）：11:49:47 `applied effect Acrylic` + `blur refresh radius=25` + `SetBackgroundColor value:2147483648`（= 0x80000000，精确对应 Effect::Acrylic color=[0,0,0,128] 的半透明黑 tint），现象用户确认。Effect::Acrylic radius=25, color=[0,0,0,128] |
| core | vibrancy | clearEffects | clearEffects removes blur ✅ | **T0** | 应用已启动，进入 Tests 视图 | 1. 点击 "vibrancy: clearEffects removes blur" 手动测试按钮 2. 观察：先模糊 1s，然后 clearEffects 后模糊消失 | ① 初始窗口背景呈磨砂模糊 ② clearEffects 后窗口背景变清晰，且无半透明颜色遮罩（完全透出背后内容，不发暗/无色调） | **2026-08-31 验证 PASS（上库前终验）**（3QC0124C11000038，pid 52915）：11:49:52.405 `blur refresh radius=25`（模糊生效）→ 1.04s 后 11:49:53.445 `blur refresh radius=0` + `SetBackgroundColor value:0`（blur 与 tint **双清除**，hilog 时序精确匹配"1s 后清除"）；第二轮（window_id 8）同样配对。现象用户确认。验证 clearEffects 同时移除 backdropBlur 和 backgroundColor tint |
| core | vibrancy | build-time effects | build-time Blur effect visible ✅ | **T0** | 应用已启动，进入 Tests 视图 | 1. 点击 "vibrancy: build-time Blur (WindowBuilder::effects)" 手动测试按钮 2. 观察弹出的透明窗口 | 窗口出现时即呈磨砂模糊（build 时 effects，非运行时 setEffects） | **2026-08-31 验证 PASS（上库前终验）**（3QC0124C11000038，pid 52915）：11:49:59 `Creating transparent window: manual-vibrancy-build-blur (effect=Some("Blur"), radius=Some(25.0))` → `applied effect Blur to window_id 4` **先于** `Creating sub-window`（.214）——效果在窗口创建时 apply，非运行时 setEffects；窗口一出现即毛玻璃（用户确认）。create_transparent_window(effect=Blur, radius=25)，WindowBuilder::effects |

---

## 二十、Deep-Link 手动用例

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | deep-link | onOpenUrl | onOpenUrl 事件触发 — 运行中收到外部链接 ✅ | **T0** | app 已运行 | 1. 在 TestRunner UI manual 区点击 "onOpenUrl (trigger with hdc)" 按钮注册监听 2. 执行 `hdc shell "aa start -U taurideeplink://manualtest"` | UI 消息区显示 `[deep-link] onOpenUrl received: ["taurideeplink://manualtest"]` | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 50114）：点按钮注册监听后 `aa start -U taurideeplink://manualtest` @11:46:24，hilog 全链路 `OnNewWant` → `NativeAbility onNewWant - uri: taurideeplink://manualtest` → `[RunEvent] Opened, urls=[Url{scheme:"taurideeplink",host:manualtest}]`，用户确认 UI 消息区显示 `[deep-link] onOpenUrl received`。RunEvent::Opened urls 非空时触发 |
| core | deep-link | getCurrent | getCurrent 冷启动 — 首启动链接拉起 ✅ | **T0** | app 未运行 | 1. `hdc shell "aa force-stop com.tauri.api"` 2. `hdc shell "aa start -U taurideeplink://coldstart"` 3. 等 app 冷启动后在 TestRunner UI manual 区点击 "getCurrent" 按钮 | UI 消息区显示 `[deep-link] getCurrent → ["taurideeplink://coldstart"]` | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 50204）：force-stop → `aa start -U taurideeplink://coldstart` 冷启动，hilog `onCreate`@11:47:29.515 → `[deep-link] init_deep_link OHOS branch`@.575（want.uri 存入 INITIAL_WANT_URI 的 lazy-take 注入点）→ 用户点 getCurrent 按钮显示 `coldstart`（消息区确认）。冷启动 onCreate want.uri 经 lazy take 注入 |
| core | deep-link | 外部唤起 | 外部链接唤起 app — 跨 app 跳转 ✅ | **T0** | app 已安装 | 1. `hdc shell "aa force-stop com.tauri.api"` 2. `hdc shell "aa start -U taurideeplink://foreground-test"` | app 唤起到前台（onCreate 冷启动或 onNewWant 运行中） | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 52915）：force-stop 后 `aa start -U taurideeplink://foreground-test` 冷启动唤起，系统侧实锤 `app 52915 foreground` + `Ability state changed isForeground: true, state 2` + `onCreate`@11:48:37.341。force-stop 杀死后外部 scheme 唤起成功拉起 app（module.json5 skills 匹配）。aa start -U 与浏览器 `<a href>` 走相同系统 Want 路由 |

> **验证记录**: 2026-08-28 真机（HUAWEI MateBook Pro HAD-W32, desktop 形态）3 例全 **PASS**：
> - onOpenUrl 运行中触发 **PASS**：app 运行中点 "onOpenUrl (trigger with hdc)" 注册监听后 `aa start -U taurideeplink://manualtest`（11:20:54），hilog 全链路：`OnNewWant` → `NativeAbility onNewWant - uri: taurideeplink://manualtest` → `[single-instance] callback fired! args=["taurideeplink://manualtest", ...]` → `[RunEvent] Opened, urls=[taurideeplink://manualtest]` → `opened urls: [...]`。后端 RunEvent::Opened urls 非空触发，前端 onOpenUrl 回调显示该 url。
> - getCurrent 冷启动 **PASS**：force-stop → `aa start -U taurideeplink://coldstart` 冷启动（pid 55083，11:21:31），hilog：`onCreate` → `NativeAbility onCreate - moduleName: "api_lib"` → **`[deep-link] init_deep_link OHOS branch`**（onCreate 时把 want.uri 存入 INITIAL_WANT_URI 的 lazy-take 注入点）→ `[RunEvent] Ready/Resumed`。app 就绪后点 "getCurrent" 按钮，前端显示 `[deep-link] getCurrent → ["taurideeplink://coldstart"]`（ARKWEB-CONSOLE 域 A01194）。lazy-take 注入链路实锤。
> - 外部唤起 **PASS**：force-stop → `aa start -U taurideeplink://foreground-test`，app 冷启动唤起到前台（pid 55505，11:23:09 `onCreate` → `[RunEvent] Resumed`）。force-stop 杀死后外部 scheme 唤起成功拉起 app，跨 app 跳转路径正常（module.json5 skills 匹配 taurideeplink scheme）。

## 二十一、Window Operations（窗口操作）手动用例

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | window-ops | minimize | 窗口最小化与恢复 ✅ | **T0** | app 已运行，进入 Tests 视图 | 1. 在 TestRunner UI 底部 "Window Operations" 区找到 "Minimize then is_minimized" 按钮，点击 2. 窗口最小化到任务栏 3. 从任务栏点击 app 图标恢复窗口 4. 查看按钮下方显示的测试结果 | ① 窗口成功最小化到任务栏 ② 按钮下方显示 `isMinimized() = true` → PASS ③ 从任务栏恢复窗口后底部内容完整无缺失 | `win.minimize()` 调 `window.Window.minimize()`（API11）；`is_minimized()` 调 `getWindowStatus() === MINIMIZE`。恢复通过任务栏点击（系统行为），非 API 调用。**2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 50114）：11:42:31.969 hilog `minimize() -> isMinimized() = true` + `如 isMinimized() = true -> PASS`（1581ms），最小化+任务栏恢复正常（用户确认） |
| core | window-ops | window-state | 窗口位置记忆与恢复 ✅ | **T0** | app 已运行 | 1. 将窗口拖动到一个明显的位置（如左上角） 2. 在 TestRunner UI 底部 "Window Operations" 区找到 "Window-State Save" 按钮，点击（保存当前位置） 3. 重启 app：终端执行 `hdc shell aa force-stop com.tauri.api` 后重新启动 4. 观察重启后窗口的位置变化 5. 也可在重启后点击 "Window-State Restore" 按钮手动恢复 | ① 重启后窗口先出现在屏幕中心（OS 默认位置） ② 随后窗口自动闪现到步骤 1 保存的位置 ③ 注意：自动测试中的 "set_position moves window" 用例会调 `setPosition(100,100)` 移动主窗口，可能覆盖恢复结果——请等自动测试跑完后（约 30 秒）再观察窗口最终位置 | OHOS 适配要点：① restore_state 从文件读取保存的位置（绕过被 Moved 事件覆盖的内存缓存）② 在 `RunEvent::Ready` 时对主窗口触发 restore（OHOS 的 `on_window_ready` 不对主窗口触发）③ `moveWindowTo` 对主窗口（id=0）用 `windowStage.getMainWindowSync()` 获取窗口句柄 ④ NAPI 调用用 Object 传参 ⑤ `inner_size()` 返回 window_rect 使 save→resize 循环幂等 ⑥ OHOS 跳过 `RunEvent::Exit` 自动保存。**2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 43431→50114）：save 按钮（"window-state save/restore"，657ms）落盘 `.window-state.json` 2696 bytes，`main:{width:2388,height:1440,x:-171,y:21}`（hdc cat 实锤）；force-stop 重启后 `[RunEvent] Ready`@11:41:21.495 → 双次 `ohos.window/restore` TSFN bridge → SCB `OnRestoreMainWindow`@.716 → **用户视觉确认窗口闪回 x=-171/y:21 保存位置**。本轮为交互包（无自动测试），预期③的 setPosition 干扰不适用 |
| core | window-ops | resize | 窗口缩放后底部内容完整 ✅ | **T0** | app 已运行，页面有可滚动内容 | 1. 用鼠标拖动窗口右边缘或下边缘向内缩小窗口 2. 松开鼠标后观察页面底部内容是否完整显示 3. 再拖动边缘向外放大窗口 4. 松开鼠标后再次观察 5. 重复缩放操作 3-5 次 | ① 缩小窗口后底部内容完整可见，无裁剪 ② 放大窗口后底部内容完整可见 ③ 多次缩放均正常 | 根因：commit `6fd8c0a` 把 Web 组件尺寸改为 `.width(data.style.width)`（BuilderNode.update 不通知 ArkWeb 重新布局）→ 缩放后底部被裁。修复：Web `.width/.height` 改回 `"100%"` 自然布局。**2026-08-31 复验 PASS（上库前终验）**（用户视觉确认多次缩放底部内容完整无裁剪） |
| core | window-ops | privacy-mode | ✅ 窗口隐私模式 — 截屏变黑（#115） | **T1** | 应用已启动；WebView DevTools 控制台可用（chrome://inspect；demo `withGlobalTauri: true`）；设备可系统截屏 | 1. 在 DevTools 控制台执行 `await window.__TAURI__.core.invoke('set_content_protection', { enabled: true })` 2. 系统截屏（2in1：截图工具/PrtSc；Phone：电源键+音量下） 3. 查看截图 4. 置 `enabled: false` 后再次截屏对照 | ① 开启后截图中该窗口区域为**黑色**（`OH_WindowManager_SetWindowPrivacyMode` 生效，窗口被排除于截屏/录屏/投屏）② 关闭后截屏恢复窗口正常内容 ③ 两次 invoke 均无错误 | issue Eulogizethesun/tauri#115：demo 自建 `set_content_protection` 命令（`@tauri-apps/api/window` 无 setContentProtection）；tao `set_content_protected` → 隐私模式；window-ops.ts 自动用例只断言命令往返不校验视觉，本用例补人眼判据；权限 `ohos.permission.PRIVACY_WINDOW` 由 cli 模板 module.json5 声明（demo 经 gen/ 再生生效）。**2026-09-20 真机 PASS（#118 V7）**（HAD-W32, SN 3QC0124C03000791, API 23, pid 38567, 18:51 构建 `--features prod,devtools`）：① 开启态 PrtSc 截图本窗口区域纯黑（用户视觉确认，两张对照截图留档）② 关闭态截图恢复窗口正常内容 ③ 两次触发均无错误。触发方式：TestRunner 手动按钮 `Content Protection`（本日为此新增——自动用例 300ms 窗口来不及截屏、控制台路径需 devtools feature 构建，改动未提交待审）；DevTools 控制台路径本次构建亦可用。V7 其余子项：C 接口签名经 SDK 头文件核对一致关闭（oh_window.h:229 vs openharmony-ability window/mod.rs:409）；未声明权限报错路径待测。存证 faultlogs/v7-privacy-115-20260920.md |
| core | persisted-scope | save | fs scope 保存到文件 ✅ | **T0** | app 已运行（建议先点 "Persisted-Scope Clear" 清掉旧 `.persisted-scope` 避免残留干扰） | 1. 在 TestRunner UI 底部 "Window Operations & Persisted-Scope Manual Tests" 区点击 "Persisted-Scope Test" 按钮 2. 查看按钮下方显示的结果 3.（可选）`hdc shell ls -l <结果中的 state_file 路径>` 核对文件落盘 | ① `allow_directory: ✅ 成功` ② `.persisted-scope 文件: ✅ 已生成 (N bytes)` ③ `路径:` 显示 state_file 完整路径 | 因 OHOS 不支持 DragDrop，通过自定义 `test_persisted_scope` command 直接调 `scope.allow_directory(test_path, true)` 触发 PathAllowed 事件 → persisted-scope 插件写 `.persisted-scope`（bincode）。**2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 43431）：先 Clear 清旧档（48ms）→ Test 输出 `.persisted-scope 文件: ✅ 已生成 (500 bytes)` + 路径 `/data/storage/el2/base/haps/entry_desktop/files/.persisted-scope`（49ms） |
| core | persisted-scope | restore | 重启后 fs scope 自动恢复 ✅ | **T0** | 已执行 save 用例（`.persisted-scope` 文件已生成） | 1. 重启 app：`hdc shell aa force-stop com.tauri.api` 后重新启动 2. 重启后**先不要点 Test**（点 Test 会再次 `allow_directory` 同一路径，使 count 恒定，掩盖 restore 是否生效） 3. 直接点击 "Persisted-Scope Clear" 按钮 4. 查看按钮下方**结果框**的 `remaining_patterns_count`（消息区会被 "Console log saved" 覆盖，看结果框或 hilog） | ① `文件删除: ✅ 已删除`（证明 `.persisted-scope` 跨重启留存）+ `remaining_patterns_count > 0` → ✅ restore 生效 ② `remaining_patterns_count = 0` → ❌ restore 失败 | persisted-scope 插件 setup 时读 `.persisted-scope`（bincode 反序列化）并恢复 fs scope。**count 判据**：`allow_directory(path, true)` 一次实际产生 **4 个 pattern**（`push_pattern` 的 canonicalize_parent 变体 + 各自 `/**`，`fs.rs:87,126-128`），幂等去重不累积；判据为 `count > 0`。**2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 43431→50114）：save 落盘 500 bytes → force-stop 重启 → hdc `ls` 实锤 `.persisted-scope` 跨重启留存（500 bytes, mtime 11:41，setup 幂等重写）→ 重启后首次 Clear 删除成功（用户操作，判据①）→ 第二次 Clear 读到 `内存中剩余 patterns: 4 个`（>0，判据② restore 生效；恰等于单次 allow_directory 的 4 pattern 理论值）。注：第二次 Clear 显示"文件不存在（无需删除）"是因为首次 Clear 已删，属操作时序非异常 |

## 二十二、Opener（打开文件/URL）手动用例

> autotest 已移除（原 `category:'manual'` 被运行器一律 skip，零覆盖）。opener 的 OHOS 实现走 `openharmony_ability::open_with_system` / plugin-url bridge `reveal-in-dir`（系统意图），行为依赖系统，必须人眼验证。测试入口：TestRunner 底部 "Plugins Manual Tests" 区按钮。
>
> **revealItemInDir 平台限制说明**：OHOS 文件管理器**不支持高亮选中文件**（无此 API），只能打开目标路径的**父目录**。**应用沙箱路径**（appCacheDir、`/data/storage/` 等）无法在文件管理器打开（平台限制，非 bug），会返回 documented 错误；只有**公共目录**（`/storage/media/100/local/files/<顶层>` 且顶层可映射为 FM 虚拟名）可 reveal。
>
> **reveal 目标解析（2026-11-28 披露）**：reveal 的 viewData 系统意图**不指定目标应用**（适配契约要求代码内不绑定任何厂商文件管理器，连兜底也不行）。系统据此自行解析：**单匹配**的系统直接拉起文件管理器；**多匹配**的系统（2026-11-24 之后的系统更新形态）由系统 AppSelector 弹「选择打开方式」让用户挑，**不再直拉文件管理器**。两种都是平台合法解析结果，reveal 本身无错误、无回退、无 crash——这是披露的平台解析边界，不是功能缺陷。
>
> **验证记录**: 2026-08-28 真机（HUAWEI MateBook Pro HAD-W32）4 例：
> - openPath **PASS**：`openPath(/data/storage/el2/base/haps/entry_desktop/cache/opener-<ts>.txt) called.`（159ms）。文件落盘（病毒扫描印证），系统弹"选择打开方式"AppSelector（`isFileOpenScene:true reqMimeType:.txt`，10:49:43.966）——OHOS 无默认 txt handler 故弹选择器，符合预期②"或文件管理器"兜底。`plugin:opener|open_path` ok=true。
> - revealItemInDir 沙箱 **PASS**：`→ documented error (expected)` 错误含 `cannot open app-sandbox paths` + `This is a platform limitation`（59ms），`respond ok=false` 未拉起 FM。文件落盘 `opener-reveal-<ts>.txt`。与 [[reveal 文件管理器 uri 形态]] 一致。
> - revealItemInDir 公共目录 **PASS**（2026-08-28，Want 参数修复后真机验证）：根因是 Want 参数放错位置——代码把 URI 放 `want.uri`（顶层）但 FM MainAbility 只读 `want.parameters.fileUri` + `want.parameters.external_storage_uuid`，`want.uri` 被忽略→FM 默认导航 home（停主页）。修复（UrlPlugin.ets 的 reveal-in-dir implicit Want 块，`parameters.fileUri` 构造处）：URI 改放 `parameters.fileUri` + `external_storage_uuid="LOCAL"`。真机验证：`initAddressByWant startAbilityFileUri: file://docs/storage/Users/currentUser/Documents`（修复前是 `home`）→ 双阶段 `setCurrentUri`（先 `myPC` 中间态，最终 `= file://docs/.../Documents`）= 导航成功。注：Rust 侧 `reveal_item_in_dir.rs` 的 `path.parent()`，故无论输入 `Docs` 或 `Docs/IDEProjects`，parent 均为 `.../Docs` → 映射 `Documents`（app 语义下 reveal 总打开文件所在父目录）。2026-08-20 旧"PASS"实为误报（FM 停首页/我的电脑被误读）；`empty uri when get uuid` 是 FM 每次启动的噪音非 URI 拒绝。见 [[reveal 文件管理器 uri 形态]]。
> - openUrl **PASS**：`openUrl('https://tauri.app') called.`（76ms）+ 浏览器 `com.huawei.hmos.browser` 拉起（pid 43906），DNS `tauri.app`→2 A 记录→TCP→SSL 证书校验→加载页面。`plugin:opener|open_url` ok=true。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | opener | openPath | Opener openPath — 打开文件 ✅ | **T0** | app 已运行，进入 TestRunner → "Plugins Manual Tests" 区 | 1. 点击 "Opener openPath (open file)" 按钮 2. 观察系统反应 3. 查看按钮下方 manualResult 输出 | ① manualResult 输出 `openPath(<appCacheDir>/opener-<ts>.txt) called.` ② 系统弹出默认文本查看器/编辑器打开该文件（或文件管理器） ③ 无 `OpenharmonyAbility` 错误 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 43431）：11:35:46 `openPath(.../opener-1788147346381.txt) called.`（605ms）+ 系统侧 AppSelector 弹窗实锤（`AppSelectorExtensionAbility com.huawei.hmsapp.appgallery` session 创建 @11:33:17 首轮）。OHOS 无默认 txt handler→弹"选择打开方式"AppSelector（符合②兜底）。实现：`commands.rs:84` `open_path` → `openharmony_ability::open_with_system(file_uri)` |
| core | opener | revealItemInDir | Opener revealItemInDir — 沙箱路径返回 documented 错误 ✅ | **T0** | app 已运行 | 1. 点击 "Opener revealItemInDir (sandbox→err)" 按钮 2. 查看 manualResult 3. 观察系统反应 | ① manualResult 输出 `revealItemInDir(<appCacheDir>/opener-reveal-<ts>.txt) → documented error (expected):` ② 错误信息含 `app-sandbox paths` / `platform limitation` ③ 文件管理器/备忘录**不**打开 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 43431）：11:35:52 `revealItemInDir(.../opener-reveal-1788147352899.txt) → documented error (expected)` + `[reveal-in-dir] OHOS file manager cannot open app-sandbox paths` + `This is a platform limitation`（80ms），全程无 FM 拉起（hilog 无 filemanager StartAbility）。实现：`reveal_item_in_dir.rs` OHOS imp → `UrlPlugin.ets` `mapToVirtualUri` 沙箱检测 → 错误上抛 |
| core | opener | revealItemInDir | Opener revealItemInDir — 公共目录打开 FM ✅ | **T0** | app 已运行；输入框路径默认 `/storage/media/100/local/files/Docs/IDEProjects`（该目录需真实存在，可改为 Docs 下任意已存在文件/目录） | 1. 在输入框确认/填入公共目录下真实存在的路径 2. 点击 "Opener revealItemInDir (public dir→FM)" 3. 观察系统反应 | ① `manualResult` 输出 `revealItemInDir(/storage/media/...) called.` 且系统解析目标（2026-11-28 判据更新为双形态）：**单匹配系统**→FM 打开所填路径的**父目录**（地址栏显示 `我的电脑>文档>...`）；**多匹配系统**→弹「选择打开方式」AppSelector，用户**选择文件管理器**后 FM 打开父目录（所选为非 FM handler 不构成 reveal，见 ability 披露） ② FM 直拉形态才判**不**高亮选中文件（OHOS 无此能力，平台限制，非 FAIL 项）；拦截形态此项 N/A ③ 无错误 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 43431）：11:33:33 `revealItemInDir(/storage/media/100/local/files/Docs/IDEProjects) called.`（44ms）→ hilog 实锤 `StartAbility <vendor FM bundle>/MainAbility` @11:33:33.075 + FM 窗口创建（windowNum 1→2，pid 21725）→ 用户确认 FM 落在父目录（文档），未高亮（平台限制）。Rust `reveal_item_in_dir.rs` 的 `path.parent()`，故 reveal 总打开父目录。注：该轮的实证形态为**显式 Want（当时带厂商 FM 包名钉，此处引文已按红线做 vendor-neutral 化）**，后按适配契约移除厂商包名钉——2026-11-28 起无钉 viewData Want 在多匹配系统上由 AppSelector 拦截（见上方「reveal 目标解析」披露），判据同步改为双形态：FM 直拉 hilog 实锤；或「选择打开方式」弹窗在场且用户选 FM 后打开父目录——仅弹窗在场不判 PASS，双形态皆缺席才 FAIL。注：FM 自身 ArkCompiler/AceStateMgmt 错误日志是 FM 内部噪音非我方缺陷；`empty uri when get uuid` 是 FM 启动噪音 |
| core | opener | openUrl | Opener openUrl — 打开 URL ✅ | **T0** | app 已运行；设备已联网 | 1. 点击 "Opener openUrl (open browser)" 按钮 2. 观察系统反应 3. 查看 manualResult | ① manualResult 输出 `openUrl('https://tauri.app') called.` ② 系统浏览器打开 https://tauri.app ③ 无错误 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 43431）：11:33:41 `openUrl('https://tauri.app') called.`（84ms）→ 系统侧实锤浏览器拉起（`com.huawei.hmos.browser` pid 25097，`caller pid: 43431, bundleName: com.tauri.api, tabOpenType:1` @11:33:44）。实现：`commands.rs:42` `open_url` → `openharmony_ability::open_with_system(url)`。**autotest 从未覆盖 openUrl**，仅手动验证 |
| core | opener | openPath | Opener openPath — 打开缓存目录 ✅ | **T0** | app 已运行 | 1. 点击 "Opener openPath (open cache dir)" 按钮 2. 观察系统反应 3. 查看 manualResult | ① manualResult 输出 `openPath(<appCacheDir>) called.` ② 文件管理器打开缓存目录（或弹"选择打开方式"AppSelector 目录兜底）③ 无错误；或有 documented 明确拒绝（如实记录错误文案）也判 PASS | SOW §六 S6-141「打开缓存目录」C2 批新增（2026-11-10）。缓存目录**本体**特化形态——上行 openPath 行（L461）为「新建临时文件」文件形态。沙箱目录若 FM 打不开则走 AppSelector/明确拒绝兜底，判据=打开或契约明确拒绝皆 PASS。2026-11-10 真机复验 PASS（3QC0124C11000038，pid 62423，console-log 15:40:56/15:41:01 两击）：走 documented 拒绝分支——`Not allowed to open path /data/storage/el2/base/haps/entry_desktop/cache`（app 沙箱目录 FM 不可开，与 §二十二 revealItemInDir 沙箱路径行同款平台行为；无 UI 反应为该分支预期形态） |
| core | opener | openUrl | Opener openUrl — 打开本地链接 ✅ | **T0** | app 已运行；localhost:3005 资产服务在跑（Run All 执行过即满足）；无外网依赖 | 1. 点击 "Opener openUrl (localhost)" 按钮 2. 观察系统浏览器 3. 查看 manualResult | ① manualResult 输出 `openUrl('http://127.0.0.1:3005/index.html') called.` ② 系统浏览器打开该本地页面（plugin-localhost 自有资产服务）③ 无错误；或有 documented 明确拒绝（如实记录）也判 PASS | SOW §六 S6-142「打开本地链接」C2 批新增（2026-11-10）。localhost 特化形态——上行 openUrl 行为 https://tauri.app 外链形态。127.0.0.1:3005 由 app 内 plugin-localhost 资产服务提供，与 std `@tauri-apps/plugin-localhost.fetch 200` 用例同源判活。2026-11-10 真机复验 PASS（3QC0124C11000038，pid 62423，console-log 15:41:24）：openUrl 干净 resolve（70ms，与 std shell.open URL resolve 即通过的 #207 回归口径一致）；本轮未目击浏览器前台形态（resolve 口径判 PASS） |

---

## 二十三、Store（持久化存储）手动用例

> autotest 仅覆盖内存 CRUD（set/get/has/keys/entries/delete/close），**刻意不碰 Exit/Drop 路径**。store timeout 修复（OHOS Drop-skip `store.rs:644`、Exit `save_or_skip` `store.rs:555`/`lib.rs:454`）是 defense-in-depth，autotest 不覆盖；磁盘持久化（set→退出→重开→数据在）也需手动验证。测试入口：TestRunner "Plugins Manual Tests" 区。
>
> **验证记录**: 2026-08-28 真机（HUAWEI MateBook Pro HAD-W32）3 例全 **PASS**：
> - 持久化-写入 **PASS**：`store.save() done. key='manual-sentinel' value='persisted-1787884832317' → manual-store.json.`（61ms）。病毒扫描日志印证落盘 `/data/app/el2/100/base/com.tauri.api/haps/entry_desktop/files/manual-store.json`。IPC `plugin:store|load→set→save` 全 `ok=true`。
> - 持久化-恢复 **PASS**：force-stop（pid 30862→35681）重启后 `store.get('manual-sentinel') → {"value":"persisted-1787884832317"}` + `PASS: value persisted across restart.`（44ms）。sentinel 值跨重启完全一致，磁盘反序列化恢复。
> - Exit 不阻塞 **PASS**：关主窗 CloseRequested(10:44:17.024)→Destroyed→ExitRequested→`[RunEvent] Exit`(10:44:17.033)→进程 `exit with code:0`(10:44:17.149)，全程 9ms 干净退出。零条 `StoreInner locked`/`save_or_skip` 异常、零 `appfreeze`/`THREAD_BLOCK`/ANR。OHOS Drop-skip（`store.rs:644`）+ Exit `save_or_skip` 降级（`store.rs:555`）未阻塞退出。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | store | 持久化-写入 | Store Persist — set+save 落盘 ✅ | **T0** | app 已运行 | 1. 点击 "Store Persist (set+save)" 按钮 2. 查看 manualResult | ① manualResult 输出 `store.save() done. key='manual-sentinel' value='persisted-<ts>' → manual-store.json.` ② 无错误 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：11:27:00.784 `store.save() done. key='manual-sentinel' value='persisted-1788146820740' → manual-store.json.`（96ms），无错误。路径 `manual-store.json` 经 `resolve_store_path`（`store.rs:30`，`BaseDirectory::AppData`）解析到 AppData 目录落盘。autotest 不调 `save()`，本用例补此路径 |
| core | store | 持久化-恢复 | Store Verify — 重启后数据留存 ✅ | **T0** | 已执行 Persist 用例 | 1. force-stop app：`hdc shell aa force-stop com.tauri.api` 2. 重新启动 app，进入 TestRunner "Plugins Manual Tests" 区 3. 点击 "Store Verify (after restart)" 按钮 4. 查看 manualResult | ① manualResult 输出 `store.get('manual-sentinel') → {"value":"persisted-<ts>"}` ② 输出 `PASS: value persisted across restart.` ③ 若输出 `FAIL: value missing` → 持久化失败 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038）：force-stop 重启（pid 17693→42348）后 11:29:03.984 `store.get('manual-sentinel') → {"value":"persisted-1788146820740"}` + `PASS: value persisted across restart.`（48ms）——sentinel 与写入轮**逐字一致**，磁盘反序列化恢复无误。force-stop 模拟进程退出后重启 |
| core | store | Exit 不阻塞 | Store Exit — 退出无 appfreeze ✅ | **T1** | app 已运行，已 load 过 store（如执行过 Persist 用例） | 1. 正常关闭 app 主窗口（触发 `RunEvent::Exit`）2. 观察窗口是否立即关闭、无卡顿/超时 3. 重新启动 app 确认正常 | ① 窗口立即关闭，无 5s 卡顿/ANR ② 重启正常 ③ hilog 无 `store: StoreInner locked on exit, skipping save` 之外的异常 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 42348）：关主窗 CloseRequested(11:31:41.200)→Destroyed(.203)→ExitRequested(.203)→Exit(.223)→进程 `exit with code:0`(.325)，全程 125ms 干净退出（本轮含 prevent_exit 测试日志行，仍无阻塞）；零 `StoreInner locked` 异常、faultlog 无今日新增 appfreeze/cppcrash（最新分别为 8-25/8-28 旧档）；重启 pid 43431 正常。验证 OHOS Drop-skip（`store.rs:644`）+ Exit `save_or_skip` 降级（`store.rs:555`）未阻塞退出 |

---

## 二十四、Upload（文件上传）手动用例

> autotest 调 upload 并注册 progress 回调，但**只断言响应体非空，未断言 progress 回调触发**。本用例验证 progress 事件确实触发。测试入口：TestRunner "Plugins Manual Tests" 区。依赖 app 内 3003 端口 echo server（autotest upload 已验证可用）。
>
> **验证记录**: 2026-08-28 真机（HUAWEI MateBook Pro HAD-W32）**PASS**：`upload response: xxx...xxx (65536 bytes)` + `progress events: 8`（progressTotal 32768→40960→49152→57344→65536 分块递增）+ `PASS: upload succeeded`，165ms 完成。`writeFile` 64KB 文件 `upload-<ts>.txt` 落盘（病毒扫描日志印证）。备注担心的"fast small uploads 可能不触发 progress"未发生——64KB 在 localhost 触发了 8 次 progress 回调。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | upload | progress 回调 | Upload — echo + progress 触发 ✅ | **T0** | app 已运行；3003 echo server 已起（autotest upload 通过即满足） | 1. 点击 "Upload (echo+progress)" 按钮 2. 查看 manualResult | ① manualResult 输出 `upload response: xxx... (65536 bytes)` ② 输出 `progress events: 8`（N ≥ 1）③ 列出最近 5 条 progress 事件（`progress=8192 total=<递增>`）④ 输出 `PASS: upload succeeded (response received)` ⑤ 若 `FAIL: no progress events` → progress 回调未触发 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：11:22:00.071-855 hilog 五判据全中——`upload response: xxx... (65536 bytes)` + `progress events: 8` + 5 条 `progress=8192 total=32768→65536` + `PASS: upload succeeded (response received)`，783ms 完成。上传 64KB 文件到 `http://localhost:3003/up`，progress 回调收 `ProgressPayload{progress, progressTotal}`。autotest 仅 `Math.max(lastProgress, p.progress)` 抓了未断言，本用例补断言 |

---

## 二十五、Localhost（本地资源服务）手动用例

> autotest fetch `127.0.0.1:3005/index.html` 断言 200 + body，但**未直接断言 CORS 头**。本用例显式检查 `Access-Control-Allow-Origin`。测试入口：TestRunner "Plugins Manual Tests" 区。
>
> **验证记录**: 2026-08-28 真机（HUAWEI MateBook Pro HAD-W32）**PASS**：`status=200 bodyLen=968 ACAO=null` + `PASS: localhost serve OK.`。服务端确认设了 `Access-Control-Allow-Origin: *`（`localhost/src/lib.rs:134-137`，`#[cfg(target_env="ohos")]` 专属）+ Allow-Methods + Allow-Headers，**但前端 `resp.headers.get('access-control-allow-origin')` 读到 null**。根因：ArkWeb 对跨源响应只暴露 safelisted response headers（Cache-Control/Content-Language/Content-Type/Expires/Last-Modified/Pragma），ACAO 不在其中且服务端未设 `Access-Control-Expose-Headers` → 前端 JS 读不到该头。**但 fetch 跨源成功拿到 200+968 字节 body 本身即证明 CORS 实际放行生效**（否则 ArkWeb 会拦截跨源响应、拿不到 body）。故 ACAO=null 是 ArkWeb 响应头过滤行为，非服务端缺头、非 CORS 失效。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | localhost | serve+CORS | Localhost fetch — 200 + CORS 放行 ✅ | **T0** | app 已运行；localhost 插件已在 3005 起服务 | 1. 点击 "Localhost fetch (CORS)" 按钮 2. 查看 manualResult | ① manualResult 输出 `fetch 127.0.0.1:3005/index.html → status=200 bodyLen=968 ACAO=null` ② 输出 `PASS: localhost serve OK. (warning: no Access-Control-Allow-Origin header)`——**warning 后缀是提示性文案非失败信号**（ACAO=null 属正常，见④） ③ **CORS 放行判据 = fetch 跨源成功拿到 body**（status=200 + bodyLen>0），而非前端读 ACAO 头 ④ `ACAO=null` 属正常（ArkWeb 不向跨源 JS 暴露此头，非服务端缺失）；仅当 status≠200 或 bodyLen=0 才算 FAIL | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：11:22:02.812-918 hilog `fetch 127.0.0.1:3005/index.html → status=200 bodyLen=968 ACAO=null` + `PASS: localhost serve OK. (warning: no Access-Control-Allow-Origin header)`，107ms 完成，与 8-28 现象逐字一致。原文预期②漏写 warning 后缀，已按实际输出修正（避免验证者把 warning 误判为失败）。OHOS 绑 `127.0.0.1`（`lib.rs:110`，非 `localhost`）。服务端 CORS 头在 `lib.rs:132-146`（OHOS 专属：ACAO=`*` + Allow-Methods + Allow-Headers）。前端读 ACAO=null 因 ArkWeb 跨源响应头白名单过滤（未设 `Access-Control-Expose-Headers`），不代表 CORS 失效——fetch 拿到 body 即放行证据 |

---

## 二十六、OHOS 适配真 gap 功能 手动用例

> **验证记录**: 2026-08-28 真机（HUAWEI MateBook Pro HAD-W32，desktop 形态）：
> - drag-overlay drag-in **PASS**（2026-08-28）：点 "Drag Overlay (§二十六)" 按钮弹出测试窗口（overlay 模式，`drag_drop_overlay=true`），从文件管理器拖入 `CodeAgentCLI-develop-green/.../package.json`，hilog `[DRAG-TEST]` 完整序列：Enter(358,268)→Over 持续(267,218→227,205)→Drop paths=["docs/storage/Users/currentUser/Desktop/CodeAgentCLI-develop-green/.../package.json"]@(227,205)。Drop 后无 Leave 属正常（Drop 即终态，ArkUI 不补 Leave；Leave 仅在拖出窗口不释放时触发）。事件链 Rust→ArkUI Stack→wry drag_drop_handler→WindowEvent→`[DRAG-TEST]` 不经页面 JS。
> - drag-overlay pointer-passthrough **PASS**（2026-08-28）：overlay 窗口内点击/滚动/选中文本均正常，`HitTestMode.Transparent`（`WebviewPlugin.ets:1341`）透传指针事件到下方 Web。
> - https-scheme 4 例（page-load/secure-context/external-https/subresource）**全 PASS**（2026-08-28，两层修复后真机验证）：点 "HTTPS Scheme" 按钮，hilog 全链路证据：
>   - create 时种子协议集成功：`[wry https-intercept] URL rewrite: tauri://localhost → https://tauri.localhost (use_https=true, protocols=["asset","myapp-async","tauri","isolation","myapp","ipc"])`——protocols 非空（修复前空集导致 onInterceptRequest early-return null）。
>   - **page-load PASS**：`[bridge https-intercept] received url=https://tauri.localhost/` → `[wry https-intercept] enter/extracted protocol='tauri'/reverted/calling handler/success status=200 mime=text/html body_len=968`。子资源 `index.js body_len=450853`、`rolldown-runtime.js`、`index.html` 均拦截成功。`location.href=https://tauri.localhost/`（非 arkweb-error 占位）。
>   - **secure-context PASS**：`[https-scheme] isSecureContext=true`（修复前 false）+ `[https-scheme] crypto.subtle OK, bytes=32`（修复前 undefined）。
>   - **subresource PASS**：`[https-scheme] subresource fetch OK: status=200 bytes=968`——子资源 fetch 被 onInterceptRequest 拦截返回内容。
>   - **external-https PASS**：`[https-scheme] external fetch resolved: type=opaque status=0`——外部 example.com fetch 未被误拦截（走真实网络栈，opaque 是 no-cors 正常返回），拦截器只处理 tauri.localhost 不误伤外部 https。
>   - 两层修复：①create 时种子 https_intercept_protocol_list（`wry/src/ohos/mod.rs:663-672`）治 create-vs-register 竞态；②`dispatch_https_intercept_sync` 用 `Arc<Mutex<Option<Response>>>` 非阻塞替 `rx.recv_timeout(3s)`（`mod.rs:1065-1149`）治主线程阻塞。见 [[OHOS https scheme issecurecontext=false]]。
> - **2026-08-31 上库前终验（全 6 例复验 PASS）**（3QC0124C11000038，pid 17693）：drag-overlay Enter(228,296)→Over×57→Drop(paths)@11:18:28 完整序列 + 透传正常；https-scheme 4 例判据行全中（success status=200 body_len=968 / isSecureContext=true+crypto.subtle OK / external resolved opaque / subresource OK bytes=968），renderer 启动参数实锤六自定义协议注册。新观察：探针在 isolation 隔离层首轮执行时 fetch 类判据报 TypeError（隔离上下文 CSP 拒绝），https 上下文终判全 OK——两轮执行形态属预期，已注明于各行备注防误判。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | drag-overlay | drag-in | Overlay 拖拽接收 — 文件拖入 webview ✅ | **T0** | desktop 形态。点 "Drag Overlay (§二十六)" 按钮即运行时创建 overlay 测试窗口（`create_ohos_test_webview` 传 `dragDropOverlay:true`），**无需改 app 配置重建** | 1. 点 "Drag Overlay (§二十六)" 按钮弹出测试窗口 2. 从文件管理器拖拽文件到测试窗口 webview 区域 3. 释放 4. hilog 搜 `[DRAG-TEST]` | ① `Enter` → `Over` → `Drop(paths)` 事件序列（Drop 后无 Leave 属正常，Drop 即终态）② paths 含拖入文件的 URI ③ Web 级 handler 被抑制（不双发） | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：`Enter paths=[] pos=(228,296)` @11:18:27.807 → `Over`×57（230,162→230,116 连续轨迹）→ `Drop paths=["…/CodeAgentCLI-develop-green/新建 文本文档.txt"] pos=(230,114)` @11:18:28.455，Drop 后无 Leave（与 8-28 记录一致）。事件链 `cmd.rs:3083-3112` `on_window_event`→`WindowEvent::DragDrop` match 打 `[DRAG-TEST]`。overlay 模式 = `WebviewPlugin.ets:1248` `data.dragDropOverlay===true` 分支，透明 Stack（`HitTestMode.Transparent`）接收 ArkUI drag 事件；主窗口走 direct 模式（`dragDropOverlay=false` 默认），ArkWeb 抢占 drop→靠 onLoadIntercept 拦 file:// 兜底恢复，机制不同，故必须用测试窗口。 |
| ohos | drag-overlay | pointer-passthrough | Overlay 透传 — 鼠标/触摸不受影响 ✅ | **T0** | 同上（overlay 窗口已渲染） | 1. 在测试窗口 webview 区域点击、滚动、选中文本 2. 页内 HTML5 拖拽（DOM 元素间拖动） | ① 鼠标点击/滚动/触摸正常响应 ② 文本选择正常 ③ HTML5 DnD 不被 overlay 干扰 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：overlay 窗口内点击/滚动/选中文本均正常（用户确认），无卡死无无响应。`HitTestMode.Transparent`（`WebviewPlugin.ets:1341`）透传指针事件到下方 Web。 |
| ohos | https-scheme | page-load | HTTPS Scheme — 页面加载 ✅ | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "HTTPS Scheme" 按钮 2. 观察弹出的测试窗口页面是否渲染 3. hilog 搜 `onInterceptRequest` / `[wry https-intercept]` | ① `onInterceptRequest` 触发 ② custom_protocol 闭包被调用 ③ 页面 HTML 正常渲染 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693，webview id=test-https-1788146328708）：11:18:49 全链路 `[wry https-intercept] enter→extracted protocol='tauri'→reverted→calling handler→success status=200 mime=text/html body_len=968`（含 favicon.ico 二次请求同样走通），renderer 启动参数 `--ohos-scheme-handler-custom-scheme={"asset","ipc","isolation","myapp","myapp-async","tauri"}` 六协议注册齐全。页面渲染正常（用户确认）。修复：create 时种子协议集（`mod.rs:663-672`）+ 非阻塞 dispatch（`mod.rs:1065-1149`）。 |
| ohos | https-scheme | secure-context | HTTPS Scheme — Secure Context 验证 ✅ | **T0** | 同上；页面加载成功 | 1. 点 "HTTPS Scheme" 按钮（代码已自动执行探针，无需 DevTools）2. hilog 搜 `[https-scheme] isSecureContext=` 和 `crypto.subtle` | ① `[https-scheme] isSecureContext=true` ② `[https-scheme] crypto.subtle OK, bytes=32` ③ 不抛异常 | **2026-08-31 复验 PASS（上库前终验）**（同上）：`[https-scheme] isSecureContext=true` + `crypto.subtle OK, bytes=32`（两轮各一次），`location.href=isolation://localhost/`（首帧隔离层，属探针两段执行形态）。`cmd.rs:3033-3065` init script 自动执行探针→hilog ARKWEB-CONSOLE。最终验收门槛已过。 |
| ohos | https-scheme | external-https | HTTPS Scheme — 外部 HTTPS 不被误拦截 ✅ | **T1** | 同上 | 1. 点 "HTTPS Scheme" 按钮 2. hilog 搜 `[https-scheme] external fetch` | ① `[https-scheme] external fetch resolved`（不被误拦截） | **2026-08-31 复验 PASS（上库前终验）**（同上）：`[https-scheme] external fetch resolved: type=opaque status=0` @11:18:49.787——外部 example.com 走真实网络栈（opaque 是 no-cors 正常返回），拦截器只处理 tauri.localhost 不误伤外部 https。注：isolation 隔离层首轮探针有 `external fetch REJECTED: TypeError`（隔离上下文 CSP 拒绝，预期内），终判以 https 上下文的 resolved 行为准。 |
| ohos | https-scheme | subresource | HTTPS Scheme — 子资源 fetch/XHR 拦截 ✅ | **T1** | 同上 | 1. 点 "HTTPS Scheme" 按钮 2. hilog 搜 `[https-scheme] subresource fetch` | ① `[https-scheme] subresource fetch OK`（被 onInterceptRequest 拦截） | **2026-08-31 复验 PASS（上库前终验）**（同上）：`[https-scheme] subresource fetch OK: status=200 bytes=968` @11:18:49.177——子资源 fetch 被 onInterceptRequest 拦截返回内容。注：同轮 isolation 首帧有 `subresource fetch REJECTED: TypeError`（隔离层 CSP `default-src 'none'` 拒绝 connect，与 8-28 记录的 CSP 拒绝同源，预期内非拦截器失败）。 |

## 二十七、OHOS 适配 8 项功能 手动用例

> **背景**: openspec 8 项适配（clipboard/zoom flag、dialog error 降级、event 转发、monitor 真实值、dialog folder-picker、webview print、drag-drop）的手动验证。**2026-08-27 起约定：已由自动测试覆盖并验证的用例不保留在本文档**——monitor 刷新率用例（其测试步骤本身即"等 auto 运行"）由 `ohos-adapter.monitor.real-size`（auto，报告 #254 PASS）覆盖后移除，断言已收紧（连续两次调用 size 一致）；注：refreshRate 是 Rust `video_modes()` 字段，JS Monitor API 未暴露（name/size/position/workArea/scaleFactor）——2026-08-29 起新增 `probe_display_refresh_rate` 探针命令（经 `tauri::ohos::APP` 核心特权模式读 DisplayManager，与 tao `video_modes()` 同源）+ TestRunner「Display Refresh Rate」按钮，手动验证路径已补齐（见下表）。测试入口：TestRunner「OHOS Adapter Manual Tests」区按钮。
>
> **验证记录**: 2026-08-27 真机（HUAWEI MateBook Pro HAD-W32）：
> - monitor from-point **PASS**（3120×2080 物理像素，hilog 无 warn）
> - webview print **判据①②③全 PASS（判据③PDF 清理缺陷已修复并复验）**：2026-08-28 复验（pid 57908）点 Print 按钮→对话框弹出→`createPrintJob`+`startPrintJob jobId=1787906950767_156`→`handleCompletedJob`(5ms)+`removePrintJob success`；原始 temp PDF `wry_print_1787906950554.pdf` 复核时 cache 目录已无残留。**修复**（`WebviewPlugin.ets:2347`）：printPdf 加 `cleanup()` 闭包（`fileIo.unlinkSync`），覆盖 4 早退路径 + 3 终态事件（succeed 延 10s/fail/cancel）+ 120s 无条件兜底。**succeed 终态事件实测确投递**（修正前误判）：全量抓取（清缓冲+Debug级+关流控）后可见 `eventType 16: success pid [57908]` + `NapiCallFunction success` + `evaluate-script` 桥接调用（notifyPrintState 副作用，铁证），`PrintTask 'succeed': job submitted` 那行在 hilog socket 丢弃的 25 行中（`write socket failed, 25 line(s) dropped!`）。故 succeed 10s 延迟 cleanup 命中、是主清理路径，120s 兜底是双保险非唯一路径。旧缺陷（273KB 残留）根因=清理逻辑只在遗留路径 `DefaultWebview.ets printPage`、桥接路径 `WebviewPlugin.printPdf` 从不删文件（属 [[bridge 重构丢失注入点]] 同族），现已闭环。
> - event start-resumed **转发链 PASS、按钮判据不适用**：hilog `[RunEvent] Resumed` 在切前台瞬间触发（20:27:31.033）证明 Rust 转发正确；但按钮监听 `tauri://resumed` 永远 FAIL——**该事件在所有平台都不存在**（TauriEvent enum 无 resumed 成员，tauri core 从不向 JS emit RunEvent::Resumed），是按钮设计缺陷非适配缺陷。建议按钮改走 Rust probe 或标注平台语义。
> - save-state 用例已移除（无法真机触发系统内存回收；代码路径保证 tao mod.rs:668-673 `debug!` drop，无 warn、不转发 Event，定性无验证价值）。
> - dialog error-degrade **PASS**（按钮显示说明信息 ×2，无崩溃；该函数 Windows-only，OHOS 分支 log::error! 不 panic）。
> - clipboard OFF/ON **PASS**：OFF 窗口选中文本 Ctrl+C 后粘贴，剪贴板内容不变（拦截生效）；ON 窗口复制粘贴正常（2026-08-27 用户确认）。
> - clipboard 默认值翻转 **PASS**（2026-08-29）：主窗口（未显式设置 clipboard）启动日志 `setWebviewFlags windowId=0 clipboard=true`，真实键盘 Ctrl+C 复制正常（manual_tests T1 回归修复，用户确认）。§27 OFF 用例在翻转后**真机回归 PASS**（2026-08-29 用户确认）：显式 `false` 走新增的 `disable_clipboard_access()`，OFF 窗口拦截仍然生效。
> - zoom OFF/ON **PASS**：OFF 窗口 Ctrl+=/-/0 页面缩放不变（拦截生效）；ON 窗口缩放/重置正常（2026-08-27 用户确认）。
> - **2026-08-31 上库前终验（全 9 例复验）**（3QC0124C11000038，pid 17693）：即点即验 4 例（monitor 边界 ALL PASS / refresh_rate 60Hz+rAF~58 自洽 / dialog 降级无 crash / Resumed hilog 判据成立）+ 弹窗 4 例（clipboard OFF/ON、zoom OFF/ON）+ print 1 例（cancel 终态路径，临时 PDF 零残留）全 PASS，逐例证据见表内备注。**新定性**：Ctrl+0 在 OHOS 无 ArkWeb 原生缩放重置绑定（事件链完整送达、透传后 webview 不响应，hilog keyCode:2000 实抓），属平台语义非适配缺口（**已被下方 2026-12-15 更正取代**），zoom 两例预期已修订；其余预期描述与本轮实测一致（start-resumed 判据改 hilog、refresh_rate"~120"措辞已修正）。
>
> **§二十七 结论**：8 例全 PASS（save-state 已移除；2026-08-31 终验 9 例复验全 PASS）。webview print 判据③临时 PDF 清理缺陷已修复并复验通过（`WebviewPlugin.ets:2347` printPdf cleanup 闭包：succeed 延 10s 命中主清理路径 + fail/cancel 即删 + 120s 无条件兜底双保险；succeed 路径 8-28 实测、cancel 路径 8-31 实测，3 终态分支均覆盖）；start-resumed 按钮监听 `tauri://resumed` 的判据设计缺陷已注明（事件在所有平台都不存在，Rust 转发本身正确）。**2026-12-15 更正**：zoom Ctrl+0 现由注入的 `zoom-hotkey.js` 处理（flag=true），原「ArkWeb 平台无绑定」定性仅适用于无 JS 注入的情形；引擎键盘组合缩放因延迟相对步进会与 polyfill 绝对目标叠加（偶发 144%/回弹），已在 API 22+ 构建分支固定 `.zoomControlAccess(false)` 关闭（API 15–21 无此属性，见 §二十七 zoom flag-on 行与 spec Known Limitations），zoom 两行预期同步修订。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | monitor | from-point | monitor_from_point — 边界判定 ✅ | **T1** | 应用已启动，进入 Tests 页面 | 1. 点击 "monitorFromPoint (边界测试)" 按钮 2. 查看输出的五行边界判定结果 3. hilog 确认 `monitor_from_point` 无 warn 日志 | ① 显示 monitor size（DisplayManager 物理像素） ② 屏内坐标（含 w-1,h-1 右下角）返回 `Some(primary)` ③ 屏外坐标（-1/99999/w,h）返回 `None` ④ 按钮结果为 ALL PASS ⑤ 无 warn | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：hilog 10:51:53.717-819 实锤五行判定 `(100,200)`✅ / `(3119,2079)`✅ / `(3120,2080)`✅ / `(-1,0)`✅ / `(99999,0)`✅ + `ALL PASS ✅`，`monitor size: 3120x2080`，104ms 完成，无 warn。OHOS 单显示器，边界判定 `0<=x<w && 0<=y<h`（半开区间）；JS API `monitorFromPoint` 经 `core:window:allow-monitor-from-point` 权限直接调用，desktop 形态命令已注册 |
| ohos | monitor | refresh-rate | display_refresh_rate — 刷新率探针 ✅ | **T1** | 应用已启动（OHOS 设备） | 1. 点击 "Display Refresh Rate" 按钮 | ① 返回 `refresh_rate=<N> Hz`（N 以设备**当前屏幕模式**为准，面板峰值规格不代表当前刷新率） ② rAF 实测帧率与上报值同数量级 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：`refresh_rate=60 Hz` + rAF 实测 `~58 fps` 同量级自洽（probe 与 NDK DisplayManager 同源，读的是当前模式真值）。注：旧版预期写 "~120" 是面板规格假设——本机当前屏幕模式即 60Hz，实测与探针一致，已修正措辞。探针命令 `probe_display_refresh_rate` 走 NDK 直连（DisplayManager），非 bridge 插件；JS Monitor API 无 refreshRate 属上游全平台语义 |
| ohos | webview | print | WebView 打印 — 系统打印对话框 ✅ | **T0** | 应用已启动；页面已加载（onPageEnd）；进入 Tests 页面 | 1. 点击 "WebView Print" 按钮 2. 观察系统打印对话框 3. 检查临时 PDF 清理（hilog 搜 `print`） | ① 弹出系统打印对话框 ② 打印任务提交后 `log.info('print: job submitted')` ③ 临时 PDF 文件清理（`fileIo.unlinkSync`） ④ 页面未加载时返回 Err | **2026-08-31 复验 PASS（上库前终验，cancel 终态路径）**（3QC0124C11000038，pid 17693）：11:08:33 按钮触发 `window.print()` → 11:08:34.8 spooler 收到 `wry_print_1788145713764.pdf` → 对话框弹出、用户**取消** → `Notify Spooler Closed for canceled` jobId=1788145713907_979 + spooler `start deleting pdf cache`；app cache 目录复检 `wry_print_*` **零残留**（旁证：11:09:30 病毒扫描回访该路径 errno=2 文件已不存在）。succeed 终态路径 8-28 已复验，本次补齐 cancel 路径，cleanup 闭包 3 终态分支均实测覆盖。`@ohos.print` + `createPdf` 降级 |
| ohos | event | start-resumed | MainEvent::Start → Event::Resumed 转发 ✅ | **T0** | 应用已启动 | 1. 点 `RunEvent::Resumed` 按钮（监听 tauri://resumed）2. 按 Home 键将应用切到后台 3. 从最近任务列表切回应用 4. 看按钮结果（30s 内 PASS/FAIL） | ① **判据以 hilog 为准**：切回时 hilog 见 `NotifyAfterLifecycleResumed` + `[RunEvent] Resumed`（Rust 转发正确）；按钮本身**确定性 FAIL**——`tauri://resumed` 在所有平台都不存在（TauriEvent enum 无 resumed 成员，core 从不向 JS emit），属按钮设计缺陷非适配缺陷 ② hilog 无 `warn: TODO: forward onStart` ③ 与 SurfaceCreate/Resume 的重复 Resumed 可接受（幂等） | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：按钮按预期 FAIL（`did not fire within 30s`，30.7s 完成，设计性）；hilog 判据成立：10:52:21.589 切前台 → `NotifyAfterLifecycleResumed: in` → `[RunEvent] Resumed` @10:52:21.591，Rust 转发链正确。预期①原文"按钮显示 PASS"与实测/头部记录矛盾，已改为 hilog 判据。tao `MainEvent::Start`（SHOWN）转发为 `Event::Resumed`；按钮自动监听 30s |
| ohos | clipboard | flag-off | with_clipboard(false) — 拦截 Ctrl+C ✅ | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Clipboard OFF" 按钮 2. 在弹出的测试窗口选中文本 3. 按 Ctrl+C 4. 在输入框 Ctrl+V 粘贴 | ① 剪贴板内容**不变**（未复制） ② hilog 无错误 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：11:07:34.602 `Test webview created with clipboard=false`（133ms），OFF 窗口选中文本 Ctrl+C 后粘贴为旧内容（用户确认），hilog 无错误。ArkUI `onKeyPreIme` 拦截 CLIPBOARD_ACCELERATORS（MainPage/FloatPage 双路径） |
| ohos | clipboard | flag-on | with_clipboard(true) — 正常复制 ✅ | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Clipboard ON" 按钮 2. 在弹出的测试窗口选中文本 3. 按 Ctrl+C 4. 在输入框 Ctrl+V 粘贴 | ① 剪贴板内容**已更新**（复制成功） | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：11:07:52.122 `Test webview created with clipboard=true`（40ms），复制粘贴新内容正常（用户确认）。ArkWeb 原生处理（flag=true 不拦截） |
| ohos | zoom | flag-off | with_zoom_hotkeys(false) — 拦截 Ctrl+= ✅ | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Zoom OFF" 按钮 2. 在弹出的测试窗口按 Ctrl+= 3. 按 Ctrl+- 4. 按 Ctrl+0 | ① Ctrl+= / Ctrl+- 页面缩放**不变** ② hilog 无错误 ③ Ctrl+0 无可见差异属预期（onKeyPreIme 拦截消费组合键；引擎键盘组合缩放已在 API 22+ 固定关闭，见 flag-on 行） | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：11:08:12.225 `Test webview created with zoom_hotkeys=false`（38ms），Ctrl+=/- 缩放不变（用户确认）；11:08:17.522 实抓 `keyCode:2000`（数字 0）down/up 送达——**Ctrl+0 组合事件正常到达且被 onKeyPreIme 拦截**（2026-08-31 当时实现：`accelerator_matcher.ets:160` 含 `'0'`，`onKeyPreIme` 拦截 `ZOOM_HOTKEY` 常量；#63 后现行实现为 `plugins/menu/src/main/ets/accelerator_matcher.ets:264` 的 `matchesZoomShortcut` 与 `plugins/webview/src/main/ets/WebviewWindowBinding.ets` 的 `matchesZoomKey`，无 `ZOOM_HOTKEY` 常量）。**2026-12-15 修正确认**：引擎键盘组合缩放已在 openharmony-ability `plugins/webview/src/main/ets/WebviewBuilder.ets`（约 870 行）的 API 22+ 构建分支固定 `.zoomControlAccess(false)`（见 flag-on 行说明），本行拦截语义不变，调试版实测 Ctrl+=/- 后 `visualViewport.scale` 恒 1.0。 |
| ohos | zoom | flag-on | with_zoom_hotkeys(true) — 正常缩放 ✅ | **T0** | 应用已启动，进入 Tests 页面 | 1. 点击 "Zoom ON" 按钮 2. 在弹出的测试窗口按 Ctrl+= 3. 按 Ctrl+- 4. 按 Ctrl+0 | ① Ctrl+= 放大一档（20%，`visualViewport.scale` 1.0 → 1.2）② Ctrl+- 缩小回落 ③ Ctrl+0 重置为 1.0——**由注入的 `zoom-hotkey.js` 执行**（2026-12-15 更正：原「OHOS 不适用」仅适用于无 JS 注入的情形；引擎键盘组合缩放已在 API 22+ 固定关闭，不再是缩放执行者） | **2026-12-15 复验 PASS**（3QC0124C11000038，调试版）：Ctrl+= → vvs=1.2 → Ctrl+- → vvs=1.0，连续多轮与双页面监测轮次（每轮两个页面各读一次缩放值）零异常。**机制更正与根因**：Tauri 注入的 `zoom-hotkey.js` 按绝对目标调用 `set_webview_zoom`；而 ArkWeb 引擎收到 Ctrl+=/- 后会以**相对步进且延迟落地**的方式再缩放（hilog `HandleZoomEventWithInput`/`ContentsZoomChange`），延迟步进叠加到 polyfill 的绝对目标上即偶发回弹/多放一档（放大落到 144%、Ctrl+- 后停 120%）。修复=在 openharmony-ability `plugins/webview/src/main/ets/WebviewBuilder.ets`（约 870 行）Web 组件构建处（API 22+ 分支）固定 `.zoomControlAccess(false)` 关闭引擎键盘组合缩放；`.zoomAccess(true)` 保留手势与 `zoom()/zoomIn()/zoomOut()` 程序化缩放。flag=true 时在 API 22+ OHOS desktop 上 polyfill 是唯一缩放执行者（含 Ctrl+0 重置；移动端无 polyfill 且引擎组合在 API 22+ 已关闭 → 零缩放；API 15–21 引擎路径仍开启，存在叠加风险）；flag=false 时 JS 不注入、onKeyPreIme 拦截。旧定性「ArkWeb 原生无 Ctrl+0 绑定」不再适用。 |
| ohos | dialog | error-degrade | dialog::error() 降级 — 不 panic ✅ | **T1** | 应用已启动；进入 Tests 页面 | 1. 点击 "Dialog Error (degrade)" 按钮 2. 查看 hilog 搜 `dialog::error` | ① 按钮显示说明信息（该函数仅 Windows 运行时调用） ② OHOS 分支为 `log::error!` 不 panic ③ 应用不崩溃 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：按钮输出 `dialog::error() is an internal runtime function.` 说明文字，1ms 完成，无崩溃（用户视觉+hilog 双确认）。`log::error!` 替代 `unimplemented!()`；实际运行时不触发（仅 Windows 调用） |

---

## 二十八、Window Ignore Cursor Events（窗口事件穿透）手动用例

> **背景**: Tauri `Window::set_ignore_cursor_events(ignore)` 在 OHOS 映射到 `ohos.window.setWindowTouchable(!ignore)`（`ignore=true` 穿透 ↔ `touchable=false` 不消费事件，取反在 tao 层）。**桥接走 WindowClient（plugin-window `set_window_touchable`，"set-touchable" typed bridge call）**，tao 层 `runtime.spawn` fire-and-forget 不等结果（防主线程死锁模式）；失败仅 hilog warn，不反向通知 Rust。
>
> **API 版本矛盾（待真机定论）**: 本地缓存文档标注 setWindowTouchable API 9+/12+，但华为官方智能问答确认为 **API 15+（HarmonyOS 5.0.0+）**。tauri api demo 默认 `compatibleSdkVersion = API 12`。若设备 API < 15，`win.setWindowTouchable` 为 undefined → ArkTS 同步抛 TypeError → 被 ArkHelper `safeLogError` 捕获，**不闪退**，仅穿透不生效。真机验证设备实际 API level 为定论步骤（design R5）。
>
> **测试入口**: `examples/api` 应用 → Tests 页面 → Manual Tests 区域 → `setIgnoreCursorEvents (3s toggle)` 按钮（smoke：toggle true→false 验证 TSFN 桥接 + 3s 穿透观察）。完整穿透验证需手动创建 Float overlay 子窗口（见 T0 用例）。
>
> **日志监控**: `hdc shell hilog | grep -iE "setWindowTouchable|WindowManager"`
>
> **验证记录**: 2026-08-27 真机（HUAWEI MateBook Pro HAD-W32，API 23）通过。新增专用按钮 `Overlay Ignore Cursor (穿透, §二十八)`（TestRunner）：`create_transparent_window` 创建 800×600 透明 Float 子窗口（label `manual-ignore-cursor-overlay`，WMS id 239）→ 子窗口 `setIgnoreCursorEvents(true)` → hilog 实锤 `WMSEvent SetTouchable: id:239, 0`（穿透生效），T0 点击穿透 + T1 hover 穿透视觉确认（下层主窗口按钮可点、hover 高亮正常）；30s 定时恢复 `SetTouchable: id:239, 1` 正常。设备 API 23 ≥ 15，T1 落在分支①（单 setWindowTouchable 足够，无需 hitTestBehavior fallback 与版本守卫）。穿透期间 overlay 自身 UI（含 "✕ Close" 链接）不可点击为**预期内**——窗口级 touchable=false 使整个窗口（含内部 webview）不消费事件，跨平台一致语义；恢复入口必须在其他窗口/定时器（本按钮即 30s 自动恢复）。
>
> **新发现缺陷（关闭生命周期，2026-08-28 已修复）**: overlay 的 "✕ Close" 链接走 `WebviewPlugin.ets` onLoadIntercept → `onCloseWindow` → `WindowManager.destroyWindow()`，ArkTS 侧直接销毁子窗口但不通知 Rust/tauri manager 摘除条目。后果：① `getAllWebviews()` 仍含已关闭 webview → `getByLabel` 返回僵尸句柄 → 同 label 重建被跳过（再次点击按钮无法创建新窗口）；② 对僵尸窗口的任何 window op（set-touchable 等）报 `Unknown OS sub-window '1' for this plugin instance`。
>
> **根因（深两层）**：① `WebviewPlugin.onCloseWindow` 回调调 `WindowManager.destroyWindow` 前漏调 `notifyWindowClose`（FloatPage × 按钮/aboutToDisappear 路径本有，但 close-window URL 路径漏）；② **更深的真根因**：`ProcessInitializer.initialize()` 从未 `AppStorage.setOrCreate(NATIVE_MODULE_STORAGE_KEY, ...)`，导致全仓所有 `AppStorage.get(NATIVE_MODULE_STORAGE_KEY)` 读取方（FloatPage × 按钮/aboutToDisappear、menu.ets closeWindow、NativeAbility windowStatusChange seed）恒 undefined → hilog 报 `NAPI notifyWindowClose not available` → notifyWindowClose 从未真正调用 → Rust drain 队列恒空 → tauri manager 残留僵尸条目。
>
> **修法（2026-08-28 落地验证通过）**：① `ProcessInitializer.ets` initialize 末尾补 `AppStorage.setOrCreate(NATIVE_MODULE_STORAGE_KEY, this.nativeModules[0])`（一处写入修复所有读取方）；② `WebviewPlugin.ets` onCloseWindow 在 destroyWindow 前补 notifyWindowClose（镜像 FloatPage × 按钮模式）。真机 hilog 实锤 `WebviewSurface: onCloseWindow: destroying windowId=1` + `FloatPage: Window 1 close notified via NAPI (system close)`（不再 not available）；windowId 递增 1→2→3 同 label 反复创建关闭全正常。详见 memory `ohos-appstorage-native-module-never-set`。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | ignore-cursor-events | touch-passthrough | setIgnoreCursorEvents(true) 触摸穿透 ✅ | **T0** | 应用已启动；已创建一个 Float 子窗口叠在主窗口上方（如透明 overlay）；设备 API ≥ 15 | 1. 在 overlay 子窗口上调用 `setIgnoreCursorEvents(true)` 2. 用手指/鼠标点击 overlay 覆盖区域 3. 观察主窗口是否收到点击 4. hilog 搜 `setWindowTouchable` 5. 调 `setIgnoreCursorEvents(false)` 恢复 | ① 点击穿透到下层主窗口（overlay 不消费触摸/鼠标事件）② hilog 输出 `setWindowTouchable: window N touchable=false`（debug）③ `setIgnoreCursorEvents(false)` 恢复后 overlay 重新消费事件 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：两轮 overlay（WMS id 647/648）hilog 实锤 `WMSEvent SetTouchable: id:647,0 → 30.0s → :1` / `id:648,0 → 30.0s → :1` 开/恢复配对；点击穿透下层按钮响应（用户视觉确认）；两次不同 WMS id 创建正常、全程无 Unknown OS sub-window（8-28 僵尸修复保持有效）。`ignore=true` ↔ `touchable=false`（tao 层取反）；fire-and-forget，Rust 返回 Ok 不代表 ArkTS 成功，以 hilog + 视觉为准 |
| ohos | ignore-cursor-events | hover-passthrough | setIgnoreCursorEvents hover 穿透 + API 版本 ✅ | **T1** | 同上 | 1. overlay 调 `setIgnoreCursorEvents(true)` 2. 鼠标悬停 overlay 覆盖区域 3. 观察下层主窗口的 hover/光标交互是否生效 4. 若 hover 不穿透，确认触摸仍穿透 5. 确认设备 API level（`hdc shell param get const.ohos.apicomversion` 或 deviceInfo.sdkApiVersion） | ① **API ≥ 15 且 hover 穿透**：单 setWindowTouchable 足够 ② **hover 不穿透但触摸穿透**：需追加组件级 `hitTestBehavior(HitTestMode.Transparent)`（参考 R72 drag-drop-overlay，task 4.3）③ **API < 15**：hilog 输出 `setWindowTouchable failed: ...`（TypeError），穿透完全不生效，需在 WindowManager 加 `deviceInfo.sdkApiVersion >= 15` 版本守卫静默跳过 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，API 23 ≥ 15，落在分支①）：穿透期间下层按钮 hover 高亮正常（用户视觉确认），单 setWindowTouchable 足够、无需 hitTestBehavior fallback。真机为定论（design R1/R5）；hover fallback 走 task 4.3；版本守卫属底层仓（openharmony-ability）职责，不加在 tao 层 |


<!-- §二十九（OHOS 初始化链 init-chain）已于 2026-08-27 移除：3 个用例（window/menu/tray T0）全部由自动测试 `ohos-init.chain.window-menu-tray`（ohos-init.ts，side-effect 类别）覆盖并真机验证（2026-08-27 报告 #255 PASS）。回归签名（not initialized / not installed / client not initialized）已内嵌为 INIT_BREAK_PATTERNS 断言，判据强于原手动 hilog grep（grep 会被无关来源的 "not installed" 日志误伤——如 huawei-account 注册缺陷）。节号保留空缺以维持既有交叉引用。 -->

## 三十、OHOS Gap 补测（notification 触发/updater）手动用例

> **背景**: 测试覆盖率分析发现的零覆盖缺口补测。自动测试位于 `examples/api/src/lib/tests/ohos-gap.ts`。**2026-08-27 起约定：已由自动测试覆盖并验证的用例不保留在本文档**——os 插件（type/family/arch/eol/exeExtension/version/locale/hostname，断言已收紧为 OHOS 精确值）与 clipboard（writeHtml/clear/round-trip）共 4 个用例从本节移除，证据见自动测试报告（2026-08-27 真机 289 例标准集 #256-269 全 PASS）。本节仅保留无法自动化的部分：通知回调**触发**（register 路径已自动化）与 updater check（环境前置条件无法满足，仅手动占位）。
>
> **版本兼容策略**: 任务1（os.version/locale、clipboard writeHtml/clear 实现）已落地（2026-08-27 验证：os.version 真实版本号非 0.0.0 占位，clipboard 三项 PASS）。
>
> **验证记录**: 2026-08-27 真机（HUAWEI MateBook Pro）：① os 七项 + clipboard 三项 auto 全 PASS（报告 #256-269），按上述约定移出本节；② onAction 触发（T0）随 §三十二 4/4 验证通过（同一按钮）；③ onNotificationReceived 触发（T1）2026-08-27 补按钮 `Send & Listen (onNotificationReceived)` 后真机验证：注册/发布链路正常（`registerListener` ok=true、`notify→show` ok），两轮 15s 窗口回调均未触发（fired=false）——**定性平台限制**：华为官方确认 `notificationManager.subscribe` 为 `@systemapi`，需 `ohos.permission.NOTIFICATION_CONTROLLER`（system_basic 级，三方不可申请），三方应用无法订阅"通知到达"事件；插件设计注释"registration succeeds but no events will be delivered"与实测一致，按用例预期②"记录形态"判定通过；④ updater check 维持占位——需 AppGallery 发布环境，且当日实锤 `UpdaterBridgePlugin` Rust 侧未注册（连带缺陷，见 §三十一 验证记录）。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | notification | onAction/trigger | onAction 触发 — 展开通知点 Action 按钮 ✅ | **T0** | 应用已启动；通知权限已授予；进入 Tests 页面 | 1. 点 Notification Manual Tests 区 `Send With Action Button (onAction)` 按钮 2. 下拉通知栏，展开 "Action 手动测试" 通知 3. 点击 "Tap Me" Action 按钮 4. 等待回调（热启动即时；冷启动需先杀进程，见 manual_tests §三十二） | ① console 输出 `[onAction] fired (N): {…}`（manualResult 显示 actionId === "manual-action" ✅）② 回调 payload 含 action id | **2026-08-31 复验 PASS（上库前终验，随 §三十二 同按钮）**（3QC0124C11000038）：回调实际触发两次、actionId='manual-action'（用户 UI 确认）。manual 类别；回调触发依赖真机通知交付；2026-08-27 已补专用手动按钮（原引用的 `onAction trigger (manual)` autotest 按钮不存在——manual 类别被 Run All 过滤且无独立运行入口） |
| plugin | notification | onNotificationReceived/trigger | onNotificationReceived 触发 — 发送后回调 ✅ | **T1** | 同上 | 1. 点 Notification Manual Tests 区 `Send & Listen (onNotificationReceived)` 按钮（2026-08-27 补齐：原引用的 `onNotificationReceived trigger (manual)` autotest 按钮不存在——manual 类别被 Run All 过滤且无独立运行入口）2. 等待最多 15s 3. 观察 console 区输出 | ① console 区输出 `onNotificationReceived manual: fired=false`（当前设备实测原文）② fired=false 为最终态，回调永不触发 ③ 通知栏可见 "onNotificationReceived 手动测试" 通知（sendNotification 链路 OK，与回调缺失无关）④ manualResult 区文案随源码版本而异（当前源码 L2497 为 `⏳ 15s 内未触发 onNotificationReceived 回调（OHOS 平台限制…记录形态）`，重建部署后应与此一致） | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 17693）：registerListener ok → 通知 id=9002 送达通知中心（sceneboard `onConsume __…com.tauri.api__9002`）→ 两轮 15s 窗口均 `⏳ …未触发…（OHOS 平台限制…记录形态）`，fired=false 最终态、manualResult 文案与当前源码逐字一致。**平台限制（2026-08-28 源码核实定论）**：OHOS 无三方可用的"通知到达"订阅 API——`notificationManager.subscribe` 为 `@systemapi`（需 `ohos.permission.NOTIFICATION_CONTROLLER`，system_basic 级，三方不可申请），故插件实现根本未 subscribe（`Plugin.ets:633` 注释："no corresponding OHOS subscription API; registration succeeds but no events will be delivered"），注册仅记 listener channel 无事件源驱动，fired=false 即最终态、不可避免。非缺陷、非待修。对照：actionPerformed 有驱动源（EntryAbility.handleNotificationAction，WantAgent 冷启动/onNewWant 热启动），故 §32 onAction T0 真 PASS。 |
| plugin | updater | check | updater.check — AppGallery 更新检查 ✅ | **T1** | 设备可连 AppGallery（场景②无需上架；场景①另须商店已发布更高版本） | 1. 启动应用触发 `plugin-updater.check`（启动探针或页面按钮）2. 查看 console/hilog 输出 | ① **无更新（当前真机常态场景）：`check()` 必须返回 `Ok(None)`**——Rust 侧 `CHECK_NONE no update available`，hilog 佐证 AppGalleryService `checkAppUpdate finish, errCode = 0` + `UpdaterPlugin.ets: No update available` ② 有新版本（须上架 AppGallery）：返回 `Ok(Some(Update))` ③ 仅链路级故障（plugin not installed/桥接失败）允许 Err；**任何反序列化类 Err（如 StringExpected）一律判 FAIL** | **2026-09-08 断言收紧并纠正 8-31 误判**：旧预期②"无 AppGallery 源时 reject（预期）"过宽——当时 `check() rejected: StringExpected … UpdaterCheckResponse.body` 被记为合法 reject 而判 PASS，定性错误；该错实为 napi-derive-backend-ohos 1.2.0 派生缺陷（`Option<String>` 字段被派生按 `String` 转换，ArkTS 类实例显式送 `body:null` 即爆；属性缺失时派生恰好跳过转换，故其他 Option 字段桥接类型未暴露）。修复 = openharmony-ability 0fef6d0 手写 `BridgeNapiType::from_bridge_value`（显式 turbofish+flatten，present-null/缺失/undefined 三态通吃）。**收紧后真机复验 PASS（2026-09-08，com.tauri.api，无更新场景）**：返回 `Ok(None)`（`UPDATER-PROBE CHECK_NONE no update available`），全链 AppGalleryKit `checkAppUpdate errCode=0`——Tier-1 链路（Rust facade→桥接→UpdaterPlugin.ets→checkAppUpdate）完整闭环。历史有效结论保留：**UpdaterBridgePlugin 漏注册缺陷已修复验证（2026-08-28）**（updater 插件 `.setup()` 闭包 register_plugin 后错误从 `not installed for 'api_lib'` 变为走到真实业务路径）；**updater config null panic 已修**（tauri.conf.json 加最小 `"updater":{"pubkey":""}`，endpoints default 空 pubkey 必填故补空串；只影响 OHOS，桌面不注册 updater 不读此配置）。场景①真实弹窗流/download_and_install 与"返回 Update 对象"仍须上架环境（Tier-2 官方约束：本地版本低于商店版本+签名一致；不支持邀请测/公测；模拟器不支持，Phone/Tablet/PC-2in1 支持） |
| plugin | updater | show-appgallery-update-dialog | showAppGalleryUpdateDialog — AppGallery 更新对话框 ✅ | **T1** | 应用已启动；设备可连 AppGallery | 1. 点 Process & Updater Manual Tests 区 `showAppGalleryUpdateDialog() (AppGallery dialog)` 按钮（2026-11-10 B 批补齐按钮） 2. 观察系统弹窗 | ① **已上架环境**：AppGallery 原生更新对话框弹出（含更新/下载入口，或无更新提示），对话框关闭后 JS promise resolve ② **未上架 dev 签名环境（本机常态）**：`updateManager.showUpdateDialog` 按契约返回 `SHOW_DIALOG_FAILURE(1)`（SDK 枚举 `@hms.core.appgalleryservice.updateManager.d.ts` 仅 SUCCESS=0/FAILURE=1 两值，无细分因），reject 干净回传 JS 即链路端到端通 ③ reject 的具体码须记录 | **2026-11-10 复验 PASS（按契约拒绝分支，用户拍板）**（3QC0124C11000038，pid 11964）：console-log.txt + ARKWEB-CONSOLE 双源 `promise rejected: Error: showUpdateDialog returned failure code: 1`（10:48:17，耗时 1123ms）；hilog 实证桥 action `ohos.updater/downloadAndInstall`（tauritest call_raw 10:48:16.605）→ ets `updateManager.showUpdateDialog` 真实调用；未弹对话框成因=com.tauri.api 本地签名未上架 AppGallery（旁证：本机 updater.check 恒 Ok(None)，见上行 check 行备注）。对齐 #237 诚实契约裁定与 §二十二 documented-error 负向形态先例；对话框弹出形态（分支①）待上架环境。2026-11-10 B 批新增（SOW 质量加固 Phase B，S6-150；Rust 命令 lib.rs show_app_gallery_update_dialog 已注册，JS 面 `@tauri-apps/plugin-updater` showAppGalleryUpdateDialog）。与上行 check 场景独立：对话框直开不依赖 check() 返回 Update 对象 |

---

## 三十一、OHOS 移动原生插件（barcode/biometric/geolocation/haptics/nfc/huawei-account）手动用例

> **背景**: 任务3 新适配的 5 个移动原生插件 + huawei-account 集成。UI 交互类流程无法自动化，自动测试仅覆盖安全子集（`examples/api/src/lib/tests/ohos-mobile-plugins.ts`：biometric.status / nfc.is_available / barcode.check_permissions / geolocation.check_permissions / haptics.selection_feedback 路由冒烟）。本节为 UI 绑定流程的手动用例。
>
> **前置**: 集成落地后重新构建部署（5 插件已注册到 examples/api lib.rs OHOS builder 链；entry module.json5 已声明 VIBRATE/LOCATION/APPROXIMATELY_LOCATION/CAMERA/ACCESS_BIOMETRIC 权限；ACCESS_BIOMETRIC 为 2026-08-29 补声明）。测试入口：TestRunner「Mobile Native Plugins Manual Tests」区按钮（2026-08-27 补齐：Barcode Scan / Biometric Authenticate / NFC / Haptics / Huawei Account；geolocation 两按钮在「Geolocation Manual Tests」区）。
>
> **验证记录**: 2026-08-27 真机（HUAWEI MateBook Pro HAD-W32，pid 17635）点击前 5 个按钮实测，逐项「设备问题 / 代码问题」判定（hilog 全链路证据）：
>
> - **barcode scan（T0）— 平台形态限制，非代码缺陷（2026-08-28 定位完成）**。权限链完整通过：check_permissions → request_permissions → 系统弹窗 → selfPermissionStateChange settle（3.1s，轮询 attempt=0，§三十二权限竞态修复在此同样生效），camera=granted。scan 本身失败：首次 `code=1000500001 Internal error`；第二次进到 HMS ScanFrameworkUIServiceExtension（SetInputOptions/ExecuteStartScanCenter 均执行）后 UIExtension 启动失败 `errorCode=1011, name=start_ability_fail`。**根因已确认**：我方用 `@kit.ScanKit` 的 `scanBarcode.startScanForResult`（默认界面扫码，`Plugin.ets:95`），该能力（及 `detectBarcode`/`customScan`）**官方明确不支持 PC/2in1 形态**（仅 Phone/Tablet/Wearable），系统无法在桌面形态拉起 `ScanUIExtAbility` 这个 UIExtensionAbility → 1011；首次 1000500001 同源（框架服务初始化在不受支持形态上失败）。我方 context/Want/CAMERA 权限声明均正确，失败在华为框架内部。验证需切 phone/tablet 形态真机或模拟器。建议（体验优化非功能修复）：scan 命令对 desktop 形态前置 reject 返回明确错误，避免触发无意义调用链。
> - **biometric（T0）— 权限缺失已修复 + 认证链路已通 + widget context 缺陷已修复验证通过（2026-08-29 mobile 真机）**。三层递进定位：
>   1. **权限缺失（已修）**：desktop/mobile 两形态 `module.json5` 均漏声明 `ohos.permission.ACCESS_BIOMETRIC`（system_grant/normal 级，HAR 模块无权声明，须 entry 模块声明）。修复前 status 查询 FACE/FINGERPRINT 均 `errCode:201`（权限拒绝）→ `isAvailable:false`。补声明后 201 消失。注：`biometric/src/main/module.json5`（type:har）层 ArkTS 静态检查器仍提示「需申请 ACCESS_BIOMETRIC」是**无害警告**——HAR 无权声明权限，检查器无法跨模块感知 entry 声明，运行时以 entry module.json5 为准。
>   2. **设备未录入（用户侧）**：权限生效后 FINGERPRINT 查询变 `errCode:12500010`（FINGERPRINT_AUTH_NOT_ENROLLED 未录入指纹），FACE 变 `12500005`（FACE_AUTH_NOT_ENROLLED）。用户录入指纹后 FINGERPRINT `result=0, errCode=0`（指纹可用）。
>   3. **认证 widget context 缺陷（已修，2026-08-29 真机验证通过）**：原缺陷——`getUserAuthInstance`/`start` 均 `result=0`（实例创建成功），但 `BeginWidgetAuth has context: 0` → `AuthWidget fail, ret:8` → 弹窗不出现。根因双层：
>      - **层一 uiContext 未注入（已修）**：API 10+ 设备 `getUserAuthInstance` 走 V10 widget 认证模式（`BeginWidgetAuth`/`AuthWidget`），`widgetParam.uiContext` 字段（`@since 18`，类型 `Context`，控制 modal-application 模式）未传 → `has context: 0`。biometric 是 tauri-cli 模板生成的 `extends Plugin`（`@tauri/app` 基类），`Plugin` 基类已持 `UIAbilityContext`（`this.context`，由 `PluginManager.setContext` 注入），而 `UIAbilityContext extends Context` 直接满足 `widgetParam.uiContext?: Context` 字段。修法：`doAuthenticate` 设 `widgetParam.uiContext = this.context`。修复后日志 `widgetParam has uiContext` + `widgetParam has valid uiContext` + `has context: 1` + `GetUserAuthInstanceV10 SUCCESS`。
>      - **层二 authType 组合不合法（已修）**：仅修 uiContext 后 `has context:1` 但仍 `AuthWidget fail ret:8` + `check permission and auth widget param failed` + `authType check fail:0`。根因：widget 认证 `authParam.authType` **只接受单一生物认证类型**，原代码传 `[FACE, FINGERPRINT]` 两种（`authTypeSize:2`）被拒。华为官方确认 widget 控件一次只展示一种生物认证方式，不能同时传两种。修法：`doAuthenticate` 先 `getAvailableStatus` 探测设备支持类型（复用 `doStatus` 逻辑），优先 FACE 其次 FINGERPRINT，只传单一 `authType: [authType]`（`authTypeSize:1`）。修复后 `BeginWidgetAuth authTypeSize:1` + `UserAuthInstance::start result:0 ret:0` + 指纹弹窗出现 + 用户认证 `✅ resolve（认证成功）`（1764ms）。
>      - status 链路（V9 getAvailableStatus）与 authenticate 链路（V10 widget）均已全通。
> - **nfc（T1）— 设备侧，符合预期**。is_available 真实查询 `nfcController.isNfcAvailable()` 返回 false（PC 无 NFC 读卡器）；scan 按文档化设计决策 reject（tag 发现需 Ability 级 ACTION_TAG_DISCOVERED intent 集成），报错含能力说明，属预期行为。
> - **haptics（T1）— 设备侧，符合预期**。4 命令（vibrate/impact_feedback/notification_feedback/selection_feedback）全部真实调到 vibrator，被拒 `Device operation failed.`（PC 无马达）；错误如实上报、无假成功，降级路径正确。
> - **huawei-account（T1）— 代码缺陷（实锤）**。login/silent_login/logout 全部 reject `Bridge plugin 'ohos.account' is not installed for 'api_lib'`。根因：ArkTS `AccountPlugin.ets`（id=`ohos.account`）存在且 EntryAbility bridgePlugins 工厂已注册，但 **Rust 侧 `BridgePluginRegistry` 无任何 `register_plugin::<AccountBridgePlugin>` 调用点**——对照：tauri-runtime-wry 注册 webview/window/url，tray-icon 注册 statusbar/menu，plugin-resource 注册 resource；account 与 updater 均无（pluginize 重构丢注入点同款系统性缺陷）。修法方向：仿 tray-icon `set_ohos_app` 模式在 huawei-account 插件 init 中注册（待修）；`UpdaterBridgePlugin` 疑似同款漏注册。
> - **geolocation get_current_position（T1）— 已验证通过（2026-08-27 补测）**。`Get Current Position` 按钮：getCurrentPosition 1445ms 返回 `lat=30.184877, lng=120.1998408, acc=4.3m, alt=0`（Wi-Fi/网络定位，坐标与 §三十二 watchPosition fix 同区域），链路（JS→runCommand getCurrentPosition→geolocationmanager）正常。本节 6 用例全部完成实测定性。
>
> **mobile 形态真机验证（2026-08-29，HUAWEI Mate 70 CLS-AL00，pid 2147）**：切 mobile 形态（`--device-type mobile`）重测前述 desktop 形态下因「PC 无硬件 / 平台不支持」而 false 的用例：
> - **barcode scan（T0）✅ 通过**：mobile 形态 `scanBarcode.startScanForResult` 正常拉起相机扫码 UI（对比 desktop 形态报 UIExtension 1011）。证实 §31 barcode 失败根因确为「scanBarcode 不支持 PC/2in1 形态」非代码缺陷。
> - **nfc is_available（T1）✅ 通过**：手机「设置→NFC」开关打开后 `isNfcAvailable` 返回 true（修复前 `NFC SA not started yet` 是系统设置 NFC 关闭，非代码缺陷）。
> - **haptics（T1）✅ 通过**：4 命令均产生震动（手机有马达，对比 desktop 形态 BusinessError 801 无马达）。
> - **geolocation get_current_position（T1）✅ 通过**：`Get Current Position` 返回位置信息。
> - **biometric authenticate（T0）✅ 通过**：详见上方 biometric 条目。双层修复（uiContext 注入 + authType 单类型）后 `has context:1` + `authTypeSize:1` + `UserAuthInstance::start result:0 ret:0` + 指纹弹窗出现 + `✅ authenticate() resolve（认证成功）`（1764ms）。对比修复前 `has context:0` + `authTypeSize:2` + `AuthWidget fail ret:8` + 弹窗不出现。
> - **huawei-account（T1）— 待修**：Rust 侧注册缺失（见上方条目），mobile 形态同 desktop 形态结论。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | barcode-scanner | scan | 扫码 — 拉起相机扫码 ✅ | **T0** | 应用已启动；CAMERA 权限已授予（首次触发系统弹窗） | 1. 点 `Barcode Scan (camera)` 按钮（内部先 check/request 权限再 scan）2. 对准任意二维码 3. 观察 manualResult | ① scan resolve 返回 `{ content, format }`，content 为二维码内容 ② 相机扫码 UI 正常拉起与关闭 ③ 无摄像头时 reject 且报错清晰 | context 注入修复后 scan 才可用（audit B2）。**desktop 形态（2026-08-27 MateBook Pro）**：权限链通过（check→request→系统弹窗→selfPermissionStateChange settle 3.1s，camera=granted），但 scan 报 UIExtension `errorCode=1011 start_ability_fail`——根因 `scanBarcode.startScanForResult` **官方不支持 PC/2in1 形态**（仅 Phone/Tablet/Wearable），非代码缺陷。**mobile 形态（2026-08-29 Mate 70）✅ 通过**：mobile 形态 `scanBarcode.startScanForResult` 正常拉起相机扫码 UI，扫码成功返回 content+format 且手机有系统内置振动反馈（见下行 vibrate 用例） |
| plugin | barcode-scanner | vibrate | 扫码成功振动反馈 ✅ | **T1** | 设备有振动马达 | 1. 完成一次 scan 2. 触发 vibrate 命令 | ① 设备振动 ② 无马达设备 reject/静默 | 复用 @ohos.vibrator（`vibrator.startVibration` duration 100ms，与 §三十一 haptics vibrate 同 API 同路径）。**2026-08-29 mobile 真机（Mate 70，pid 43842）实测通过**：点 `Barcode Vibrate` 按钮 → `IPC-DIAG: cmd=plugin:barcode-scanner\|vibrate reached Rust` → `JSAPP: runCommand: plugin=barcode-scanner, cmd=vibrate` → `MiscdeviceService: Vibrate Start vibrator, duration:100, package:com.tauri.api` → `vibrator_host: VibrateOn: duration is 100` → `respond ok=true` → `✅ vibrate() resolve`。插件 `vibrate` 命令本身真实触发马达振动 100ms（区别于系统扫码内置震动）。另：实际扫二维码成功时手机亦有系统内置振动反馈（OHOS `scanBarcode` 默认 UI 内置，非插件 `vibrate` 命令触发；插件 `doScan` L95-101 成功路径不调 vibrate）。按预期②"无马达设备 reject"在 desktop 形态 haptics 已验证 BusinessError 801 降级路径（同 `vibrator.startVibration` API） |
| plugin | biometric | authenticate | 生物认证 — 拉起系统认证框 ✅ | **T0** | 应用已启动；设备已录入指纹/人脸；ACCESS_BIOMETRIC 权限已声明（2026-08-29 补） | 1. 点 `Biometric Authenticate` 按钮（内部先 status 再 authenticate）2. 完成认证/取消 3. 观察 manualResult | ① 认证成功 resolve（result.success=true），hilog `✅ authenticate() resolve（认证成功）` ② 取消/失败 reject 且 errorCode 清晰 ③ 系统认证 UI（指纹 widget）正常显示，hilog `widgetParam has valid uiContext` + `has context:1` + `authTypeSize:1` + `UserAuthInstance::start result:0 ret:0` | 双层修复（2026-08-29 mobile 真机验证通过）：层一 `widgetParam.uiContext = this.context`（UIAbilityContext extends Context）；层二 `authType` 只传单一类型（widget 不支持 FACE+FINGERPRINT 组合，先 getAvailableStatus 探测）。详见验证记录 |
| plugin | geolocation | get_current_position | 定位 — 获取当前位置 ✅ | **T1** | LOCATION 权限已授予；设备定位服务开启 | 1. 点 Geolocation Manual Tests 区 `Get Current Position` 按钮 2. 观察 manualResult | ① 返回 `{ coords: { latitude, longitude, ... }, timestamp }` 数值合理（Wi-Fi/网络定位）② 无 fix 时超时 reject——记录形态即可 | ~~watchPosition 流式回推是已知架构限制~~ **已过时**：emit/Channel 已落地（§三十二），watchPosition 流式回传真机验证通过（2026-08-27 收到位置 fix 回调） |
| plugin | haptics | vibrate 效果 | 触觉反馈 — 三种效果 ✅ | **T1** | 设备有振动马达 | 1. 点 `Haptics (vibrate/impact/notification/selection)` 按钮（内部依次调 4 个命令）2. 观察 manualResult | ① 各命令 resolve ② 有马达设备产生对应振动模式 | **desktop 形态（2026-08-27 MateBook Pro）**：4 命令（vibrate/impact_feedback/notification_feedback/selection_feedback）全部真实调到 vibrator，被拒 `Device operation failed.`（PC 无马达）；错误如实上报、无假成功，降级路径正确。**mobile 形态（2026-08-29 Mate 70）✅ 通过**：4 命令均产生震动（手机有马达，对比 desktop 形态 BusinessError 801 无马达）。PC 无马达时 BusinessError 801→测试 skip（路由链已验证） |
| plugin | nfc | scan/write | NFC 扫描/写入（三按钮）⏳ | **T1** | 设备支持 NFC；备一张可写 NFC 标签（desktop 形态无 NFC 硬件，可验 clean-reject） | 1. 点 `NFC isAvailable` 按钮 2. 点 `NFC scan (贴标签)` 后贴一张标签 3. 点 `NFC write (贴标签写入文本)` 后贴同一张标签 4. 观察 manualResult | ① is_available 返回布尔 ② scan resolve 返回 `{id,kind,records}`（非 NDEF 标签 records 为空数组）③ write resolve（写入 NDEF 文本记录，NFC Tools 等可读回）④ 无 NFC 硬件时 is_available=false、scan/write reject `NFC unavailable: Device does not have NFC capabilities` | **2026-09-11 scan/write 已实现**：`tag.on('readerMode')` 前台读卡模式（API11+；NFC_TAG 权限已声明、ACL 已加 `nfc:allow-write`），Android Session 语义对齐——pending invoke 持续到贴标签、keepSessionAlive/tag 存储、先扫后写（write 带 kind）、techLists AND-OR 后置过滤、非 NDEF 标签走 NdefFormatable.format 回退、读写后 resetConnection。**desktop 形态（2026-09-11 HAD-W32，uinput 注入三按钮实测）**：is_available→`{"available":false}`、scan/write→reject `NFC unavailable: Device does not have NFC capabilities`——clean-reject 链路全通过、无崩溃（PC 无 NFC 读卡器，硬件路径不可测）。**mobile 形态（2026-08-29 Mate 70）**：is_available 开 NFC 后返回 true。**贴标签 scan/write 真机验证待 Mate 70 + 可写标签补验** |
| plugin | huawei-account | login | 华为账号一键登录 | **T1** | 设备已登录华为账号；AppGallery Connect 配置完成 | 1. 点 `Huawei Account (login/silent/logout)` 按钮 2. 完成一键登录授权 3. 观察 manualResult | ① resolve 返回 { openId, unionId, ... } ② silent_login 免弹窗返回 ③ logout 后 silent_login reject | **AccountBridgePlugin 漏注册缺陷已修复验证通过（2026-08-28）**：在 huawei-account 插件 `.setup()` 闭包 register_plugin（仿 tray-icon 模式）后，错误从 `not installed for 'api_lib'` 变成真实 Account Kit 业务错误 `1001502003:Invalid clientId or profile`（AGConnect 配置缺失，app_id 为空）。bridge 链路完整：`[bridge] call_raw: ohos.account/login` → ArkTS `controller.executeRequest` → Account Kit SDK 返回 1001502003 → catch logError → 回传 Rust → 前端 runCallback。**前端显示修复**：原 `onMessage('huawei-account flow attempted')` 未推 manualResult，现补 `onMessage(manualResult)`，UI 可见 `❌ login() reject：1001502003...` + `silent_login reject：1001502003...` + `(logout 已调用)`。要弹登录界面需：AppGallery Connect 注册 com.tauri.api + 开通 Account Kit + 下载 agconnect-services.json 放 entry_desktop/resources/rawfile/ + 设备登录华为账号 + 重建部署（环境前置，非代码缺陷）。零自动覆盖为已知缺口 |
| plugin | barcode-scanner | settings | 扫码 — 打开扫码设置页 ✅ | **T0** | 应用已启动 | 1. 点 `Barcode Open App Settings` 按钮 2. 观察 manualResult 与系统反应 | ① invoke `plugin:barcode-scanner|open_app_settings` 链路触发 ② mobile：系统设置页弹出（应用管理/扫码权限相关页面）② desktop（2in1）：无接收 ability → 系统弹"暂无可以打开方式"选择器弹窗（want 发出+系统诚实反馈，documented 形态） | SOW §六 S6-124「打开扫码设置」C2 批新增（2026-11-10）。TestRunner Mobile Native Plugins 区 raw invoke 按钮（同 scan/vibrate 惯例——barcode 无 JS 包）。实现：Plugin.ets `open_app_settings` → UIAbilityContext startAbility 设置页（:382-402）。2026-11-10 真机复验 PASS（3QC0124C11000038，pid 62423，console-log/hilog 15:39:50）：desktop 双态披露形态——ets 侧 `No matching ability is found`（hilog BarcodeScannerPlugin E 行）+ 用户目击系统"暂无可以打开方式"弹窗；判据由 mobile 单态修订为双态（复验前新行判据修订，非既有行改动） |
| plugin | barcode-scanner | cancel | 扫码 — 取消扫码（mobile 形态） ✅ | **T1** | mobile 形态：先点 `Barcode Scan (camera)` 拉起扫码 UI；desktop 形态可直接点 | 1.（mobile）扫码 UI 在前台时点 `Barcode Cancel` 按钮 2.（desktop）直接点按钮 3. 观察 manualResult | ① invoke `plugin:barcode-scanner|cancel` 干净 resolve ② mobile：扫码页面关闭 ③ desktop：无程序化 cancel API，干净 resolve 即契约验证（ScanKit 桌面拉不起 1011 实证见上行 scan 行） | SOW §六 S6-123「取消扫码」C2 批新增（2026-11-10）。双态披露：Plugin.ets handleCancel（:205-208）对 OHOS 直接 resolve('')——无程序化 cancel API；mobile 全流程判据=扫码中 cancel→页面关闭；desktop=契约 resolve。cov 层 `barcode-scanner.cancel` 盲调保留。2026-11-10 真机复验 PASS（3QC0124C11000038，pid 62423，console-log 15:40:21）：desktop 契约分支——`✅ cancel() resolve`（34ms 干净回传，handleCancel resolve('') 链路验证）；mobile 全流程形态留 mobile 轮 |

---

## 三十二、OHOS Plugin 基类 emit/Channel 事件回传机制

> **背景**: 打通 ArkTS→webview 事件流：ArkTS `Plugin.emit(channelId, payload)` → NAPI `tauri_send_channel_data` → Rust CHANNELS 注册表 → `Channel.send` → webview.eval → JS 回调。对标 Android `send_channel_data` / iOS `send_channel_data_handler`。
>
> **改动范围**: Rust（channel.rs cfg + mobile.rs CHANNELS pub + ohos_plugin.rs NAPI）、ArkTS Plugin 基类（emit/setEmitHandler/parseChannelId/onNotificationAction）、PluginManager（getPlugin）、EntryAbility（setEmitHandler 注入 + onNewWant/handleNotificationAction）、geolocation（watchPosition channel emit）、notification（registerListener/removeListener + action dispatch）。
>
> **自动测试**（`examples/api/src/lib/tests/ohos-mobile-plugins.ts`）：notification.registerListener（注册/注销不报错即通过）。geolocation watchPosition 的 emit 事件流依赖设备位置开关与位置 fix，环境依赖强，转为手动用例（TestRunner「Geolocation Manual Tests」两按钮：①请求权限+打开定位设置 ②Watch Position (emit)）。
>
> **验证记录**: 2026-08-27 真机（HUAWEI MateBook Pro）4/4 用例通过。① 权限链：requestPermissionsFromUser 发起→settle 3.3s（selfPermissionStateChange 兜底胜出，四路竞合去重正常，轮询 attempt=1 双 granted），无挂起；② watchPosition：10s 窗口收到 1 次位置 fix（lat=30.1849/lng=120.1998/acc=3.6m，Wi-Fi 定位），clearWatch 正常，emit 端到端验证通过；③ 冷启动：`aa force-stop` 后点 action → 新 pid onCreate 拉起 + `Notification action: id=9001` 派发，emit 被吞（`No listener registered` warn，无 crash，文档预告限制精确复现）；④ 热启动：onNewWant 派发 + `evaluate-script`（webview.eval）注入回调链 hilog 闭环。另补手动按钮 `Send With Action Button (onAction)`（TestRunner Notification Manual Tests 区，热/冷启动共用，监听常驻跨后台）。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | geolocation | 权限+开关 | 请求权限 + 打开定位设置（按钮一） ✅ | **T1** | 应用已安装 | 1. 点击「请求权限 + 打开定位设置」按钮 2. 系统弹权限对话框时选"允许" 3. 跳转设置页后开启「定位服务」总开关 4. 返回应用 | ① 弹出位置权限对话框（LOCATION + APPROXIMATELY_LOCATION）② 跳转到系统定位设置页（uri=location_manager_settings；失败则兜底跳应用详情页 application_info_settings）③ requestPermissions 返回 granted ④ 弹窗授权后数秒内完成（不挂起） | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038）：ATM `Pop ui extension dialog` → `{"location":"granted","coarseLocation":"granted"}` → openLocationSettings 跳定位设置页（用户 UI 确认）→ 2274ms 结算不挂起。平台坑（2026-08-22 修复+真机验证）：`requestPermissionsFromUser` 的 Promise 在地图预览弹窗形态下可能永不 resolve（事件循环不冻结，是 Promise 本身不结算）→ ArkTS 侧 fire-and-forget + 四路兜底 settle（onForeground 生命周期 / on('selfPermissionStateChange') 事件（API 18+）/ 60s setTimeout 安全网 / Promise 本身）；且 selfPermissionStateChange 事件在 ATM 提交前触发，同步 checkAccessTokenSync 读到旧 denied → settle 后轮询（立即首查+300ms×6 次直到全 granted）；应用级权限与系统总开关是两道独立门槛，总开关关闭时 locManager 报 3301100 |
| plugin | geolocation | watchPosition | Watch Position 位置流回传（按钮二） ✅ | **T1** | 按钮一已完成（权限 granted + 定位服务开启） | 1. 点击「Watch Position (emit)」按钮 2. 观察 10s 内结果区的位置更新计数 3. 自动 clearWatch 结束 | ① watchPosition resolve 返回 channelId ② 设备产生位置 fix 时收到 `{ coords: { latitude, longitude, accuracy, ... }, timestamp }` 回调（计数递增）③ 结果区显示「emit 端到端链路验证通过」④ clearWatch 后不再有回调 ⑤ 无位置 fix 时提示注册/注销链路已通过，事件流待有 fix 设备验证 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 2074）：前端判词「✅ emit 端到端链路验证通过：locationChange → Plugin.emit → NAPI → Channel → JS 回调」（收到 Wi-Fi fix 回调后打出，10s 窗口 10098ms）；clearWatch 后 locationhub remove request 干净、无后续回调。验证链路：locationChange → Plugin.emit(channelId, position) → NAPI tauri_send_channel_data → Rust CHANNELS → Channel.send → JS 回调；MateBook Pro 无 GPS，事件依赖 Wi-Fi/网络定位 fix |
| plugin | notification | actionPerformed | 通知 action 按钮 — 冷启动 ✅ | **T0** | 通知权限已授予；已 registerActionTypes；前台发一条带 actionTypeId 的通知 | 1. `onAction(cb)` 注册监听 2. 发通知 `notify({ id, title, body, actionTypeId })` 3. 切到后台 4. 点击通知 action 按钮 5. App 冷启动拉起 | ① App 被拉起 ② hilog 见 `Notification action: id=…, actionId=…` 派发且无 crash（冷启动 emit 早于 webview 注册监听，**确定性**被 warn 吞——cb 不触发属预告限制，非 FAIL）③ actionId（hilog 侧）与点击的按钮一致 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038）：杀 app 后点通知 action → 新 pid 17693 拉起 + `Notification action: id=9001, actionId=manual-action` 派发 + `No listener registered` warn 吞 emit、无 crash（确定性限制精确复现）。冷启动 webview 未就绪→emit 被 warn 吞（不 crash，2026-08-27/08-31 两次实测均确定性复现，非"可能"）；热启动更可靠 |
| plugin | notification | actionPerformed | 通知 action 按钮 — 热启动 ✅ | **T1** | 同上；App 在后台运行 | 1. `onAction(cb)` 注册监听 2. 发通知 3. 点击通知 action 按钮 4. App 回到前台（onNewWant） | ① cb 收到 `{ id, actionId }` ② actionId 与点击的按钮一致 ③ `removeListener` 注销后不再收到回调 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 2074）：两次点击通知 action 均派发 `Notification action: id=9001, actionId=manual-action` 且页面回调收到（用户 UI 确认 actionId='manual-action'）；注：removeListener 子判据今日未显式触发（前端仅在下一次运行开始时 unregister 旧监听，全程无报错；API 层注册/注销不报错由 auto 测试覆盖）。热启动走 onNewWant→handleNotificationAction→onNotificationAction→emit 链路 |

---

## 三十三、Key Repeat Detection（键盘连发检测）手动用例

> **背景**: ArkWeb 物理键盘走 IME 插入管线，原生 DOM keydown 为空壳事件（无 key/code、不连发、e.repeat 恒 false，且每个重复周期合成一对假 keydown/keyup）。`ohos-webview-key-synthesis` 在 MainPage.onKeyPreIme 检测连发并派发合成 KeyboardEvent（带按键身份与 repeat），shim 抑制原生退化事件。测试入口：Tests 页面 → Key Repeat Detection (OHOS desktop / 2in1)。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| webview | key-synthesis | 长按连发 | Hold Key — 长按按键触发连发 repeat ✅ | **T0** | 应用已启动；设备连接物理键盘；进入 Tests 页面 Key Repeat Detection 区域 | 1. 点击 "Start" 2. 点击输入框获取焦点（光标闪烁） 3. **长按**字母键 j 约 3 秒（手指不松开） 4. 松开 | ① 首行 `D key="j" code=KeyJ repeat=false` ② 长按期间连续多行 `D ... repeat=true`（绿色高亮），中间**无 U 行、无灰色空壳 D/U 对** ③ 松开后单行 `U key="j" code=KeyJ` ④ 输入框正常连出 `jjjj`（无翻倍） | **2026-08-31 验证 PASS（上库前终验）**（3QC0124C11000038，pid 2074）：①②③④全符（绿色 repeat=true 连发、无 U 行/灰色行、松开单 U、jjjj 不翻倍，用户页面确认）；hilog 佐证 OnKeyPreIme ~51ms 间隔连发（10:11:14.764→10:11:16.216 ≈20Hz）+ KeyAutoRepeat Stop 松键。关键判定：`code=KeyJ` 有值 + `repeat=true` 连发；灰色行=shim 失效（scriptRules 匹配问题） |
| webview | key-synthesis | 点按对照 | Tap Key — 快速点按不触发 repeat ✅ | **T0** | 同上；已完成长按用例 | 1. 快速点按字母键 j 一次（按下立即松开） 2. 再快速点按一次 | ① 每次 `D ... repeat=false` ② 每次点按配对一行 `U` ③ 无 repeat=true 出现 | **2026-08-31 验证 PASS（上库前终验）**（3QC0124C11000038）：两次快速点按各一行 D repeat=false + 配对 U、无 repeat=true（用户页面确认）；hilog 佐证两次点按各一对 KeyboardReDispatch type:0/2（10:15:18.965/10:15:19.180），无连发串。验证 Up 正确清除按下集合，不误报 |
| webview | key-synthesis | 快捷键拦截 | Accelerator Interception — 被消费按键不泄入页面 ✅ | **T1** | 应用配置了菜单快捷键（如 Ctrl+Shift+T 类 accelerator） | 1. 长按快捷键组合 2 秒 | ① 页面**不**收到该组合键的 keydown/keyup（被 onKeyPreIme 拦截链消费） ② 松开修饰键后页面收到修饰键事件正常 | **2026-08-31 验证 PASS（上库前终验）**（3QC0124C11000038）：长按 Ctrl+M（已注册 accelerator）→ hilog `[Accelerator] combo="ctrl+m"` 匹配 + `menuClickHandler id=5 predefinedType=minimize` 执行（10:18:52.548/10:18:56.477 两次）+ **无 KeyboardReDispatch 泄入页面**；松开后修饰键 keyup 页面正常收到（用户确认两点）。对照组：未注册 ctrl+shift+t 全量透传页面（fall-through 正常，非 FAIL）。验证 fall-through 接线：拦截优先于合成 |
| webview | key-synthesis | 告警检查 | No Warnings — hilog 无派发失败 ✅ | **T1** | 已完成长按用例 | 1. `hdc shell "hilog -x \| grep KeySynthesis"` | ① 无 `runJavaScript failed` 告警 | **2026-08-31 验证 PASS（上库前终验）**（3QC0124C11000038）：全量 hilog 复查（覆盖长按/点按/快捷键全部操作）0 条 `runJavaScript failed` 告警。派发失败仅 warn 不刷屏（20Hz 连发下静默成功） |

---

## 三十四、OHOS P1/P2 新插件（无障碍/截图取色/应用接续）手动用例

> **背景**: 2026-08-27 交付的无障碍、截图取色与应用接续（被动恢复）插件。只收录自动测试**未覆盖**的维度（系统设置联动、事件端到端、人眼比对、接续边界）；已被自动用例覆盖的断言（getFontScale 正数、红块阈值、base64 前缀+宽高、接续普通启动 false/null）不再重复。splash/字体（P0）已有 hilog/静态验证结论，不设手动用例。
>
> **自动测试**: 无障碍 `plugins.ts`（getFontScale auto / 查询 auto / onAccessibilityStateChange manual-console）；截图 `ohos-screenshot.ts`（captureWebview auto / 红块取色 side-effect / 越界 auto / demo manual-console）；接续 `ohos-continuation.ts`（isContinuationRestoreLaunch false+peek 幂等 auto / getContinuationData null+take 幂等空 auto / setContinuationData 保存+清空+超限拒绝 auto / demo manual-console）。
>
> **手动入口**: 无障碍三按钮在 TestRunner「Accessibility Manual Tests」区；截图在 App 侧栏「Screenshot」demo 页；接续在 App 侧栏「Continuation」demo 页。
>
> **双设备接续迁移流用例**: 见下表 continuation source-restore 行（Phase 3c 已交付源端保存 setContinuationData + onContinue 快照 + continuable 门控）。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | accessibility | fontScale | 字号缩放跟随系统设置 ✅ | **T1** | 应用已安装 | 1. TestRunner 点「Font Scale 查询」记录当前值 2. 系统设置 → 显示和亮度 → 字体大小与显示大小，调大字号 3. 返回应用重新点击按钮 | ① 第一次返回正数（默认 1.0）② 第二次返回值 > 第一次（fontSizeScale 跟随系统变化） | **2026-08-31 复验 PASS（上库前终验，交互包）**（3QC0124C11000038，pid 2074）：基线 `getFontScale() → 1`（09:58:45）→ 调大系统字号后 `→ 1.45`（09:59:00，hilog ARKWEB-CONSOLE `[ManualTest] getFontScale() → 1.45`），①②均符。**2026-08-28 PASS（配置补全后）**（3QC0124C11000038）：预期①✅ 基线 `getFontScale() → 1`（hilog ARKWEB-CONSOLE + IPC-DIAG `get_font_scale respond ok=true`）。预期②**首次实测值不跟随**——根因：`AccessibilityPlugin.ets:115-121` 读 `abilityContext.config.fontSizeScale`，该属性**仅在 app.json5 声明 `"fontSizeScale": "followSystem"` 后才跟随系统字体大小**（华为 AI 确认）；原 `AppScope/app.json5` 未配 `configuration` 字段 → 默认 nonFollowSystem → 恒 1。**补 configuration.json (`fontSizeScale:followSystem`) + app.json5 加 `$profile:configuration` 引用、重建部署后，调系统字体大小，Font Scale 值随之变化**（用户确认 2026-08-28）。插件读取代码本身正确，无 cfg 缺陷。注：app 主界面(ArkWeb 网页)字体不自动跟随系统 fontSizeScale（网页有 CSS 字体定义），需应用层 onConfigurationUpdated 应用到 webview 字体缩放——属增强项非本用例判据（本用例只要求返回值跟随系统变化）。零权限；auto 用例只断言正数；配置属 init 后手动补（模板无此字段，见 [[ohos-fontscale-followsystem-config]]） |
| plugin | accessibility | screenReader | 屏幕阅读器查询与开关对照 ✅ | **T1** | 应用已安装 | 1. TestRunner 点「Screen Reader 查询对照」记录两查询值 2. 设置 → 辅助功能，开关屏幕阅读器 3. 返回重新点击按钮 | ① `isScreenReaderEnabled()` 与系统开关一致 ② 切换后查询值跟随变化 ③ 全程无权限错误（真机实测 ACCESSIBILITY 只读不设防） | **2026-08-31 复验 PASS（desktop ①③，上库前终验）**（3QC0124C11000038）：`isScreenReaderEnabled() → false` + `touchEnabled[0]`，39ms 完成无权限错误。**①③2026-08-28 desktop 基线已验 + ②2026-08-29 mobile 补验通过**。desktop（3QC0124C11000038）：`isScreenReaderEnabled() → false` + `isTouchExploreEnabled() → false`，链路完整（IPC-DIAG `respond ok=true` + napi `touchEnabled[0]`），预期①③满足，②因 desktop 无屏幕阅读器能力无法验。**mobile（HUAWEI Mate 70 CLS-AL00，pid 43842）2026-08-29 补验 ② 通过**：系统设置 → 辅助功能 → 屏幕阅读器(TalkBack) 拨开（hilog 14:26:14 `Toggle switch isOn:true` → 14:26:24 `set accessibility state to TP, state = 1` + com.huawei.hmos.screenreader pid 44421 拉起）后，再点「Screen Reader 查询对照」→ `IsOpenTouchExploration touchEnabled[1]`（基线 OFF 时 `touchEnabled[0]`）→ 前端 `isTouchExploreEnabled` 返回 true。**`touchEnabled` 从 [0]→[1] 证明查询值跟随系统开关变化**。③全程无权限错误（ACCESSIBILITY 只读不设防，desktop/mobile 一致）。结论：2in1 桌面形态无屏幕阅读器能力属实，但 mobile 有 TalkBack，链路在 mobile 上完整验证通过，原"设备能力限制"定性被 mobile 实测补全。零权限 |
| plugin | accessibility | stateChange | 屏幕阅读器状态事件端到端 ✅ | **T1** | 应用已安装 | 1. TestRunner 点「State Change Watch (20s)」 2. 20s 内：设置 → 辅助功能，开关屏幕阅读器 | ① 结果区显示「✅ 状态事件链路验证通过：共 N 次事件」② 事件 payload enabled 与开关动作一致 | **2026-08-29 mobile 真机验证通过**（HUAWEI Mate 70 CLS-AL00，pid 43842）。desktop（3QC0124C11000038）因无屏幕阅读器能力无法触发状态变更事件（2026-08-28 定性），**mobile 补验通过**：点「State Change Watch (20s)」订阅后，20s 内在系统设置关掉屏幕阅读器（TalkBack）→ hilog 14:28:57 系统侧分发 `OnAccessibilityStateChange: 0`（值 0=切到关闭态），**插件订阅收到事件并回调前端**（用户确认前端"有收到"），emit→listen 链路端到端打通。结论：订阅注册 + 状态变更事件分发 + 插件回调全链路在 mobile 实测通过，原"设备能力限制"定性被 mobile 补全。auto 测试无法触达（需操作系统设置），手动验证收口 |
| plugin | screenshot | preview | 截图预览与页面一致 ✅ | **T0** | 应用已安装 | 1. App 侧栏切到「Screenshot」页 2. 点「📷 截图预览」 3. 检查预览 img | ① 预览图完整显示当前页面（含 5 个色块）② 无空白/截断 ③ 尺寸信息 ≈ 视口物理分辨率（实测 2092×1249） | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038）：人眼比对预览完整含 5 色块、无空白/截断；同会话 capture 2092×1249 与本行记录尺寸逐字一致。**2026-08-28 PASS**（3QC0124C11000038，人眼比对）：点「📷 截图预览」→ 预览图完整显示当前页面（含 5 个色块、无空白/截断），用户确认预览与页面一致。hilog 佐证：render_service 侧 `GetImageSnapshot: DDGRSurface::GetImageSnapshot! 0 1955 3120 2080`（3120×2080 物理像素快照链路系统侧证据）。auto 已断言 base64 前缀+宽高（iVBOR…/width>0/height>0）；pickColor（本行下行）已验取色链路正常，间接证明截图内容可读。内容正确性判据以人眼为准（不能自动化/不能读截图，见 [[subagent-no-screenshot-reads]]） |
| plugin | screenshot | pickColor | 全色块取色人眼比对 ✅ | **T1** | Screenshot 页已打开 | 1. 依次点击 5 个色块（#FF0000/#00FF00/#0000FF/#FFFFFF/#000000） 2. 核对每次显示的 rgba | ① 各色块通道与色值一致（±极小偏差；红块实测像素级精确 rgba(255,0,0,255)）② 显示的 snapshot 坐标与色块位置对应 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038）：5 色块人眼核对符合（opacity 陷阱修复保持有效）。**2026-08-28 真机（3QC0124C11000038）实测 + 根因定位完成**：首次实测 5 色块"应 0"通道恒为 101（红 rgba(255,101,101) 等），白色精确。**根因非插件缺陷**——demo 页 `testPickColor` 设 `busy=true`→按钮 `disabled`→CSS `.block:disabled{opacity:0.6}` 在 `await captureWebview()` 让出事件循环后、快照捕获前已应用，TOCTOU 时序致快照取到 60% 透明度混合后的像素（opacity:0.6 混合公式 `fg*0.6+bg*0.4`，白底理论 102，ArkWeb 量化为 101，完美匹配 5 色块）。像素读取代码 BGRA→RGBA 转换正确（WebviewPlugin.ets:2212-2214）；auto 测试不受影响（注入 div 无 disabled/opacity，阈值 g<60 正常）。旧设备正常是渲染管线慢未及时应用 opacity（TOCTOU 时序差异）。**已修复**（Screenshot.svelte `.block:disabled` 移除 `opacity:0.6`，仅保留 `cursor:wait`），**2026-08-28 重建部署后真机验证通过**（用户确认 pickColor 修复确认，5 色块取色像素级精确）。auto 已覆盖红块阈值断言；本用例补全其余 4 色块 |
| plugin | screenshot | canvas-snapshot | Take Snapshot canvas 渲染与页面一致 ✅ | **T0** | 应用已启动，TestRunner 页已加载 | 1. 点 TestRunner「Take Snapshot (verify canvas matches page)」按钮 2. 检查下方 canvas 是否渲染出当前 WebView 内容 | ① canvas 显示当前页面（非空白）② manualResult 显示尺寸+base64 字符数 ③ 视觉与页面一致 → PASS | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 2074）：hilog `[ManualTest] Snapshot captured: 2092×1249, base64 523296 chars` + canvas 渲染确认。**2026-08-28 修复+验证通过**（3QC0124C11000038，pid 17061）。**原缺陷（接线 bug，非平台限制）**：`test_web_page_snapshot` 命令走 `web_page_snapshot()` 桥接路径，ArkTS `WebviewPlugin.ets:2132 webPageSnapshot` **按设计不传 RGBA 像素字节**（1.9MB 跨 NAPI 太慢，只返回 `success/width/height/rgba_len`），但前端 `manualWebPageSnapshot`（TestRunner.svelte:2262）却读 `result.rgba` 做 `putImageData` → `new Uint8ClampedArray(undefined)` 0 长度 → `ImageData` 抛 RangeError → canvas 永远空白。**修法（方案 A，复用已验证路径）**：`test_web_page_snapshot` 命令体（现 cmd.rs:1923）改调 `handle.capture_webview()`（返回 base64 PNG）替代 `web_page_snapshot()`，emit `png_base64`+width+height；前端改用 `new Image()` + `ctx.drawImage` 替代 `putImageData(result.rgba)`，与 Screenshot.svelte 截图预览逻辑统一。hilog 铁证：`test_web_page_snapshot called` → `capture_webview success: 2389x1492 (389148 base64 chars)`（链路走通，base64 返回前端）。用户确认 canvas 渲染当前 WebView 内容 OK。对比：「📷 截图预览」按钮走 `capture-webview` 命令本就带 base64 PNG（一直正常），两按钮现统一路径 |
| plugin | continuation | boundary | 非 CONTINUATION 启动的参数不误判为接续 ✅ | **T1** | 应用已运行， hdc 可用 | 1. App 侧栏「Continuation」页点「查询恢复状态+数据」记录基线（普通启动：false/null） 2. `hdc shell aa start -b com.tauri.api -m entry_desktop -a EntryAbility --ps customKey customValue` 触发 onNewWant（带 parameters 的普通 want） 3. 回到 Continuation 页再点查询 | ① `isContinuationRestoreLaunch()` 仍为 false（launchReason 非 CONTINUATION）② `getContinuationData()` 仍为 null ③ hilog 无 onNewWant 异常 | **2026-08-31 复验 PASS（上库前终验）**（3QC0124C11000038，pid 2074）：基线 false/null → `aa start --ps customKey customValue` 注入后 hilog `onNewWant - uri: , parametersJson.length: 422` + `[JUA1277] not in continuation` → 复查询仍 false/null。**2026-08-28 PASS**。真机（3QC0124C11000038，pid 19880）hilog 铁证（清缓冲+Debug级+关流控全量抓取）：① 基线 `plugin:continuation\|is_continuation_restore respond ok=true`（UI `isContinuationRestoreLaunch: false`）+ `get_continuation_data respond ok=true`（UI 结果框 `getContinuationData：null（非接续启动或已被消费）`）；② `aa start --ps customKey customValue` 触发后 hilog 见 `NativeAbility: onNewWant - uri: , parametersJson.length: 423`（应用收到带参数 want）+ 框架判定 `[JUA1277] not in continuation`——带参数普通 want 走 WANT_PARAMETERS 通道不误入接续存储，与预期一致。注：getContinuationData 返回 null 时前端只赋 dataText 不 onMessage（结果框可见但 console 消息流不显示），非 invoke 挂起。真接续（launchReason=CONTINUATION）单设备不可注入，双设备流见下行 |
| plugin | continuation | source-save | 源端快照保存与 onContinue AGREE ✅ | **T1** | 双设备（同华为账号、均安装 app、`tauri.conf.json` 开 `bundle.openHarmony.continuable: true` 后 build 部署） | 1. 源设备 Continuation 页输入 payload（如 `{"route":"/article/42"}`），点「💾 保存快照」 2. `hdc shell hilog | grep -i onContinue` 开始监听 3. 从系统迁移入口（超级终端/接续）把 app 迁移到目标设备 | ① 源端 hilog 出现 `onContinue - AGREE, snapshot length: N`（N 为 payload 长度）② 目标设备 app 启动且迁移完成 | **2026-08-29 PASS**。双设备真机（源 Mate 70 CLS-AL00，目标 MateBook Pro 3QC0124C11000038，同华为账号，`bundle.openHarmony.continuable:true` 已验传播至 module.json5 ability 级 `continuable:true`+`continueType:["com.tauri.api"]`）。源端 setContinuationData(`{"route":"/article/42"}`) 后从超级终端迁移，hilog 铁证：`onContinue - AGREE, snapshot length: 23`（= `{"route":"/article/42"}` 23 字符）→ `DSchedContinueStateMachine update state from 0 to 1` → `OnContinueEndCmd called` → `update state from 1 to 2` → `update state from 2 to 3` → `onContinueDeviceChange set true: com.tauri.api`。状态机 0→1→2→3 完整流转，AGREE 确认。 |
| plugin | continuation | source-restore | 双设备完整往返（set → 迁移 → 目标端恢复） ✅ | **T1** | 上一用例通过（源端已 set 快照） | 1. 在源设备完成迁移 2. 目标设备 app 内进入 Continuation 页，点「isContinuationRestoreLaunch」 3. 点「getContinuationData」查看 payload | ① 目标端 `isContinuationRestoreLaunch()` === true（launchReason 为 CONTINUATION）② `getContinuationData()` 返回 JSON 串且 `JSON.parse(...).continuationData` 与源端 set 的 payload 逐字一致 ③ 再次调用返回 null（消费型） | **2026-08-29 PASS**。双设备真机（源 Mate 70→目标 MateBook Pro）。三判据全过：① `isContinuationRestoreLaunch` UI 显示 **true**；② 首次 `getContinuationData` UI 显示 JSON 内容（含 `{"route":"/article/42","scrollOffset":120}`，与源端 payload 逐字一致）；③ 再次 `getContinuationData` UI 显示 **null**（消费型）。hilog 铁证三按钮桥接全 `respond ok=true`（pid 8703）：`is_continuation_restore` + 首次 `get_continuation_data` + 二次 `get_continuation_data`。**关键修复**：此前目标端接续拉起白屏（只剩 app 图标，`SetUIContent timeout`），根因 `NativeAbility` 缺 `onWindowStageRestore` override——接续目标端（进程已存在 warm 路径）系统调 `onWindowStageRestore` 而非 `onWindowStageCreate`，基类空实现 → 不 loadContentByName + 不接线 bridge → webview 不创建 → 白屏。修法：加 `onWindowStageRestore(windowStage): void` override，warm continuation（`windowStageActive=true`）跳过重复 setup 避免覆盖已加载页，cold continuation（进程关掉重拉起）委托 `onWindowStageCreate` 全量 setup。两条路径真机均验白屏未复现：warm（pid 5766 `onWindowStageRestore: stage already active, skipping full setup`→`Resumed`）+ cold（pid 8703 `onWindowStageRestore: cold continuation, delegating to window-stage setup`→全量 webview/create→`Page End`）。注：接续后前端停在默认 Tests 页不自动导航到 `/article/42` 是 example app 设计（无自动恢复导航逻辑，需手动进 Continuation 页查 getContinuationData），非 native 层缺陷。`onWindowStageRestore` 签名须对齐基类 `(windowStage) => void`（三参数+async 版被 ArkTS 编译拒）。[[ohos-continuation-onwindowstagerestore-fix]] |

---

## 三十五、OHOS — Stronghold 插件（密钥保险库）手动用例

> **背景**: 2026-09-09 接入 examples/api 的 IOTA Stronghold 密钥保险库插件（`tauri-plugin-stronghold`，纯 Rust 原生、无 bridge；`stronghold-runtime` 2.0.1 适配版走私仓源替换，见 [[ohos-stronghold-revival-plan]]）。上游快照加密用 scrypt work factor 19——debug 构建单次 save/load 各约 107s（上游密码加固设计，非 OHOS 缺陷；release 按上游设计 ~1s），故快照读写归手动档；内存态操作与 BIP39→SLIP10→Ed25519 过程链由自动用例覆盖。插件走插件级命令（`plugin:stronghold|*`），不涉自定义 app command / build.rs 四处。
>
> **自动测试**: `stronghold.ts`（initialize+store 增删查 auto / 过程链 auto / 快照三连 manual-console，OHOS 以外平台 skip）。
>
> **手动入口**: TestRunner「Stronghold (密钥保险库) Manual Tests」区三按钮（Snapshot Save / Reload Verify / Wrong Password），结果区有 ⏳ 进行中提示。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | stronghold | snapshot-roundtrip | ✅ 快照保存+重载回读一致 | **T0** | 应用已安装（OHOS 构建须 SODIUM_LIB_DIR 指向预编译 libsodium，见插件 README OHOS Build） | 1. TestRunner 点「Snapshot Save」，结果区先显示 ⏳（release ~1-2s／debug ~107s）2. 记录结果区显示的写入值（`manual-roundtrip = manual-secret-<ts>`）3. 点「Reload Verify」等待回读 | ① save 输出「✅ 快照已保存（save() 耗时 …s）」② reload 输出的回读值与保存时写入值逐字一致 ③ 全程无 panic/报错，应用无卡死 | **已验证（2026-09-09，HAD-W32 release HAP）**：Save ✅ → Reload Verify 回读同值（经 loadClient 从快照解密恢复）；快照落盘 `haps/entry_desktop/files/stronghold-manual.hold`（295B），save/load 各 ~1-2s（release；debug 为 ~107s）。首轮 Reload 曾回读 null——测试代码误用 createClient（上游 `create_client` 对同名客户端静默覆盖为空、不报错，读持久态必须 `loadClient`），修复 helper 后通过，插件本身无缺陷。同语义链路另见插件仓 `tests/ohos_e2e.rs`（HAD-W32，323.51s PASS） |
| plugin | stronghold | wrong-password | ✅ 错密码加载必拒 | **T1** | 上一用例已保存快照 | 1. 点「Wrong Password」，结果区先显示 ⏳（release ~1s／debug ~107s） | ① load 以错误密码 reject，结果区显示「✅ 错密码被拒绝（预期）」② 报错为快照解密失败（非命令错误/非超时） | **已验证（2026-09-09，HAD-W32 release HAP）**：✅ 被拒，报错来自快照解密失败——`Stronghold::new` 读盘解密在 initialize 即 reject。判据成立：快照真用 argon2 派生密钥加密。注意时序：须先点过 Snapshot Save（快照不存在时 load 无从解密、不会失败） |
| plugin | stronghold | persistence | ✅ 杀进程重启后数据仍在 | **T1** | 已完成「Snapshot Save」 | 1. 确认已保存快照 2. `hdc shell aa force-stop com.tauri.api`（或系统多任务划掉）后重新打开应用 3. 点「Reload Verify」，等待回读（release ~1s／debug ~107s） | ① 重启后 reload 仍回读与保存时一致的值 ② 无「回读为 null」类结果 | **已验证（2026-09-09，HAD-W32 release HAP）**：aa force-stop → aa start 重启 → Reload Verify 回读同值；重启前后 `haps/entry_desktop/files/stronghold-manual.hold`（295B）与盐文件 `stronghold-salt.txt`（32B）均完好。证明快照真落盘（相对路径经插件 OHOS AppData 解析）且跨进程持久 |

---

## 三十六、OHOS 窗口能力手动按钮（Window Manual Buttons）手动用例

> **背景**: 本节合并 `doc/ohos-window-test-buttons.md` A 区（有手动按钮的窗口能力）全部用例，使本文件成为窗口手动测试的唯一完整清单（该文档转为历史参考）。合并时已剔除其过时结论：① "不要跑 Run All（sizeChange 事件风暴 appfreeze）" 已过时——serializeOp 队列修复后全量套件可安全运行（2026-09-15 真机 296✅/0❌/2⏭️，THREAD_BLOCK=0）；② 多 UIAbility 两按钮 "⏸️ deferred" 已过时——multi-uiability-windows Phase 1-5 落地后可用（见 36.6）。
>
> **测试入口**: `examples/api` 应用 → Tests 页面（TestRunner）底部 **Manual Tests** 区各分区。每个按钮点完后在按钮下方 `manualResult` 显示操作结果 + 预期判据。
>
> **已由既有章节覆盖的按钮**（不重复设例，按下表跳转）：
>
> | 按钮 | 已覆盖章节 |
> |------|-----------|
> | Create Transparent+Borderless | §十 T0（透明无边框 Float 子窗口，同一能力） |
> | vibrancy: Blur / Acrylic / clearEffects / build-time Blur | §十九（4 例，2026-08-31 全验证） |
> | setFocus（OHOS Window Ops 区） | §十八（setFocus 子窗口 raiseToAppTop 层级验证） |
> | on_new_window: Allow (window.open) | §十一 T0（Create real OS window 同路径） |
> | Toggle IgnoreCursor (3s) / setIgnoreCursorEvents (3s toggle) / Overlay Ignore Cursor | §二十八（穿透 2 例） |
> | window-state save/restore（Window Operations & Persisted-Scope 区） | §二十一（窗口位置记忆与恢复，含重启恢复） |
>
> **测试顺序建议**: ① 顶部通用区（Window DPI / currentMonitor / isFocused）确认基础读取 → ② 安全项（Set Title / Set Theme / Window ID / set_bounds）→ ③ 子窗口族（Create Decorated Window → 装饰按钮 36.7 → Set BG 36.4 → setOuterPosition / setInnerSize → ✕ 关闭）→ ④ 光标族（36.8）→ ⑤ 多 UIAbility 两按钮（36.6，建议最后做——留下的实例窗口须用其标题栏 ✕ 清理）→ ⑥ Set Min Size 组放最末并紧接 Reset Min Size（历史卡死风险提示，见该行备注）。

### 36.1 顶部通用区

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | geometry-read | 尺寸/位置/DPI | Window DPI — inner/outer 尺寸与位置读取 | **T0** | 应用已启动 | 1. 点击 "Window DPI (resize/drag to verify)" 2. 拖动/缩放主窗口后再次点击 3. 对比两次输出 | ① manualResult 显示 innerSize / outerSize / innerPosition / outerPosition / scaleFactor 五项 ② 拖动后 position 变化、缩放后 size 变化 ③ outerSize ≥ innerSize | inner/outer 语义双侧闭环（2026-08-20 修复）：setter `set_inner_size` 补偿标题栏高度、getter `inner_position` 补 decor_height；scaleFactor 对应 hidumper Scale（本机 ≈2） |
| core | geometry-read | 显示器信息 | currentMonitor — 分辨率/缩放/位置 | **T1** | 应用已启动 | 1. 点击 "currentMonitor" 按钮 2. 查看输出 | ① 返回 size（DisplayManager 物理像素，本机 3120×2080）+ scaleFactor + position + name ② 非空 monitor 对象 | 与 §二十七 refresh-rate 探针同源显示器体系；JS Monitor API 无 refreshRate 属上游全平台语义（Rust `video_modes()` 字段未暴露） |
| core | focus | 读取 | isFocused — 前台聚焦读取 | **T0** | 应用已启动 | 1. 点击 "isFocused (should be true)" 按钮 | 返回 `true`（点击按钮时 app 必在前台）；若 false 记录现象 | isFocused 读 app 级 HAS_FOCUS 位（主窗口专属读回）；子窗口无独立焦点读回 API |
| core | focus | 事件 | Watch onFocusChanged — 聚焦变化事件 | **T1** | 应用已启动 | 1. 点击 "Watch onFocusChanged" 开启监听 2. 切后台再回前台 3. 点击 "Stop watching focus" | ① 监听期间事件数 > 0 ② 事件含 focused=true/false 翻转 | 停止后显示 Total events；与 §二十七 start-resumed 的 SHOWN→Resumed 转发同源 |

### 36.2 Mouse Events（OHOS desktop / 2in1）

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | mouse-events | 光标读取 | Get Cursor Position — 光标坐标读取 | **T1** | 应用已启动（desktop 形态） | 1. 移动鼠标到某位置 2. 点击 "Get Cursor Position" | 返回当前光标 X/Y 坐标，移动鼠标后再点数值变化 | `cursorPosition` API → tao → pointer |
| core | mouse-events | 实时流 | Start Mouse Tracking — 鼠标事件实时流 | **T1** | 应用已启动 | 1. 点击 "Start Mouse Tracking" 2. 在绿色虚线区域内移动/点击/滚动/双指缩放 3. 点击 "Stop Mouse Tracking" | mouseEvents 列表实时刷新：type（move/click/scroll/pinch-zoom）+ 坐标 + button | 触摸板双指缩放产生 pinch-zoom（列表紫色高亮）；仅 desktop/2in1 分区 |

### 36.3 Window Decorations & Transparency

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | decorations | 主窗开关 | Toggle Decorations — 主窗口装饰开关 | **T0** | 应用已启动 | 1. 点击 "Toggle Decorations (main window)" 2. 观察标题栏显隐与 isDecorated 读数 3. 再点恢复 | ① isDecorated 读数翻转（before→after 显示在结果区）② 标题栏视觉随读数变化；若读数翻转但主窗无视觉变化，记录现象（OHOS 主窗为系统管理窗） | 主窗口 setDecorations；结果区显示 `isDecorated: X → Y` |
| core | decorations | 无装饰子窗 | Create Borderless Window — 纯无边框子窗口 | **T1** | 应用已启动 | 1. 点击 "Create Borderless Window (decorations=false)" 2. 观察子窗口 3. Ctrl+W 关闭 | ① 弹出无标题栏/无拖拽区/无关闭按钮的子窗口 ② 仅深色内容区 + "🖼️ Borderless Window" 文字 ③ 该窗口成为 Set BG 按钮靶窗 | decorations=false（不透明变体）；透明+无边框变体见 §十 T0；无 ✕ 按钮须 Ctrl+W 关闭 |
| core | decorations | 有装饰子窗 | Create Decorated Window — 带标题栏子窗口（装饰按钮靶窗） | **T0** | 应用已启动 | 1. 点击 "Create Decorated Window (title bar)" 2. 观察标题栏 + 三按钮 3.（可选）点标题栏 □ 最大化再 ❐ 还原 4. 点 ✕ 关闭 | ① SubWindowPage 自绘标题栏 + 最小化/最大化/关闭按钮 ② 标题显示 "🪟 Decorated Test Window"（setTitle API15+）③ □/❐ 最大化/还原正常且**还原位置不漂移** ④ ✕ 关闭走 CloseRequested→destroy ⑤ 该窗口成为 36.7 装饰按钮靶窗 | 子窗口最大化三连修复（2026-08-27）：`maximizeSupported:true` + recover `moveTo` 回原位 + isMaximized 跳过 startMoving；OHOS 子窗口无系统装饰，decorations 控制的是 SubWindowPage 自绘按钮渲染 |

### 36.4 Window Background Color

> 先创建子窗口（Create Borderless / Create Decorated），再点 BG 按钮改**该子窗口**背景色。按钮经 label 直调 `plugin:window\|set_background_color`（@tauri-apps/api `Window.setBackgroundColor` 曾不传 label 会误作用主窗口——已在 fork 修复（3ff13dff9 补 label），上游化待办）。双层语义=窗口层 `setWindowBackgroundColor` + webview 层 ArkWeb `backgroundColor`（对齐 Rust `WebviewWindow::set_background_color`）；测试子窗口页面背景已透明化（init script），否则不透明 CSS 盖色。2026-08-27 真机 Set BG Red 验证通过。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| core | background-color | 不透明 | Set BG Red — 子窗口背景变红 | **T0** | 已创建子窗口（36.3） | 1. 点击 "Set BG Red (opaque)" 2. 观察子窗口背景 | 子窗口背景变红（[255,0,0,255] 全不透明） | 结果区显示靶窗 label 与 RGBA |
| core | background-color | 半透明 | Set BG Blue — 半透明背景 | **T1** | 同上 | 1. 点击 "Set BG Blue (alpha=128)" | 子窗口背景呈半透明蓝（透出背后内容偏蓝） | [0,0,255,128] |
| core | background-color | 全透明 | Set BG Green — 全透明背景 | **T1** | 同上 | 1. 点击 "Set BG Green (alpha=0)" | 子窗口背景全透明（内容区不可见） | [0,255,0,0] alpha=0 |
| core | background-color | 重置 | Reset BG — 恢复默认背景 | **T1** | 已设过背景色 | 1. 点击 "Reset BG (null)" | 子窗口背景恢复默认（不透明白） | value=null 走重置分支 |

### 36.5 OHOS Window Ops — 几何/状态

> setOuterPosition / setInnerSize / 装饰按钮组（36.7）作用在**最后创建的 Float 子窗口**（需先 Create）。Toggle Maximize / Minimize / Fullscreen / Hide-Show 作用在主窗口（getCurrentWindow）。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | window-ops | 位置设置 | setOuterPosition — 子窗口位置移动 | **T0** | 已创建子窗口（36.3） | 1. 点击 "setOuterPosition (toggle 100/400)" 2. 观察子窗口移动 3. 再点一次（100↔400 toggle） | ① 子窗口左上角移动到 (100,100) 或 (400,400) ② manualResult 显示 before→after 读数与目标一致 | 结果区显示 `outerPosition (x,y) → (x,y) target` |
| ohos | window-ops | 尺寸设置 | setInnerSize — 子窗口缩放与还原 | **T0** | 已创建子窗口 | 1. 点击 "setInnerSize (half size, restore)" 2. 观察缩放与自动还原 | ① 子窗口内容区缩到一半（下限 400×300）② 约 0.7s 后读数回显 ③ 自动还原原尺寸 | 内部 setSize→读回→还原三段；结果区显示 before→after |
| ohos | window-ops | 最大化 | Toggle Maximize — 主窗口最大化开关 | **T0** | 应用已启动 | 1. 点击 "Toggle Maximize" 2. 再点还原 | ① 主窗口最大化铺满屏幕 ② isMaximized 读数翻转 ③ 还原后无底部白条 | 作用主窗口；子窗口最大化用其标题栏 □（36.3）；OHOS 用 FOLLOW_APP_IMMERSIVE_SETTING 避免 recover 白条 |
| ohos | window-ops | 最小化 | Minimize (2s restore) — 最小化自动恢复 | **T1** | 应用已启动 | 1. 点击 "Minimize (2s restore)" 2. 等待 2 秒 | ① 主窗口最小化 ② 2 秒后 `unminimize()` 自动恢复前台 | 与 §二十一 minimize 用例互补（彼为任务栏点击恢复路径，此为 API 自动恢复路径）。系统标题栏最小化为**每窗 session 级对称**（2026-09-16 6.5 修正定性：只隐藏被点窗自身，焦点回落其他窗；此前"按 app 聚合"观察系套件残留窗叠加态特例） |
| ohos | window-ops | 全屏 | Toggle Fullscreen — 沉浸全屏开关 | **T0** | 应用已启动 | 1. 点击 "Toggle Fullscreen" 2. 再点（或 Esc）还原 | ① 进入沉浸布局：隐藏系统标题栏/Dock/应用菜单栏 ② isFullscreen 读数翻转 ③ 还原完整 | `WindowManager.setFullscreen` 双路径（桌面 maximize(ENTER_IMMERSIVE)+隐藏标题栏/Dock；手机沉浸式）；2026-08-27 三处分裂统一修复（tao 镜像位/菜单栏 inline/菜单回调） |
| ohos | window-ops | 可见性 | Hide/Show (2s restore) — 主窗口 hide 契约拒绝 + minimize 验证 | **T0** | 应用已启动 | 1. 点击 "Hide/Show (2s restore)" 2. 观察拒绝断言与 isVisible 读数 3. 观察 minimize → 1.5s → unminimize | ① 主窗口 hide() 按契约**拒绝**（报错含 "not supported on OpenHarmony"；Eulogizethesun/tauri#241 TR-2：主窗 hide 不支持，**拒绝即正确**）② isVisible() 仍为 true（窗口不消失）③ minimize 后 1.5s `unminimize()` 恢复前台 | 2026-10-28 契约收窄（#241 TR-2）：主窗 hide 在 dispatcher 层拒绝（旧 blanket hide=minimize 已移除）；子窗口 hide 仍走 tao `set_visible`（kind-split，T28-4）。断言失败**无结果面板 FAIL 分类**——wrapManual 只把异常记为 `[ManualTest] Failed: showHide` console.error 行（并随 console log 落盘），由人工按 console 行 + isVisible 读数判定。平台门控（#241 F3）：非 OHOS 平台 hide() 合法 resolve，按钮在该平台自动改走 hide→show 往返分支，不触发拒绝断言 |
| ohos | window-ops | 置顶 | Toggle AlwaysOnTop — 跨应用置顶 | **T1** | 应用已启动 | 1. 点击 "Toggle AlwaysOnTop (partial)" 2. 切到其他 app（如文件管理器）观察主窗口 | ① isAlwaysOnTop 读数翻转 ② 置顶期间主窗口跨应用常驻最前（不被其他 app 遮挡） | `setWindowTopmost` API14+（WINDOW_TOPMOST 权限）；按钮标注 (partial)——视觉遮挡判定为准 |

### 36.6 OHOS Window Ops — 多 UIAbility 实例（startAbility）

> **状态更新（2026-09-15）**: 旧文档 "⏸️ deferred：多 UIAbility 建窗未移植" 定性已过时——multi-uiability-windows Phase 1-5 落地后两按钮均可用。desktop 形态 launchType 现为 **specified**（Phase 5 修订；多实例行为与 standard 一致已实证），按钮提示文字里旧文案 "Requires launchType: standard" 已随 2026-09-30 检视修复改为 specified + onAcceptWant 语义。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | multi-uiability | 实例创建 | Create UIAbility Instance Window — 第二实例主窗口 | **T0** | 应用已启动（desktop 形态） | 1. 点击 "Create UIAbility Instance Window" 2. 观察新窗口 3. 分别操作两窗口（拖动/聚焦/点击）验证相互独立 4. 点新窗口标题栏 ✕ 关闭 | ① 弹出**独立 UIAbility 实例主窗口**（区别于 Float 子窗：系统标题栏 + 独立生命周期 + 最近任务卡片）② 新实例加载传入的 WebviewUrl（hello.html：helloworld 文案 + 点击计数器 + 输入框；URL 经 wry 待队列在 stage 注册握手后加载，OQ5 定案）③ 实例间焦点/输入/事件不串台 ④ ✕ 关闭触发 D13 销毁链（on_window_close→Destroyed→stage unregister），主窗不受影响 | `create_ui_ability_window` → start_ui_ability（app-control bridge fire-and-forget）→ PENDING 注册表握手 → 新 EntryAbility 实例；label `test-*` 前缀匹配 ACL；spawned 为系统管理窗，resize/move 返回 1300002（no-op，预期内）；销毁链 6.1/E4 已十二轮真机验证，本用例为按钮路径手动复验 |
| ohos | multi-uiability | 透明实例 | Create Transparent UIAbility — 透明主窗口实例 | **T1** | 应用已启动 | 1. 点击 "Create Transparent UIAbility (主窗口透明)" 2. 观察透明效果 3. 测试页内三组按钮（① setBackgroundColor 系统窗口层 ② CSS background 内容层 ③ CSS opacity 整体） 4. 点击其他窗口使实例失焦 | ① 新 UIAbility 实例主窗口透明（透出桌面/背后窗口）② 三组按钮分别改对应层 ③ **失焦后变不透明白**（inactive container color，预期行为非缺陷） | `builder.transparent(true)` → want.parameters['tauri_transparent'] → registerUIAbilityStage(transparent=true) → setWindowContainerColor('#00000000','#FFFFFFFF')（active 透明/inactive 白） |

### 36.7 OHOS Window Ops — 装饰按钮（Float 子窗口生效）

> 需先 Create Decorated Window（36.3）。closable 是唯一被 SubWindowPage 消费的 flag（控制自绘 ✕ 显隐）；maximizable/minimizable 写入 LocalStorage 但 SubWindowPage 未消费——**无 UI 效果，判定以 is*() 读数翻转 + API 拦截层为准**（tao Rust + ArkTS 双层拦截，问题四修复：flag=false 时相应 API 被拦截）。**resizable 例外（2026-10-28 与 ohos-window-test-mapping.md #46 对齐，旧"写 LocalStorage/无 UI 效果"口径作废）**：运行期双腿——① decoration-flags bit3→LocalStorage（API 拦截层：set_inner_size 的 FLAG_RESIZABLE 门）② set-resize-by-drag deferred 腿→ArkTS 按 windowId===0 路由（主窗 setResizeByDragEnabled API14+ / 子窗 enableDrag API20+，失败仅 log::warn）——**用户可感面=边缘拖拽缩放开关**；创建期 resizable(false) 同样双腿播种（tao seed_creation_attrs）。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | decoration-flags | 可关闭 | Toggle Closable — 关闭按钮显隐 | **T0** | 已 Create Decorated Window | 1. 点击 "Toggle Closable" 2. 观察子窗口自绘 ✕ 按钮 3. 再点恢复 | ① isClosable 读数翻转 ② false 时 SubWindowPage 自绘 ✕ 消失（无可点关闭按钮）③ 系统路径 API 层拦截生效 | 唯一被 SubWindowPage 消费的 flag |
| ohos | decoration-flags | 可最大化 | Toggle Maximizable — 最大化 flag | **T1** | 同上 | 1. 点击 "Toggle Maximizable" | isMaximizable 读数翻转（state-only，无 UI 变化） | SubWindowPage 声明 @LocalStorageProp('maximizable') 但未消费（无最大化按钮） |
| ohos | decoration-flags | 可最小化 | Toggle Minimizable — 最小化 flag | **T1** | 同上 | 1. 点击 "Toggle Minimizable" | isMinimizable 读数翻转（state-only） | 同上（无最小化按钮） |
| ohos | decoration-flags | 可调整大小 | Toggle Resizable — 缩放 flag（双腿） | **T1** | 同上 | 1. 点击 "Toggle Resizable" 2. resizable=false 时拖子窗口边缘 3. 再点恢复 | ① isResizable 读数翻转 ② **用户可感**：false 时子窗口边缘拖拽缩放失效（enableDrag(false)），恢复后重新可拖 ③ 程序化 setInnerSize 被拦截（FLAG_RESIZABLE 门，不变） | 双腿（tao set_resizable，2026-10-28 对齐 mapping #46）：bit3→LocalStorage（API 拦截层）+ set-resize-by-drag→子窗（id>0）走 enableDrag（API20+）；用户可感面=边缘拖拽开关；创建期有双腿种子。旧"state-only/需另走 enableDrag"口径作废 |
| ohos | decoration-flags | 可聚焦 | setFocusable(false) — 拒绝键盘焦点（自验式） | **T0** | 已创建子窗口；**主窗口当前持有焦点**（先点主窗口空白处） | 1. 点击 "setFocusable(false) (3s)" 2. **3 秒内点击子窗口一次** 3. 等自动判定 | ① ✅ PASS：主窗口焦点保持（子窗拒绝焦点点击）② ❌ FAIL：3 秒内主窗焦点丢失（子窗仍抢走焦点） | setWindowFocusable **无视觉变化**（语义=不接受键盘焦点，2026-08-27 A/B 实测定案）；按钮自验（轮询主窗 isFocused 3s 后判定）；程序化 setFocus() 不能用于验证（raiseToAppTop 只抬 z-order 不转移焦点） |

### 36.8 OHOS Window Ops — 光标

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | cursor | 可见性 | setCursorVisible(false) — 光标全局隐藏 | **T0** | 应用已启动 | 1. 点击 "setCursorVisible(false) (3s)" 2. 移动鼠标观察光标 3. 等 3 秒 | ① 光标隐藏（移动鼠标也不见）② 3 秒后自动恢复可见 | `pointer.setPointerVisible` **全局** API（非窗口级，遗留语义问题六）；修复史：bridge facade 迁移曾丢 Rust 调用成 no-op，2026-08-27 恢复（plugin-window set-cursor-visible action + tao facade） |
| ohos | cursor | 图标 | Cycle CursorIcon — 光标样式循环 | **T1** | 应用已启动 | 1. 连续点击 "Cycle CursorIcon" 多次 2. 移动鼠标观察样式 | 光标样式循环 9 种：default → hand → crosshair → text → wait → copy → not-allowed → grab → zoom-in | `pointer.setPointerStyleSync`；每点一次切下一个 |

### 36.9 OHOS Window Ops — 自动测试补充区

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | window-misc | 窗口 ID | Window ID — getCurrentWindow label | **T1** | 应用已启动 | 1. 点击 "Window ID (getCurrentWindow)" | label 非空字符串（主窗口 "main"） | 验证 getCurrentWindow 解析 |
| ohos | window-misc | 关闭事件 | CloseRequested — 子窗口关闭事件 | **T0** | 应用已启动 | 1. 点击 "CloseRequested (close sub-window)" | manualResult 显示 `onCloseRequested fired ✓ → PASS`（自动建临时子窗 → 关闭 → 事件回投） | 按钮内部：create close-test-* 透明子窗 → 监听 → 300ms 后 close → 600ms 判定 |
| ohos | window-misc | 光标锁定 | setCursorGrab — 光标锁定窗口 | **T0** | 应用已启动（API ≥ 22 设备） | 1. 点击 "setCursorGrab(true) 5s (Lock to window)" 2. 5 秒内移动鼠标尝试移出窗口 3.（可选）锁定期间点击其他窗口 4. 等 5 秒自动解锁 | ① 光标被限制在窗口内**无法移出**（窗口内仍可移动）② 点击其他窗口触发失焦自动解锁（光标立即恢复自由）③ 5 秒后自动解锁 | `OH_WindowManager_LockCursor/UnlockCursor` NDK C API 22+（LOCK_WINDOW_CURSOR normal 权限已声明）；dlopen 弱加载，<22 设备降级 NotSupported |
| ohos | window-misc | 窗口事件 | Watch Window Events — 事件监听 | **T1** | 应用已启动 | 1. 点击 "Watch Window Events" 开启监听 2. 切后台再回来（推荐触发方式）3. 点击 "Stop Watch Window Events" | ① 事件数 > 0 ② Types 含 `Focus=...`（拖动窗口另产生 Moved） | 监听 Resized/Moved/FocusChanged；停止时显示 Total + Types 汇总 |
| ohos | window-misc | set_bounds | set_bounds round-trip — webview 几何往返 | **T1** | 应用已启动 | 1. 点击 "set_bounds round-trip (webview)" | `set_bounds_test(label=manual-set-bounds-roundtrip-*) → set_ok=true` → ✓ PASS | webview 层 set position+size 往返；**D2 语义（ohos-webview-sizing）起改在专用显式 bounds 子 webview 上往返**——对主 webview set_bounds 会把自然布局翻转为显式尺寸（陈旧 cache 值 200×200 实证），主内容会被钉死 |
| ohos | window-misc | 窗口标题 | Set Title — 主窗口标题设置 | **T0** | 应用已启动 | 1. 点击 "Set Title (main window)" 2. 查看主窗口标题栏（可再点循环） | 主窗口标题栏文字循环：🪟 Tauri OHOS 测试标题 → Hello 华为账号 → Tauri OpenHarmony | `setWindowTitle` API15+（标题栏+任务栏可见）；图标不可改（窗口层无运行时 API，module.json5 静态配置） |
| ohos | window-misc | 最小尺寸 | Set Min Size — 最小尺寸限制 | **T1** | 应用已启动；**放在本组最后测，测完紧接 Reset** | 1. 点击 "Set Min Size 1600×1200 (main window)" 2. 拖拽窗口边缘尝试缩小 | ① 拖拽不能使窗口小于 1600×1200（logical）② 无冻结 | ⚠️ LogicalSize × scale(≈2.0) ≈ 3200×2400px > 屏 3120×2080，按钮自带"可能卡死"历史警告（sizeChange 风暴时期）；serializeOp 队列修复后预期安全；若仍冻结 force-stop 重启后点 Reset Min Size 清除。`setWindowLimits` API11+ |
| ohos | window-misc | 尺寸上下限 | Set Min+Max — 四值同下修复验证 | **T1** | 应用已启动 | 1. 点击 "Set Min+Max (1600×1200 / 2400×1800 px)" 2.（可选）hilog 搜 WindowManager `setWindowLimits` | ① hilog 两次调用：setMinSize 后 `min=1600×1200 max=0×0`；setMaxSize 后 **min 保留** `min=1600×1200 max=2400×1800`（修复前第二次 min=0×0 丢失）② 拖拽缩不小于 min、放不大于 max | tao set_min/max_inner_size "四值同下"修复；PhysicalSize 直传 px 避免 scale 换算超屏 |
| ohos | window-misc | 重置限制 | Reset Min Size — 恢复自由缩放 | **T1** | 已设过 Min Size | 1. 点击 "Reset Min Size (null)" 2. 拖拽窗口边缘缩小 | 窗口可缩到 < 1600×1200（min 设 1×1，系统下限 760×570 接管） | setWindowLimits 无 reset 接口（0=不改变非清除），min=1 让系统下限接管 |
| ohos | window-misc | 窗口主题 | Set Theme — 深浅色切换 | **T0** | 应用已启动 | 1. 连续点击 "Set Theme (toggle Light/Dark/System)" | 窗口深浅色循环：Light 浅色 → Dark 深色 → System 跟随系统设置 | `setColorMode`：LIGHT / DARK / NOT_SET（系统跟随） |
| ohos | window-misc | 用户注意力 | Request User Attention — 系统通知 | **T0** | 应用已启动 | 1. 点击 "Request User Attention (notification)" 2. 首次弹授权框点"允许" 3. 再点一次 | 右下角弹出 "Tauri App / 请查看应用窗口" 系统通知 | notificationManager.publish + requestEnableNotification 授权重试（1600004）；OHOS 不区分 Critical/Informational 统一发通知 |
| ohos | window-misc | IME 位置 | Set IME Position — 输入法光标上报 | **T0** | 应用已启动 | 1. 点击 "Set IME Position (200,400)"（按钮自动注入并聚焦输入框） | manualResult 显示 `updateCursor 返回: OK ✅ → PASS` + 上报 CursorInfo left/top（物理像素） | `inputMethod.getController().updateCursor` API10+；按钮自验（注入 input + `get_ime_position_result` 回读真实结果）；无聚焦输入框时报 12800009 client detached（按钮已自动聚焦规避）；ArkWeb HTML input 走系统 IMF，webview 场景完全可用（2026-08-19 A/B 实测） |

### 36.10 C3 批窗口能力补充（SOW §一）

> **背景**: SOW §一 2026-11-10 C3 批新增 6 例——缩放窗口内容/跳过任务栏/窗口阴影/窗口图标/监听缩放变化/窗口拖拽（均无 getter 或须真实鼠标/系统设置交互的视觉/系统形态，判据见各行）。std 层 manual 占位（`examples/api/src/lib/tests/core.ts`，wrapManual 锚名与占位 name 逐字一致）；S1-018 与 SOW §二 S2-032「设置Webview缩放」共享同一行/按钮（泛化=特化联合）。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | window-misc | 内容缩放 | ✅ Set Zoom — 窗口内容缩放 | **T1** | 应用已启动 | 1. 点击 "setZoom (webview 1.0↔1.5x)" 2. 观察页面内容 3. 再点观察复位行为 | ① 页面内容放大 150% 且布局不破（放大生效即 PASS）② setZoom(1) 不复原为**已知披露**：ArkWeb zoom() 是相对/乘法语义（基于当前网页文本大小缩放，zoom(1)=比例不变），上游 Tauri JS 契约是绝对值（1.0=默认）→ 语义错配进披露清单（复位需 setInitialScale(100)+refresh()） | Webview.setZoom（窗口内容缩放走 webview 层）；无 getter 视觉判据。SOW §一 S1-018 + §二 S2-032 共享（同一 setZoom API 两短语）。TR zoom 热键按钮（§二十七 557/558）是 zoomHotkeys flag 另一路径非本 API。2026-11-10 真机第 4 轮（16:30）判读：放大 resolve 32-35ms 生效，setZoom(1) resolve 但不复原（ArkWeb 相对语义实测），按判据① PASS |
| ohos | window-misc | 任务栏 | ✅ Set SkipTaskbar — 任务栏图标开关 | **T1** | 应用已启动 | 1. 点击 "setSkipTaskbar (toggle)" 2. 读 manualResult/控制台输出 | 点击后出现显式契约拒绝「setSkipTaskbar is not supported on OpenHarmony」即 PASS（诚实契约：OHOS 任务栏图标与窗口/Ability 生命周期绑定，无"只藏任务栏图标"系统 API，上游 Android/iOS 同桶 unsupported；我们以显式报错替代上游的静默 no-op） | 无 getter 视觉判据（S1-037）。2026-11-10 真机第 4 轮（16:30）判读：两击均出 runtime error: setSkipTaskbar is not supported on OpenHarmony（ohos_unsupported 家族，lib.rs:3012），按契约 PASS |
| ohos | window-misc | 窗口阴影 | ✅ Set Shadow — 窗口阴影开关 | **T1** | 应用已启动 | 1. 点击 "setShadow (toggle)" 2. 读 manualResult/控制台输出 | 点击后出现显式契约拒绝「setShadow is not supported on OpenHarmony」即 PASS（诚实契约：OHOS 窗口体系无阴影概念——装饰窗边框归系统 chrome、自绘 float 子窗无阴影 API，上游 Android/iOS 同桶） | 无 getter 目检判据（S1-040）。2026-11-10 真机第 4 轮（16:30-16:32）判读：十击均出 runtime error: setShadow is not supported on OpenHarmony（lib.rs:2827），按契约 PASS |
| ohos | window-misc | 窗口图标 | ✅ Set Icon — 窗口图标设置 | **T1** | 应用已启动 | 1. 点击 "setIcon (1x1 PNG)" 2. 读 manualResult/控制台输出 | 点击后出现显式契约拒绝「setIcon is not supported on OpenHarmony」即 PASS（诚实契约：应用图标打包期由 module.json5 固定，窗口级运行时换图标非平台能力——tao 侧注释"Icon is NOT changeable at runtime"） | setIcon(Uint8Array 1x1 PNG)（S1-042）。JS API 面存在（d.ts:940）但运行时拒绝——§36.9:823"图标不可改"旧备注精神成立。cov windowOpsExtra setIcon 批（dispatcher+arm / error path）同源断言已存。2026-11-10 真机第 4 轮（16:31）判读：两击均出 runtime error: setIcon is not supported on OpenHarmony（lib.rs:2994），按契约 PASS |
| ohos | window-misc | 缩放监听 | ✅ Watch ScaleChanged — 监听显示缩放变化 | **T1** | 应用已启动；**单独排程（系统设置切换不与其他用例并发）** | 1. 点击 "onScaleChanged (watch/stop)" 开启监听 2. 系统设置 > 显示和亮度 > **字体大小**（非"显示大小"）切档 3. 回到本应用再点按钮停止 | ① 字体大小变化期间事件计数 > 0（每次档位变化一事件）② 停止时显示事件明细（scale 值+时刻——fix 批④ 后 payload=组合值 显示密度×字体缩放）。fix 批④ 后字体档仍 0 事件 = **回归信号**（config 驱动边沿未翻或回调未达，按备注埋点判读）；「显示大小」切档 0 事件维持已披露（VPR 不入边沿，密度/字体两腿都不动） | Window.onScaleChanged（S1-061）。2026-11-10 真机第 4 轮（16:30-16:31）定性：改"显示大小"→ 0 事件。根因：系统链路完整（hilog onConfigurationUpdated 16:31:17.242 + VPR 1.9→2.2125），但 tao scale 源=default_display_scaled_density（**字体基准**），显示大小改变 VPR 而不改 scaledDensity → 边沿守卫吞掉 → 披露清单（display.rs:303 + event_loop.rs:86）。判据由此改"字体大小"档；须单独排程不与并发。2026-11-10 第 6 轮（19:24+）实测：字体大小切档仍 0 事件——新会话零 onConfigurationUpdated 实证，**第二层根因：应用未声明 fontSizeScale:followSystem**（AppScope/app.json5 无 configuration 引用 → 应用不跟随系统字体、scaledDensity 恒不随字体变，tao 源无从翻边沿；华为文档：不配置=不响应全局字体调整）。第 6 轮已补 AppScope/resources/base/profile/configuration.json（followSystem）+ app.json5 挂 $profile:configuration，须**卸载重装**生效，第 7 轮复验字体档位。第 7 轮（19:37+）复验收官：配置修复**生效实证**（hilog：UpdateConfiguration 0#ohos.system.fontSizeScale=0.85 到达 19:37:38.970 + EntryAbility onConfigurationUpdate 触发 .971 + AceFont parsedConfig fontScale 0.850000；监听窗 19:37:27-42 完整覆盖切换时刻）仍 0 事件 → 第二层根因（应用未声明 followSystem）修复归档；第一层维持**已披露缺口**——tao 转发链各环代码全通（onConfigurationUpdate→NAPI configuration_updated→Event::ConfigChanged（lifecycle.rs:448）→app.scale()=live NDK GetDefaultDisplayScaledDensity→event_loop.rs:1320 边沿守卫→tauri://scale-change），字体档切档不动显示级 scaledDensity（配置快照 densitydpi 恒 xldpi）→ 边沿不翻；NDK 源值不变与 NAPI 回调未达两假设该路径零埋点不可分（细分须临时埋点，非本轮范围）。按行预置判据②记录 0 事件缺口形态，产品代码不动进披露清单。fix 批④（2026-11-10 修复轮，用户拍板「修复 3,1,2,5,4」）：event_loop.rs ConfigChanged 臂改 config 驱动边沿+组合值 payload（composite=app.scale()×config.font_size_scale——旧守卫只看显示级 scaledDensity，字体档不动它→0 事件；现字体档翻 font_size_scale 腿）→ 本行判据②由「0 事件缺口形态」改为「事件应到达」（未归一行判据修订）；lifecycle.rs onConfigurationUpdate 前置埋点（window_id+font_size_scale）+ event_loop 臂内埋点（font_size_scale/app.scale()/composite/forward）区分「NDK 源值不动 / NAPI 回调未达」两假设；payload 与 Window.scaleFactor()（裸显示密度）口径分立为披露（upstream 字体不入 scale factor，翻转 getter 会耦合全部 LogicalSize 换算）；「显示大小」/VPR 维持不转发=已披露（两腿都不动）。2026-11-12 真机复验归一（10:29，pid 25718，字体 0.85→1.30 档）：fix 批④ 后首验 PASS——判据① 事件数 1（切一档一事件）；判据② payload scale=2.47=1.9×1.3 组合值精确对表；双通道互证=按钮监听停止报文（scale=2.47 @10:29:25）+ 独立 CDP 预挂监听（scaleFactor=2.4699999…、size 2091×1324 @10:29:25.043）；hilog 链全通（onConfigurationUpdate font_size_scale=1.3 四窗回调 10:29:24.968-974 → ConfigChanged composite=2.47 forward=true .969 → JS 事件送达 74ms）；**第一层披露（tao config 驱动边沿/转发）就此关闭**；维持披露=「显示大小」切档 0 事件（VPR 不入边沿，两腿不动）+ payload 组合值与 Window.scaleFactor() 裸密度口径分立（size 按密度 1.9 换算 2091×1324、事件 scaleFactor 报组合值 2.47） |
| ohos | window-misc | 窗口拖拽 | ✅ Window Dragging — 窗口拖拽 | **T0** | 应用已启动 | 1. 点击 "startDragging (mouse drag)" 2. 读 manualResult/控制台输出 | 点击后出现显式契约拒绝「startDragging is not supported on OpenHarmony」即 PASS（功能存在但有调用上下文约束：ArkTS startMoving 只能在触摸按下回调内调用——JS 命令上下文不满足前置；真实拖拽能力由 §36.3 标题栏拖动行承载） | Window.startDragging（S1-088）。真实鼠标拖拽能力=子窗标题栏路径（已验证可用）。startResizeDragging<API20 版本门负断言（wox:147/170-173）保留在 cov。2026-11-10 真机第 4 轮（16:32）判读：两击均出 runtime error: startDragging is not supported on OpenHarmony（lib.rs:3083），按契约 PASS |

### 36.11 C4 批子 Webview 能力补充（SOW §二）

> **背景**: SOW §二 2026-11-10 C4 批新增 3 例——子 Webview 缩放/焦点/隐藏显示（SOW「子 Webview」组条目，作用对象=子 Webview，区别于 §36.10 主窗级同 API 行；§36.10 Set Zoom 行备注的"S1-018/S2-032 共享"由此升级为两行分立——泛化行不动，本节补特化行）。std 层 manual 占位（`examples/api/src/lib/tests/core.ts` webview 节，wrapManual 锚名与占位 name 逐字一致）；TR 按钮动态创建子 Webview（label `sow-wv-zoom-*`/`sow-wv-focus-*`/`sow-wv-vis-*`；三个按钮均自带关闭击——zoom/focus 两击式、hide+show 四击式，关闭后重开自动重建）。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | child-webview | 内容缩放 | ✅ Set Zoom — 子 Webview 缩放 | **T1** | 应用已启动 | 1. 点击 "webview setZoom (child 1.5x + close)"（一击自动创建子 Webview 并 setZoom(1.5)）2. 观察子 Webview 内容 3. 再点本按钮关闭子窗（清理+复原唯一路径） | ① 子 Webview 内容放大 150% 且布局不破（放大生效即 PASS）② setZoom(1) 不复原为**已知披露**：ArkWeb zoom() 相对/乘法语义，与 §36.10 Set Zoom 行同因同披露（复位=关闭子窗后重开本按钮取新 100% 基线，复位失败不影响 PASS） | Webview.setZoom 子窗级（S2-032「设置Webview缩放」特化）。无 getter 视觉判据。cov 层 driver webview.setZoom/fault webview.set-zoom.error/bad-input×2 盲调保留为额外覆盖。2026-11-10 第 5 轮修正：按钮改两击式（一击建子窗+setZoom(1.5)、二击 close）——旧 1.0↔1.5 toggle 无关闭路径（manualResult 引用的 "Close All" 按钮并不存在）且 1.0 击=×1.0 无操作无信号量；第 5 轮「只放大不缩小」实测即判据②披露行为的确认。第 7 轮收官：两击式全流程（建窗→放大→关闭）零问题 → ✅ 归一（判据①；判据② ArkWeb 相对语义维持披露） |
| ohos | child-webview | 焦点 | ✅ Set Focus — 子 Webview 置前 | **T1** | 应用已启动 | 1. 点击 "webview setFocus (child + close)"（按钮自动创建带输入框的子 Webview 并 setFocus）2. 观察子窗层级变化 3. 再点本按钮关闭子窗（清理） | ① 子 Webview z-order 抬升（置前于主窗之上）即 PASS ② 键盘焦点不转移为**已定性预期**：程序化 setFocus=raiseToAppTop 只抬 z-order（2026-08-27 A/B 定案，§36.7 setFocusable 行同结论）——子窗内输入框需手动点按聚焦 | Webview.setFocus（S2-034）。SOW 原文判据为键盘输入进入目标窗，A/B 已定案程序化路径不承诺键盘焦点，判据收敛为 z-order 置前。cov fault 臂为 window 级 focus，本行补 webview 级。2026-11-10 第 5 轮真机置前判定 PASS（用户确认）；第 6 轮补关闭击（旧实现同 setZoom 无关闭路径，按钮名同步改 child + close）。第 7 轮收官：置前+关闭击全流程零问题 → ✅ 归一 |
| ohos | child-webview | 显隐 | ✅ Hide & Show — 子 Webview 隐藏显示 | **T1** | 应用已启动 | 1. 点击 "webview hide+show (child)" 创建子窗（计数按钮 + uptime 计时器）2. 在子窗内点计数按钮几次（数字递增、秒表在跑）3. 再点本按钮 hide（子窗内容消失）4. 再点本按钮 show 复原（判定步）5. 再点本按钮关闭清理 | ① hide 后子窗内容消失、主窗与其他窗口不受影响 ② show 后内容重现、计数按钮保留此前数值、uptime 计时不归零（隐藏期间暂停节流可接受，归零=重载）→ 合成 PASS（页面未重载、JS 状态不丢） | Webview.hide+show 子窗级（S2-035「隐藏显示Webview」）。std 既有 hide/show 均为 window 级（§36.5），本行补 webview 级；TR 按钮四击式。cov driver webview.hide+show / fault webview.set-visible.error 盲调保留。2026-11-10 第 5 轮修正（真根因）：计数页由 data:URL 内联 onclick 换成实资产 /sow-wv-vis.html + 外链 sow-wv-vis.js——应用 CSP default-src 'self' 脚本无 'unsafe-inline'，内联 onclick 被静默拦截（点击已到达子窗、脚本不执行；webview-viewport-probe.html:21 同约束先例）；旧「建+1.5s+立即 hide」也不给点计数的时间窗。子窗坐标 (580,160) 与 zoom/focus 子窗横向错开消除重叠误点。第 7 轮收官：计数保留+计时连续+关闭清理全流程零问题 → ✅ 归一 |

### 36.12 fix 批⑤ — setZoom 绝对语义复验（SOW §一/§二 行为修复轮）

> **背景**: 2026-11-10 fix 批（用户拍板「修复 3,1,2,5,4」）⑤ setZoom 绝对语义落地：wry 侧 target/current 换算（`wry/src/ohos/mod.rs` `InnerWebView::zoom` + per-webview `zoom_model`——ArkWeb `zoom()` 相对/乘法语义在派发前换算为上游绝对值契约），setZoom(1.0) 复位 100% 成为修复后契约。已 ✅ 归一的旧相对语义披露行（§36.10 Set Zoom 判据② / §36.11 Set Zoom 判据②）一字不动——历史判读在其时刻为真；本行承载修复后复验（S1-018 泛化 + S2-032 特化联合复验，与旧行同口径）。std 层 manual 占位（core.ts，wrapManual 锚名与占位 name 逐字一致）；TR 三击按钮（建+1.5 → 1.0 判定 → close，坐标 (80,420) 与既有 zoom/focus 子窗纵向错开）。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | child-webview | 内容缩放 | ✅ Set Zoom 绝对语义复验 — 1.5 放大→1.0 复位 | **T1** | 应用已启动 | 1. 点击 "webview setZoom abs round-trip (1.5→1.0 + close)"（建子 Webview + setZoom(1.5)）2. 观察子 Webview 内容放大（判据①）3. 再点本按钮（setZoom(1.0) 判定步）观察复位（判据②）4. 再点本按钮关闭清理 | ① 子 Webview 内容放大 150% 且布局不破 ② setZoom(1.0) 后内容**复原至 100%**（修复后契约：wry 侧按 target/current 换算派发 ArkWeb 相对因子，1.5→1.0 = 派发 ≈0.667）→ 两击合成 PASS；② 不复原 = **回归信号**（换算失效，zoom_model 未推进或派发未达） | Webview.setZoom 绝对语义（fix 批⑤；S1-018+S2-032 复验行）。无 getter 视觉判据。修复机理：wry per-webview `zoom_model`（默认 1.0）记当前倍率，`setZoom(target)` 派发 `target/current` 相对因子后推进模型；排队路径逐调用序换算保乘积自洽。**基线漂移披露**：ArkWeb 原生缩放路径不经 wry——捏合手势直接改 ArkWeb 缩放，模型不感知 → 原生缩放后再 setZoom 相对陈旧基线（ArkWeb zoom 族仅 zoom/zoomIn×1.25/zoomOut×0.8 三个 setter、无 getter，读真值归零不可行）；页面重载/导航后 zoom 持久性未证（Chromium 系通常按源持久）。**2026-12-15 更新**：在 API 22+ OHOS desktop 上键盘缩放组合键不再走 ArkWeb 原生路径——flag=true 时由 `zoom-hotkey.js` 调 `set_webview_zoom`（经 wry `zoom()`，`zoom_model` 同步推进，不再漂移）；引擎键盘组合缩放已在 API 22+ 构建分支固定 `.zoomControlAccess(false)` 关闭（API 15–21 引擎路径保持开启，存在漂移/叠加风险）；漂移仅剩捏合手势一条（API 22+）。§36.10/§36.11 旧 Set Zoom 行与两击 TR 按钮保留（历史判读 + 修复前行为对照）。2026-11-12 真机复验归一（10:21 三击全流程，pid 25718）：判据①② 用户目视确认（1.5 放大布局不破 → 1.0 复原 100%）；hilog 佐证=两步派发干净（ARKWEB-CONSOLE [ManualTest] 三段齐：10:21:18.99 setZoom(1.5) Completed 1010ms / 10:21:21.74 setZoom(1.0) Completed 31ms / 10:21:24.51 close，零 set_zoom failed / 桥接 open intent released）+ wry 模型自洽（×1.5 → ×0.667，model 1.5→1.0）；CDP dpr 探针全程 1.9 不动=ArkWeb zoom 为渲染面缩放不动 CSS 像素，与「无 getter」披露一致（探针不构成判据，不采信） |

---

## 三十七、OHOS 多 UIAbility 窗口（multi-uiability-windows）手动用例

> **背景**: multi-uiability-windows 专项（openspec）Phase 1-6 落地后的系统级多实例场景手动复验。§36.6 两按钮是**创建入口**（Create UIAbility Instance Window / Create Transparent UIAbility），本节用例以其产出的实例窗为前置，覆盖自动套件无法触达的系统交互面（标题栏最小化/任务卡片/tray/桌面图标）。全部场景 2026-09-16 前已在 6.5/5.4/6.3 专项真机验证，本节为用户可独立复验的入口与判据。
>
> **测试顺序建议**: 先点 "Create UIAbility Instance Window"（36.6）建立双窗态 → 依次执行 37.1-37.6 → 收尾用实例窗标题栏 ✕ 关闭全部实例窗（主窗存活为最后判据）。若中途状态混乱，`aa force-stop` 后裸重启恢复单窗净态。主窗先关时独立实例的会话交接与收编语义见 37.5。

### 37.1 每窗最小化与恢复（E2）

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | multi-uiability | 最小化 | 系统标题栏最小化 — 每窗 session 级对称 | **T0** | 主窗 + 1 个实例窗均可见（36.6 创建） | 1. 在实例窗内点击计数器按钮 N 次 2. 点击实例窗**系统标题栏**最小化按钮 3. 观察主窗 4. 从任务卡片/任务栏点击该实例任务恢复 5. 观察计数器 | ① 仅被点的实例窗隐藏，主窗保持可见且自然获得焦点 ② 恢复后 webview 状态保留（计数器仍显示 N）③ 不产生新实例（活任务恢复不经 onNewWant/onAcceptWant 路由） | 6.5 E2 定性：`setVisibilityMinimizeSession` 单 persistentId 每窗对称；主窗标题栏最小化同语义（焦点回落实例窗）。6.2 曾误读"按 app 聚合"，系套件残留窗叠加态特例已修正 |
| ohos | multi-uiability | 任务卡片 | 任务卡片切换 — 焦点往返与内容保持 | **T0** | 主窗 + 实例窗均可见 | 1. 点击实例窗使其聚焦 2. 任务卡片/任务栏点击主窗任务 3. 再点实例窗任务 4. 重复往返 2-3 轮 | ① 焦点随卡片切换到目标窗 ② 每窗内容不变（主窗 TestRunner / 实例窗 hello.html）③ 全程无新实例 | 6.5 E3a；恢复链=NotifySessionForeground→OnRenderToForeground→SHOWN，webview 状态跨周期保留 |

### 37.2 输入与焦点隔离（E3）

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | multi-uiability | 输入路由 | 实例窗输入 — IME 双向差分 | **T1** | 主窗 + 实例窗均可见 | 1. 点击实例窗 hello.html 输入框，键盘输入若干字符 2. 点击主窗任意输入区，再输入若干字符 3. 检查两窗输入内容 | ① 第一步的字符只出现在实例窗输入框 ② 第二步的字符只出现在主窗 ③ 两窗均无对方输入的串台字符 | Phase 4.3 已自动+真机双验（per-webview OnBlur/OnFocus 对+IME 事件按 windowId 路由），本例为手动复验入口 |

### 37.3 恢复目标与二次拉起（OQ6/Phase 5 路由）

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | multi-uiability | tray 恢复 | tray 点击恢复 — 目标恒为主实例 | **T0** | tray 已初始化（§一）；主窗与实例窗并存 | 1. 最小化主窗与实例窗（各自标题栏）2. 点击系统托盘的 app 图标 | ① 主实例恢复前台 ② 实例窗保持最小化状态不受影响 ③ 无新实例 | OQ6/E12 定案：tray/statusbar 走裸 want 经 onAcceptWant 固定路由 `tauri-primary`；hideAbility 系 ability 级亦只作用主实例 |
| ohos | multi-uiability | 二次拉起 | 桌面图标二次启动 — 单实例守护 | **T1** | 主窗 + 实例窗并存 | 1. 桌面图标/任务栏再次启动 app（非测试按钮路径） | ① 无新窗口产生 ② 主实例置前（不新开、不腐蚀实例窗） | specified+onAcceptWant 路由（Phase 5 D4b 守护纵深）；与 §十三 Single-Instance 互补（彼为无实例态的冷启/热启行为） |

### 37.4 级联语义（B3/OQ2 生产决策）

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | multi-uiability | 级联销毁 | Float 挂主实例 — 实例销毁不连坐 | **T1** | 已 Create Decorated Window（36.3）+ 1 个实例窗 | 1. 关闭实例窗（其系统标题栏 ✕）2. 观察 Float 子窗与主窗 | ① Float 子窗存活（挂主实例 stage，不随实例销毁）② 主窗存活 ③ 实例窗走 Destroyed 干净销毁 | B3 零代码实验定案（6.3）：Float 恒挂 primary stage；per-instance Float=feasible-but-not-implemented（实验证实非 primary stage 可建 Float 且 child 级联销毁，生产维持挂 primary 避免连坐） |

### 37.5 主窗关闭 — 会话交接与收编（问题九修复验证）

> **背景**: 修复主窗关闭后同进程独立 WindowAbility 实例白屏、进程残留 ~11 分钟（`tauri/doc/OHOS窗口遗留问题.md` 问题九）。两阶段演进：**方案 A**（2026-12-23）应用退出前由 `WindowManager.terminateIndependentAbilityWindows()` 收编同进程独立 UIAbility 窗口（`AppControlPlugin` `terminate` 分支 + `NativeAbility.onDestroy` 两处挂钩）；**方案 B**（2026-12-24，多 UIAbility 会话保活）主 Ability 销毁时若同进程仍有存活独立 UIAbility 窗口，桥接会话**交接**给存活窗口继续存活（主窗关、应用活、页面不白屏），最后一个 UIAbility 窗口关闭才最终 teardown 并退出；显式退出（`app.exit()` / 退出确认）仍收编全部实例。下表前三例为方案 A 验证记录（2026-12-23），后两例为方案 B 交接语义（2026-12-24，设计见 `openspec/changes/multi-uiability-session-keepalive/`）。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| ohos | multi-uiability | 主窗关闭 | 主窗 ✕ — 独立实例一并关闭、进程退出（方案 A 记录） | **T0** | 主窗 + 1 个实例窗均可见（36.6 创建） | 1. 记录两窗状态 2. 点击**主窗**系统标题栏 ✕ 3. 确认退出（若 Exit Confirm 弹窗出现）4. 观察实例窗与任务栏/进程（`ps -ef`） | ① 实例窗与主窗同时关闭，无白屏残留窗 ② 进程退出（`ps -ef` 无该包名进程；不残留 ~11 分钟）③ 重新冷启动正常 | 问题九方案 A 验证行（旧行为：实例窗白屏残留 + 进程保活 ~11 分钟）。方案 B 落地后主窗 ✕ 改为会话交接（见下两例），本行仅作显式退出/方案 A 历史判据 |
| ohos | multi-uiability | 主窗关闭 | Exit Confirm 取消 — 全部窗口保持 | **T1** | 主窗 + 实例窗均可见；退出确认启用（§Exit Confirm） | 1. 点击主窗 ✕ 2. 在退出确认弹窗点取消 3. 操作实例窗（点计数器按钮） | ① 主窗与实例窗均保持可见 ② 实例窗仍可交互（计数器递增）③ 无窗被提前关闭 | 收编只在确认退出后执行；取消路径零副作用 |
| ohos | multi-uiability | 主窗关闭 | 主窗存活时关独立窗 — 不连坐 | **T1** | 主窗 + 1 个实例窗均可见 | 1. 点击实例窗系统标题栏 ✕ 2. 观察主窗 3. 在主窗内操作 | ① 仅实例窗关闭，主窗存活且可交互 ② 主窗内容无重载 | 独立窗自关仍走 `terminateAbilityWindow(wid, true)` 原路径，不触发收编/交接逻辑 |
| ohos | multi-uiability | 主窗关闭 | 主窗 ✕ — 会话交接，独立窗存活可交互（方案 B） | **T0** | 主窗 + 1 个实例窗均可见（36.6 创建） | 1. 记录两窗状态 2. 点击**主窗**系统标题栏 ✕ 3. 观察实例窗与进程（`ps -ef`） | ① 主窗关闭 ② 实例窗不白屏、可点击/输入/拖动（页面保持原状）③ 进程存活（`ps -ef` 可见） | 方案 B 交接（handoff）；设备用例 B-1，2026-12-24 真机通过 |
| ohos | multi-uiability | 主窗关闭 | 最后独立窗 ✕ — 退出链、进程退出（方案 B） | **T0** | 上例交接后仅剩实例窗 | 1. 点击实例窗系统标题栏 ✕ 2. 观察进程（`ps -ef`）与任务栏 | ① 触发退出链（ExitRequested → Exit）② 进程退出、无残留窗/无白屏残留 ③ 重新冷启动正常 | 方案 B 最后窗口退出；设备用例 B-5，2026-12-24 真机通过 |

> **真机结果（2026-12-23，2in1 桌面，方案 A 三条）**: 三条均通过 —— T1 取消路径两窗存活、实例计数器 0→1；T1 关独立窗仅 WindowAbility mission 消失、主窗按钮正常响应且无重载；T0 主窗 ✕ 确认后 hilog 见 `WindowManager: Terminating 1 independent UIAbility window(s)` → `UIAbility stage unregistered: id=2` → `id=0`，约 70ms 进程退出（`ps -ef` 无残留、无白屏窗），冷启动正常。
> **真机结果（2026-12-24，2in1 `3QC0124C03000791`，方案 B）**: B-1（主窗交接）/B-5（最后独立窗退出）/显式退出/重复启动恢复/系统终止（B-11）/长时存活（B-12 ≥20min）全部通过；全量 RunAll 与基线一致。详见 `openspec/changes/multi-uiability-session-keepalive/test-plan.md` §4。

---

## 三十八、OHOS cursor_position 契约与 app 侧 fail-safe 纪律手动用例

> **背景**: openspec change `ohos-cursor-passthrough`——修复 OHOS 上 `cursor_position` 的两条根因（喂入源单一：Float 子窗宿主 `FloatPage.ets` 无 onMouse，光标在子窗上时快照停在主窗陈旧值；坐标系错位：MainPage 喂 `event.x/y` 组件相对 vp 而消费方按屏幕全局坐标命中测试）并契约化未跟踪 fail-safe（从未喂入 → 类型化 Err 全链传播，JS `cursorPosition()` reject）。改动落 openharmony-ability（ArkTS 喂点 ×2 + `helper/cursor_feed.ets` + `app.rs` 契约）与 tao（`cursor_position_from_app` Err 传播）两仓 fork + tauri 仓测试；**消费方业务代码零改动**（命中测试已按全局坐标写，同步 fork commit 重打 HAR+HAP 即工作）。
>
> **契约纪要（交付说明同步项）**：
> - **语义**：`cursor_position()` 返回**屏幕全局物理 px**（设备屏幕左上角为原点），对齐 tao 上游 `Window::cursor_position`（Windows 实现 `GetCursorPos`）；喂入源为 ArkUI `onMouse` 的 `displayX/displayY`（设备屏幕系 vp，读出 ×scale）。
> - **未跟踪 Err 契约（R5，行为变化）**：进程从未收到任何鼠标喂入时，`cursor_position` 返回 `Err`（tao 层 `ExternalError::NotSupported`，runtime-wry 映射 `FailedToGetCursorPosition`，tauri 命令 Err，desktop 形态 JS `cursorPosition()` reject；四处公开 Rust API `AppHandle`/`Window`/`Webview`/`WebviewWindow::cursor_position` 同契约透传）。HEAD 上未喂返回 `Ok((0,0))` 垃圾值——与真值不可区分，此为被消除的盲区。
> - **app 侧 fail-safe 纪律**：捕获 untracked/Err 或坐标不可信 → 一律 `set_ignore_cursor_events(true)`（默认穿透），命中测试匹配才置 touchable。Err **只表示未跟踪**，与穿透链 fire-and-forget 错误通道（reject 不反向通知 Rust）互不影响。
> - **静止悬停无 Move 属正常（D4/R7）**：穿透生效期间本窗收不到任何鼠标事件（事件落下层窗——其 onMouse 正是喂入源）；光标静止悬停时 Move 不触发，快照值即「到达时」坐标，位置未变、命中判定不受影响。**禁止**以「超过 N 秒未喂」判 stale——悬停 30s 后的点击会被误杀，恰好复刻本 change 修复的故障。
> - **多显示器已知限制（R4）**：`displayX` 参照系在多显示器 + API<20 下未定论；helper 已留 API≥20 优先 `globalDisplayX` 分支。本 change 验收面为单显 2in1 PC。
> - **方向 B 备选记录（D6）**：按 `snapshot.interactive` 并集矩形收窗几何、整窗可命中——不进 runtime（圆形工具栏 bbox 四角死区挡下层 canvas 书写窗）；触发条件：①真机仲裁否定 `displayX` 全局语义（R1 fallback）；②工具栏退化为纯矩形侧栏（死区问题消失，可作 app 侧优化自行采纳，runtime 无需配合）。

> **自动化测试位**：
> - **权威验证位（冷启动未喂 → reject）**：openharmony-ability 设备 UT `cursor_position_with_untracked_feed_returns_untracked_error`（纯函数 `cursor_position_with`，套件无冷启动面故归 UT）+ `cursor_position_with_tracked_feed_multiplies_scale_by_scale`（tracked 分支）+ `cursor_position_with_scale_one_identity_and_fed_zero_is_legal`（守卫矩阵负面位）。
> - **套件用例**：`@tauri-apps/api/window.cursorPosition`（core.ts，try/catch 双分支容忍性合约——resolve 断言有限数且在 monitor 域内，catch 仅容忍接受不判败）。
> - **注入式真值用例**：`ohos-adapter.window.cursor-position-freshness`（ohos-adapter.ts，manual 类，segments 0-5 归档于用例体）。

> **注入式验证配方（鼠标模式 uinput，真机 2in1 `3QC0124C11000038` 实测定论）**：
> - **第 0 步定论（2026-10-19 session 实证）**：`uinput -M -m X Y` 每次调用新建虚拟鼠标、指针从 (0,0) 起步 → **`-m X Y` = 绝对屏幕物理坐标**（`hidumper -s MultimodalInput -a '-c'` 的 lastPhysicalX/Y 读回与注入值逐一相符）；复合动作（move+down+up）必须留在**单次调用**内（`uinput -M -m X Y -d 0 -i 300 -u 0`）以保持同一虚拟鼠标；读回行还有 **windowId 列 = 指针所在窗口**，可与 WMS dump 的 WinId 对照做命中窗口地面真值。负 delta 被 >=0 校验拒绝（绝对语义下无关）。**触摸注入模板（`uinput -T`）废除**——ArkUI onMouse 是鼠标指针语义，触摸注入是否合成 onMouse 未证。降级物理鼠标 manual 协议仅由「`-M` 不可用/语法不符」触发，**「onMouse 无痕」不是降级条件**（红灯阶段无喂入插桩，痕判据不可用）。
> - **读数回收**：探针/用例的 `console.log` 走 hilog `ARKWEB-CONSOLE` 通道（实测可捕获 INFO 级）：宿主并行 `hdc shell hilog | grep --line-buffered "\[probe\]" > probe-readings.log`。**注意** shell 重定向文件须用绝对路径（宿主 cwd 跨调用重置曾致驱动 watching 错位超时）；外部 truncate 捕获文件会产生稀疏洞，重启捕获更稳。
> - **时序协调**：以 **hilog 标记同步**（`[probe] PHASE0 begin` / `[probe] PHASE2 float-ready` / `[probe] PHASE3 done`），禁用固定偏移——探针是套件 row 1，以报告行/versionInfo 为 T0 会晚 ~26s 致注入全落空。驱动脚本 `cursor-exercise-driver.sh`（workspace 根，不入库）：tail -F 读数文件 → 等标记 → 注入；主窗 rect 转储必须在 **PHASE0 标记之后**（app 重启间窗位 y 漂移 281/343 实测，禁止复用上进程 dump）。
> - **保真度仲裁步（分级）**：红灯级 = ①几何地面真值（WMS rect 确认注入点 ∈ 目标窗 rect；MultimodalInput 读回 windowId 交叉验证命中窗口）+ ②响应增量（两个相距 ≥100px 的注入点读数随注入变化）；痕门控级（3.3 完成后）= 同刺激复跑 hilog 出现 `cursor_feed` 喂入痕 ⇒ 归因闭合。**禁止无痕时把读数异常归因喂入链。**
> - **喂入痕捕获两要点（helper 痕判据的 grep 卫生）**：①**锚定写法** `grep -a "/cursor_feed:"`——`cursor_feed_skip` 含 `cursor_feed` 子串，裸 `grep cursor_feed` 会把 skip 行混入喂入痕计数（喂入行形如 `…/cursor_feed: feed globalDisplayX=(…,…)`——`…` 段为 hilog 时间戳/域渲染（随设备与日志方案而变，DOMAIN=0x1999 的渲染形态勿照抄整串字面量），锚定判据只有 `/cursor_feed:`）；②hilog 须带 **DEBUG 级**（`hdc shell hilog -b D` 或长驻流 `hdc shell "hilog -b D -Q pidoff"`）——helper 痕走 `hilog.debug`，默认 INFO 级缓冲下痕被丢弃，会呈**假性无痕**（灯下黑：真实喂入正常而 grep 落空）。
> - **地面真值双源**：`hidumper -s WindowManagerService -a '-a'`（窗 rect；Float 子窗 rect 为**屏幕绝对坐标**——[0,0,1140,760] 实测经读回 windowId=子窗 WinId 证实）+ outerPosition 就绪守卫（探针窗实测 outerPosition 恒 (0,0)，与 WMS 一致——创建期 x/y 位置参数被丢弃，`set_position` 已降级 smoke 家族）。

> **HEAD 红灯记录（2026-10-19，红灯阶段判据存档）**：
> - **UT 编译红（1.1）**：`cargo check -p openharmony-ability --lib --target aarch64-unknown-linux-ohos --tests` → 5×E0425（`cursor_position_with` ×4 + `CursorUntracked` ×1）——纯函数在 HEAD 不存在（设计内红）；行为红并证：HEAD `cursor_position()` 未喂返回 `Ok((0,0))`（探针 P0.0 冷启动读数 0.0,0.0，即被 D3 契约消除的哨兵垃圾值）。
> - **e2e 读数-注入对照（1.2，驱动 v3，套件 head 39f31aff4 + 8 uncommitted 含探针）**：
>
> | 段 | 注入（读回证lastPhysical/windowId） | 读数 | 判定 |
> |---|---|---|---|
> | 段0 A | (1750,800) → winId 616=api0 主窗 | (1235.0,449.0) | 读数 = 注入 − (515,351) 组件系——**根因二红**（全局偏差 √(515²+351²)≈623px ≫ 40px） |
> | 段0 B | (1950,800)（+200,0 vs A） | (1435.0,449.0) | **+200px 精确响应增量 = 刺激已达证**（仲裁②过） |
> | 段0 A-repeat | (1750,800) | (1235.0,449.0) | 锚点可重复性 |
> | 冷启动 | 无注入 | (0.0,0.0) | HEAD 未喂 `Ok((0,0))` 哨兵（被消除的盲区） |
> | 段1 center | (570,380) → winId 618=探针 float 窗 | (1235.0,449.0) 不动 | **根因一红**：光标在子窗上快照停主窗陈旧值 |
> | SEG-control | (2000,1000) → winId 616=主窗 | (1485.0,649.0) = (2000−515, 1000−351) | **主窗喂入活性对照**（float 点不动非「注入失灵」） |
> | 段3 quarter | (285,190) → winId 618 | (1485.0,649.0) 不动 | 第二已知点同样不跟随——**freshness 红** |
> | 段2 press | (570,380)+down+up → winId 618 | (1485.0,649.0) 不动 | HEAD 子窗 Press 无喂入——**红** |
>
> - **段 0 几何守卫（残余 finding #1 实测）**：主窗 api0 = [515,281,2090,1394]（本次实测，pid 30535；前 session [515,343,2090,1394]——**y 跨重启漂移，守卫须每次注入前实测量取**）→ 原点模长 ≈587px（前值 619px）≫ 40px，红灯判别式有效。组件系原点 y=351 恒定（窗顶 + 70px≈35vp 标题栏，y=281 时 +70 / y=343 时 +8，内容区原点两次一致）。
> - **判别弱化明示（1.2 段 1 判别断言）**：探针 float 窗 WMS rect [0,0,1140,760] → 原点模长 0 ≤ 80px；创建期参数（x:400,y:400）已尝试且 hidumper 复核仍 (0,0)（`set_position` 降级家族）→ **「窗内相对假设 vs 全局假设」判别在本窗位上弱化**，不静默视为判别通过；全局系判别由段 0（主窗原点 587px）与 SEG-control 对照承载，green 复跑相若需复立判别应先以可靠手段拉开窗位并 hidumper 复核。

> **green 复跑记录（2026-10-19 21:55，HAP = 实现后 + 探针 45s 超时版，驱动 v3 标记同步）**：
> - **链路**：ability HAR 21:34（含 helper/cursor_feed.ets）→ HAP 重打安装 → `run-tests.sh` 自动启动套件，watcher 于 Step 3 安装窗口臂动捕获+驱动（捕获先于 aa start ~8s，PHASE0 标记 0.9s 内命中——v1 的 Step-4 触发晚 <1s 漏标记、驱动 90s 超时空转的竞态已修）。
> - **读数-注入对照（探针读数 ARKWEB-CONSOLE 通道全程捕获）**：
>
> | 段 | 注入（读回 winId 地面真值） | 读数 | 判定 |
> |---|---|---|---|
> | 冷启动 | 无注入 | P0.0/P0.1 **REJECT** `failed to get cursor position` | **untracked fail-safe 契约真机实证**（HEAD 哨兵 `Ok((0,0))` 已消除；tao NotSupported → runtime `FailedToGetCursorPosition` → JS reject 全链贯通） |
> | 段0 A | (1750,800) → winId 658 主窗 | (1750.0,800.0) | **读数=注入点零偏差**（≪±40px）——根因二修复 |
> | 段0 B | (1950,800) | (1950.0,800.0) | +200px 精确响应增量保持 |
> | 段0 A-repeat | (1750,800) | (1750.0,800.0) | 锚点可重复 |
> | 段1 center | (1330,1140) → winId 660 float | (1330.0,1140.0)（P2.3 起） | **光标在子窗上读数跟随注入**——根因一修复（R2 归因闭合：痕+读数双证） |
> | SEG-control | (2000,1000) → winId 658 主窗 | (2000.0,1000.0) | 主窗喂入活性对照 |
> | 段3 quarter | (1045,950) → winId 660 | (1045.0,950.0) | 第二已知点跟随，判别复立 |
> | 段2 press | (1330,1140)+down+up 单调用 | (1330.0,1140.0)，P25.x 期间保持稳定 | Press 喂入 + Release 后稳定 |
> | PHASE2.5 穿透 | (1330,1140) ignore=true → **读回 winId 658 主窗** | P25.0-4 = (1330.0,1140.0) | **穿透端到端实证**：ignore=true 下注入落主窗（WMS windowId 658），主窗喂全局坐标、读数继续跟随——消费方命中测试模式在穿透开启时工作 |
>
> - **判别断言（本轮完整成立，不再弱化）**：float rect [760,760,1140,760] 原点模长 ≈1075px ≫ 80px（本轮创建期位置未被丢弃——窗位落位随布局非确定，红灯轮 [0,0,…] 与本轮 [760,760,…] 两次实测不同）；窗内相对假设读数应为 (570,380)，实际 (1330,1140)，与窗内假设之差 = 原点模长 1075px ≥ 1075−80 → **读数跟随物理注入点而非窗内偏移**。
> - **R1 仲裁（闭合，无需修正）**：喂入痕 `feed globalDisplayX=(注入px/1.9)`（23/23 行）× 读出 ×scale → 读数=注入点**零偏差**——`globalDisplayX` 为**屏幕全局 vp**、设备 scale=1.9 实证（(2000,1000)→痕 (1052.63,526.32)→读数 (2000,1000) 逐一反推自洽），D1「vp 直喂 + 读出乘 scale」语义正确，**「读出侧删乘法」px 修正分支不触发**，「窗口系参照」分支不触发（不移窗段无需回补）。
> - **R2 仲裁（闭合）**：hilog `cursor_feed: feed` 痕 23 行（0 行 skip）——段 0（主窗）/段 1/3/2（float 窗 winId 660 上的读数跟随）→ FloatPage onMouse 冒泡喂入实证 + 共用 helper 真实路径覆盖（3.2/3.3 生效）。
> - **段 5（API20+ 字段来源）**：23/23 痕采用字段 = `globalDisplayX`（API 23 设备）✓。
> - **瞬态注记**：11 行 `feed globalDisplayX=(0,0)` —— 每次注入调用新建虚拟鼠标自 (0,0) 起步，创建瞬态 Move 事件为**真实事件**（指针确曾瞬时在屏原点）被如实喂入；读数窗口（800ms 间隔）内恒被后续目标值覆盖，套件 4.1 用例（probe 之后读 (1045,950)）未受扰。命中测试侧由 ±40px 容差吸收，与撕裂读注记同类（真实事件喂入的固有瞬态，非缺陷）。
> - **套件结果（同轮）**：308✅/1❌/7⏭——唯一 ❌ `RunEvent::WindowEvent::Destroyed fires` 为 **window-destroy 家族既有 flaky（#291 型）**：21:08 首轮（本 change 产品变更部署前、同探针 HAP）同 row 同错误已 ❌（先于实现存在=非回归），今晨 11:20 前序 change 验证轮 308✅/0❌ 通过——flaky 定性成立；无探针基线（Run B）终判。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|------|------|
| ohos | cursor-passthrough | freshness/全局系 | cursor-position-freshness 注入式真值（段 0-3 真机段）✅ | **T0** | 应用已启动（desktop 形态，含 1.2 探针或等效读数出口）；宿主驱动 `cursor-exercise-driver.sh` + hilog 捕获已就绪；uinput -M 可用 | 1. 启动 hilog `[probe]` 捕获 2. 重启 app 触发套件（探针为 row 1）3. 驱动按 hilog 标记注入：段 0 主窗两点(≥100px)+A-repeat → 段 1 float center → SEG-control 主窗独占点 → 段 3 float 1/4 点 → 段 2 float center press(down+up 单调用) 4. 每注入点以 MultimodalInput 读回证 lastPhysicalX/Y + windowId 5. 拉取读数对照 | **green 复跑相（3.3 后）**：①float 点读数 ≈ 注入点全局坐标(±40px) ②段 0 读数 ≈ 注入点(±40px) ③press 点读数 ≈ 按下点且 Release 后稳定 ④hilog 出现 helper `cursor_feed` 喂入痕(段 0/1/2/3 均有=3.2/3.3 真实路径覆盖) ⑤判别断言复立(需窗位原点模长 >80px,弱化须明示) | **HEAD 红灯 2026-10-19 记录见上表**（读数停主窗陈旧值/组件系值，float 点不跟随）。**green 复跑 2026-10-19 21:55 全部预期断言达成，见上节「green 复跑记录」**（R1 闭合=globalDisplayX 全局 vp×scale 语义正确；R2 闭合=cursor_feed 痕 23 行；判别断言本轮窗位 1075px 完整成立；穿透端到端 winId 658 实证）。R1 仲裁归因按 helper 实际采用字段（API 23 设备 `globalDisplayX`）；若判 px → 读出侧删乘法单点修正后复跑；若判窗口系 → 回补「hidumper 确认窗位真变」移窗段或触发 D6-B 裁定。R2 仲裁：float 点读数更新 + `cursor_feed` 痕 = FloatPage onMouse 冒泡实证；无痕且读数不动 → 修注入/查 R2（DefaultXComponent fallback 位） |
| ohos | cursor-passthrough | fail-safe | cursorPosition reject → 保持穿透纪律 ✅ | **T1** | 应用已启动；能观察穿透链状态（hilog `setWindowTouchable`） | 1. （冷启动态）调 `cursorPosition()` → reject 2. 演示纪律：catch → `setIgnoreCursorEvents(true)`（默认穿透）3. 任意窗口 Move/Press 后再调 `cursorPosition()` → resolve 全局坐标 4. 验证 Err 只表示未跟踪：穿透链 fire-and-forget 错误与 cursor_position resolve 互不影响 | ①冷启动 reject（权威验证位=设备 UT，套件无冷启动面，catch 为容忍分支不判败）②喂入后 resolve 有限数且在 monitor 域内(+40px) ③fail-safe 纪律演示：命中测试匹配才置 touchable | 段 4（有限数值守卫）**非真机执行段**：`displayX` 声明必填、NaN/undefined 来源不可达（D2），实现期以 debug 变体合成 event 直调 `feedCursorFromMouse` 观察跳过+无痕，或代码走查级。段 5（API20+ 字段来源）：ArkTS helper 的 hilog.debug(tag `cursor_feed`) 显示实际采用字段，API 23 设备应为 `globalDisplayX`；API 15+ 若原生鼠标观测通道接管该窗口（Rust `crates/ability/src/cursor.rs` 的 `register_native_mouse_observer` 经 `ohos_window_manager_binding::Window::on_mouse_event` / `OH_NativeWindowManager_RegisterMouseEventFilter` 注册，api-15），helper 痕按设计跳过；该 Rust 路径无逐事件日志，仅注册失败时 `crate::debug!("Native mouse filter unavailable ...")`，验证以 `cursorPosition()` resolve 物理 px 有限值为准（注册失败痕可作排除性佐证） |

## 三十九、Process（进程）手动用例

> **背景**: SOW §六「重启应用」（plugin-process.relaunch）手动用例——进程冷重启无法在套件内断言（进程先于 IPC 响应终止，JS promise 恒不 resolve）。自动侧仅 std manual 占位（`examples/api/src/lib/tests/plugins.ts` `@tauri-apps/plugin-process.relaunch`，runner 恒 skip）；真实链路由 TestRunner「Process & Updater Manual Tests」区 `relaunch() (app will restart)` 按钮驱动（wrapManual 锚名与 std 占位逐字一致）。
>
> **验证记录**: 2026-11-10 复验 PASS（3QC0124C11000038）：pid 6912→11964 进程冷重启，重启后 TestRunner 可重入；Run All 先行完成（report 341 行=330✅/11⏭/0❌）不冲账。详见下表行备注。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | process | relaunch | relaunch — 进程冷重启 ✅ | **T1** | 应用已启动；进入 Tests 页面 | 1. 点 Process & Updater Manual Tests 区 `relaunch() (app will restart)` 按钮（manualResult 文案显示 1.5s 后进程重启） 2. 观察应用窗口约 2s 3. 应用重现后确认 TestRunner 可正常进入 | ① 应用 ~2s 内消失并重现（OHOS 走 restartApp(want) 冷重启，无 onDestroy 回调） ② 重启后 TestRunner 正常可用 ③ 按钮 JS promise 不 resolve 属预期（进程先于 IPC 响应被杀） ④ hilog 佐证：restartApp 请求与进程重生链 | **2026-11-10 复验 PASS**（3QC0124C11000038）：pid 6912→11964 进程冷重启（hilog ARKWEB-CONSOLE 新进程 pid 起 10:47:59）；重启后 TestRunner 可重入（用户继续执行 §三十 updater 对话框按钮）；Run All 先行完成（report 341 行=330✅/11⏭/0❌），重启不冲账。2026-11-10 B 批新增（SOW 质量加固 Phase B，S6-134）。§九 danger-mode restart 验的是 core request_restart 命令非 plugin-process.relaunch，两条能力不同源 |

## 四十、Shell（进程与命令 — plugin-shell.open）手动用例

> **背景**: SOW §六「打开帮助」（S6-138）——plugin-shell.open('help') 形态。std 层 manual 占位已存（`examples/api/src/lib/tests/plugins.ts` `@tauri-apps/plugin-shell.open`，runner 恒 skip）；cov 层 side-replay `side.shell.open.help`（driver-generated.ts）盲调无断言；`risk-supplement.ts:127` 仅覆盖 https URL 形态（tauri#207 修复回归）。真实判据（帮助目标被打开或按契约明确拒绝）须人眼验证。测试入口：TestRunner「Process & Updater Manual Tests」区 `shell.open('help')` 按钮。

| 一级场景 | 二级场景 | 三级场景 | 用例名称 | 用例级别 | 预置条件 | 测试步骤 | 预期结果 | 备注 |
|---------|---------|---------|---------|---------|---------|---------|---------|------|
| plugin | shell | open | shell.open — 打开帮助 ✅ | **T0** | 应用已启动 | 1. 点 Process & Updater Manual Tests 区 `shell.open('help')` 按钮 2. 观察 manualResult 与系统反应 | ① 帮助目标被打开（系统分配 handler），或 ② 插件按契约明确拒绝（错误文案清晰，如实记录）——**两种结局皆判 PASS** ③ 无静默失败（既不打开也不报错） | SOW §六 S6-138 C2 批新增（2026-11-10，cov 镜像 side.shell.open.help）。'help' scheme 形态走 `open_with_system` 意图路由，行为依赖系统 handler 注册情况，故双结局判据。TestRunner 按钮 wrapManual 锚名与 std 占位 `@tauri-apps/plugin-shell.open` 逐字一致。2026-11-10 真机复验 PASS（3QC0124C11000038，pid 62423，console-log 15:41:58）：走契约明确拒绝分支——`Scoped command argument at position 0 was found, but failed regex validation ^((mailto:\w+)|(tel:\w+)|(https?://\w+)).+`（plugin-shell open 白名单 scope 校验先于系统路由拒非 URL scheme 参数，契约工作正常；39ms 干净回传） |

## 四十一、手动用例统计汇总

| 模块 | T0 | T1 | 合计 |
|------|-----|-----|------|
| Tray（系统托盘） | 5 | 6 | **11** |
| Menu — MenuBar | 9 | 15 | **24** |
| Menu — PopupMenu | 3 | 3 | **6** |
| Clipboard — writeImage | 4 | 3 | **7** |
| Dialog | 8 | 0 | **8** |
| plugin-os（平台检测） | 2 | 4 | **6** |
| Autostart（开机自启动） | 2 | 2 | **4** |
| Webview — createPdf | 1 | 1 | **2** |
| Webview — Cookie | 1 | 0 | **1** |
| Webview — DevTools | 0 | 1 | **1** |
| Webview — Fullscreen | 1 | 0 | **1** |
| WebView User-Agent | 1 | 2 | **3** |
| RunEvent（生命周期事件） | 3 | 4 | **7** |
| Transparent（透明窗口） | 1 | 1 | **2** |
| on_new_window（新窗口拦截） | 2 | 1 | **3** |
| Single-Instance（单实例） | 3 | 1 | **4** |
| Predefined Multi-Window（预定义操作多窗口支持） | 6 | 8 | **14** |
| Notification（通知） | 1 | 2 | **3** |
| Sentry（错误追踪） | 1 | 2 | **3** |
| Unstable Feature（窗口与 Webview 解耦） | 2 | 1 | **3** |
| Global Shortcut（全局快捷键） | 2 | 0 | **2** |
| Window Focus（窗口聚焦） | 1 | 0 | **1** |
| Vibrancy（窗口模糊） | 3 | 1 | **4** |
| Deep-Link（深度链接） | 3 | 0 | **3** |
| Window Operations（窗口操作） | 3 | 1 | **4** |
| Persisted Scope（fs scope 持久化） | 2 | 0 | **2** |
| Opener（打开文件/URL） | 6 | 0 | **6** |
| Store（持久化存储） | 2 | 1 | **3** |
| Upload（文件上传） | 1 | 0 | **1** |
| Localhost（本地资源服务） | 1 | 0 | **1** |
| OHOS — Drag Overlay（拖拽降级） | 2 | 0 | **2** |
| OHOS — HTTPS Scheme（安全上下文） | 2 | 2 | **4** |
| OHOS — Monitor（真实值 + from-point） | 0 | 2 | **2** |
| OHOS — WebView Print（打印） | 1 | 0 | **1** |
| OHOS — Event Lifecycle（Start→Resumed） | 1 | 0 | **1** |
| OHOS — Clipboard Flag（with_clipboard 开/关） | 2 | 0 | **2** |
| OHOS — Zoom Flag（with_zoom_hotkeys 开/关） | 2 | 0 | **2** |
| OHOS — Dialog Error（降级不 panic） | 0 | 1 | **1** |
| OHOS — Window Ignore Cursor Events（事件穿透） | 1 | 1 | **2** |
| OHOS Gap — notification 触发（onAction/onNotificationReceived） | 1 | 1 | **2** |
| OHOS Gap — updater check（AppGallery 占位） | 0 | 2 | **2** |
| OHOS 移动原生插件 — barcode-scanner（scan/vibrate/settings/cancel） | 2 | 2 | **4** |
| OHOS 移动原生插件 — biometric（authenticate） | 1 | 0 | **1** |
| OHOS 移动原生插件 — geolocation（定位/权限） | 0 | 1 | **1** |
| OHOS 移动原生插件 — haptics（三种效果） | 0 | 1 | **1** |
| OHOS 移动原生插件 — nfc（is_available/scan/write） | 0 | 1 | **1** |
| OHOS 移动原生插件 — huawei-account（一键登录） | 0 | 1 | **1** |
| OHOS Plugin emit/Channel（geolocation watch/notification action） | 1 | 3 | **4** |
| OHOS — Accessibility 插件（fontScale/屏幕阅读器） | 0 | 3 | **3** |
| OHOS — Screenshot 插件（截图预览/色块取色/canvas snapshot） | 2 | 1 | **3** |
| OHOS — Continuation 插件（接续边界/源端保存/双设备往返） | 0 | 3 | **3** |
| OHOS — Stronghold 插件（快照往返/错密码/重启持久） | 1 | 2 | **3** |
| Key Repeat Detection（key-synthesis 长按/点按） | 2 | 2 | **4** |
| OHOS — 窗口能力手动按钮（§三十六，ohos-window-test-buttons A 区合并 + C3 批 §36.10 + C4 批 §36.11 + fix 批 §36.12） | 21 | 30 | **51** |
| OHOS 多 UIAbility 窗口（§三十七，multi-uiability-windows 系统级场景） | 3 | 3 | **6** |
| OHOS — cursor_position 契约与 fail-safe（§三十八，cursor-passthrough 注入式） | 1 | 1 | **2** |
| Process（§三十九，plugin-process.relaunch 冷重启） | 0 | 1 | **1** |
| Shell（§四十，plugin-shell.open 帮助） | 1 | 0 | **1** |
| **合计** | **127** | **124** | **251** |

> **统计口径（2026-08-27 起）**: 已由自动测试覆盖并验证的用例不保留在本文档（从 §三十 移除 os 七项 + clipboard 三项，断言收紧进 `ohos-gap.ts`）。2026-08-27 逐行实核：此前合计含 4 个幽灵 T0（声称 96/78/174，实际 92/77/173），已按逐节表格行修正为 92/79/171（含本日新增 continuation T1 一例）。同日 Phase 3c 二次实核又发现分项表 6 处与表格行不符（Opener 少计 1 T0、Monitor 多计 1 T0、webPageSnapshot 幽灵行、emit/Channel 多计 1 T1、Accessibility 错记 1 T0 为 T1），已全部修正。2026-08-28 复验期间移除 §二十七 save-state（无法触发的定性用例，1 T1）；同日补 §三十四 screenshot canvas-snapshot（Take Snapshot 接线 bug 修复，1 T0）→ 92 T0 / 79 T1 / 171；key-synthesis 新增 2 T0 + 2 T1。以逐行 grep 实数为准（`grep -cE "\*\*T0\*\*"` / `"\*\*T1\*\*"` 校验行数，勿用 -o 计出现次数）。2026-08-29 移除 §九 Resumed T1（接续目标端白屏修复后由自动测试覆盖，判据 hilog `onWindowStageRestore` 双路径），合计 94 T0 / 81 T1 / 175。2026-08-31 移除 §十八 热键缩放 T1（主窗口默认 opt-in 不响应、flag=true 路径由 §二十七 覆盖，避免误判为缺陷），合计 94 T0 / 80 T1 / 174。2026-09-01 三次实核：分项表 4 处与表格行不符（Monitor 少计 1 T1、biometric 多计 1 T1、haptics/nfc 各多计 1 T0），已按表格行修正——分项行求和现与合计一致（94 T0 / 80 T1 / 174）。2026-09-09 新增 §三十五 Stronghold（1 T0 + 2 T1，快照 scrypt debug ~107s/次归手动档），原 §三十五 统计汇总顺延为 §三十六，合计 95 T0 / 82 T1 / 177；同日三例真机验证通过（HAD-W32 release HAP，release 下快照读写 ~1-2s）。2026-09-15 新增 5 例：§四 Dialog.open (directory)（#99，T0）、§九 预关闭探针（#103，T0）+ danger-mode exit（#100，T0）/ restart（#101，T0）、§二十一 隐私模式（#115，T1），合计 98 T0 / 81 T1 / 179。2026-09-15 新增 §三十六（ohos-window-test-buttons.md A 区"有手动按钮的窗口能力"整体合并入本文件，41 例 = 20 T0 + 21 T1，grep 实核；已由既有章节覆盖的 6 组按钮以交叉引用表列出不计例：透明+无边框→§十、vibrancy→§十九、setFocus→§十八、on_new_window Allow→§十一、IgnoreCursor→§二十八、window-state→§二十一），原统计汇总顺延为 §三十七，合计 115 T0 / 103 T1 / 218（grep 行数实核一致）。合并时剔除源文档两条过时结论（"Run All 触发事件风暴勿跑"已随 serializeOp 修复过时；多 UIAbility 两按钮 "deferred" 已随 multi-uiability-windows Phase 1-5 落地可用）。2026-09-16 新增 §三十七（multi-uiability-windows 系统级场景 6 例 = 3 T0 + 3 T1：每窗最小化/任务卡片切换/IME 差分/tray 恢复目标/二次拉起守护/Float 级联语义；§36.6 两按钮为创建入口不重复计例），原统计汇总顺延为 §三十八，合计 118 T0 / 106 T1 / 224（grep 行数实核一致）。同日修正 §36.5 最小化备注（"按 app 聚合"误读按 6.5 每窗对称定性更正）与 §36.6 实例窗加载页（hello.html，OQ5 定案，非 MainPage）。2026-09-28 新增 1 例：§九 应用层退出确认 Exit Confirm（#103 之上的应用 UX，T1）；移除 1 例：§九 预关闭探针开启态 T0（裸拦截测试由 Exit Confirm 按钮用例取代，关键判据/权限信息已并入该行备注），合计 97 T0 / 82 T1 / 179。2026-09-28 rebase 并轨：上游 2026-09-15/09-28 五例（#99/#100/#101/#103/#115）与本文 §三十五（1 T0/2 T1）、§三十六（20 T0/21 T1）、§三十七（3 T0/3 T1）分谱系并轨，合计 121 T0 / 108 T1 / 229（上游表格行 98/81 为陈旧值，已按逐行 grep 实数修正；首版并轨算式漏计本文 §三十五 Stronghold 3 例，本行已订正）。2026-11-10 SOW 质量加固 B 批新增 2 例（均 T1）：§三十 showAppGalleryUpdateDialog（S6-150，补 TR 按钮）+ 新 §三十九 Process relaunch（S6-134，原统计汇总顺延为 §四十），合计 122 T0 / 111 T1 / 233；以逐行 grep 实数为准。既有 229 用例行零改动（本次只动统计小表与顺延节号，属文档自身惯例）。2026-11-10 SOW 质量加固 C2 批新增 6 例：§二十二 Opener +2（T0：打开缓存目录 S6-141 / 打开本地链接 S6-142）+ §三十一 barcode +2（打开扫码设置页 T0 S6-124 / 取消扫码 T1 S6-123）+ §十五 Sentry release 形态 dormant 契约 T1（S6-155，同步修订既有 Rust Panic 行 2026-08-31「无 debug 门控」过时定性——现行 sentry_test_panic 命令有 cfg 门，修订以新行备注承载，既有行一字不动）+ 新 §四十 Shell open 帮助 T0（S6-138，原统计汇总顺延为 §四十一），合计 126 T0 / 113 T1 / 239。另有 S6-103「恢复fs授权」为既有 §二十一 restore 行（2026-08-31 复验已实收）审计漏挂，本批仅补注册表挂接不新增文档行。既有用例行零改动（只追加）。同日 C2 真机复验轮（3QC0124C11000038，pid 62423）：§二十二 Opener 两行、§三十一 barcode 两行、§四十 shell 帮助行共 5 行 ✅ 归一（openPath/shell 走 documented 契约拒绝分支、openUrl resolve 口径、barcode settings 按实测修订为双态判据——desktop 无接收 ability 弹"暂无可以打开方式"、cancel 干净 resolve）；§十五 release dormant 行留 release 包形态复验（debug 包上按钮=崩溃测试，判据见上行既有 debug 行）。2026-11-10 SOW 质量加固 C3 批新增 6 例（§36.10 新小节，1 T0 + 5 T1）：Set Zoom 窗口内容缩放 T1（S1-018，与 SOW §二 S2-032 共享）/ Set SkipTaskbar T1（S1-037）/ Set Shadow T1（S1-040）/ Set Icon T1（S1-042）/ Watch ScaleChanged T1（S1-061，须单独排程）/ Window Dragging T0（S1-088，真实鼠标判据），合计 127 T0 / 118 T1 / 245。既有用例行零改动（只追加）。同日 C3 真机第 4 轮判读（3QC0124C11000038，pid 12267，16:20 Run All + 16:30-16:32 六按钮）：§36.10 六行中 5 行按修订判据 ✅ 归一（setZoom=放大生效+复原差异披露[ArkWeb zoom() 相对/乘法语义 vs 上游绝对值契约]；setSkipTaskbar/setShadow/setIcon/startDragging=ohos_unsupported 显式契约拒绝，C2 barcodeOpenAppSettings 先例）——五行为未归一新行判据修订（批准机制），既有行零改动；Watch ScaleChanged 行判据由"显示大小"改"字体大小"（根因：tao scale 源=字体基准 scaledDensity，显示大小只改 VPR 不改它→0 事件；scale 源不跟踪 VPR 进披露清单），待下轮字体大小档复验归一。2026-11-10 SOW 质量加固 C4 批新增 3 例（§36.11 新小节，均 T1）：Set Zoom 子 Webview 缩放（S2-032，特化行——§36.10 泛化行不动，两行分立）/ Set Focus 子 Webview 置前 T1（S2-034，判据按 A/B 定案收敛为 z-order）/ Hide & Show 子 Webview 隐藏显示 T1（S2-035，计数按钮承载未重载判据），合计 127 T0 / 121 T1 / 248。既有用例行零改动（只追加）。2026-11-10 P0-3 孤儿标记消解批新增 2 例（均 T1）：§2.1 About Dialog 预定义关于对话框（S5M-034，复用既有 MenuBar Show 按钮恢复的默认菜单 Help→About，人验 AlertDialog 弹臂——孤儿标记 menu.about_exec 落名分）+ §九 In-flight Close Drain 子窗 ✕ 关闭排水（S3-021 补子窗排水级行，孤儿标记 ut_pending_close_drain_confirms_removal 回流），合计 127 T0 / 123 T1 / 250。第三条孤儿 shell.Command.spawn（外部二进制）经注册表 S6-137 std 落名分（desktop risk-supplement 实跑臂 + mobile 沙箱形态占位），第四条 shell.sidecar 已在 B 批 excluded 登记——四孤儿全部消解，不新增按钮。既有用例行零改动（只追加）。同日第 5 轮真机（pid 33252）判读：§2.1 About Dialog 行 ✅ 归一（hilog 点击链 menuClickHandler id=226 → handleItemClick predefinedType=about → executor 执行无失败日志=成功路径静默 + 用户确认弹窗出现）；§九 In-flight Close Drain 行 ✅ 归一（两窗各恰一条 CloseRequested/dispatching destroy_window/Destroyed，第二窗快速连点不产生第二条链=排水去重实证）——P0-3 两条新行全部归一，孤儿消解批收口。第 6 轮 C4/S1-061 修正（setZoom 两击式补关闭击 / setFocus 两击式补关闭击 / hide+show 四击式换实资产页——CSP default-src 'self' 无 unsafe-inline 静默拦内联 onclick 为计数不增根因 / Watch ScaleChanged 补 AppScope configuration profile fontSizeScale:followSystem 且须卸载重装生效）第 7 轮复验收官（pid 56163）：C4 三行（§36.11 setZoom/setFocus/hide+show 子窗）关闭击与显隐复原全流程零问题 → 三行 ✅ 归一（127 T0/123 T1 中 +3 归一）；Watch ScaleChanged 行 followSystem 配置修复生效实证（UpdateConfiguration fontSizeScale 0.85 到达+onConfigurationUpdate 触发+AceFont 0.85）但 JS 仍 0 事件 → 第二层根因归档、第一层（tao scale 源/转发）维持已披露缺口（行不归一，产品代码不动）；第 5/7 两轮 Run All 账一致（384 行 ✅373/⏭️11/❌0）→ P0-2「连续两轮真机账一致」勾销条件达成。2026-11-10 fix 批（用户拍板「修复 3,1,2,5,4」）新增 1 例：§36.12 Set Zoom 绝对语义复验 T1（⑤——wry target/current 换算落地，S1-018/S2-032 复验行；已归一的旧相对语义披露行不动），合计 127 T0 / 124 T1 / 251。同批行为修复四项不新增行：③ webview reload（S2-004 转 std）/① center/② title getter 各自既有 std 用例判据随修复收敛；④ Watch ScaleChanged（§36.10 该行）未归一行判据②修订为「事件应到达」。既有用例行零改动（只追加；§36.10 该行为未归一行判据修订）。2026-11-12 fix 批两遗留 manual 行真机复验归一（pid 25718）：§36.12 Set Zoom 绝对语义复验（10:21 三击全流程：1.5 放大→1.0 复原 100%，用户目视判据①② + ARKWEB-CONSOLE [ManualTest] 三段佐证、零 set_zoom failed；CDP dpr 探针 1.9 恒值=ArkWeb zoom 渲染面缩放不动 CSS 像素，与「无 getter」披露一致不采信）+ §36.10 Watch ScaleChanged（10:29 字体 0.85→1.30 档：事件数 1、payload 组合值 2.47=1.9×1.3，按钮监听与独立 CDP 预挂监听双通道互证、hilog onConfigurationUpdate→ConfigChanged forward=true 全链 74ms 送达）——fix 批四项行为修复（①center/②title/③reload/⑤zoom/④scale）全部真机闭环，S1-061 第一层披露（tao config 驱动边沿/转发）关闭；维持披露=「显示大小」切档 0 事件（VPR 不入边沿）+ payload 组合值与 Window.scaleFactor() 裸密度口径分立 + §36.10/§36.11 旧相对语义行历史判读不动。
