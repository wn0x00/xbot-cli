# CLI 操作参考

目录：[通用参数与发现](#discovery) · [应用与源码](#flows) · [发布与恢复](#publishing) · [In/Out](#parameters) · [运行与恢复](#runs) · [Web](#web) · [元素库](#selector-library) · [Windows](#windows) · [MCP](#mcp) · [依赖与安装](#environment) · [企业 API](#oapi)。每节按命令列出能力和参数；只读所需章节。示例是独立操作，替换真实 ID/ref 后按任务选择执行。exit 见 [主文件](../SKILL.md#exit)。

PowerShell 中 `@file` 必须作为字符串传递，例如 `'@params.json'`、`'@C:\任务目录\before.txt'`；裸写 `@params.json` 会被按 splatting 语法解析并报错。先替换 `<app-id>` 等示意占位符，再执行选中的命令，不能整段无条件粘贴运行。

已知流程和命令直接执行，CLI 负责通道适配；仅命令/复杂载荷未知或现场不支持时查对应叶命令 help/schema，同一用法的有效结果可复用，不逐步重复发现。下面 legacy/copilot 差异仅在相关操作需要时核对，不作为打开工程前的调查任务；未知版本不凭版本号套用磁盘字段。字段不一致时记录实际 CLI/客户端/provider、schema 或有效样本来源与回读结果，无需另造版本说明文件。

## 阅读与复用

按目录定位当前章节，不为执行一条命令加载全文。示例中的 info、list、current、open 和 check 是可选操作，不组成固定前置链：已有目标 ID 就直接 open；open/current 已返回的身份和 flows 不重复查询；写入已有有效静态诊断就不再 check。目标、账号、源码或页面状态变化时，只更新受影响的证据。Studio 状态变更串行，单纯只读发现可按工具契约并行。

<a id="discovery"></a>
## 通用参数与能力发现

表中 `<值>` 必填，`[值]` 可省略，`…` 表示多个位置参数；命令均以 `xbot-cli` 开头，超时单位均为秒。不要把这些记号当作实际参数。

| 命令或参数 | 用法与结果 |
| --- | --- |
| `help [命令路径]` / `schema [命令路径]` | 逐层查看可用子命令；叶命令列出必填项、类型、默认值、取值、输入结构及副作用。help 默认文本，schema 默认 JSON，均可离线使用 |
| `version` / `info` | 前者查看正在调用的 CLI 版本；后者读取客户端、账号、工程、运行状态与通道健康，检查 partial，不从后端安装目录猜运行版本 |
| `--json` / `--format auto/text/json/pretty` | 显式 JSON 用于程序解析；与 --format 不同时传。auto 通常终端文本/管道 JSON，snapshot 在管道仍为文本 |
| `--expect-app <ID>` | 仅 `schema.requires_studio=true` / supports_expect_app=true 的叶命令接受，执行前断言当前 Studio 工程；不切换工程，也不确认业务账号/页面/窗口 |
| `--dry-run` | 支持该选项的命令仅本地验证输入、预览动作；不验证实时工程、权限或后端接受性。先查 schema.supports_dry_run |
| `--yes` | 已获任务授权时通过发布、回收、force 等命令的确认门槛；不代替授权或业务验证 |
| JSON/文本输入 | 按叶 schema 使用字面量、`'@file.json'` 或 `-` stdin；--file 通常接文件路径而不加 @。一次仅一个参数消费 stdin |

安装、升级及 Skill 同步见[依赖与安装](#environment)。没有列在帮助中的兼容旧入口不作为新流程首选；先发现能力再调用，不能根据其他 CLI 的命令名猜用法。

全局帮助中出现 --expect-app 不代表每个命令可用。app/activity 的 current/save/exit、依赖、元素库及大多数 flow 命令可用；publish/versions/detail/open/view/list/recycle、task、Web、Win32、oapi、info、flow params types 不用。无关命令传该参数会 BAD_ARGS，且未执行动作；核对显式 ID/当前账号后修正命令，不移除真正用于 Studio 写入的断言。

同一 Studio 的写入、save/reload、selector、params、exit 按顺序完成，不与用户编辑或另一 Agent 并发。动作后的读取失败与动作失败分开，保留 applied/phase 和原始错误；超时不取消客户端已受理的任务。普通读命令可重查，写/运行命令先回读实际状态再决定。`info` 顶层 ok 不代表每个通道正常，要看 partial 和具体字段；发布门槛用 shell_cli.state 的原始布尔值，不能从窗口已消失猜空闲。

PowerShell 的 npm 安装可用 `xbot-cli.cmd` 避开 .ps1 对 stderr 的 NativeCommandError 包装；错误原因看 CLI 的 error.code/message/data 与退出码，不把包装本身当作 Node 故障。

<a id="flows"></a>
## 应用、流程与源码

`app` 操作应用，`activity` 操作指令集。下表的共享命令在两个分组中分别存在，位置 ID 使用对应资源的真实 ID。

| 命令 | 参数与用途 |
| --- | --- |
| `app create <name>` | `--desc <描述>` 可选；创建并打开编辑器，读取返回的 app_id |
| `app list` / `activity list` | `--search <名称>`、`--page 1`、`--page-size 20`；activity 额外支持 `--owner <账号>`、`--all`，page-size 最大 100，all 从指定页继续扫描 |
| `app open <ID>` / `activity open <ID>` | `--timeout 60`；`--force --yes` 会先关闭当前会话，先保护已有草稿，不为普通切换默认 force |
| `app view <ID>` / `activity view <ID>` | `--timeout 60`，只读查看，不能用于保存修改 |
| `app current` / `activity current` | 读取当前资源完整信息；activity 会核对资源类型 |
| `app save` / `activity save` | 保存、编译及静态检查；用 --expect-app 锁定工程 |
| `app exit` / `activity exit` | 退出编辑器返回主页面；无需 --yes |
| `app publish <ID>` / `activity publish <ID>` | `--log <更新日志>`、`--timeout 600`（1–86400，确认等待秒数）；支持 --dry-run，实际发布需 --yes，须先退出编辑器，不接受 --expect-app |
| `app versions <ID>` / `activity versions <ID>` | 查询服务端版本，可能含 Development；核对 ID、状态、在线标志、日志和修改账号 |
| `app detail <ID>` / `activity detail <ID>` | 查询资源详情 |
| `app recycle <ID>` / `activity recycle <ID>` | 移入回收站，需任务授权和 --yes |

| 流程命令 | 参数与用途 |
| --- | --- |
| `flow list` | 列举流程；可省略 flow_id 的命令按客户端当前流程处理，需要确定目标时显式传 ID |
| `flow create <name>` | `--kind code/visual`，默认 code；指令集 CodeFlow 自动初始化业务/测试/main 及 text(In str)/result(Out str)，普通应用保留客户端默认内容 |
| `flow get [flow-id]` | 自动读取源码或旧版可视化块。`--offset` 从 1 开始，`--limit` 为 1 到 2000。旧版 VisualFlow 分页时可将非空 `next_offset` 直接用于下一次 `--offset`。旧版 VisualFlow 默认返回块详情和 form，可加 `--summary` 只读摘要。新版 VisualFlow 支持 `--block-nos '10:20,25'`，与分页、摘要互斥 |
| `flow source write [flow-id]` | `--file <UTF-8源码路径>` 整体写入；`--file -` 读 stdin，路径不加 @ |
| `flow source edit [flow-id]` | `--old <原文或@文件>`、`--new <新文或@文件>`，默认唯一精确替换；只有明确要替换全部匹配才加 `--replace-all` |
| `flow code write/edit [flow-id]` | CodeFlow 专用兼容入口，写入和编辑参数同上 |
| `flow visual edit [flow-id]` | `--file <JSON路径或->` 插入/删除块；结构用叶 schema.input_shapes，包含真实 prototype_name/block_id 等字段 |
| `flow visual fill [flow-id]` | `--fills <JSON或@文件或->` 填块字段/分组字段，读取 fill_errors 后只补失败项 |
| `flow visual enable <block-id>…` / `flow visual disable <block-id>…` | `--flow <flow-id>` 可选；仅在获准改变相应块状态时使用，不等于公开指令启用开关 |
| `flow visual variables [flow-id]` | `--offset` 从 0 开始、`--limit` 正整数，读静态变量与作用域 |
| `flow visual snapshots [flow-id]` | `--block-id <ID>` 可选，读运行后的块级快照；与 web/win32 snapshot 含义不同 |

参数声明见[In/Out](#parameters)，静态检查、运行和日志见[运行与恢复](#runs)。

```powershell
xbot-cli info --json
xbot-cli app list --json
xbot-cli activity list --page 1 --page-size 20 --json
xbot-cli app open <app-id> --json
xbot-cli flow list --expect-app <app-id> --json
xbot-cli flow get <flow-id> --expect-app <app-id> --json
xbot-cli flow create <flow-name> --kind code --expect-app <app-id> --json
xbot-cli flow get <flow-id> --offset 1 --limit 200 --expect-app <app-id> --json
xbot-cli flow code edit <flow-id> --old '@before.txt' --new '@after.txt' --expect-app <app-id> --dry-run --json
xbot-cli flow code edit <flow-id> --old '@before.txt' --new '@after.txt' --expect-app <app-id> --json
```

打开/切换前保护当前草稿，只读查看按现场 `app view` 使用，不能在 View 保存开发修改。记录创建返回的 flow_id。已有源码先完整读取受影响范围、备份原文，写前再回读；优先唯一精确替换，新文件或确需整份替换再用 `flow code write ... --file entry.py`。不把分页省略标记写回源码。

指令工程使用 `activity open/view/current/save/exit/publish/versions/detail/recycle`，共享 `flow` 和 `python package`；没有 `activity create`。`activity list` 需要开放平台凭据，open 不需要；分页按筛选后的指令计数，`--all` 从指定页开始扫描，有扫描上限，检查 complete/truncated，未扫完时 total/pages 可为 null。`activity current/save/exit` 会核对当前资源是指令。

回收会影响后续使用，按明确目标 ID 和任务授权执行，需 `--yes`；超时先查详情/列表，不直接再次回收。发布按下节执行。

```powershell
xbot-cli activity open <activity-id> --json
xbot-cli activity current --expect-app <activity-id> --json
xbot-cli activity save --expect-app <activity-id> --json
xbot-cli activity exit --expect-app <activity-id> --json
xbot-cli activity publish <activity-id> --log '更新说明' --dry-run --json
xbot-cli activity versions <activity-id> --json
```

| 写入方式 | CodeFlow | VisualFlow |
| --- | --- | --- |
| legacy | `flow code write/edit` 或支持的 source 入口 | `flow visual edit/fill/enable/disable`，按真实 block_id 与最新 form 操作 |
| copilot | `flow source write/edit`，code 入口兼容 | 同样走 source；写入客户端支持的 `xbot_visual.*` Flow body |

copilot source 默认 200 行、上限 2000 行，另受 40 KiB 预算约束，检查 returned_lines/total_lines。offset 从 1 开始；`--block-nos '10:20,25'` 指可视化指令编号，最多 100 个，不能和 offset/limit 同用，也不是 legacy block_id。

copilot VisualFlow 仅提交 body，Studio 提供 main、脚手架及已声明 In；普通 Python 业务放 CodeFlow。精确编辑保留 `_block` 等客户端注解，以编译后已持久化源码为下次基线。写入成功但 ready_to_run/诊断未完成时只补检查，不重复写。

legacy 编辑后回读块与 form；`fill_errors` 只修失败 block_id，不能整批重放已应用修改。具体插入/删除/填字段格式查叶命令 schema，不跨版本猜块结构。

create 会创建真实模块并可能初始化示例参数，记录返回 ID 后再改，不因后续读取失败再次 create。code/source write 是整份替换，edit 默认要求唯一原文；不能用 --replace-all 掩盖多个匹配。visual enable/disable 只在用户授权该状态调整后使用，保留已有分组/名称与指令编码约束。`flow get` 返回内容可能分页或截断，先取齐所需范围再写。

<a id="publishing"></a>
## 发布与结果恢复

1. 用 info 核对当前客户端登录账号与目标工程，查对应 app/activity versions，确认没有他人刚产生的版本或未完成发布。已有账号不同的历史版本不等于正在并发，但须协调本次编辑/发布目标。多个本地账号的同 UUID 不能互换工程目录。
2. 完成源码/参数/元素库修改和必要验收，逐条等待写入及 reload 结束，再 save 并处理静态错误。用 app/activity exit 退出编辑器返回主页面；info 中 `data.shell_cli.state.hasStudioOpened=false`、`isStudioBusy=false` 才继续。exit 失败先读实际状态并处理原错误，不循环退出或强杀客户端；关闭状态不证明发布内容已正确上传。
3. 按显式 ID 预览并发布：`activity publish <activity-id> --log '更新说明' --timeout 600 --dry-run --json`，核对后用 `--yes` 替换 `--dry-run`；普通应用对应 app。省略或空 log 使用客户端默认日志；需要更新说明必须显式填写。publish 不使用 --expect-app，不自动保存/退出编辑器，门槛未满足返回 PUBLISH_STUDIO_NOT_READY、applied=false。
4. CLI 只发送一次官方 console app publish 请求，再只读轮询。--timeout 默认 600 秒，从发布请求返回后开始计算；请求自身最多等待 180 秒，读取有独立传输开销，因此总耗时可能更长。超时不取消已排队任务，也不证明未上传。运行中的本机 CLI 发布互斥，不覆盖其他账号/电脑的服务端编辑。
5. 成功须 confirmed=true，核对 version_id、version_status=Publish、is_online_version=true、log。支持新版本以及已有 Development 原 ID 上线；旧在线版本和相同历史日志不能作为本次成功。官方发布接口不支持固定版本 ID，CLI 的前后核对不能替代服务端版本锁；不以 task run 代替上线确认，也不因发布授权而启动业务。

| 结果/阶段 | 下一步 |
| --- | --- |
| PUBLISH_BUSY / PUBLISH_STUDIO_NOT_READY，applied=false | 本次未提交；处理原发布或编辑器状态后，重新核对目标再执行 |
| PUBLISH_NOT_CONFIRMED，stage=uploaded_only | 观察到 Development，只能证明开发版存在，未确认上线；继续只读查 versions 和客户端上传/发布日志，不自动再次 publish |
| stage=awaiting_online / log_mismatch | Publish 尚未在线，或已在线但日志不符；保留实际版本与说明，先核查，不报上线成功、不自动覆盖日志 |
| stage=unconfirmed / request_failed / account_unconfirmed，或 verification_error 非空 | 版本/请求/账号证据不完整；保留 baseline_versions、observed_versions、candidates、原始 call_error 与账号，查原结果；403/配置异常按真实接口处理，不归因于内容无变化 |
| PUBLISH_CONFLICT / PUBLISH_ACCOUNT_CHANGED | 观察到其他账号、多个候选或登录切换；停止写入，协调并核对版本/内容，不覆盖别人版本 |

若长时间只剩 Development，先确认前次发布请求已经结束、客户端空闲、当前账号正确、目标开发版内容和版本 ID 正确且没有并发，再按任务授权决定是否补上线。补上线仍使用公开的 app/activity publish（允许原 ID 转 Publish），不把“看到开发版”自动当作重新发版许可，不用底层工具绕过确认。操作后重新核对 ID/状态/在线标志/日志；若仍有前次任务，继续观察，不叠加提交。

<a id="parameters"></a>
## 流程 In/Out

| 命令 | 参数与用途 |
| --- | --- |
| `flow params types` | 离线读取已安装客户端的精确类型 ID 和适用范围，不需要猜 Python 类路径 |
| `flow params list [flow-id]` | 回读当前流程参数，检查名称、方向、类型、初值和描述 |
| `flow params set [flow-id]` | 必填 `--operations <JSON或@文件或->`，批量 upsert/remove；支持 --dry-run，写后 list 回读 |

CodeFlow 与 VisualFlow 使用同一命令：

```powershell
xbot-cli flow params types --json
xbot-cli flow params list <flow-id> --expect-app <app-id> --json
xbot-cli flow params set <flow-id> --operations '@params.json' --expect-app <app-id> --dry-run --json
xbot-cli flow params set <flow-id> --operations '@params.json' --expect-app <app-id> --json
xbot-cli flow params list <flow-id> --expect-app <app-id> --json
```

`params.json` 可为数组或 `{"operations":[...]}`；stdin 用 `--operations -`。

参数批次结构、类型与默认值示例见 [flow-parameters 文档](https://github.com/wn0x00/xbot-cli/blob/main/docs/flow-parameters.md)；按现场 schema 准备工程外 JSON 输入文件。

- upsert 的 direction/type 必填；新增 name 为合法 Python 标识符。type 使用本机 types 返回的精确 ID，不把对象类型改成 any；目录是静态资源，不保证所有编辑器都可选。没有 password 参数类型。
- kind 为 Text/Expression，建议显式给出；value 是文本或 Python 表达式源码的**字符串**，不是 JSON 原生数组或布尔值。省略值、空串、`None` 与对象创建分别处理，不为获得默认值执行表达式。
- 同类型同方向更新保留省略字段；改类型/方向的默认行为按实际后端。正式默认值见 [开发规范](../../xbot-activity-dev/SKILL.md#codeflow)，不要把示例变成正式兜底值。
- copilot 主流程 In 仅支持 int/float/str/bool/file；子流程按客户端注册类型。新 str/file 默认 Text，表达式省略初值为 `None`；需要 `0/False/[]` 时显式写 kind/value。
- copilot 连续不重名 upsert 合并请求，remove 或重复名称分批顺序执行；无跨请求事务。读取 completed_count/results/cause，回读现状后只补未完成项。客户端原生保存，CLI 不附加 legacy 磁盘/reload 流程。
- legacy 适配要求目标流程已本地保存、无运行任务，操作期间不并发编辑；CLI 完成保存、本地元数据适配、reload 与回读，**此参数命令不调用 exit 关闭设计器**。失败按阶段和回读恢复，不手工重放整批。省略值的详细旧版规则见 [flow-parameters 文档](https://github.com/wn0x00/xbot-cli/blob/main/docs/flow-parameters.md)。
- dry-run 不验证实时类型目录、表达式、权限或客户端接受性。参数声明存在也不证明原入口实际消费了该值。
- remove/改名/改方向或类型前核对调用方与公开契约；新增参数同时完善中文 label、说明、指令描述及动作描述，按开发/维护 Skill 验收。批次不是整体事务，不能因为最后一步报错就重发全部操作。

<a id="runs"></a>
## 运行、输出与恢复

| 命令 | 参数与用途 |
| --- | --- |
| `flow check [flow-id]` | 仅静态诊断，不运行；返回范围可能是整个 app |
| `flow run [flow-id]` | 运行编辑版，`--timeout 600` 等待终态，保留 run_id |
| `flow verify [flow-id]` | 静态诊断后真实运行并读取 Out，失败附日志；`--timeout 600`，无通用 --input 参数 |
| `flow wait <run-id>` | `--timeout 600` 继续等待同一次 Studio 运行，不重新启动 |
| `flow stop` | 停止当前 Studio 运行，随后核对终态 |
| `flow logs` | `--cursor <游标>` 增量读取、`--limit <正整数>` 限条数，默认最多 50 条 |
| `task run <app-id>` | 运行已发布应用；重复 `--input 'KEY=VALUE'` 或 `--inputs-json <JSON或@文件或->`，后者同名键优先；`--no-wait` 立即返回 task_id，默认 `--timeout 600` 等终态 |
| `task status <task-id>` / `task logs <task-id>` | 查原任务终态和日志；logs 支持 `--cursor <游标>`，没有 task wait |
| `task stop <task-id>` | `--reason <原因>` 可选，停止该发布版任务，不使用 Studio run_id |

```powershell
xbot-cli flow check <flow-id> --expect-app <app-id> --json
# 仅在任务要求真实运行时执行 verify。
xbot-cli flow verify <flow-id> --expect-app <app-id> --timeout 600 --json
xbot-cli flow wait <run-id> --expect-app <app-id> --timeout 600 --json
xbot-cli help task run
xbot-cli schema task run
```

check 传 flow_id 也可能返回 `scope:app` 静态诊断；verify 会执行。编辑版走 flow，已发布应用走 task run/status/logs/stop；保留 task_id，用 status/logs 续查，没有 task wait，不混用 Studio run_id。普通应用从已有主流程运行。

成功 JSON 为 `ok:true,data`；失败读 `ok:false,error` 以及 partial data，error 常含 type/code/message/hint/retryable。通常默认终端文本、管道 JSON；snapshot 在两者均默认文本，解析完整结构须显式 `--json`。退出码：0 命令成功；1 操作失败；2 参数；3 认证/权限/配置；4 网络/超时；5 上下文冲突；6 协议/内部；10 CLI 确认门槛，已有具体授权才加 `--yes`。命令成功、运行终态、Out 和业务结果分别判断。

| 症状 | 处理 |
| --- | --- |
| 超时/断连/结果 unknown | 查原 run_id/task_id、日志和业务回执，不新启运行 |
| 写入成功，诊断或快照失败 | 只补观测/检查，保留 applied、已完成前缀 |
| `FLOW_STATIC_ERRORS` | 处理 static_errors；该阶段未运行 |
| `FLOW_FILL_FAILED` | 只处理 fill_errors，先回读已写项 |
| 暂停、停止或取消 | 记录终态/现场，按当前任务范围决定后续 |
| `VIEW_MODE_READONLY` / `studio_already_open` | 确认正确工程与草稿，按正常关闭/open 处理，不直接 force 抢占 |
| `MCP_OFFLINE` / `SHELL_CLI_MISSING` | 查客户端、登录、实际安装路径和通道；不换通道重放已发出的动作 |

copilot 的 running/stop_requested 仍在运行，completed 为终态成功，failed 保留堆栈，canceled 为取消；矛盾证据不算成功，legacy 仍按 canonical run_succeeded。copilot 仅保留当前一次 Studio 运行，启动下一次前保存日志；`FLOW_RUN_MISMATCH` 表示记录已替换，停止等待旧 ID，也不能重启原流程补证据。

run/verify/task run 都可能产生真实业务副作用，静态检查通过不授权试运行。--no-wait 只表示已启动并返回查询标识，不表示完成；--timeout 到点后沿原 ID 续查。stop 是停止请求，须再次 status/wait 确认终态。logs 的 cursor 来自同一任务/运行，不跨 ID 复用；分页末尾或当前无新日志不证明业务结束。task 运行服务端发布版，不会自动包含未发布的本地修改。

<a id="web"></a>
## Web 浏览器操作

网页命令均可显式传 `--browser <浏览器ID>`；每条保持一致，不能仅在 open 时指定。按下面能力选择命令，输入真实 ref，不把 CSS/XPath 当 ref。

| 命令 | 参数与用途 |
| --- | --- |
| `web browser list` | `--all` 同时显示有程序路径但未检测到插件的浏览器；返回 ID、安装、注册及 Web 支持信息 |
| `web open [url]` / `web active` | open 缺省 about:blank，必要时启动浏览器并新建页；active 绑定当前活动页，不新建页。`--no-python` 省略等价代码 |
| `web snapshot` | 观察绑定页面及 iframe，样式、标签开关、范围、筛选与分页见下表 |
| `web screenshot` | `--output <新文件>`、`--image-format png/jpeg`（默认 png）、JPEG `--quality 0–100`；截可视区域并激活目标页 |
| `web xpath <ref>…` | 1–20 个当前 ref；单元素最多 5 个候选，多 ref 生成相似组 XPath，核对唯一性/实际成员 |
| `web selector <ref>…` | 必填 `--name <名称>`、`--output <新JSON路径>`；`--locator-mode regular/xpath` 默认 regular，同旁导出 PNG；仅采集，不入库 |
| `web click <ref>` | `--button left/right/middle` 默认 left；`--no-python` 可选 |
| `web dblclick <ref>` / `web hover <ref>` | 双击或悬停；`--no-python` 可选 |
| `web fill <ref> <text>` | 清空再填写，适用于可编辑输入控件；`--no-python` 可选 |
| `web type <text>` | 向当前焦点输入，不等于替换指定 ref 的内容；`--no-python` 可选 |
| `web press <key>` | 如 Enter、Tab、Control+A；`--ref <ref>` 可先定位目标，否则作用于当前焦点；`--no-python` 可选 |
| `web check <ref>` / `web uncheck <ref>` | 勾选/取消复选框；`--no-python` 可选 |
| `web select <ref> <value>…` | 按实际 option value 选择，非显示 label；`--no-python` 可选 |
| `web goto <url>` / `web reload` / `web go-back` / `web go-forward` | 绑定页内导航、刷新、后退、前进；`--no-python` 可选，动作后重新 snapshot |
| `web close` | 关闭当前受控页，不能据此关闭其他用户页面 |
| `web eval <code>` | 只读异步函数体，使用 activePage；DOM 读取放 activePage.evaluate，示例见下文 |

点击、双击、悬停、填写、勾选和 select 还接受 `--name <临时选择器名>`；press 的 --name 必须搭配 --ref。这只是动作中的临时名称，持久元素用 selector create/update。

| snapshot 参数 | 用途与默认值 |
| --- | --- |
| `--snapshot-view acctree/tree/compact/table/jsonl/raw` | 默认 acctree；依次为 AccTree、连接线树、紧凑层级、表格、JSON Lines、后端原文本 |
| `--show-tag true/false` | 默认 true，结构化样式显示 `textbox <textarea>`、`generic <div>`；false 隐藏标签。table 增加 tag 列，jsonl 增加 tag 字段；raw 保持原文，完整 --json 始终保留采集到的 tag |
| `--frame <fN>` / `--root <ref>` | 展开最近快照的 iframe/子树，不重新采集；组合时 root 必须在该 frame 内 |
| `--snapshot <ID>` | 固定并复用快照版本，导航、替换、过期时报错，不自动换版本 |
| `--filter <文本>` / `--role <角色>` | 搜索所选完整子树后限制显示，保留祖先；filter 匹配 ref/名称/角色/DOM 标签，role 仍按 textbox/button 等语义角色匹配 |
| `--limit <行数>` / `--offset <偏移>` | limit 正整数，offset 默认 0；非零 offset 续读缓存，按 next_offset 分页 |
| `--max-chars <字符数>` | 默认 10000，可设 1024–1000000；含头尾提示，不割裂 JSONL 记录 |
| `--full` | 展开所选范围并取消默认长文本/字符截断，仍可主动传 max-chars/limit |
| `--output <新文件>` | 保存完整后端原始文本，独立于展示预算/标签开关，不覆盖已有文件 |
| `--json` / `--format json/pretty` | 完整结构和元素元数据；--show-tag 只控制展示，不删改底层 DOM 或 ref |

仅 `web snapshot` 返回页面树。默认 AccTree 概览并显示 DOM 标签名，先列 iframe 目录，子文档与深层区域折叠。标签是已采集节点的真实 localName，不会把快照切换为完整 DOM 源码，也不会补出被语义采集省略的包装节点。语义角色、DOM 标签与显示名称含义不同，名称可来自 aria-label、label、title 或 placeholder；疑似目标先结合上下文和 `web xpath <ref>` 核对，不能只按名称/标签推定支持与否。JSON Lines 仅含可解析记录；raw 保留原始文本。

按业务含义选目录中的 `--frame fN`，或用真实 `--root ref` 展开子树；两者可组合，但 root 必须属于该 frame。展开、`--snapshot ID` 和非零 offset 复用最近快照，保留原 ref；分页须保持同一版本、范围、筛选、样式和 show-tag，读取 next_offset，若 shown=0 则增大 `--max-chars` 或用 `--full`。`--role/--filter` 先搜索所选完整子树（包含 iframe），再限制输出；不能因概览没显示目标就判断不存在。

导航/刷新、所选 iframe 文档变化、版本替换或动作后缓存失效时重新调用不带范围/版本的 snapshot，禁止静默换快照续读；动态 DOM 变化也需重新观察。显式 `--full` 完整展开所选范围并取消默认文本/字符截断，仍可用 `--max-chars` 指定上限。`--json` 保留整份原始结构，`--output` 保存完整原始文本，均不受展示预算影响。概览减少返回内容，当前底层仍完整采集可读取的 iframe。

普通 XPath 维护按原调用确认单个或集合，生成后验证目标及业务结果，无须运行专用用途分析。

```powershell
xbot-cli web browser list --json
xbot-cli web open https://example.com --browser edge --json
xbot-cli web active --browser edge --json
xbot-cli web snapshot --browser edge --format text
xbot-cli web snapshot --browser edge --snapshot <snapshot-id> --snapshot-view tree
xbot-cli web snapshot --browser edge --snapshot <snapshot-id> --show-tag false
xbot-cli web snapshot --browser edge --frame <frame-id> --snapshot <snapshot-id>
xbot-cli web snapshot --browser edge --root <ref> --snapshot <snapshot-id> --snapshot-view table
xbot-cli web snapshot --browser edge --snapshot <snapshot-id> --snapshot-view jsonl --limit 50
# 返回 next_offset 时，保留以上选项并追加 --offset <next_offset>；确有需要才 --full。
# 实际 ref 来自该页面当前快照。
xbot-cli web fill <ref> '检索词' --browser edge --json
xbot-cli web press Enter --ref <ref> --browser edge --json
xbot-cli web xpath <ref> --browser edge --json
```

`web` 通过 Chrome Bridge/CDP，不调用 browser-use-mcp，不要求 Studio。浏览器 ID 取自 list；installed/registered/webSupported 不证明扩展在线，Firefox 可查询但当前不能操作。显式 `--browser` 每条都传，不自动沿用上一条选择，也不离线回退另一浏览器。

open/active 绑定管道与标签，用户切换活动标签不会自动换页；active 显式重绑，goto 在受控页跳转。默认按 Codex 的 `CODEX_THREAD_ID`（缺失时 `CODEX_SESSION_ID`）保持跨 Shell 的绑定和快照；没有这些标识时按调用终端隔离。其他 Agent 每条命令新开 Shell 时，应为 open/active、snapshot、元素动作及 selector 命令设置相同的 `XBOT_WEB_SESSION` 后重新采集；不同并行任务使用不同值，不能仅在 snapshot 那次设置。显式 `XBOT_WEB_SESSION` 优先于自动识别，只隔离绑定，不创建独立 profile；`XBOT_WEB_PIPE/TAB_ID` 可指定上下文，绑定过期后重绑。显式 pipe 与 browser 冲突会拒绝。

Chrome/Edge 管道被占用时 CLI 优先尝试 UIAutomation 共享连接；Windows 231 不代表正在运行流程。权限不足会请求用户确认 Windows UAC，临时助手只负责连接，结果仍回到当前终端，连接关闭后助手退出；取消后不自动重试。无人值守可设置 `XBOT_WEB_ELEVATE=0`，权限错误按提示核对账号/权限。已有页面/ref 始终固定原标签页，`WEB_CONTEXT_CHANGED` 时先 active 重新绑定再采集。显式 pipe 与 CEF 不启用共享连接，多个用户目录无法确认目标时拒绝切换。连接成功后的动作/握手错误不会换连接重放。

`web open` 在需要时按发现的绝对 exePath 启动浏览器并等待扩展连接。指定 --browser 只启动该目标；未指定时先复用在线连接，否则优先支持 Web 的系统默认浏览器，再选 Chrome/Edge 或已注册浏览器。仅有后台进程或没有普通窗口时可新建窗口；显式 pipe、cef 和其他命令仍按原通道连接。失败不换浏览器、不重放打开动作。

open 完成页面信息观察后返回，不自动采集快照；需要确认页面与元素时显式执行 snapshot。CEF 保留原有 chrome.create 及无窗口恢复协议；观察失败时保留已打开的上下文，不重复 open。

常用命令有 open/active/snapshot/screenshot、click/dblclick/hover、fill/type/press、check/uncheck/select、goto/reload/go-back/go-forward/close。fill 清空后填写，type 向焦点输入，select 使用 option value。日期、上传、下载等专用能力查 `tool browser list/schema/call`。当前没有通用 tabs/storage/trace 命令。

ref 是当前快照编号，不接受 CSS/XPath 或其他页面编号；页面变化后显式采集新快照。动作返回只说明调用结果，仍需按业务目标验证；观察失败只补 snapshot，不重放动作。selector 暂存提示不代表填写成功。快照 `--output` 不覆盖文件；role/filter/limit/offset 是部分显示，raw 查看原始文本。

open/active/goto 后核对实际标题、URL 与业务登录账号，--browser 和 --expect-app 都不能代替业务身份。type/无 ref 的 press 依赖当前焦点，执行前定位确认；点击提交、Enter、check/select 也可能触发业务事件，结果不明先观察。close/reload/前进后退会改变受控页并可能丢失未提交表单，不能为获取新 ref 默认刷新；read-only eval 不能替代写动作。snapshot 不保证所有 DOM 包装节点均被采集，未显示目标时先查完整范围及 iframe，不猜 ref。

支持的动作可返回 `data.python`；`runtime_verified:false` 表示未在影刀执行验证。生成失败不代表已执行动作失败。动作不附带快照，观察时显式调用 `web snapshot`；`--no-python` 可省略等价代码，旧 `--no-snapshot` 仅兼容接收；兼容 `--name` 不会持久写入元素库。

只读求值示例：`web eval "return await activePage.title();" --json`。这是注入 activePage 的异步函数体，返回可序列化值；DOM 读取放 `activePage.evaluate(...)`，顶层没有 document。不用 eval 代替交互或提交工具。

XPath 来自当前 DOM 并验证身份、作用域和唯一性。`web xpath` 单 ref 最多 5 组备选，多 ref 得到共同规则，不能证明集合完整。单目标多匹配应缩小业务区域，不取 `[1]`。iframe 输出分段数组交给 `Selector.xpath.segments`，不能直接传 find_by_xpath；open ShadowRoot 使用 `/xbotShadowRoot` 影刀语法，需影刀实测。目标或祖先实际经过 closed ShadowRoot 时不生成等价 XPath/Python；`shadowRoot===null` 本身不能证明 closed。

`web screenshot --browser edge --output page.png` 通过影刀 browser.captureVisibleArea 截取当前标签页可视区域，会激活目标标签页；默认 PNG，`--image-format jpeg --quality 85` 可选 JPEG，--output 保存到新文件，省略时用 --json 获取图像 base64，不返回元素树。图片格式由 --image-format 决定，全局 --format 只控制命令结果展示。

长期网页指令使用当前 SDK 已核实的 XPath/Selector API；失效路径、历史身份、单元素/集合和复杂上下文修复，按 [Web 修复规程](../../xbot-activity-fix/references/web-repair.md)。

<a id="selector-library"></a>
### 元素库增删改查

本组默认当前打开的应用，`--expect-app` 可锁定工程；共享 `--timeout 180`、`--python <解释器路径>`（默认 XBOT_UIA_PYTHON 或 python）。

| 命令 | 参数与用途 |
| --- | --- |
| `selector create <ref>…` | 实时采集最多 20 个同文档样本，必填 `--name`；可选 `--group <名称或ID>`、`--browser <ID>`、`--locator-mode regular/xpath`，默认 regular |
| `selector update <元素ID或完整名> [ref]…` | 有 ref 时更新定位/截图，模式默认沿用；显式 `--name` 改名、`--group` 换组，省略保留；无 ref 可只改名称/分组 |
| `selector create/update … --file <采集JSON>` | 用已有 web selector 文件代替 ref；不能同时指定 ref、browser 或 locator-mode，create 可沿用文件名称 |
| `selector delete <元素ID或完整名>` | `--group <名称或ID>` 可限定范围；使用标准 delete 命令 |
| `selector search [关键词]` | 名称包含搜索；`--id <元素ID>` 精确查询且与关键词互斥；`--group` 限组，`--details` 附 XML/截图路径，`--limit 50`（1–2000）、`--offset 0` 分页 |

1. 确认当前打开的应用；可用 --expect-app 断言身份。先 `selector search <关键词>` 获取元素 ID、名称、分组及定位模式；--group 接受已有 Web 分组的完整名称或 ID，--details 返回定位 XML 和截图路径。查询不保存，有未保存修改时会提示结果来自最近保存版本。
2. 用当前 web snapshot 的真实 ref 新增或更新，多个同文档 ref 作为样本生成完整相似组；实际匹配数 count 可大于样本数 sample_count，须覆盖全部样本并核对完整组成员，单元素须唯一匹配。CLI 按客户端当前登录 userId 与当前编辑 app_id 确认工程目录，结果含 user_id/project_dir；其他账号的同 UUID 副本不影响选择，也不得移走或删除它们来消歧。账号未知、当前账号缺少工程或操作中账号切换时停止，不能按目录顺序或修改时间猜。CLI 自动采集定位及红框截图并入库，不需要填写 app-id、app-dir 或输出文件。新增省略 --group 时按采集页面标题复用同名 Web 分组，多个同名分组按元素库顺序使用第一个，无匹配时才创建；标题为空时须显式指定。更新省略时保留原组。核对定位对应的文字/语义条件和实际匹配对象，避免宽泛定位误选其他页面上的元素。
3. update/delete 按准确 ID 或完整名称定位，同名须用 ID。update 只在显式 --name/--group 时改名/换组，否则保留名称、分组及未知字段，ID 始终保留；delete 的 --group 限定删除范围。只按已授权的目标执行，不批量删除。

```powershell
xbot-cli selector create e15 --name "测试元素" --group "业务按钮" --browser edge
xbot-cli selector create e28 e33 e38 --name "相似元素组" --group "业务按钮" --browser edge
xbot-cli selector update "测试元素" e15 --locator-mode xpath --browser edge
xbot-cli selector update <元素ID> --name "新名称" --group "目标分组"
xbot-cli selector search "测试" --group "业务按钮"
xbot-cli selector search --id <元素ID> --details --json
xbot-cli selector delete "测试元素" --group "业务按钮"
```

4. 新建默认 regular，更新未指定 --locator-mode 时沿用原模式；xpath 额外启用分段 XPath，常规路径保留。常规模式被 SDK 编译为 XPath 不表示启用了 XPath 定位。元素截图默认后台执行，不切换标签页、不抢焦点、不还原最小化窗口；失败直接报错，不自动改用前台截图。单元素留 32 CSS 像素边距，相似组截整页并标记全部匹配成员；红框使用 4px 小圆角，完成或失败后清理红框并恢复滚动和临时样式。iframe/open Shadow Root 保留上下文，不同文档不能合成相似组。
5. 写操作自动保存已有编辑、原生 reload、回读及再次保存，无需 exit/open。修改前自动备份 selectorsV2.xml 到 `%TEMP%/xbot-cli/selector-backups/<应用目录标识>/`，每个应用仅保留最近 5 份 `*.selectorsV2.backup.xml`，返回的 backup 为本次备份路径。成功后自动清理采集 JSON/PNG 和操作回执；search 成功不留文件。失败时在 `%TEMP%/xbot-cli/selector-errors/` 保留 JSON 回执，该目录最多保留最近 5 份，返回 receipt；先核对 applied/phase/reloaded/readback_verified/persisted_verified，不盲目重放已应用动作。正式元素截图保留在应用 `.dev/screenshot/`，用户提供的 --file 不会被清理。出现新编辑、工程切换、运行任务或文件漂移时停止；文件回读通过后仍需按业务目标验证定位。操作不发布。

已有采集文件可用 `selector create --file capture.json --group <分组>` 或 `selector update <元素ID> --file capture.json`，输入文件归用户所有并保持原样。显式导出采集文件仍用 web selector，其 --output JSON/PNG 是用户请求的产物，不自动清理。元素库增删改查操作当前打开的应用。

元素库写入会保存当前已有编辑并 reload，连续维护必须等待每次回执完成，勿紧接着并发 save/发布。失败而 applied=true 或部分阶段完成时，先 search --id 回读；create 不能直接重发，delete 先确认准确 ID 及目标仍存在。备份是 XML 历史，不能单凭它认为截图和所有工程文件均已回滚；恢复前核对当前账号/工程和编辑器状态。

<a id="windows"></a>
## Windows 命令

先 list 确认 HWND/PID，再 snapshot 获取 ref。所有基于 ref 的命令都要求 `--snapshot <快照ID>`，共享 `--timeout 10`（1–60）。Win32 不是网页 DOM，不支持 Web 的 show-tag/frame/root 参数。

| 命令 | 参数与用途 |
| --- | --- |
| `win32 list` | `--title <关键词>` 字面包含且不区分大小写；`--exact` 配 title 精确匹配，`--pid` 限进程，`--all` 包含隐藏/无标题窗口 |
| `win32 activate` | 必填 `--hwnd <句柄>`、`--pid <进程ID>`；`--provider auto/shadowbot/wework` 默认 auto，`--timeout 30`（1–60），用于目标元素树需要激活时 |
| `win32 snapshot` | 必填 --hwnd/--pid；`--max-nodes 1000`（1–5000）、`--max-depth 12`（0–64）、`--timeout 10`（1–60）、`--snapshot-view acctree/tree/compact/table/jsonl` |
| `win32 screenshot` | 必填 --hwnd/--pid；`--output <新文件>`，`--image-format png/jpeg` 默认 png，JPEG `--quality 0–100`，`--timeout 10`（1–60） |
| `win32 inspect <ref>` | 实时读取属性和支持的动作，不交互 |
| `win32 click <ref>` | `--method physical/invoke` 默认 physical，invoke 要求 InvokePattern |
| `win32 dblclick <ref>` / `win32 hover <ref>` / `win32 focus <ref>` | 双击、移鼠标、设焦点，按实时控件身份执行 |
| `win32 fill <ref> [text]` / `win32 type <ref> [text]` | fill 用 ValuePattern 替换，type 输入字面文本；也可用 `--file <UTF-8路径或->`，与 text 互斥 |
| `win32 press <ref> <keys>` | 发送单键/组合键，如 Enter、Ctrl+A |
| `win32 check <ref>` / `win32 uncheck <ref>` / `win32 select <ref>` | TogglePattern 勾选/取消或 SelectionItemPattern 选择，不接受 Web option values |
| `win32 expand <ref>` / `win32 collapse <ref>` | 展开/折叠，要求相应控件 Pattern |
| `win32 scroll <ref> <方向>` | up/down/left/right，`--large` 使用大步长，默认小步长 |

`win32 screenshot --hwnd <HWND> --pid <PID> --output window.png` 截取指定窗口（含边框），不依赖 UIA、Python 或影刀，不自动激活/还原窗口。默认 PNG，--image-format jpeg --quality 85 可选 JPEG；输出文件不覆盖，指定 --output 时不重复返回 base64，省略时用 --json 获取。隐藏、最小化、身份不符或超时会报错；部分硬件加速/受保护窗口可能空白，须查看图像核对。不返回元素树。

snapshot 同样支持 `--snapshot-view acctree/tree/compact/table/jsonl` 五种展示，默认 AccTree 无障碍树；jsonl 将采集完整性和警告保留在元信息记录中，密码继续脱敏，完整结构用 `--json`。

```powershell
xbot-cli win32 list --title '目标软件' --json
xbot-cli win32 screenshot --hwnd <HWND> --pid <PID> --output window.png
xbot-cli win32 snapshot --hwnd <HWND> --pid <PID> --max-nodes 1000 --max-depth 12 --timeout 10 --format text
xbot-cli win32 inspect <ref> --snapshot <snapshot-id> --json
xbot-cli win32 click <ref> --snapshot <snapshot-id> --json
```

list 原生只读枚举，标题默认字面包含匹配，exact 完整匹配，all 含隐藏/无标题窗口；多匹配不取首项，重启后重查 PID/HWND。确需激活元素树时查 `win32 activate`，它会改变目标进程：auto 对支持的 x86 企微使用内置适配，其他按架构使用本机组件。未知结果不重复注入/换 provider，成功后仍须 snapshot 核对。

click 默认 physical，显式 `--method invoke` 才用 InvokePattern；缺 Pattern 或无效果不自动切换方式。fill 用 Value、type 输入文字、press 按键，check/select/expand/scroll 等依实际 Pattern。动作前确认窗口、前台、实时身份与遮挡。

ref 绑定进程实例、窗口、祖先链和 RuntimeId；缺身份拒绝动作。当前快照最长 24 小时，动作开始即标记 used；动作不返回新树，后续动作前显式运行 `win32 snapshot`，使用新 snapshot_id/ref。`applied:true,effect_verified:false` 只说明调用返回，另验业务结果；观察失败只补快照，不重放动作。动作/快照预算按 schema，当前为 1–60 秒。独立 Python UIA 资产不能替代 CLI snapshot；持久修复见 [Windows 专题](../../xbot-activity-fix/references/windows-repair.md)。

节点预算/深度导致的截断不代表控件不存在，按返回的采集完整性决定是否扩大范围。截图能成功不代表 UIA 已就绪，UIA 动作成功也不证明业务完成；窗口或进程重启后重新 list/snapshot，不沿用旧 HWND/PID/ref。禁止在动作未知时改用坐标、invoke 或另一 provider 自动重放同一提交。

<a id="mcp"></a>
## MCP 兼容与能力发现

两个通道均支持下表命令；将 `<通道>` 替换为 studio 或 browser，字段以实时工具 schema 为准。

| 命令 | 参数与用途 |
| --- | --- |
| `tool <通道> list` | 默认只列名称，`--full` 附完整描述，`--timeout 30` |
| `tool <通道> schema <工具名>` | 查询实时 inputSchema，`--timeout 30`；与离线 CLI schema 不同 |
| `tool <通道> call <工具名> [参数JSON]` | 参数是 JSON 对象，支持 `'@文件'` / `-`，省略用空对象；`--timeout 130`，副作用和结果按该工具契约判断 |

`info` 汇总读取 cli.version、运行 client.version/processes、当前账号（account）、shell_cli.backend、studio_mcp provider/endpoint、运行状态（runtime）与通道健康报告（health）；后端目录可能被覆盖，不代表运行客户端版本。account 来自官方 auth current，含 ok/logged_in、user_id（字符串）、user_name、display_name、account_type、is_enterprise；未登录时身份字段为 null，读取失败为 ok=false/error。任一通道失败降级为字段错误，整体仍返回 ok，检查 partial/detection_complete。多实例或不可读路径保留未知。

legacy 常用 `/api/v1/mcp`，copilot 常用 `/api/v1/copilot-mcp/mcp`；按实际接口发现分流。copilot 提供 xbot-bash/execute_cell，旧版块 JSON/按 block_id 运行快照等没有完全对应接口，缺能力返回 `MCP_CAPABILITY_UNAVAILABLE`。

```powershell
xbot-cli tool studio list --json
xbot-cli tool studio schema xbot-bash --json
xbot-cli tool studio call xbot-bash '@command.json' --expect-app <app-id> --json
```

只读 `command.json`：`{"command":"xbot-bash --help","explanation":"查看客户端命令"}`。继续通过该接口查 api get、run variables、run start 的 help；精确 API 可查 `api get --names`。xbot-bash 文本不交给 PowerShell/cmd 执行。运行输入仅在现场 `run start --help` 确认支持 --args 后使用。

execute_cell 需要客户端绑定的工作区/探索会话，列出不等于可运行；通用端点 session_unavailable 时核对客户端实际绑定地址，不能猜 workspace，也不假定跨 CLI 进程共享状态。常规编辑/运行不依赖它，非文本内容保留在 mcp_content。

`XBOT_MCP_MODE=auto` 只在标准旧路径 404 时尝试同服务新路径，认证/503/断连不切换；legacy/copilot 显式选协议。`XBOT_MCP_ENDPOINT` 自定义路径不自动改写；会话仅单 CLI 进程有效，过期后当前写入/运行不重试。`XBOT_SHELL_CLI` 只选后端文件，不改变运行客户端身份。配置不能绕过目标断言和任务范围。

工具 list/schema 是发现能力，不证明当前应用、工作区或浏览器前提已满足；call 的副作用以工具契约为准，不能因通用名称视为只读。先查精确 inputSchema；原生工具成功响应仍需验证业务终态，未知结果不换通道重放。优先使用已封装的公开命令，让 CLI 执行目标和阶段核对，不能用 raw call 绕过发布前置条件或用户授权。

<a id="environment"></a>
## 依赖与安装

| 命令 | 参数与用途 |
| --- | --- |
| `python package list` | 读取当前工程可用包；共享 `--verbosity 1`（0–4）、`--timeout 390` |
| `python package install <包>…` | 1–50 个包名或 NAME==VERSION；`--index-url <HTTP(S)索引>` 可选，共享 verbosity/timeout，自动更新工程依赖 |
| `python package uninstall <包名>…` | 1–50 个包名，不传版本，共享 verbosity/timeout；回读确认依赖变化 |
| `skills list` / `skills read <name> [relative-path]` | 列出或读取 EXE 内置的 Skill，默认读取 `SKILL.md`。JSON 正文在 `data.content` |
| `skills check [--global]` | 比较安装目录与内置内容，读取 `data.skills[].status` |
| `skills install` / `skills update` / `install --skills` | 三者均补齐缺失项、跳过相同内容并更新未改动的旧版。支持 `--global`、`--dry-run`、`--force` |
| `update --check` / `update` | npm 启动器检查最新版本或升级 CLI。原生 EXE 不支持自升级 |

应用依赖用 `python package list/install/uninstall`，用 expect-app 和实际应用引擎核对；仅用法或复杂载荷未知时查对应 schema，固定版本用 `NAME==VERSION`。包安装到应用环境，不用系统 pip 代替。安装/卸载超时先回读，不自动重试；源和约束按当前能力填写。

```powershell
xbot-cli python package list --expect-app <app-id> --json
xbot-cli python package install 'openpyxl==3.1.5' --expect-app <app-id> --dry-run --json
xbot-cli python package install 'openpyxl==3.1.5' --expect-app <app-id> --json
xbot-cli python package uninstall openpyxl --expect-app <app-id> --json
```

`list` 表示包可用，不等于已声明为直接依赖；发行包名与 import 名可能不同。安装/卸载后回读应用依赖，安装源按当前 `--index-url` 契约填写。`--timeout` 只限制等待，不会停止客户端安装；View 模式拒绝修改，也不切换系统 pip 或另一协议重放。

缺 CLI 且任务要求安装时，分发包为 `@guanzhu.me/xbot-cli`，面向 Windows x64、Node.js 22+。已有安装不无理由重装或改 PATH。npm 版和独立 EXE 都内置 xbot-cli、xbot-activity-dev、xbot-activity-fix。升级 CLI 后按需执行 `skills check`、`skills update --dry-run`、`skills update`。默认目标为当前目录的 `.agents/skills/`，用户级安装需每步加 `--global`，目标为 `~/.agents/skills/`。查看定制内容请直接读安装目录。

`missing` 补齐，`current` 跳过，`outdated` 更新。无安装记录时，整个目录的文件名和内容完全匹配 0.14.0 官方版也能正常迁移。既不匹配内置版本也不匹配该官方版的无记录目录为 `unmanaged`。若 `.agents/xbot-cli-skills.json` 损坏，安装器会报错并停写，提示用户检查并移开该文件后重新运行同一范围的 `skills check`。

`modified`（相对安装记录增删或修改文件）和 `unmanaged` 都会阻止整批写入。`--yes` 不跳过冲突。仅在用户明确允许替换后加 `--force`，核对并报告冲突目录的备份位置。安装器还会将旧名称 xbot-app-dev、xbot-development-standards、xbot-cli-doc 整目录归档到对应 `.agents/skill-backups/` 下。`--dry-run` 不迁移或写入。

安装/升级完成后用 Get-Command 和 version 核对实际执行文件，避免 PATH 仍指向旧版本；全局和工作区 Skill 分别同步，不能因 CLI 升级就假定所有安装副本更新。依赖安装器的超时与应用执行超时无关，不在安装尚未完成时发起另一次修改。

<a id="oapi"></a>
## 企业 Open API

`oapi` 是用户明确选择的独立通道，不因客户端离线自动切换。先查 `oapi auth` 和目标叶命令 schema；密钥经受支持 stdin 输入，本地按 DPAPI 存储，不写报告。机器人、scheduleUuid/taskUuid/jobUuid 与本机任务标识分开，不能把调度创建当作业务已运行。下表覆盖公开命令，HTTP 查询默认 `--timeout 30`；未列出的后端字段通过 `oapi api schema` 发现。

| 命令 | 参数与用途 |
| --- | --- |
| `oapi auth login` | 必填 `--ak <AccessKeyID>`，推荐 `--sk-stdin` 从 stdin 读密钥；`--base-url <HTTPS origin>` 可指定专有云，默认 api.yingdao.com；--sk 是兼容入口，不把密钥写进报告 |
| `oapi auth status/check/logout` | status 离线查看配置且隐藏密钥；check 联网验证；logout 清理本地凭据/token，不影响环境变量 |
| `oapi app list` | `--search`、`--owner`、`--page 1`、`--size 20`（1–100） |
| `oapi app detail <app-id>` / `oapi app versions <app-id>` / `oapi app flows <app-id>` | 查发布版参数/版本/子流程；detail 的 `--dev` 改查开发版；versions 支持 page/size |
| `oapi app transfer <app-id>` | 必填 `--receive <接收账号>`，写操作需 --yes |
| `oapi app records` | 必填 `--from`/`--to`，跨度最多 7 天；可选 `--app`、`--user`、`--mode <逗号分隔值>`、`--page 1`、`--size 10` |
| `oapi robot list` / `oapi robot groups` | list 可用 `--search`/`--status`/`--group`；groups 可用 search；均 `--page 1`、`--size 20`（1–100） |
| `oapi robot detail` | `--robot <账号>` 或 `--uuid <机器人UUID>` 二选一，确认在线及运行状态 |
| `oapi job start` | 必填 `--app <UUID>`，`--robot <账号>` 或 `--group <UUID>` 二选一；group 配 `--scope any/all` 默认 any。可选 `--params <JSON数组或@文件或->`、`--run-timeout 60–950400`、`--idempotent <最多36字符>`、`--callback <URL>`、`--summary <最多128字符>`；需 --yes，返回 jobUuid |
| `oapi job stop/status <jobUuid>` | stop 需 --yes；status 查询状态、错误及截图地址 |
| `oapi job list` / `oapi schedule runs <scheduleUuid>` | 游标查询；job list 可用 `--app`/`--schedule`/`--robot`；共享 `--size 20`（1–100）、`--cursor <游标>`、`--direction next/pre` 默认 next、`--status <逗号分隔值>`、`--from`/`--to` |
| `oapi job logs <jobUuid>` | `--page 1`、`--size 20`、`--search`、`--from`/`--to`、`--order asc/desc` 默认 desc；`--async` 通知并轮询，timeout 为整个查询上限，保留 requestId |
| `oapi schedule list` / `oapi schedule detail <scheduleUuid>` | 查询控制台预配置调度；list 支持 search/page/size，size 最大 500 |
| `oapi task start <scheduleUuid>` | `--idempotent`、`--params <JSON数组或@文件或->` 覆盖参数，需 --yes，返回 taskUuid |
| `oapi task stop/status <taskUuid>` / `oapi task jobs <taskUuid>` | stop 需 --yes，status 读关联 jobUuid，jobs 必填 `--robot <账号>` |
| `oapi task latest` | `--page 1`、`--size 20`，每条常规任务最近一次记录 |
| `oapi user list` | `--search`、`--phone`、`--page 1`、`--size 20`（1–100） |
| `oapi user create` | 必填 --name/--account/--phone/--password/--account-type basic或senior/--role e_admin或e_user，可选 --email；需 --yes，不保留密码输出 |
| `oapi user modify` | 必填 --account；仅更新显式 --name/--phone/--email/--role，需 --yes |
| `oapi user delete` / `oapi user reset-password` | delete 必填 --account/--receive，reset-password 必填 --account/--old/--new，均需 --yes |
| `oapi queue list` / `oapi queue items <queueUuid>` | list 可 search，items 可 status；均 `--page 1`、`--size 20`（10–100） |
| `oapi queue enqueue <queueUuid>` | 必填 --name/--priority 0或100或200/--biz-info；可选 --description/--effective-time/--expire-time，时间为秒级时间戳，需 --yes |
| `oapi queue dequeue/count <queueUuid>` / `oapi queue statuses` | dequeue 出列并需 --yes；count 查数量；statuses 查状态流转 |
| `oapi queue modify/reenqueue <itemUuid>` | modify 必填 --status processed或exception，可选 --description；reenqueue 重新排队，均需 --yes |
| `oapi queue batch-status <queueUuid>` | 必填 --from/--to 状态，批量变更需 --yes |
| `oapi api list` / `oapi api schema <endpoint>` | list 可 `--search`，schema 接口名/文档ID/路径；均离线发现接口及输入输出 |
| `oapi api call <endpoint>` | --body/--query/--path 按 schema 传 JSON，支持 @文件/-；`--file <路径>` 仅 file.upload 的 multipart；写接口需 --yes，支持 --dry-run |
| `oapi docs [id]` | 省略 ID 列出内置接口文档，指定 ID 离线读取 |

先核对凭据所属账号/企业及 auth status 的 base-url，用 check 联网验证；客户端登录账号与 oapi 凭据是两个身份。status 离线存在配置不证明凭据有效，logout 不清理环境变量覆盖。查询分页/游标/时间范围只返回相应范围，列表为空不证明资源全局不存在，查询调度不启动任务。

job/task start 在不确定响应时使用原始 jobUuid/taskUuid 和相同业务幂等键续查，不能换键再次启动；job/task stop 后核对终态。--idempotent 只有支持该参数的接口使用，不能推定为所有写 API 的通用保证。transfer、账号变更、队列写入和原始 api call 都按确切目标与业务授权执行，超时先回读；dequeue 会取走/改变队列项，不是只读预览。batch-status 影响所有匹配项，先查询 from 状态范围。api call 的 path/query/body 不互换，按离线 schema 校验后读取真实服务端结果，--dry-run 不验证权限和资源存在性。

```powershell
xbot-cli oapi auth status --json
xbot-cli oapi api list --search 日志 --json
xbot-cli oapi api schema <接口名> --json
xbot-cli oapi app detail <app-id> --json
# 真正启动前，按接口 schema 准备 params.json；仅已获授权时执行。
xbot-cli oapi job start --app <app-id> --robot <机器人账号> --params '@params.json' --dry-run --json
```
