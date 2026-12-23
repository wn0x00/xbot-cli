---
name: xbot-cli
description: 查询或使用 xbot-cli 命令、参数、输出和客户端兼容，覆盖应用/流程、运行、依赖及 Web/Windows 操作。指令开发和维护分别使用 xbot-activity-dev、xbot-activity-fix。
---

# xbot-cli 使用

已有开发/维护 Skill 给出明确命令流程时直接按其进入目标，不把命令发现作为每次操作的前置步骤。仅在用法不明、复杂载荷未知、参数不支持或现场失败时查询对应叶命令 `help/schema`，以正在调用的 CLI 为准，不从旧示例猜参数。下列是按需发现示例，无须逐条执行；仅查询或运行已有流程时，无须加载开发/维护规范。

```powershell
Get-Command xbot-cli | Select-Object Source
xbot-cli version --json
xbot-cli help
xbot-cli help flow get
xbot-cli schema flow get
```

| 能力 | 入口 |
| --- | --- |
| 离线帮助、版本及安装更新 | help/schema/version；install --skills 安装内置 Skill；npm 启动器的 update --check 查版本，update 升级 CLI，之后按需重新安装 Skill |
| 客户端与工程 | info 汇总当前账号/客户端/运行状态/通道健康；app 管理应用，activity 管理我开发的指令；两者支持打开、只读查看、当前详情、保存、退出、发布、版本、详情和回收，创建仅 app 支持 |
| 源码与流程参数 | [flow 源码/可视化块](references/operations.md#flows)、[params In/Out](references/operations.md#parameters)；列举、创建、读取、写入、精确替换、参数增删改 |
| 运行与日志 | [flow 编辑版与 task 发布版](references/operations.md#runs)；启动、等待、检查终态、停止和增量日志 |
| 浏览器操作 | [web 命令和 snapshot 参数](references/operations.md#web)；浏览器发现、页面绑定、快照、截图、交互、导航、XPath、只读求值与采集导出 |
| 原生窗口操作 | [win32 命令及参数](references/operations.md#windows)；窗口搜索、激活、快照、截图、实时检查和 UIA 动作 |
| 当前应用 Web 元素库 | [selector 增删改查及参数](references/operations.md#selector-library)；按分组操作，自动识别当前工程、采集截图并保存刷新 |
| 底层工具 | [tool studio/browser](references/operations.md#mcp)；发现、实时 schema 和 JSON 调用，按各自前提使用 |
| 指令模块初始化 | 指令集中 flow create <name> --kind code 自动写入业务/测试/main 及 text(In str)/result(Out str)，再按开发/维护 Skill 完善真实业务与面板 |
| Python 依赖 | [python package](references/operations.md#environment)；列举、安装、卸载，指定包索引、详细度和等待时间 |
| SDK 与企业 API | Copilot 查实际 SDK；[oapi 认证、资产、调度、账号、队列和接口调用](references/operations.md#oapi)仅用户明确选择时用 |

各能力的命令、参数含义、默认值和示例集中在[操作参考](references/operations.md)，只读当前任务所需章节；[通用参数与发现](references/operations.md#discovery)适用于所有分组。现场版本有差异时，以该可执行文件的叶命令 help/schema 为准，不能因简表未列就认定不支持，也不编造 flag；没有通用 `xbot-cli repair`。

<a id="exit"></a>
## exit 与关闭重开

`app exit` / `activity exit`：退出编辑器返回主页面。用 `--expect-app` 断言当前工程，无需 `--yes`。

```powershell
xbot-cli app save --expect-app <app-id> --json
xbot-cli app exit --expect-app <app-id> --json
xbot-cli info --json
# 手工维护磁盘配置前，必须独立确认 data.runtime.state.studio.opened=false。
xbot-cli app open <app-id> --json
```

先核对当前工程；已退出就继续，不为退出再打开。异常/超时先用 `info` 核对状态，不循环 exit 或强制终止客户端。指令工程对应使用 `activity save/exit/open`；保存使用独立的 save 命令。

手工维护元数据须真实保存、独立确认退出、正常打开并通过 `info --json` 确认 `data.runtime.state.studio.opened=true`、再次保存和回读比较，详细循环见 [配置维护](../xbot-activity-dev/references/metadata.md#closed-edit)。CLI 已封装的 save/reload 流程按对应命令执行；元素库导入见下方操作参考。独立的只读查询无需额外退出；开发或维护任务无论成功、失败都须按对应 Skill 最终关闭目标编辑器，重开验收后也须再次退出并独立确认。

## 结果与输入

- 机器读取显式加 `--json`，同时检查退出码、ok/error、partial/applied、阶段与运行 ID；非零退出不证明动作未发生，retryable 不授权重放写动作。
- `--expect-app` 仅用于叶命令 `schema.requires_studio=true`（也可看 supports_expect_app），断言当前工程；显式 ID 的 publish/versions/detail/open、task、Web、Win32、oapi、info、params types 不接受。不切换应用或确认业务账号/页面/窗口；使用真实 flow_id，替换示例 ID/ref/路径。
- 同一 Studio 的写入、参数、元素库、save、reload、exit 逐条完成并核对回执后再继续，不并发排队。保存/静态检查通过不证明正式上线；发布须独立核对账号、目标 ID 与服务端版本。
- `app/activity publish <ID> --log '更新说明' --timeout 600 --yes --json` 前，保存目标工程并退出编辑器，再确认 `info.data.shell_cli.state.hasStudioOpened=false`、`isStudioBusy=false`。publish 不接受 --expect-app，不自动关闭编辑器。详见[发布与恢复](references/operations.md#publishing)。
- 发布只有本次候选版本 `Publish`、在线且指定日志一致才 confirmed；支持开发版原 ID 上线。Development 是开发版，不能交付为上线成功。超时只结束确认等待，先读 versions 与 stage/observed_versions/verification_error；不得自动重复 publish、改用底层发布重放或启动业务补证据。官方接口不能固定版本 ID，并发发布须先协调。
- `--dry-run` 是支持该选项的命令的离线输入预览；flow check 静态，flow verify 真实运行。超时/断连/动作后观察失败先续查原 run_id/task_id 与业务结果，部分完成只补已确认未完成项。
- 仅 web snapshot / win32 snapshot 返回元素快照，其他操作不附带新树。snapshot 在终端和管道默认均用 AccTree 无障碍树；--snapshot-view acctree/tree/compact/table/jsonl 切换 AccTree、连接线树形、紧凑层级、表格、JSON Lines。程序需要完整结构时显式 --json。
- Web 默认显示真实 DOM 标签名，如 `textbox <textarea>`、`generic <div>`；`--show-tag false` 隐藏标签。角色、标签与名称是不同信息，名称可来自 label/placeholder；按当前 ref 核对 XPath 和业务含义。概览与 iframe 目录默认最多 10000 字符；用 --frame fN/--root ref 展开，同份快照以 --snapshot ID 固定版本并按 next_offset 续读，保留范围/筛选/样式/标签开关。无进展可增大 --max-chars，必要时 --full；折叠、截断或未采集不证明目标不存在。
- web screenshot 截取标签页可视区域；win32 screenshot --hwnd/--pid 截取指定窗口，均支持 --output 新文件和 PNG/JPEG，不附带元素快照。Windows 截图不依赖 UIA，不自动激活或还原窗口。
- 元素库直接用 selector create/update/delete/search，默认当前打开的应用，--group 支持已有分组名称或 ID；新增省略时复用网页标题同名的第一个 Web 分组，无匹配时才创建，更新省略时保留原组。新建默认 regular，更新沿用原定位模式，--locator-mode xpath 可显式切换。采集、红框截图、保存及 reload 由 CLI 完成，无需退出编辑器；具体步骤见[操作参考](references/operations.md#selector-library)。
- Web ref 来自同一会话、同一浏览器对应页面的当前快照；Codex 跨 Shell 自动沿用会话，其他 Agent 若每次新开 Shell，须为整组命令固定 XBOT_WEB_SESSION 后重新采集。Win32 ref 配对当前 snapshot_id，动作后取新快照。ref、PID/HWND、坐标不是长期业务身份。
- Chrome/Edge 管道被后台服务持有时 CLI 自动尝试 UIAutomation 共享连接；Windows 231 不代表有流程正在运行。连接权限不足会请求 Windows UAC，由用户确认后使用临时连接助手；取消后不自动重试。无人值守可设置 `XBOT_WEB_ELEVATE=0`；仍报权限错误时按提示核对账号/权限。`WEB_CONTEXT_CHANGED` 先重新绑定页面再采集 ref。显式管道、CEF 和多个用户目录的约束见 CLI 文档，不循环重试写动作或终止后台服务。
- 复杂载荷用文件/stdin 保留类型和表达式；PowerShell 写 `'@params.json'`，一次只用一个 stdin 消费者。npm 安装在 PowerShell 可显式用 `xbot-cli.cmd`，避免 .ps1 对 stderr 的 NativeCommandError 包装；仍以 CLI JSON 和退出码为准。日志/交付不保留凭据及无关业务正文。

## 开发与维护

新建指令或扩展能力使用 [开发 Skill](../xbot-activity-dev/SKILL.md)，已有故障及文案/开关/分组使用 [维护 Skill](../xbot-activity-fix/SKILL.md)。普通应用沿用正常主流程。

**未经用户明确允许不得调整已有指令/模块名称、启用状态或分组；已有指令编码禁止修改，即使用户要求也须拒绝并提醒“已发布指令修改指令编码将影响线上调用”。** 新增指令或参数必须按 [完成清单](../xbot-activity-dev/SKILL.md#completion) 落实指令描述、参数、中文 label/说明、动作描述及展示/保存重开验收。

三份 Skill 同级安装，名称固定为 xbot-cli、xbot-activity-dev、xbot-activity-fix；工作区路径为 `<调用目录>/.agents/skills/`，`--global` 为 `~/.agents/skills/`。源码位于仓库 skills/，无需依赖仓库才能使用已安装内容；配套缺失仍可用现场帮助完成独立查询，写入前补可靠契约。

Skills 仅保存规范和操作流程，不安装代码模板或可执行辅助脚本。根目录 openai.yaml 保存用途注释与元数据。CLI 内置实际操作及指令模块初始化，完整调用对照见 [flow-mapping 文档](https://github.com/wn0x00/xbot-cli/blob/main/docs/xbot-visual-to-xbot.md)。在线文档可能领先已安装版本，命令仍以当前 CLI help/schema 为准。安装 Skill 时，npm 版读取包内的 `skills/` 目录，单文件 EXE 使用构建时内置的副本，均无需访问 GitHub。
