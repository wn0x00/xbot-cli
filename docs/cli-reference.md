# xbot-cli 使用手册

面向用户与 AI Agent 的影刀（ShadowBot）RPA 命令行工具完整使用指南。  
日常速查请优先用 `xbot-cli help <命令>` 查看用法、`xbot-cli schema <命令>` 查看机器可读参数契约（两者均可离线执行）。

---

## 1. 安装、升级与环境检查

**环境要求**：Windows x64、Node.js 22+（npm 包内置预编译原生可执行文件，无需安装 Rust）。

```powershell
# 全局安装与版本确认
npm install -g '@guanzhu.me/xbot-cli'
xbot-cli version

# 升级到最新版（--check 仅检查不升级）
xbot-cli update
xbot-cli update --check
```

操作影刀客户端前，先确认客户端状态与实际 MCP 通道：

```powershell
xbot-cli info --json    # 一条命令汇总客户端版本、安装目录、MCP 协议（6.3 / 6.4）、运行状态与通道健康（通道异常降级为字段错误，不整体失败）
```

> [!TIP]
> 离线帮助（`help` / `schema` / `version`）、浏览器自动化（`web`）、Windows 自动化（`win32`）和企业开放平台（`oapi`）按各自前提独立使用，**并不强制要求打开影刀设计器**。

---

## 2. 一键接入 AI Agent（安装内置 Skill）

运行下方命令，即可为当前工作区（或全局 `~/.agents/skills`）安装三份分工明确的 Agent Skill：

```powershell
xbot-cli install --skills --json           # 安装到当前工作区 .agents/skills
xbot-cli install --skills --global --json  # 安装到用户全局 ~/.agents/skills
xbot-cli install --skills --dry-run --json # 仅预览写入清单，不改动磁盘
```

| Skill | 适用场景 |
| --- | --- |
| `xbot-cli` | 查询 CLI 命令、输出契约、客户端兼容、运行已有流程 |
| `xbot-activity-dev` | 新建影刀指令 / 指令集、规划 In/Out 参数、配置中文面板与验收 |
| `xbot-activity-fix` | 排查已有指令故障、修复失效定位器、维护文案及经授权的名称 / 开关 / 分组 |

- 重新运行会强制覆盖已安装的内置 Skill 目录（同时清理旧版残留文件，无需额外传 `--yes`）。
- 检测到旧版 `xbot-app-dev` / `xbot-development-standards` / `xbot-cli-doc` 目录时，会自动整目录备份到 `.agents/skill-backups/` 后再安装。
- Skills 仅安装规范、操作流程及根目录元数据，不包含代码或脚本。元数据/定位能力通过 `xbot-cli maintain` 执行，模板和应用模块用 `maintain resources/export` 获取，详见 [内置维护能力](maintain-runtime.md)。完整调用对照见 [影刀公共 Flow 指令 → xbot Python 调用对应清单](xbot-visual-to-xbot.md)。
- 未经用户明确允许不得修改已有指令 / 模块的名称、启用状态或分组；已有指令编码禁止修改，即使用户要求也须拒绝并提醒“已发布指令修改指令编码将影响线上调用”。新增指令或任一 In/Out 参数，必须完善指令描述、参数声明、中文 label / 说明和动作描述，并验证真实面板、保存及完整重开。
- 每份 Skill 的 `openai.yaml` 保存在根目录并注释用途，不建立 `agents/` 子目录；Codex 标准 UI 元数据路径为 `agents/openai.yaml`，根目录配置不保证自动加载。

---

## 3. 输出格式、传参规则与退出码

### 输出模式

- 终端交互默认简洁文本；管道或重定向默认紧凑 JSON；脚本与 Agent 调用请始终显式传 `--json`。
- 成功结果写 **stdout**（退出码 `0`），失败写 **stderr**（非零退出码）。

| 选项 | 说明 |
| --- | --- |
| `--json` / `--format json` | 输出紧凑 JSON 信封 `{"ok": true, "data": ...}` 或 `{"ok": false, "error": ...}` |
| `--format pretty` | 输出缩进 JSON（字段与 `--json` 一致） |
| `--format text` | 强制输出可读表格 / 树形文本 |
| `--dry-run` | 离线校验入参并预览将执行的动作，不实际修改或触发后端 |
| `--yes` | 显式确认高风险写操作（如 `app publish`、`app recycle`、`app open --force`、`oapi` 写接口） |
| `--expect-app <app-id>` | Studio 写入前的安全断言，防止 GUI 切走后误改其他应用 |

### 文件与标准输入传参（PowerShell 注意事项）

复杂 JSON 或多行源码建议通过文件（`@file`）或标准输入（`-`）传入，避免转义出错：

```powershell
# PowerShell 中必须把 @file 放进引号，否则会被当作 splatting 语法报错
xbot-cli flow params set process2 --operations '@params.json' --expect-app <app-id> --json
Get-Content hello.py -Raw | xbot-cli flow code write hello --file - --expect-app <app-id> --json
```

### 退出码速查

| 退出码 | 含义 | 常见处理方式 |
| ---: | --- | --- |
| `0` | 成功 | 读取 stdout `data` |
| `1` | 业务、API 或运行失败 | 读取 stderr `error` 与 `data`，先核对实际状态再决定是否重试 |
| `2` | 参数或输入校验失败 | 运行 `xbot-cli schema <命令>` 核对必填项与类型 |
| `3` | 认证、权限或配置错误 | 检查客户端登录、`oapi auth status` 或管理员权限 |
| `4` | 网络、服务离线或超时 | 先检查已有任务/运行状态（如 `flow wait`），不要盲目重放写操作 |
| `5` | 冲突或资源占用 | 检查目标应用是否切换、已有运行或并发锁 |
| `6` | 内部或协议错误 | 运行 `xbot-cli info --json` 诊断后端通道 |
| `10` | 需要显式确认 | 核对目标与影响范围后追加 `--yes` |

---

## 4. 应用、指令与流程日常操作

### 应用（`app`）与指令（`activity`）

```powershell
xbot-cli app list --json                           # 列出应用
xbot-cli app open <app-id> --json                  # 以编辑模式打开应用
xbot-cli app save --expect-app <app-id> --json     # 保存当前编辑应用
xbot-cli app sync --expect-app <app-id> --json     # 同步云端并关闭 Studio（不发布）
xbot-cli app publish <app-id> --log "版本说明" --dry-run --json
xbot-cli app publish <app-id> --log "版本说明" --yes --json

# 查询与打开“我开发的指令”（list 依赖 oapi 凭据；open 直接走本机客户端）
xbot-cli activity list --page 1 --page-size 20 --json
xbot-cli activity open <activity-id> --json
```

### 流程读写、静态检查与运行（`flow`）

支持自动适配影刀 6.3 Legacy MCP 与 6.4 Copilot MCP：

```powershell
xbot-cli flow list --expect-app <app-id> --json
xbot-cli flow get main --expect-app <app-id> --json

# 新建与编辑 CodeFlow
xbot-cli flow create hello --kind code --expect-app <app-id> --json
xbot-cli flow code read hello --expect-app <app-id> --json
xbot-cli flow code write hello --file hello.py --expect-app <app-id> --json
xbot-cli flow code edit hello --old '@before.txt' --new '@after.txt' --expect-app <app-id> --json

# 6.4 读写 VisualFlow / CodeFlow 统一源码入口
xbot-cli flow source read report --offset 1 --limit 200 --expect-app <app-id> --json
xbot-cli flow source edit report --old '@before.txt' --new '@after.txt' --expect-app <app-id> --json

# 静态检查（不运行）与真实运行验证
xbot-cli flow check hello --expect-app <app-id> --json
xbot-cli flow verify hello --timeout 600 --expect-app <app-id> --json

# 运行超时后继续等待原 run_id，不重复启动
xbot-cli flow wait <run-id> --timeout 600 --expect-app <app-id> --json
xbot-cli flow logs <run-id> --expect-app <app-id> --json
```

### 流程 In/Out 参数（`flow params`）

```powershell
xbot-cli flow params types --json                                                # 离线查看本机客户端全部参数类型 ID
xbot-cli flow params list process2 --expect-app <app-id> --json                  # 读取流程参数
xbot-cli flow params set process2 --operations '@params.json' --expect-app <app-id> --dry-run --json
xbot-cli flow params set process2 --operations '@params.json' --expect-app <app-id> --json
```

详细 JSON 写法、默认值表与 6.3/6.4 差异见 [流程参数使用指南](flow-parameters.md)。

### 已发布应用运行（`task`）

运行已发布应用使用 `task`（与 Studio `flow` 的 `run_id` 区分）：

```powershell
xbot-cli task run <app-id> --inputs-json '@inputs.json' --json
xbot-cli task status <task-id> --json
xbot-cli task logs <task-id> --json
xbot-cli task stop <task-id> --json
```

---

## 5. 应用 Python 依赖管理

操作作用于当前打开的 Studio 应用工作区（自动兼容 6.3 与 6.4，不需要改系统 Python）：

```powershell
xbot-cli python package list --expect-app <app-id> --json
xbot-cli python package install 'openpyxl==3.1.5' requests --expect-app <app-id> --dry-run --json
xbot-cli python package install 'openpyxl==3.1.5' requests --expect-app <app-id> --json
xbot-cli python package install openpyxl --index-url https://pypi.org/simple --expect-app <app-id> --json
xbot-cli python package uninstall openpyxl --expect-app <app-id> --json
```

> [!WARNING]
> `--timeout`（默认 390 秒）仅限制 CLI 等待时长，超时后客户端后台 pip 可能仍在运行；请先用 `python package list` 回读，不要直接重试安装。

---

## 6. Web 浏览器自动化（`web`）

驱动影刀插件操作 Chrome、Edge、360 及自定义浏览器，按 **打开/附着 → 快照取 `ref` → 交互 / 生成 XPath** 循环使用：

```powershell
# 1. 查询本机浏览器与影刀插件安装状态
xbot-cli web browser list --json

# 2. 打开网页或附着当前活动页（指定 --browser 且未运行时自动启动目标浏览器）
xbot-cli web open baidu.com --browser edge --json
xbot-cli web active --browser edge --json

# 3. 获取带元素编号（ref）的完整页面快照
xbot-cli web snapshot --browser edge

# 4. 用当前快照中的真实 ref 执行交互（默认同时返回新快照与等价影刀 Python 代码）
xbot-cli web fill e4 "影刀 RPA" --browser edge
xbot-cli web click e7 --browser edge
xbot-cli web press Enter --browser edge

# 5. 生成单元素 XPath（单个 ref）或相似元素集合 XPath（多个 ref）
xbot-cli web xpath e7 --browser edge --json
xbot-cli web xpath e7 e8 --browser edge --json

# 6. 截取当前标签页可视区域截图（会先激活目标标签页；png 默认，jpeg 可设质量）
xbot-cli web screenshot --browser edge --output page.png
xbot-cli web screenshot --browser edge --output page.jpg --image-format jpeg --quality 80
```

- 不需要返回新快照或影刀 Python 时，可分别附加 `--no-snapshot`、`--no-python`。
- `ref` 仅对当前页面当前快照有效，iframe 内的 `ref` 带文档作用域前缀，不能去掉前缀或跨页复用。
- `web screenshot` 走影刀协议 `browser.captureVisibleArea`（`chrome.tabs.captureVisibleTab`），只抓窗口可视区域且窗口必须可见；`--output` 必须是新文件名，不覆盖已有文件；省略 `--output` 时图像 base64 只在 `--json` 输出中返回。
- 更多导航与交互命令（`goto`、`reload`、`go-back`、`go-forward`、`dblclick`、`hover`、`check`、`select`、`eval`、`close`）可用 `xbot-cli help web` 查看。

---

## 7. Windows 桌面自动化（`win32`）

独立于 Studio，按 **搜窗口 →（按需激活）→ 拍 UIA 快照 → 校验并操作控件** 使用：

```powershell
# 1. 按窗口标题搜索 PID 与 HWND
xbot-cli win32 list --title "企业微信"

# 2. 若目标软件（如企微、Qt、Electron 等）默认看不到内部控件，先激活元素树
xbot-cli win32 activate --hwnd <HWND> --pid <PID> --json

# 3. 采集 UIA 元素树快照（返回 snapshot_id 与各控件 ref）
xbot-cli win32 snapshot --hwnd <HWND> --pid <PID> --format text

# 4. 检查控件属性并执行动作（动作前会校验窗口/控件身份，动作后自动返回新快照）
xbot-cli win32 inspect w4 --snapshot <SNAPSHOT_ID> --json
xbot-cli win32 click w4 --snapshot <SNAPSHOT_ID>                # 默认物理点击；可选 --method invoke
xbot-cli win32 fill w8 "替换文本" --snapshot <SNAPSHOT_ID>
xbot-cli win32 type w8 "字面文本" --snapshot <SNAPSHOT_ID>
xbot-cli win32 press w8 Ctrl+A --snapshot <SNAPSHOT_ID>
xbot-cli win32 scroll w12 down --snapshot <SNAPSHOT_ID>
```

- `win32 snapshot` 和控件动作依赖安装有 `uiautomation` 的 Python，默认调用 `python`，也可用 `XBOT_UIA_PYTHON` 指定路径。
- 每次动作消耗当前快照并返回一个新的 `snapshot_id`，后续动作必须使用新快照中的 `ref`。
- 激活机制、企微内置适配与支持边界见 [Windows 原生激活指南](windows-native-components.md)。

---

## 8. 企业开放平台 Open API（`oapi`，可选）

适合企业版用户在**不打开本机客户端**的情况下管理云端应用、机器人、任务调度、日志和队列（别名 `platform`）：

```powershell
# 登录并加密保存凭据（Windows DPAPI 加密，密钥不进入命令行历史）
xbot-cli oapi auth login --ak <AccessKeyId> --sk-stdin --json
xbot-cli oapi auth status --json

# 常用操作
xbot-cli oapi robot list --json
xbot-cli oapi app list --json
xbot-cli oapi job start --app <appId> --robot <accountName> --dry-run --json
xbot-cli oapi job start --app <appId> --robot <accountName> --yes --json
xbot-cli oapi job status <jobUuid> --json
xbot-cli oapi job logs <jobUuid> --async --timeout 10 --json
xbot-cli oapi queue list --json

# 离线浏览全部 44 个开放接口及其参数 schema
xbot-cli oapi api list --json
xbot-cli oapi api schema job.start --json
```

---

## 9. 原始工具与常用环境变量

### 原始后端工具（高级用法）

需要直接调用底层 MCP / Bridge 工具时，先查实时工具 schema 再调用：

```powershell
xbot-cli tool studio list --json
xbot-cli tool studio schema app.get_info --json
xbot-cli tool studio call app.get_info '{}' --json
xbot-cli tool browser list --json
```

### 常用环境变量

| 环境变量 | 用途 |
| --- | --- |
| `XBOT_SHELL_CLI` | 手动指定 `shadowbot.shell-cli.exe` 路径（客户端安装在非标准位置时使用） |
| `XBOT_MCP_ENDPOINT` | 指定非默认 Studio MCP HTTP 地址 |
| `XBOT_MCP_MODE` | 强制 MCP 协议模式：`auto`（默认）/ `legacy` / `copilot` |
| `XBOT_UIA_PYTHON` | 指定安装了 `uiautomation` 的 Python 可执行文件路径 |
| `XBOT_WEB_SESSION` | 多脚本并发操作浏览器时隔离各自的页面绑定会话 |
| `XBOT_OAPI_ACCESS_KEY_ID` / `XBOT_OAPI_ACCESS_KEY_SECRET` | 以环境变量方式提供企业开放平台密钥（优先级高于本地登录文件） |
| `XBOT_OAPI_BASE_URL` | 指定专有云开放平台地址（默认 `https://api.yingdao.com`） |
