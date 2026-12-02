# Windows 控件树激活指南

部分桌面软件（例如企业微信、Qt、Electron 等应用）默认只暴露极少数外层窗口节点，直接运行 `xbot-cli win32 snapshot` 看不到内部按钮和输入框。此时需先运行 `xbot-cli win32 activate` 激活目标进程的无障碍元素树，再重新采集快照。

---

## 1. 基本用法

```powershell
# 1. 找到目标窗口的 HWND 和 PID
xbot-cli win32 list --title "企业微信"

# 2. 离线预览（可选）
xbot-cli win32 activate --hwnd <HWND> --pid <PID> --dry-run --json

# 3. 激活元素树（默认 --provider auto 自动选择最佳方式）
xbot-cli win32 activate --hwnd <HWND> --pid <PID> --json

# 4. 激活后重新采集 UIA 快照确认控件可见
xbot-cli win32 snapshot --hwnd <HWND> --pid <PID> --format text
```

---

## 2. 激活方式选择（`--provider`）

| 选项 | 适用场景与行为 |
| --- | --- |
| `auto`（默认） | 检测到 x86 企业微信（`WXWork.exe` / `WeWorkWindow`）时自动使用内置企微适配；其他 x86/x64 应用按目标架构调用本机影刀 `RpaBuilder.dll` |
| `wework` | 强制使用内置企微 DuiLib/MSAA 适配（无 Python、无影刀安装依赖；目标身份或布局不符直接拒绝，不回退） |
| `shadowbot` | 强制使用本机影刀组件：x86 企微调用 `Native\x86\misc.exe`，其余应用按进程位数调用 `Native\x86` 或 `Native\x64` 下的 `RpaBuilder.dll` |

---

## 3. 使用注意事项与支持边界

- **无需打开 Studio**：`win32 activate` 仅按注册表 `HKLM\SOFTWARE\ShadowBot x64` 自动发现本机影刀组件，不要求启动设计器。
- **一次性生效、重复安全**：首次激活返回 `activated`，同一进程重复调用会核验状态并返回 `already_active` / `already_loaded`，不会重复注入；激活持续到目标应用退出，不常驻后台进程。
- **权限匹配**：若目标程序以管理员权限运行，请同样以管理员权限运行 `xbot-cli`。
- **激活成功 ≠ 所有控件都能点**：结果中的 `tree_verification: not_checked` 表示仍需随后运行 `win32 snapshot` 核对实际控件树。部分 DuiLib/MSAA 控件缺少 `RuntimeId`（快照中提示 `MISSING_RUNTIME_ID`），这类无身份控件当前不支持通过 `win32 click/fill` 安全定位。
- **尚未接入的框架**：Java 桥接（`ShadowBotJavaBridgeHook.dll`）与 WinForms 专用检查器（`ShadowBot.Inspectors.dll`）的跨进程树协议暂未接入；若返回 `WIN32_ACTIVATION_PROVIDER_UNSUPPORTED`（`E_NOTIMPL`），说明影刀 `RpaBuilder` 不支持该目标应用。
- **超时与重试**：`--timeout` 范围为 `1–60` 秒（默认 30 秒）；超时时目标进程可能已开始加载，请先用 `win32 snapshot` 核对，不要自动重试。
