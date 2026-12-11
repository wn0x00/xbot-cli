# CLI 操作参考

目录：[应用与源码](#flows) · [In/Out](#parameters) · [运行与恢复](#runs) · [Web](#web) · [Windows](#windows) · [MCP](#mcp) · [依赖与企业 API](#environment)。示例是独立操作，按任务选择执行，参数以现场 schema 为准。exit 见 [主文件](../SKILL.md#exit)。

PowerShell 中 `@file` 必须作为字符串传递，例如 `'@params.json'`、`'@C:\任务目录\before.txt'`；裸写 `@params.json` 会被按 splatting 语法解析并报错。先替换 `<app-id>` 等示意占位符，再执行选中的命令，不能整段无条件粘贴运行。

先用当前 CLI 的 help/schema 核对叶命令、参数和输出。下面 legacy/copilot 差异是适配指引，现场先发现实际 provider，未知版本不凭版本号套用磁盘字段。固定上限、状态和字段有差异时以现场 schema/有效样本为准，在本任务清单记录“CLI/客户端/provider → 目标命令或字段 → schema/样本来源 → 实际回读结果”，无需另造版本说明文件。

<a id="flows"></a>
## 应用、流程与源码

```powershell
xbot-cli info --json
xbot-cli app list --json
xbot-cli activity list --page 1 --page-size 20 --json
xbot-cli app open <app-id> --json
xbot-cli flow list --expect-app <app-id> --json
xbot-cli flow get <flow-id> --expect-app <app-id> --json
xbot-cli flow create <flow-name> --kind code --expect-app <app-id> --json
xbot-cli flow source read <flow-id> --offset 1 --limit 200 --expect-app <app-id> --json
xbot-cli flow code edit <flow-id> --old '@before.txt' --new '@after.txt' --expect-app <app-id> --dry-run --json
xbot-cli flow code edit <flow-id> --old '@before.txt' --new '@after.txt' --expect-app <app-id> --json
```

打开/切换前保护当前草稿，只读查看按现场 `app view` 使用，不能在 View 保存开发修改。记录创建返回的 flow_id。已有源码先完整读取受影响范围、备份原文，写前再回读；优先唯一精确替换，新文件或确需整份替换再用 `flow code write ... --file entry.py`。不把分页省略标记写回源码。

指令工程使用 `activity open/view/current/save/exit/publish/versions/detail/recycle`，共享 `flow` 和 `python package`；没有 `activity create`。`activity list` 需要开放平台凭据，open 不需要；分页按筛选后的指令计数，`--all` 从指定页开始扫描，有扫描上限，检查 complete/truncated，未扫完时 total/pages 可为 null。`activity current/save/exit` 会核对当前资源是指令。

发布仅按任务授权执行；`app publish <app-id>` / `activity publish <activity-id>` 都支持 `--log '更新说明'`、离线 `--dry-run`，实际发布需 `--yes`。核对返回的 confirmed/version_id 和版本历史；超时先查原发布结果，不重复发布。回收同样需明确任务授权及 `--yes`。

```powershell
xbot-cli activity open <activity-id> --json
xbot-cli activity current --expect-app <activity-id> --json
xbot-cli activity save --expect-app <activity-id> --json
xbot-cli activity exit --expect-app <activity-id> --json
xbot-cli activity publish <activity-id> --log '更新说明' --dry-run --json
xbot-cli activity versions <activity-id> --json
```

| provider | CodeFlow | VisualFlow |
| --- | --- | --- |
| legacy | `flow code read/write/edit` 或支持的 source 入口 | `flow visual list/edit/fill/enable/disable`，按真实 block_id 与最新 form 操作 |
| copilot | `flow source read/write/edit`，code 入口兼容 | 同样走 source；写入客户端支持的 `xbot_visual.*` Flow body |

copilot source 默认 200 行、上限 2000 行，另受 40 KiB 预算约束，检查 returned_lines/total_lines。offset 从 1 开始；`--block-nos 10:20,25` 指可视化指令编号，最多 100 个，不能和 offset/limit 同用，也不是 legacy block_id。

copilot VisualFlow 仅提交 body，Studio 提供 main、脚手架及已声明 In；普通 Python 业务放 CodeFlow。精确编辑保留 `_block` 等客户端注解，以编译后已持久化源码为下次基线。写入成功但 ready_to_run/诊断未完成时只补检查，不重复写。

legacy 编辑后回读块与 form；`fill_errors` 只修失败 block_id，不能整批重放已应用修改。具体插入/删除/填字段格式查叶命令 schema，不跨版本猜块结构。

<a id="parameters"></a>
## 流程 In/Out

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

<a id="runs"></a>
## 运行、输出与恢复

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

<a id="web"></a>
## Web 浏览器操作

仅 `web snapshot` 返回页面树。默认 AccTree 无障碍树概览，先列 iframe 目录，子文档与深层区域折叠；默认输出上限 10000 字符，名称/属性长文本标记截断。`--snapshot-view acctree/tree/compact/table/jsonl` 切换 AccTree、连接线树形、紧凑层级、表格、逐行 JSON；JSON Lines 只有可解析的 JSON 记录，含版本、节点、框架及分页/警告摘要。`raw` 查看后端原始文本。

按业务含义选目录中的 `--frame fN`，或用真实 `--root ref` 展开子树；两者可组合，但 root 必须属于该 frame。展开、`--snapshot ID` 和非零 offset 复用最近快照，保留原 ref；分页须保持同一版本、范围、筛选和样式，读取 next_offset，若 shown=0 则增大 `--max-chars` 或用 `--full`。`--role/--filter` 先搜索所选完整子树（包含 iframe），再限制输出；不能因概览没显示目标就判断不存在。

导航/刷新、所选 iframe 文档变化、版本替换或动作后缓存失效时重新调用不带范围/版本的 snapshot，禁止静默换快照续读；动态 DOM 变化也需重新观察。显式 `--full` 完整展开所选范围并取消默认文本/字符截断，仍可用 `--max-chars` 指定上限。`--json` 保留整份原始结构，`--output` 保存完整原始文本，均不受展示预算影响。概览减少返回内容，当前底层仍完整采集可读取的 iframe。

普通 XPath 维护按原调用确认单个或集合，生成后验证目标及业务结果，无须运行专用用途分析。

```powershell
xbot-cli web browser list --json
xbot-cli web open https://example.com --browser edge --json
xbot-cli web active --browser edge --json
xbot-cli web snapshot --browser edge --format text
xbot-cli web snapshot --browser edge --snapshot <snapshot-id> --snapshot-view tree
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

支持的动作可返回 `data.python`；`runtime_verified:false` 表示未在影刀执行验证。生成失败不代表已执行动作失败。动作不附带快照，观察时显式调用 `web snapshot`；`--no-python` 可省略等价代码，旧 `--no-snapshot` 仅兼容接收；兼容 `--name` 不会持久写入元素库。

只读求值示例：`web eval "return await activePage.title();" --json`。这是注入 activePage 的异步函数体，返回可序列化值；DOM 读取放 `activePage.evaluate(...)`，顶层没有 document。不用 eval 代替交互或提交工具。

XPath 来自当前 DOM 并验证身份、作用域和唯一性。`web xpath` 单 ref 最多 5 组备选，多 ref 得到共同规则，不能证明集合完整。单目标多匹配应缩小业务区域，不取 `[1]`。iframe 输出分段数组交给 `Selector.xpath.segments`，不能直接传 find_by_xpath；open ShadowRoot 使用 `/xbotShadowRoot` 影刀语法，需影刀实测。目标或祖先实际经过 closed ShadowRoot 时不生成等价 XPath/Python；`shadowRoot===null` 本身不能证明 closed。

`web screenshot --browser edge --output page.png` 通过影刀 browser.captureVisibleArea 截取当前标签页可视区域，会激活目标标签页；默认 PNG，`--image-format jpeg --quality 85` 可选 JPEG，--output 保存到新文件，省略时用 --json 获取图像 base64，不返回元素树。图片格式由 --image-format 决定，全局 --format 只控制命令结果展示。

长期网页指令使用当前 SDK 已核实的 XPath/Selector API；失效路径、历史身份、单元素/集合和复杂上下文修复，按 [Web 修复规程](../../xbot-activity-fix/references/web-repair.md)。

<a id="selector-library"></a>
### 元素库增删改查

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

<a id="windows"></a>
## Windows 命令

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

<a id="mcp"></a>
## MCP 兼容与能力发现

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

<a id="environment"></a>
## 依赖、安装与企业 API

应用依赖用 `python package list/install/uninstall`，先查具体 schema，用 expect-app 和实际应用引擎核对；固定版本用 `NAME==VERSION`。包安装到应用环境，不用系统 pip 代替。安装/卸载超时先回读，不自动重试；源和约束按当前能力填写。

```powershell
xbot-cli python package list --expect-app <app-id> --json
xbot-cli python package install 'openpyxl==3.1.5' --expect-app <app-id> --dry-run --json
xbot-cli python package install 'openpyxl==3.1.5' --expect-app <app-id> --json
xbot-cli python package uninstall openpyxl --expect-app <app-id> --json
```

`list` 表示包可用，不等于已声明为直接依赖；发行包名与 import 名可能不同。安装/卸载后回读应用依赖，安装源按当前 `--index-url` 契约填写。`--timeout` 只限制等待，不会停止客户端安装；View 模式拒绝修改，也不切换系统 pip 或另一协议重放。

缺 CLI 且任务要求安装时，分发包为 `@guanzhu.me/xbot-cli`，面向 Windows x64、Node.js 22+；已有安装不无理由重装或改 PATH。`install --skills` 写入当前目录的 `.agents/skills/`，`install --skills --global` 写入 `~/.agents/skills/`。安装三份 xbot-cli、xbot-activity-dev、xbot-activity-fix；重装覆盖这三个目录并清理旧版残留文件，定制内容先备份。旧 CLI 内置清单可能仍含旧名目录，核对版本与返回的 data.skills。

新安装器把旧版 xbot-app-dev、xbot-development-standards、xbot-cli-doc 整目录移到对应 `.agents/skill-backups/`，保留定制与附加文件。`--dry-run` 不迁移或写入。通过 npm 启动器运行 `update --check` 仅检查更新，`update` 升级 CLI；直接运行原生 exe 不支持自升级。升级后重新执行所需作用域的 install --skills，已安装 Skill 不实时跟随 GitHub。

企业 `oapi` 是用户明确选择的独立通道，不因客户端离线自动切换。先查 `oapi auth` 和目标叶命令 schema；密钥经受支持 stdin 输入，本地按 DPAPI 存储，不写报告。机器人、scheduleUuid/taskUuid/jobUuid 与本机任务标识分开；raw endpoint 先确认 schema/语义，不能把调度创建当作业务已运行。
