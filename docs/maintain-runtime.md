# 内置维护能力

维护实现由当前 xbot-cli 可执行文件内置，通过 `maintain` 调用；无需安装 Skills，不从 GitHub 实时读取实现。Skills 只保存规范和操作流程，根目录 `openai.yaml` 保存元数据。Node/Python worker 在单次临时目录展开，执行后清理，不安装到 Skills。

先用 `xbot-cli help maintain`、`xbot-cli schema maintain` 发现命令。`--dry-run` 离线读取并校验输入和输出路径，不启动 worker、不连接客户端、不创建文件。所有 `--out` 必须使用已存在目录中的新文件，相对路径以调用目录为准；报告放在应用目录外。

## 命令

普通网页定位与维护直接用 `web snapshot`、`web xpath` 和原调用验证。`maintain web` 是保留的专用接口，按需使用，不作为维护或发布的必经步骤；Agent 流程见 [Web 维护](../skills/xbot-activity-fix/references/web-repair.md)。

当前应用元素库优先用顶层 `selector create/update/delete/search`：自动识别当前工程，--group 接受已有分组名称或 ID，新增省略时按网页标题自动创建或复用 Web 分组，更新省略时保留原组。实时采集和入库可在一条命令内完成，无需填写工程或回执路径。maintain selector import 保留给显式路径及离线导入，详见 [CLI 元素库命令](cli-reference.md#当前应用元素库selector)。

| 命令 | 输入和结果 |
| --- | --- |
| maintain selector import | --file、--app-dir、--app-id、--group（新增）或 --id（更新）、--out；合并 web selector 的常规/XPath 定位与红框截图。已打开同一工程时自动保存、reload、定位回读并再次保存；关闭时离线导入。保留身份及无关 XML，回执区分 applied/reloaded/readback_verified/persisted_verified |
| maintain metadata snapshot | --app-dir、--app-id、--out；只读创建原始基线，不含可恢复原文 |
| maintain metadata check | --app-dir、--policy、可选 --baseline/--stable-snapshot、--phase、--out；检查注册、契约、精确许可和保存重开漂移 |
| maintain web usage capture | --flow、--locator、可选 --asset/--callsite、--out；读取打开且空闲的工程和原流程，用 AST 采集用途证据 |
| maintain web usage validate | --input、--analysis、--out；离线核对原文、调用点和资产绑定 |
| maintain web capture | --profile data-contract-v1、--ref、--robula-source、--out；采集当前正常目标的真实基线 |
| maintain web diagnose | --asset、--robula-source、--out；只读诊断 |
| maintain web propose | --asset、--usage-analysis、--robula-source、--out；只读生成单元素兼容提议 |
| maintain web revalidate | 同 propose，另需 --plan；重读流程并即时复核，不点击或采用补丁 |
| maintain windows normalize/capture/redact | --input 或 --snapshot 及实际身份/脱敏选项；规范化旧快照、采集身份或脱敏，输出原始文档可供下一命令读取 |
| maintain windows query/repair | --snapshot、--asset、--out；处理 sky.window2 规范化快照，离线解析或追加唯一原身份的新变体 |
| maintain windows uia | --request、--out；有界 UIA 单控件查询、修复资产及原有微信专用适配 |
| maintain resources | 列出当前版本可导出资源和类型 |
| maintain export | `<resource> --out <新文件>`；导出模板/应用模块，不接入、不运行业务 |

Web 在线命令可带全局 `--expect-app`，内部固定调用当前 CLI，继承调用者的浏览器标签页与文档绑定，在采集及原流程读取时核对工程；它不确认业务账号或页面身份。元数据命令用 `--app-id` 指定磁盘工程，无需 Studio。元素库导入按实际编辑器状态选择离线或 reload 流程，写入和 reload 前核对工程、运行状态、未保存编辑及文件漂移；若写入后中止，先核对阶段回执，不重复新增。

```powershell
xbot-cli maintain metadata snapshot --app-dir '<应用目录>' --app-id '<实际应用ID>' --out '<工程外baseline.json>' --json
xbot-cli maintain export metadata-policy --out '<工程外policy.json>' --json
# 按真实全量流程、明确授权和精确字段填写策略后：
xbot-cli maintain metadata check --app-dir '<应用目录>' --policy '<policy.json>' --baseline '<baseline.json>' --out '<check.json>' --json
xbot-cli maintain resources --json
xbot-cli maintain export usage-analysis --out '<analysis.json>' --json
```

完整 VisualFlow 对照见 [xbot-visual-to-xbot.md](xbot-visual-to-xbot.md)。

## 解释器与能力边界

`--python <解释器>` 指定 Python，默认 XBOT_UIA_PYTHON 或 python；`--node <解释器>` 默认 XBOT_NODE 或 node。元数据检查使用 Python 3.9+ 标准库，用途 AST 需要 Python 3.8+。Web 工具使用 Node；单元素引擎还需支持 `node:module.stripTypeScriptTypes`，显式提供固定来源的 ROBULA+ src/index.ts，不自动下载或切换上游。

ROBULA+ 固定修订为 `cyluxx/robula-plus` 的 `5f33589dadba0f71075294611aa79801da123e40`，SHA-256 为 `a674d99763c8045456add711d549f53bfe6103f025b338b30e1cec398b2b29d4`。Web 修复只适配 data-contract-v1 强身份属性，不适配任意网页；详细合同、API 和示例见 [locator-maintenance.md](locator-maintenance.md)。

实时 UIA 需 Windows，以及实际执行解释器中的 `uiautomation==2.0.29`，不自动安装。原生 CLI snapshot、sky.window2 规范化快照和 uiautomation 资产各有协议，不可互换。request 中交互、激活窗口或修复资产需要任务授权与 `--yes`；普通 query、inspect_chat、reconcile 默认只读。发送仍保留原有精确身份、草稿检查、稳定台账和 issued/receipt 防重协议，请求字段不能代替用户授权。详细格式见 [uia-maintenance.md](uia-maintenance.md)。

`--timeout`（默认 180 秒）限制整个 worker，超时请求终止进程树，返回 TIMEOUT、outcome=unknown，不自动重试。已发出的业务动作仍可能生效，先按原 run/operation/ledger 对账。

## 结果与证据

CLI 使用统一 envelope。成功为 ok=true；未通过、待复核和 worker 失败均为非零退出，retryable=false。data.worker_exit_code 保留引擎原始退出码，data.result 保留引擎结果，data.report（有独立报告时）保留完整文档。

元数据 `--out` 保存原始快照，可直接传 --baseline；不要把 stdout envelope 当基线。检查报告始终 acceptance_complete=false；no_findings_in_checked_rules 仅表示已执行规则无发现，不证明客户端或业务验收。issues_found 返回 METADATA_ISSUES_FOUND；needs_review 或定位引擎待复核返回 MAINTENANCE_REVIEW_REQUIRED，CLI 退出码 2。报告文件已产生不代表通过。

Web 输出保留绑定哈希、历史身份和原文证据；WAIT/REVIEW_REQUIRED/BLOCKED 不会成为成功。propose 输出文件直接传 revalidate --plan，用途校验输出直接传 --usage-analysis；不能将 envelope 当资产文件。

## 导出资源

| 资源 | 用途 |
| --- | --- |
| metadata-policy | 全量元数据策略示例；精确许可不是用户授权，不能放行已有编码变更 |
| activity-example / activity-parameters | 最小 normalize_text CodeFlow 与配套 In/Out 批次；需适配真实业务并完成中文面板验收 |
| usage-analysis / element-identity | Agent 用途分析与原业务身份记录 |
| repair-plan / locator-registry / repair-acceptance | 人工方案、兼容登记和验收记录；repair-plan 不是自动 propose 产物，不能直接传 revalidate --plan |
| collection-analysis / collection-contract | 集合消费分析和解析器合同示例，必须填独立覆盖来源及逐键字段 |
| uia-request | 虚构的最小只读请求示例，须替换为可信原身份 |
| collection-module | 普通 DOM 集合验证实现，依赖应用 xbot SDK 和真实 browser 对象 |
| uia-module | 应用内 UIA 实现，公开 execute(request)，依赖应用环境的 uiautomation |

集合模块公开 attribute_locator、resolve_collection、revalidate_collection、validate_business_action、public_result、screen_collection_candidates；内部结果含句柄，跨 Flow Out 用 public_result 去除。它不能在宿主 Python 上凭 JSON 代替真实 browser，也不支持 frame/Shadow 集合。导出不会创建页面；示例 main 会新建 Edge 页面，维护已有调用应按真实对象来源接入公开函数。详细参数见 [locator-maintenance.md](locator-maintenance.md)。

完整 VisualFlow 对照见 [xbot-visual-to-xbot.md](xbot-visual-to-xbot.md)，不随 Skills 展开。按原 name/function 检索受影响条目，核对参数、返回、对象来源及异常差异；映射不证明当前 SDK 或目标环境已验收。
