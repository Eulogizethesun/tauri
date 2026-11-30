// scripts/sow-reverse-orphan-allow.mjs — reverse-orphan 白名单（review tauri#262
// T262R-12）：manual_tests.md 里按设计不被 SOW 注册表引用的文档行（按钮驱动/系统
// 交互/超出 SOW 能力清单范围的扩展章：§九 退出确认、§三十一 触觉/NFC/账号、
// §三十四 无障碍与截图、§三十五 stronghold、§36.x/§37.x 多实例等）。键='节号|用例名称'
// （与注册表 manual 锚同构，不存行号——行号随文件增删漂移）。
// 语义：strict 档（默认）下，不在本名单且未被注册表引用的 T 标记行=ERROR（新漂移
// 被拦）；在名单=常显 warning（名单本身可见）。名单条目若变得被引用/消失→
// stale-allowlist warning 提示清理。运行期降级旗标：--reverse-orphan=warn。
// review tauri#262 T262R2-2：SOW 范围内、note 自认是证据的 manual 行不得留在这里
// （原「六|isEnabled()」「二十一|窗口缩放后底部内容完整」两条已移除——前者随 S6-059
// 登记 manual 锚，后者从 S1-088 note 删去错引）。本名单只收「按设计不被引用」的行。

export const SOW_REVERSE_ORPHAN_ALLOW = [
  "九|应用层退出确认 — Exit Confirm 弹窗（#103 之上的应用 UX）",
  "九|danger-mode restart — request_restart 杀进程重启拉起（#101）",
  "十六|webview.reparent returns error — 防死锁验证",
  "十六|webview operations after failed reparent — 无级联死锁",
  "十六|webview.create_webview — multi-webview 创建验证",
  "二十一|fs scope 保存到文件",
  "二十二|Opener openUrl — 打开 URL",
  "二十七|dialog::error() 降级 — 不 panic",
  "三十一|触觉反馈 — 三种效果",
  "三十一|NFC 扫描/写入（三按钮）⏳",
  "三十一|华为账号一键登录",
  "三十三|No Warnings — hilog 无派发失败",
  "三十四|字号缩放跟随系统设置",
  "三十四|屏幕阅读器查询与开关对照",
  "三十四|屏幕阅读器状态事件端到端",
  "三十四|截图预览与页面一致",
  "三十四|全色块取色人眼比对",
  "三十四|Take Snapshot canvas 渲染与页面一致",
  "三十四|非 CONTINUATION 启动的参数不误判为接续",
  "三十四|源端快照保存与 onContinue AGREE",
  "三十四|双设备完整往返（set → 迁移 → 目标端恢复）",
  "三十五|快照保存+重载回读一致",
  "三十五|错密码加载必拒",
  "三十五|杀进程重启后数据仍在",
  "36.7|setFocusable(false) — 拒绝键盘焦点（自验式）",
  "36.9|Window ID — getCurrentWindow label",
  "36.9|set_bounds round-trip — webview 几何往返",
  "36.9|Reset Min Size — 恢复自由缩放",
  "36.9|Set IME Position — 输入法光标上报",
  "37.1|系统标题栏最小化 — 每窗 session 级对称",
  "37.1|任务卡片切换 — 焦点往返与内容保持",
  "37.2|实例窗输入 — IME 双向差分",
  "37.3|tray 点击恢复 — 目标恒为主实例",
  "37.3|桌面图标二次启动 — 单实例守护",
  "37.4|Float 挂主实例 — 实例销毁不连坐",
  "三十八|cursorPosition reject → 保持穿透纪律",
];
