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
xbot-cli info --json    # 汇总当前账号、客户端版本、安装目录、MCP 协议（6.3 / 6.4）、运行状态与通道健康（通道异常降级为字段错误，不整体失败）
```

`info` 的终端输出包含当前登录状态、显示名、账号名、用户 ID 和账号类型。JSON 的 `data.account` 来自官方 `auth current`：`ok`、`logged_in`、`user_id`（字符串）、`user_name`、`display_name`、`account_type`、`is_enterprise`；未登录时身份字段为 null，读取失败时为 `ok=false/error` 并设置 `partial=true`。

> [!TIP]
> 离线帮助（`help` / `schema` / `version`）、浏览器自动化（`web`）、Windows 自动化（`win32`）和企业开放平台（`oapi`）按各自前提独立使用，**并不强制要求打开影刀设计器**。

---

## 2. 一键接入 AI Agent（安装内置 Skill）

npm 版和独立 EXE 都从可执行文件读取三份内置 Skill。可以先离线查看文档，再选择项目级或用户级安装。

```powershell
xbot-cli skills list --json                           # 列出内置 Skill
xbot-cli skills read xbot-activity-dev                # 读取内置 SKILL.md
xbot-cli skills read xbot-cli references/operations.md --json
xbot-cli skills install --json                        # 安装到当前工作区 .agents/skills/
xbot-cli skills install --global --json               # 或安装到用户目录 ~/.agents/skills/
xbot-cli skills check --json                          # 比较当前项目与内置版本
xbot-cli skills update --dry-run --json               # 只预览，不写入
xbot-cli skills update --json                         # 补齐缺失项并更新未改动的旧版
```

| Skill | 适用场景 |
| --- | --- |
| `xbot-cli` | 查询 CLI 命令、输出契约、客户端兼容、运行已有流程 |
| `xbot-activity-dev` | 新建影刀指令 / 指令集、规划 In/Out 参数、配置中文面板与验收 |
| `xbot-activity-fix` | 排查已有指令故障、修复失效定位器、维护文案及经授权的名称 / 开关 / 分组 |

- `skills read <name> [relative-path]` 只读内嵌文件，默认读取 `SKILL.md`。JSON 正文在 `data.content`。查看本地改动应读取已安装目录里的实际文件。
- `skills check` 在 `data.skills[].status` 中报告安装状态。检查、安装和更新都支持 `--global`。升级 CLI 不会自动更新项目或用户目录。
- `skills install`、`skills update` 和兼容入口 `install --skills` 都补齐缺失项、跳过相同内容并刷新未改动的旧版。三者都支持 `--dry-run` 和 `--force`。
- 没有安装记录时，只要整个 Skill 目录的文件名和内容与 0.14.0 官方版完全一致，安装器就能识别并按需更新。既不匹配内置版本也不匹配该官方版的目录标为 `unmanaged`。
- `modified` 和 `unmanaged` 都会阻止整批写入。`--yes` 不会绕过保护。确认覆盖时使用 `--force`，安装器将冲突目录先移到 `.agents/skill-backups/` 再替换。
- 安装记录损坏会报错并停止写入。检查并移开对应的 `.agents/xbot-cli-skills.json` 后，重新运行同一范围的 `skills check`。详见 [Skills 更新流程](skills-updating.md)。
- 检测到旧版 `xbot-app-dev` / `xbot-development-standards` / `xbot-cli-doc` 目录时，会自动整目录备份到 `.agents/skill-backups/` 后再安装。
- Skills 仅安装规范、操作流程及根目录元数据，不安装代码模板或可执行辅助脚本。指令入口和流程参数由 CLI 在创建指令 CodeFlow 时自动初始化；元数据由 Agent 按规程核对，元素库使用 selector。完整调用对照见 [影刀公共 Flow 指令 → xbot Python 调用对应清单](xbot-visual-to-xbot.md)。
- 未经用户明确允许不得修改已有指令 / 模块的名称、启用状态或分组；已有指令编码禁止修改，即使用户要求也须拒绝并提醒“已发布指令修改指令编码将影响线上调用”。新增指令或任一 In/Out 参数，必须完善指令描述、参数声明、中文 label / 说明和动作描述，并验证真实面板、保存及完整重开。
- 每份 Skill 的 `openai.yaml` 保存在根目录并注释用途，不建立 `agents/` 子目录；Codex 标准 UI 元数据路径为 `agents/openai.yaml`，根目录配置不保证自动加载。

---

## 3. 输出格式、传参规则与退出码

### 输出模式

- 终端交互默认简洁文本；管道或重定向默认紧凑 JSON（snapshot 默认 AccTree 文本）；程序需要完整结构时显式传 `--json`。
- 成功结果写 **stdout**（退出码 `0`），失败写 **stderr**（非零退出码）。

| 选项 | 说明 |
| --- | --- |
| `--json` / `--format json` | 输出紧凑 JSON 信封 `{"ok": true, "data": ...}` 或 `{"ok": false, "error": ...}` |
| `--format pretty` | 输出缩进 JSON（字段与 `--json` 一致） |
| `--format text` | 强制输出可读表格 / 树形文本 |
| `--dry-run` | 离线校验入参并预览将执行的动作，不实际修改或触发后端 |
| `--yes` | 显式确认高风险写操作（如 `app publish`、`app recycle`、`app open --force`、`oapi` 写接口） |
| `--expect-app <app-id>` | 仅叶命令 schema.requires_studio / supports_expect_app 为 true 时接受；断言当前 Studio 工程。publish/versions/detail/open、task、Web、Win32、oapi、info 不接受 |

### 文件与标准输入传参（PowerShell 注意事项）

复杂 JSON 或多行源码建议通过文件（`@file`）或标准输入（`-`）传入，避免转义出错：

```powershell
# PowerShell 中必须把 @file 放进引号，否则会被当作 splatting 语法报错
xbot-cli flow params set process2 --operations '@params.json' --expect-app <app-id> --json
Get-Content hello.py -Raw | xbot-cli flow code write hello --file - --expect-app <app-id> --json
```

PowerShell 使用 npm 安装时，可显式运行 `xbot-cli.cmd`，避免 `.ps1` 对 stderr 的 `NativeCommandError` 包装；仍以 CLI JSON 的 error/code/data 与退出码判断结果。超时或非零退出不表示后端操作已取消，同一 Studio 的写入、元素库热更新、保存和退出应逐条完成并核对回执。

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

`app exit` / `activity exit`：退出编辑器返回主页面。

```powershell
xbot-cli app list --json                           # 列出应用
xbot-cli app open <app-id> --json                  # 以编辑模式打开应用
xbot-cli app save --expect-app <app-id> --json     # 保存当前编辑应用
xbot-cli app exit --expect-app <app-id> --json     # 退出编辑器返回主页面
xbot-cli app publish <app-id> --log "版本说明" --dry-run --json
xbot-cli app publish <app-id> --log "版本说明" --timeout 600 --yes --json

# 查询与打开“我开发的指令”（list 依赖 oapi 凭据；open 直接走本机客户端）
xbot-cli activity list --page 1 --page-size 20 --json
xbot-cli activity open <activity-id> --json
xbot-cli activity exit --expect-app <activity-id> --json  # 退出编辑器返回主页面
```

### 发布前置条件与确认

`app publish` / `activity publish` 使用显式资源 ID，不接受 `--expect-app`。先完成保存与检查，退出目标编辑器，再用 `info --json` 核对账号和 `data.shell_cli.state.hasStudioOpened=false`、`isStudioBusy=false`，并查询 `app/activity versions <ID>` 核对最新版本及修改账号；未确认编辑器退出/空闲时返回 `PUBLISH_STUDIO_NOT_READY`、`applied=false`，不会自动关闭编辑器。

发布只发送一次官方请求，运行中的本机 CLI 发布互斥。`--timeout` 默认 600 秒，可设 1–86400，控制请求返回后的上线确认窗口；发布请求自身最多等待 180 秒，加上读取开销，总耗时可能更长。超时不取消客户端排队任务，不自动重发。

成功要求出现本次候选版本且 `versionStatus=Publish`、`isOnlineVersion=true`，非空 `--log` 必须与 `versionLog` 一致。既支持新版本，也支持已有 Development 原 ID 转为正式上线；不接受历史在线版本作为本次成功。结果包含 `confirmed`、`stage`、`version_id`、`version_status`、`is_online_version`、`log` 和账号证据。省略或空日志采用客户端默认日志。

`PUBLISH_NOT_CONFIRMED` 返回 `baseline_versions`、`observed_versions`、`candidates`、`verification_error` 等证据：`uploaded_only` 仅观察到开发版，`awaiting_online` 尚未在线，`log_mismatch` 说明已在线但日志不符，`unconfirmed/request_failed/account_unconfirmed` 表示证据不足。先只读查 versions 和客户端日志，不自动重复发布或运行业务验证。只有确认前次操作结束、版本正确且无并发后，才决定是否用公开 publish 补齐上线。

登录账号变化、多个候选或其他账号修改的新版本会停止确认。官方发布接口不能固定版本 ID，本机互斥和前后核对不能锁住另一台电脑的编辑；共享工程发布前需协调，避免相互覆盖。

### 流程读写、静态检查与运行（`flow`）

支持自动适配影刀 6.3 Legacy MCP 与 6.4 Copilot MCP：

```powershell
xbot-cli flow list --expect-app <app-id> --json
xbot-cli flow get main --expect-app <app-id> --json

# 新建与编辑 CodeFlow
xbot-cli flow create hello --kind code --expect-app <app-id> --json
xbot-cli flow get hello --expect-app <app-id> --json
xbot-cli flow code write hello --file hello.py --expect-app <app-id> --json
xbot-cli flow code edit hello --old '@before.txt' --new '@after.txt' --expect-app <app-id> --json

# 6.4 读写 VisualFlow / CodeFlow 统一源码入口
xbot-cli flow get report --offset 1 --limit 200 --expect-app <app-id> --json
xbot-cli flow source edit report --old '@before.txt' --new '@after.txt' --expect-app <app-id> --json

# 静态检查（不运行）与真实运行验证
xbot-cli flow check hello --expect-app <app-id> --json
xbot-cli flow verify hello --timeout 600 --expect-app <app-id> --json

# 运行超时后继续等待原 run_id，不重复启动
xbot-cli flow wait <run-id> --timeout 600 --expect-app <app-id> --json
xbot-cli flow logs <run-id> --expect-app <app-id> --json
```

`flow get` 自动选择源码或旧版可视化块。`--offset` 从 1 开始，`--limit` 为 1 到 2000。旧版 VisualFlow 分页时可将非空 `next_offset` 直接用于下一次 `--offset`。旧版 VisualFlow 默认返回完整块，可加 `--summary` 查看摘要。新版 VisualFlow 可用 `--block-nos '10:20,25'` 指定指令编号，不能与分页或摘要混用。

当前工程为指令集时，`flow create <name> --kind code` 自动写入含使用提醒的 `business_function`、`test_business_function` 和 `main(args)`，并声明 `text`（In str，默认空字符串）和 `result`（Out str）。开发测试在非扩展环境执行示例并以 `exit()` 结束，正式扩展环境跳过测试、读取流程参数并写回同一个 args。创建不会运行测试或业务；用返回的 `flow_id` 回读后按实际业务修改源码、参数和面板。普通应用及 VisualFlow 保留客户端默认内容，已有模块不会被套用模板。

初始化失败返回 `FLOW_INITIALIZATION_FAILED`、已创建的 `flow_id`、阶段和写入进度；当前阶段结果可能未知，先回读补齐，不能重复创建。`--dry-run` 离线展示按工程类型初始化的规则，不读取客户端。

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

# 2. 打开网页或附着当前活动页（open 必要时自动启动浏览器）
xbot-cli web open baidu.com --browser edge --json
xbot-cli web active --browser edge --json

# 3. 获取概览和 iframe 目录，再按业务范围展开（编号取自返回结果）
xbot-cli web snapshot --browser edge
xbot-cli web snapshot --browser edge --frame <frame-id> --snapshot <snapshot-id>
xbot-cli web snapshot --browser edge --root <ref> --snapshot <snapshot-id>

# 4. 用当前快照中的真实 ref 执行交互（仅返回操作结果与等价影刀 Python 代码，需要观察时再执行 snapshot）
xbot-cli web fill e4 "影刀 RPA" --browser edge
xbot-cli web click e7 --browser edge
xbot-cli web press Enter --browser edge

# 5. 生成单元素 XPath（单个 ref）或相似元素集合 XPath（多个 ref）
xbot-cli web xpath e7 --browser edge --json
xbot-cli web xpath e7 e8 --browser edge --json

# 6. 截取当前标签页可视区域截图（会先激活目标标签页；png 默认，jpeg 可设质量）
xbot-cli web screenshot --browser edge --output page.png
xbot-cli web screenshot --browser edge --output page.jpg --image-format jpeg --quality 80

# 7. 采集元素库配置及红框截图，默认常规定位，可显式启用 XPath 定位
xbot-cli web selector e7 --name 查询 --browser edge --output query.json
xbot-cli web selector e7 e8 --name 预约组 --locator-mode xpath --browser edge --output reserve.json
```

`web selector` 输出可移植采集 JSON 和同名 PNG，不直接写入工程。多个 ref 作为样本生成完整相似组，实际匹配数 `count` 可以大于样本数 `sample_count`；所有样本必须被覆盖，补充定位条件时保留完整组成员。单元素仍须唯一匹配。元素截图默认后台执行，不切换标签页、不抢焦点、不还原最小化窗口；失败直接报错，不退回前台截图。`selector create/update` 使用 ref 时复用该截图方式，无须额外参数。单元素裁剪时四周留 32 CSS 像素（页面边缘截断），相似组截取整页并给全部匹配成员加红框；截图期间固定滚动条占位，避免布局变宽造成红框偏移。完成或失败后清理红框并恢复滚动与临时样式。常规节点始终保留，`--locator-mode xpath` 另写 `<xpath enable="true">` 分段配置；SDK 把常规节点编译成 XPath 不代表启用了该模式。

`WEB_BRIDGE_BUSY`（Windows 231）只表示管道当前没有可用连接实例，不证明有流程正在运行。影刀 `ShadowBot.UIAutomation.Provider.exe` 可能持续持有 Chrome/Edge 的连接。CLI 遇到占用时会自动通过本机客户端的 UIAutomation 共享接口转发原浏览器协议，继续使用快照、iframe、Shadow Root 和元素库采集；成功结果中 `browser_context.transport` 为 `uia-shared`，直接连接为 `named-pipe`。主管道被占用时优先协商共享连接，避免备用管道接受连接却不回复握手导致卡住。

已有页面/ref 绑定保留原浏览器管道与标签页；原页关闭会报 `WEB_CONTEXT_CHANGED`，可用 `web active --browser <id>` 重新绑定。存在多个用户目录、无法确认共享接口的目标时返回 `WEB_UIA_PROFILE_AMBIGUOUS`；显式 `XBOT_WEB_PIPE` 和影刀 CEF 不启用共享连接。旧客户端不支持共享接口时仍限时等待原管道；失败的 JSON 包含 `shared_connection` 原因，新绑定还提供 `connection_attempts` 和 `waited_ms`。已连接后的握手或动作失败不换连接重放，也不因占用启动浏览器。

页面绑定和快照默认跟随 Codex 的 `CODEX_THREAD_ID`，缺失时使用 `CODEX_SESSION_ID`，因此 Agent 每次新建 Shell 仍能沿用本会话的 ref。没有 Agent 标识时按调用终端隔离。其他 Agent 若每条命令都新开 Shell，须为整组 open/active、snapshot、元素动作及 selector 命令固定相同的 `XBOT_WEB_SESSION` 后重新采集；不同并行任务使用不同值。显式 `XBOT_WEB_SESSION` 优先于自动识别。不同会话、浏览器和页面的 ref 仍不可混用；页面导航/刷新后须重新 snapshot。

影刀以管理员权限运行、CLI 使用普通权限时，系统可能拒绝写入浏览器或共享管道。CLI 遇到这个确切权限错误后自动发起 Windows UAC 请求；用户同意后，仅由临时的管理员连接助手打开该管道，原命令继续在当前 CLI 执行，参数、stdin、输出和页面绑定保持不变。`browser_context.elevated=true` 表示本次连接使用了助手。连接关闭后助手退出；不安装后台服务，不重启影刀，不重放已执行的请求。

UAC 必须由用户确认，CLI 不能绕过。取消时返回 `WEB_ELEVATION_CANCELLED`，助手启动或连接失败返回 `WEB_ELEVATION_FAILED`，两者均不自动重试。无人值守或不希望弹出 UAC 时设置 `$env:XBOT_WEB_ELEVATE='0'`；移除该环境变量恢复自动请求。禁用提权或已是管理员但仍被拒绝时，共享接口返回 `WEB_UIA_ACCESS_DENIED`，直接管道返回 `WEB_BRIDGE_ACCESS_DENIED`，可检查运行账号/系统策略或手动在管理员 PowerShell 运行 CLI。未发现/无法连接仍返回 `WEB_BRIDGE_UNAVAILABLE`。

### 当前应用元素库（`selector`）

直接使用当前打开的应用，自动完成采集、入库、备份、保存和 reload，无需退出编辑器或填写应用目录。`--group` 支持已有 Web 分组的名称或 ID；新建省略时，按采集页面标题复用同名 Web 分组，多个同名分组按元素库顺序使用第一个，仅无匹配分组时创建，分组与元素一并写入；标题为空需显式指定分组。更新省略时保留原组，查询/删除省略时不限定分组。显式指定的分组名或元素名称不唯一时须使用准确 ID。生成定位时补充文字、名称等语义条件，并校验实际命中节点与所选元素一致，避免仅凭 `/` 等宽泛条件定位。

工程目录由官方 `auth current` 的当前登录 `userId` 与 Studio 的当前 `app_id` 共同确定，固定为 `%LOCALAPPDATA%\ShadowBot\users\<userId>\apps\<app_id>\xbot_robot`，同时核对 package.json 的 UUID。其他账号同 UUID 的缓存不参与选择，无需移动或删除。操作结果包含 `user_id` 和 `project_dir`，查询时可用 `selector search --json` 核对。无法确认登录、当前账号没有该工程或执行中账号/应用切换时停止，不回退其他账号，也不按修改时间猜目录。

```powershell
xbot-cli selector create e7 --name "查询" --browser edge
xbot-cli selector create e7 e8 --name "预约组" --group "业务按钮" --locator-mode xpath --browser edge
xbot-cli selector update "查询" e9 --browser edge
xbot-cli selector update <元素ID> --name "新名称" --group "目标分组"
xbot-cli selector search "查询" --group "业务按钮"
xbot-cli selector search --id <元素ID> --details --json
xbot-cli selector delete "测试元素" --group "业务按钮"
```

create/update 可用 `--file query.json` 代替 ref 读取已有采集文件。update/delete 接受元素 ID 或完整名称；update 的 --name 显式改名、--group 移动分组，未提供时保留原值。delete/search 的 --group 限定查找范围。新建默认 regular，更新沿用原定位模式，--locator-mode 可显式切换。search 支持关键词、--id、--limit/--offset 和 --details，查询最近保存的元素库；若存在未保存修改会明确提示。

写操作修改前自动备份 selectorsV2.xml 到 `%TEMP%/xbot-cli/selector-backups/<应用目录标识>/`，每个应用保留最近 5 份 `*.selectorsV2.backup.xml`，成功结果返回 backup 路径。成功后清理采集 JSON/PNG 和操作回执；search 成功不留文件。失败时在 `%TEMP%/xbot-cli/selector-errors/` 保留回执并返回 receipt，该目录最多保留最近 5 份；先核对 applied/phase/reloaded/readback_verified/persisted_verified，不能盲目重放。正式截图保留在应用 `.dev/screenshot/`，用户提供的 --file 原样保留。出现新编辑、切换工程、运行任务或文件漂移时停止。操作不发布，也不返回元素快照。

已有采集文件通过 `selector create --file query.json --group <Web分组>` 或 `selector update <元素ID> --file query.json` 导入当前打开的应用；显式 web selector --output 导出的 JSON/PNG 是用户请求的产物，不自动删除。不同文档的相似组、缩放/变换 iframe、自定义 XML namespace 和不可完整截图会明确拒绝。

- 仅 `web snapshot` 返回快照；open/active、导航及控件操作均不自动采集。`--no-python` 可省略等价代码；旧 `--no-snapshot` 仍可接收，但已无须填写。
- `web open` 优先复用在线浏览器；未连接且未指定 `--browser` 时，优先启动支持 Web 的系统默认浏览器，再选 Chrome/Edge 或已注册浏览器。指定浏览器则仅启动该目标；显式 `XBOT_WEB_PIPE` 和 `cef` 保留原连接方式。
- 浏览器只有后台进程或没有普通窗口时，open 可创建窗口；沿用 0.12.10 的页面信息观察流程后返回。CEF 保留原有 `chrome.create` 及无窗口恢复协议；需要观察元素时调用 snapshot，观察失败不重复 open。
- `snapshot` 在终端和管道默认均输出 AccTree，使用 `- 角色 <DOM标签> "名称" [ref=编号]` 和缩进表达层级，例如 `- textbox <textarea> "检索词" [ref=e4]`。`--show-tag false` 隐藏 DOM 标签（默认 true），保留角色、名称、ref 和层级；table 增加 tag 列，jsonl 增加 tag 字段。`--snapshot-view acctree/tree/compact/table/jsonl` 切换 AccTree、带 `├─/└─/│` 连接线的树形、紧凑层级、表格、JSON Lines；`raw` 查看后端原始文本，不受标签开关影响。`--json` / `--format json/pretty` 显式返回完整 JSON 信封，节点/元素始终保留采集到的 tag。
- Web 默认显示主页面概览与 iframe 目录，折叠子文档和深层区域，名称/属性长文本标记截断，整次文本输出默认最多 10000 字符；`--max-chars` 可调整。框架目录保留 parent/owner 关系，同 URL 的 iframe 仍按不同 fN 区分。底层当前仍完整采集可读取的框架，优化的是返回给 Agent 的内容。
- `--frame fN` 展开指定 iframe，`--root ref` 展开指定元素子树；同时传入时 root 必须属于该 frame。范围展开、`--snapshot ID`、非零 `--offset` 读取同一份缓存，不重采集/不重编号。分页保留版本、范围、筛选、样式和标签开关，按 next_offset 续读；零行进展时增大预算。`--filter` 匹配 ref、名称、角色和 DOM 标签，`--role` 仍筛选语义角色；两者搜索完整所选范围（含 iframe），再限制输出。角色如 textbox 不等于 HTML 标签，名称可来自 label/placeholder；结合真实 tag、业务上下文和 web xpath 核对，概览未显示目标不证明不存在。标签标注不等于完整 DOM 源码，不补出语义采集省略的节点。
- 浏览器动作会使缓存失效；页面/所选 iframe 导航刷新、版本替换等情况明确报错，需要先运行不带范围/版本的 snapshot。动态 DOM 变化后也应重新观察。`--full` 显式完整展开所选范围并取消默认字符/长文本截断；仍可组合 `--max-chars`。`--json` 保留整份原始结构，`--output` 保存完整原始文本，不受展示预算影响。
- `ref` 仅对当前页面当前快照有效，iframe 内的 `ref` 带文档作用域前缀，不能去掉前缀或跨页复用。
- `web screenshot` 走影刀协议 `browser.captureVisibleArea`（`chrome.tabs.captureVisibleTab`），只抓窗口可视区域且窗口必须可见；`--output` 必须是新文件名，不覆盖已有文件；省略 `--output` 时图像 base64 只在 `--json` 输出中返回。
- 更多导航与交互命令（`goto`、`reload`、`go-back`、`go-forward`、`dblclick`、`hover`、`check`、`select`、`eval`、`close`）可用 `xbot-cli help web` 查看。

```powershell
# 复用已返回的 snapshot-id，切换展示样式
xbot-cli web snapshot --snapshot <snapshot-id> --snapshot-view acctree
xbot-cli web snapshot --snapshot <snapshot-id> --snapshot-view tree
xbot-cli web snapshot --snapshot <snapshot-id> --snapshot-view compact
xbot-cli web snapshot --snapshot <snapshot-id> --snapshot-view table
xbot-cli web snapshot --snapshot <snapshot-id> --snapshot-view jsonl
xbot-cli web snapshot --snapshot <snapshot-id> --show-tag false
# 同一范围/样式下续读；需要时增加预算或显式完整展开
xbot-cli web snapshot --snapshot <snapshot-id> --snapshot-view jsonl --offset <next_offset>
xbot-cli web snapshot --frame <frame-id> --snapshot <snapshot-id> --max-chars 20000
xbot-cli web snapshot --snapshot <snapshot-id> --full
```

JSON Lines 输出仅含 JSON 记录：首条为 snapshot 元信息，中间为 frame/node（保留 ref、parent、depth、状态及属性），末条 summary 给出 total_rows、shown、partial、next_offset 和警告计数；逐行独立可解析，不混入普通提示文字。原始 JSON 信封中的完整数据结构保持不变。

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

# 4. 检查控件属性并执行动作（动作前校验窗口/控件身份，动作只返回结果）
xbot-cli win32 inspect w4 --snapshot <SNAPSHOT_ID> --json
xbot-cli win32 click w4 --snapshot <SNAPSHOT_ID>                # 默认物理点击；可选 --method invoke
xbot-cli win32 fill w8 "替换文本" --snapshot <SNAPSHOT_ID>
xbot-cli win32 type w8 "字面文本" --snapshot <SNAPSHOT_ID>
xbot-cli win32 press w8 Ctrl+A --snapshot <SNAPSHOT_ID>
xbot-cli win32 scroll w12 down --snapshot <SNAPSHOT_ID>
```

- `win32 snapshot` 和控件动作依赖安装有 `uiautomation` 的 Python，默认调用 `python`，也可用 `XBOT_UIA_PYTHON` 指定路径。
- 每次动作消耗当前快照，后续动作前须显式调用 `win32 snapshot`，使用新快照的 `snapshot_id/ref`；动作不会自动采集或返回树。
- `win32 screenshot --hwnd <HWND> --pid <PID> --output window.png` 截取指定窗口（含边框），不依赖 UIA、Python 或影刀，不自动激活/还原窗口。默认 PNG，--image-format jpeg --quality 85 可选 JPEG；输出文件不覆盖，指定 --output 时不重复返回 base64，省略时用 --json 获取。隐藏、最小化、身份不符或超时会报错；部分硬件加速/受保护窗口可能空白，须查看图像核对。不返回元素树。

```powershell
xbot-cli win32 screenshot --hwnd <HWND> --pid <PID> --output window.png
xbot-cli win32 screenshot --hwnd <HWND> --pid <PID> --output window.jpg --image-format jpeg --quality 85
xbot-cli win32 screenshot --hwnd <HWND> --pid <PID> --json
```

- `win32 snapshot` 默认也用 AccTree 无障碍树，管道同样如此；`--snapshot-view acctree/tree/compact/table/jsonl` 切换 AccTree、连接线树形、紧凑层级、表格、JSON Lines。JSON Lines 将采集完整性和警告保留在元信息记录中；所有展示均保留密码脱敏，完整结构使用 `--json`。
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
| `XBOT_WEB_SESSION` | 显式指定页面绑定会话；跨 Shell 的 Agent 为所有相关命令使用相同值，并行任务使用不同值，覆盖默认 Codex/终端会话识别 |
| `XBOT_OAPI_ACCESS_KEY_ID` / `XBOT_OAPI_ACCESS_KEY_SECRET` | 以环境变量方式提供企业开放平台密钥（优先级高于本地登录文件） |
| `XBOT_OAPI_BASE_URL` | 指定专有云开放平台地址（默认 `https://api.yingdao.com`） |
