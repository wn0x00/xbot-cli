# Web 定位维护

目录：[诊断与兼容](#diagnosis) · [用途分析](#usage) · [单元素 helper](#single) · [集合 helper](#collection) · [验收](#acceptance) · [记录模板](#templates)。进入前先按 [维护流程](../skills/xbot-activity-fix/SKILL.md#元素故障分流) 核实失败接收对象属于 Web；连接、快照/ref 和 CLI 语法见 [操作参考](../skills/xbot-cli/references/operations.md#web)。

## 普通 XPath 维护

由 Agent 读取原调用，确认原本使用 find_by_xpath 还是 find_all_by_xpath，以及后续动作或遍历；不额外生成用途分类文件。先核对登录、权限、页面/记录和就绪条件，再显式调用 web snapshot，用当前真实 ref 执行 web xpath。一个 ref 生成单元素路径，多个样本 ref 生成集合路径；集合样本不证明全量覆盖。

Agent 先用 `web snapshot` 读取默认 AccTree 概览和 iframe 目录，默认输出预算 10000 字符；按业务选择 `--frame fN` / `--root ref` 展开。`--snapshot-view acctree/tree/compact/table/jsonl` 切换 AccTree、连接线树形、紧凑层级、表格、JSON Lines，`raw` 查看后端原始文本；分页保留 `--snapshot ID`、范围、筛选和样式，按 next_offset 续读。折叠/截断不代表目标不存在，确有需要才 `--full`；`--max-chars` 可调输出预算。其他网页操作不返回快照；动作或文档/DOM 变化后重新采集，JSON 保留完整数据供程序处理。

候选须在相同页面上下文只读验证：单个目标唯一且业务身份正确，集合按原消费核对成员/字段/过滤/分页和子定位。备份原文后最小修改、回读/静态检查，再从原入口验证业务效果。无匹配、多匹配或身份不明时继续调查；动作结果未知先对账，不换定位重放。完整 Agent 步骤见 [Web 维护流程](../skills/xbot-activity-fix/references/web-repair.md)。

以下接口保留给已接入专用维护能力的工程，**普通 XPath 维护不需要 ROBULA+、data-contract-v1、用途回执或整套资产文件**。

## 专用维护接口的适用路径

| 当前条件 | 维护步骤与工具 |
| --- | --- |
| 登录/权限/未就绪、参数或普通业务错误 | 核对原调用与前置条件，按根因修复；不为使用定位 helper 先准备整套资产 |
| 普通站点的 XPath 失效 | 读原调用和历史目标证据，观察真实 DOM，验证候选与旧新兼容后最小修复；缺历史身份时先补证据。data-contract-v1 不能直接套用 |
| 有可信历史资产且页面满足 data-contract-v1 | 做用途分析和单元素只读提议；确认后最小写入，再做原入口与业务验收 |
| 集合且能取得独立完整键清单与逐键字段 | 用集合合同验证；只支持普通 DOM，不能交给单元素引擎 |
| 动作已发出或结果未知 | 先查原执行与业务对账，不换定位重试 |

只执行实际选择路径所需步骤；helper 不支持不等于整个故障无法维护，可继续已授权的源码分析和常规诊断。候选修复仍须下面的身份、兼容与动作规则，不以手工猜 XPath 绕过证据缺口。

**运行前只检查所选路径：** 普通故障无需准备下表全部材料。使用 CLI 内置维护命令；相对输入/输出路径以调用目录为准，证据输出使用工程外新路径。

| 路径 | 必要环境与输入 | 入口和产物 | 缺条件时的下一步 |
| --- | --- | --- | --- |
| 普通常规诊断 | 真实失败调用、原身份与当前对象证据；现场 CLI/SDK 契约 | 原调用/日志和按需 DOM 观察 → 根因或待核实项 | 补调用链、前置和目标证据；不先装 helper 依赖 |
| 用途分析 | Node、Python 3.8+ AST、实际原生 CLI、原流程及历史资产 | maintain web usage capture/validate → input、analysis、receipt | 动态/封装或 VisualFlow 未适配时保留人工分析结论；不能伪造自动放行 |
| 受控单元素提议 | Node 有 `stripTypeScriptTypes`、指定哈希的本地 ROBULA+ 源码、在线 Web 通道、data-contract-v1 及可信历史身份；propose/revalidate 需有效 usage receipt | maintain web → 采集/提议/即时复核 JSON，均不动作或修改应用，证据写入 --out 新文件 | 缺源码/能力/页面适配时标该 helper 受阻；继续可靠常规诊断，不伪造属性或更换上游 |
| 普通 DOM 集合 | 应用 xbot SDK、原 browser 对象、独立完整键清单与逐键字段合同 | maintain export collection-module 导出的函数 → 只读证据；传 Flow Out 用 public_result | 无独立覆盖来源先补清单；frame/Shadow 集合需另适配，不改成 single |

`node -p "typeof require('node:module').stripTypeScriptTypes"` 可离线检查所需 Node 能力；`function` 仅证明该 API 存在。`--help` 不验证第三方源码、浏览器在线或目标适配。helper 返回提议后，仍须完成实际写入、原入口运行、业务验收与临时恢复。

<a id="diagnosis"></a>
## 先判断原因，再修定位

取得错误、run_id、原入口/调用点及前置；先判断动作是否已发出，unknown 只对账。登录/权限/验证码、未就绪、业务数据变化、语法/连接错误不按定位失效处理。快照为空或旧 XPath 零匹配不证明目标已删除。

修复须有可信历史业务身份：原输入、旧资产/Selector、历史快照或日志，明确页面/记录、区域/frame/host、元素含义、动作和后置条件。不能用当前候选反造基线。ROBULA+ 为已确认节点生成路径，不恢复失效 XPath 的业务意图。

| 旧新观测 | 决策 |
| --- | --- |
| 仅旧或仅新有效 | 确认业务身份后使用，保留另一版本的有效历史和适用条件 |
| 两者命中同一实际 DOM 节点 | 按节点身份去重，操作一次，不靠 Python 包装对象 is 或相同文字判断 |
| 隐藏模板/非活动区域副本 | 排除副本；不能绕过目标禁用或业务等待状态 |
| 两个不同可见目标 | 用业务键、区域、弹窗或真实版本条件继续消歧；仍不唯一停止 |
| 均无匹配 | 统一等待预算内观察，到期明确失败，不取相似元素 |

查找、等待和兼容共用有界预算。禁止 XPath union 后取首项、无依据 `[1]`、捕获动作异常后换定位重放。旧定位错误命中时保留历史但停用执行；共享资产新增版本，只替换已确认引用。父子定位仅按真实数据流联动，不按 `./` 前缀全局替换。

目标唯一还需查可见/启用、祖先 hidden/display/visibility/opacity/disabled/aria-disabled/inert/pointer-events 和实际点击点遮挡；iframe 逐层映射和检查父文档，未适配 transform/zoom 拒绝自动采用。离屏按授权滚动后重新快照复核，不用旧坐标。

<a id="usage"></a>
## 先分析定位用途

当前 Agent 读完整调用链并分类，脚本采集/校验，不需新增模型服务。分类对象是**使用位置**，同一字符串可被不同调用点以不同方式消费。

| classification | 处理 |
| --- | --- |
| single | 查询契约为单元素，包含循环中逐行找一个按钮；证据通过后进单元素引擎 |
| collection | 遍历/计数/提取集合，进集合契约 |
| collection_then_single | 先查集合再选一个，仍需修复集合；位置选择另审，参考解析器拒绝 |
| mixed / unknown | 拆分真实失败调用点或补证据，不改共享定位 |

历史匹配数为一、变量名或当前零匹配不能决定用途。Agent 根据 [定位用途分析模板](#usage-template) 填分类、consumer、相关调用点、逐行原文、理由和真实缺口，不改 observations 迎合结论。用 maintain export usage-analysis 导出新 JSON 文件，按真实证据填写；Markdown 不能当 CLI 输入。

在任意目录使用 CLI，输出均用新路径：

```powershell
xbot-cli maintain web usage capture --flow <flow-id> --locator '<原XPath>' --asset <历史资产.json> --expect-app <app-id> --out <usage-input.json>
# 用 maintain export usage-analysis --out analysis.json 取得模板，读取完整 source/observations 后填写。
xbot-cli maintain web usage validate --input <usage-input.json> --analysis <analysis.json> --out <usage-receipt.json>
```

资产须包含失败原表达式的真实已验证关联，无 asset 可分析但不能放行修复。调用点 ID 为 `py:行:列`（行 1 起、列 0 起），只有已对应真实失败调用才用 --callsite 缩小范围，不能排除集合调用取巧。propose/revalidate 必须带 --usage-analysis 并回读原流程；source_sha256、资产或分析变化使旧 receipt 作废。

CodeFlow 适配器需 Python 3.8+ AST，可 --python 指定，只支持直接 find_by_xpath/find_all_by_xpath、字符串及保守单次常量赋值；不执行源码。动态/别名/跨函数封装保留未验证，AST 不证明接收对象平台或全部消费逻辑。VisualFlow 可采集但缺已核验块适配，自动交接 REVIEW_REQUIRED_USAGE_UNVERIFIED，不能猜字段。

USAGE_CONTEXT_CAPTURED 仅有材料，USAGE_ANALYZED 仅证据一致；只有 single_repair_allowed=true 可进入原单元素引擎。COLLECTION_REPAIR_NOT_SUPPORTED 指该引擎不承接集合，不是业务失败或集合已经修复。冲突/材料变化/缺口保留报告重新分析，不能清空 uncertainties 强行通过。

<a id="single"></a>
## 单元素提议与即时复核

原身份契约参考 [元素身份契约模板](#identity-template)：页面 origin/path、业务 query/hash 与记录 ID、目标业务键/tag/role/动作、行/区域/工作流/活动弹窗、每层 frame 的路径/业务键、host 层级、就绪/权限状态、历史候选、资产版本及共享引用、动作影响/幂等/对账。origin/depth 或标签名不足以识别上下文。

`maintain web` 只读调用 status、flow get、web snapshot/eval，不点击、改流程或建库；已集成到 xbot-cli maintain web，内部固定调用当前 CLI，输出不覆盖。受控适配 data-contract-v1 依赖页面 data-app/page-id/record-id/page-state、元素 data-business-key、区域 data-region/record-id/workflow-key/dialog-id、frame-key/host-key，默认 query 的 record 和完整 hash 参与身份。**不适配任意站点，不注入这些属性伪造合同**；实际站点需要可信等价适配。

```powershell
xbot-cli maintain web --help
xbot-cli maintain web capture --profile data-contract-v1 --ref <当前ref> --robula-source <index.ts> --out <新资产.json>
xbot-cli maintain web diagnose --asset <资产.json> --robula-source <index.ts> --out <诊断.json>
xbot-cli maintain web propose --asset <资产.json> --usage-analysis <usage-receipt.json> --robula-source <index.ts> --out <提议.json>
xbot-cli maintain web revalidate --asset <资产.json> --usage-analysis <usage-receipt.json> --plan <提议.json> --robula-source <index.ts> --out <复核.json>
```

capture 适用于正常时建立真实基线；已失效且无历史身份时返回 REVIEW_REQUIRED_NO_IDENTITY_BASELINE，不能拿新 capture 冒充历史。人工方案和登记分别参考 [定位修复方案模板](#repair-template)、[定位兼容登记模板](#compatibility-template)；`revalidate --plan` 仍使用 `propose` 实际生成的提议 JSON。

加权算法和 ROBULA+ 独立产生候选/错误，逐段验证唯一命中同一真实节点，不用结构序号或泛化路径自动采用。第三方源码不随包附带，须显式提供本地 `cyluxx/robula-plus` 修订 `5f33589dadba0f71075294611aa79801da123e40` 的 src/index.ts，SHA-256：

```text
a674d99763c8045456add711d549f53bfe6103f025b338b30e1cec398b2b29d4
```

运行时须支持 Node stripTypeScriptTypes；缺依赖/哈希不符明确失败，不自动联网、更换上游或降级成手写 XPath。ROBULA_SCOPE_LIMIT 当前预检上限 20,000 元素及其他预算；不自动调大/裁剪页面。另一算法成功仍可作为经验证候选，但不能报告两算法均成功。结果压缩/解析失败不修补 JSON 冒充成功，单调用超时不是全链路硬 deadline。

iframe 使用逐文档 segments，open ShadowRoot 使用 `/xbotShadowRoot` 影刀协议，不能拼成普通 XPath。修复 helper 比 CLI 生成能力更窄：不支持 closed ShadowRoot 或 ShadowRoot 内 iframe；复杂路径生成、ref 点击、Selector 和影刀运行分别验收。

| helper 结果 | 含义 |
| --- | --- |
| CAPTURED / DIAGNOSED | 采集/诊断，未执行或写入 |
| REPAIR_VALIDATED | 当前候选提议通过，persisted=false |
| ACTION_REVALIDATED | 当前文档即时预检通过，不跨导航、不证明授权/业务成功 |
| WAIT_PAGE_LOADING | 在剩余预算内重新观察 |
| REVIEW_REQUIRED_* / BLOCKED_* | 缺基线、身份弱、歧义、不支持、状态/路径变化等，保持零动作 |

写入前再次核对工程、原文、source 摘要、调用点和资产版本；执行前重查文档代次、业务记录与可操作性。reload、ref/候选/资产变化使提议作废。在授权范围最小写入，回读/静态，再按原入口验证；配置回滚不撤销业务提交。

<a id="collection"></a>
## 集合、父子定位与业务完整性

集合用于 collection/collection_then_single，不把集合缩成唯一节点交单元素引擎。先按 [集合完整性分析模板](#collection-template) 从源码反推区域、成员键、字段、过滤/排序/遍历、空集含义及 dependent_locators，区分直接事实、推断和缺口；成员分支名称或历史数量不是全量清单。

`maintain export collection-module` 导出的应用模块 是普通 DOM 只读参考模块，由 maintain export collection-module 导出供应用调用，不是自动补丁器。Agent 在读取真实证据后构造字典并在目标应用用已核实的 browser 对象调用：

| 字段 | 必要内容 |
| --- | --- |
| schema_version / classification | 1，collection 或 collection_then_single，真实缺口解决后才 uncertainties=[] |
| page / region | origin/path/完整 query/fragment、就绪与页面身份；唯一可见区域的定位及业务断言 |
| variants | 旧/新父相对 XPath 和版本；不能因新版存在丢掉有效旧版 |
| coverage | kind=exact_keys，keys 来自本次输入、可靠业务接口或独立清单，不能复制待修 DOM 自证 |
| member | 键属性、身份/启用约束、字段读取及旧新子路径；相对查询不越出成员 |
| selection / allow_empty | all 按明确键顺序，或 business_key；空集须业务允许且独立来源证明确实为空 |
| merge_policy | same_region_union 仅在同一实际区域、已证实允许两版成员混合时使用 |

locator 为 `{kind:"xpath",value:"...",version:"old"}`；原子审计当前只支持普通 XPath，拒绝越界轴/union 和 Selector 集合，iframe/Shadow 集合尚未支持。不能改标志绕过 ATOMIC_SELECTOR_PROFILE_UNSUPPORTED。

业务采用必须 `validation_profile:"business"`，省略时的结构通过不能采用补丁；另需：

- coverage.source 为独立清单出处；member.expected_by_key 覆盖每键**全部读取字段**，member.identity_fields 明确租户、账期、名称等身份；来源不抄当前候选 DOM，脚本不能认证来源真实性。
- page/region 的业务身份断言与登录/权限/就绪证据可靠。名称/允许值集合不替代逐键基线，同名不同租户、字段互换和可见镜像须拒绝。
- 原流程确需点击时，member.action_field 指真实动作字段，member.action 给 kind=click、已核实 tag/role、attributes、prior_outcome=not_attempted 或 confirmed_not_applied；已执行/未知不进预检。纯读取不虚构 action 字段。
- 写动作须核验显示键与后端记录/动作绑定，如真实 href/表单主键；隐藏事件无法核验、虚拟行复用或同内容节点替换而无可靠代次时停在只读提议，不能把结构通过提升为业务授权。

**只读集合最小合同示例：** 导出模板说明实际解析器字段，业务键/属性/XPath 都是虚构样本，不是对真实站点的已验证定位。使用前用独立来源填入完整 keys 与 expected_by_key，保留真实缺口，不能照抄 uncertainties=[]。

使用 `xbot-cli maintain export collection-contract --out <工程外新文件.json>` 获取当前版本的完整格式，依据真实材料填写。

此例无动作字段，仅用于读取。单个版本可以作为最小起点，兼容修复须加入真实验证的旧/新 variants；same_region_union 不能合并不同区域。复用 helper 函数时传入已确认业务页面对象；脚本内演示 main 会新建 edge 页面，不能不经适配拿它代替原流程的登录态和对象来源。

主要 API：

| API | 作用 |
| --- | --- |
| attribute_locator(...) | 为已确认属性生成正确引号的 XPath，不发现目标 |
| resolve_collection(browser, contract, budget_seconds=12) | 解析全部版本/字段和精确覆盖，返回内部句柄与证据 |
| public_result(...) | 移除不能跨 Flow 传递的句柄，供 result_json 等 Out 使用 |
| revalidate_collection(...) | 重新解析并使用新句柄，变化使旧结果作废 |
| screen_collection_candidates(browser, baseline, candidates, budget_seconds=30) | 候选 `{name,region_locator}` 只能改定位；两处不同区域均满足合同则 CANDIDATES_AMBIGUOUS，不按分数/位置选 |
| validate_business_action(...) | 当前仅点击预检，调用前准备视口；不滚动、不点击，BUSINESS_ACTION_READY 不证明执行 |

只有同一实际 DOM 节点去重；两个可见成员同键、字段旧新指向不同节点、缺字段/漏成员/误入或嵌套成员不明均拒绝，不跳过伪造完整。先验证父集合，再逐成员检查旧子路径，有效保留，失效新增版本并测试父子组合。SDK/XPath 异常直接暴露，不当作旧版不存在转用新版。

解析器在 DOM 任务内读语义、核对句柄并复读，降低撕裂；同内容替换仍可能无法辨认，重查与点击之间也没有事务。底层 SDK 阻塞不受步骤间预算硬中断。分页/虚拟列表须独立完整性协议；未知键、动态封装或无可靠绑定时不降级为结构匹配采用。

候选通过不自动写源码。协调 Agent 写前核对 source/usage receipt、资产版本与共享引用；仅改真实失败调用及关联字段，旧新兼容，不全局替换常量。子流程测试失败先处理；不自动发布。

<a id="acceptance"></a>
## 按影响验收与交付

按风险选用例，记录每例预期/实际、页面条件、匹配数、身份、选中版本、动作次数和独立业务回执：

- 旧版、新版、同节点共存、隐藏副本、不同可见目标、均无匹配；歧义/拒绝动作数为 0，唯一成功操作为 1。
- 身份错误（记录/query/hash/frame/host）、登录权限/未就绪、祖先禁用/遮挡、过期 ref、提议后 reload/版本漂移、缺基线及损坏 XPath。
- 集合追加混合成员、父子独立变化、字段缺失/多匹配/互换、漏页、同键错租户/账期、镜像区域、嵌套项、同内容节点替换及后端绑定缺口。记录 DOM/候选/目标规模，负载通过不代表业务正确。
- 动作后观测失败、超时或结果未知：只查原运行/对账，不能换 XPath 重新动作。“当前未见”不证明从未发生。

使用 [修复验收用例模板](#acceptance-template) 按需建用例；真实环境与故障注入分开记录，不向生产页面复制旧按钮造兼容场景。分别给探索、写入、静态、原入口运行和业务结论，状态为 passed/failed/not_run/blocked/unknown。无法取得旧页面明确未验证。

可修复需有根因、身份、兼容及依赖验证；不可修复/不确定交付已尝试方法、拒绝原因和下一步，不改生产业务或旧资产。DOM 证据不能证明所有后端语义；helper 不是监听器、事务锁或恢复执行器。

<a id="templates"></a>
## 按需使用的记录模板

<!-- 用途：集中保存定位维护的六种记录格式，避免单独分散文件；只阅读当前步骤引用的模板。 -->
模板用于整理真实证据，不是自动执行配置或授权。需要 CLI JSON 输入时，通过 maintain export 导出对应格式并填写；不要把整个 Markdown 当输入。

<a id="usage-template"></a>
<!-- 用途：记录原流程中定位的真实消费方式，判断单元素、集合或混合用途；供 Agent 分析后填写。 -->

### 定位用途分析模板

在读取原调用链和 `maintain web usage capture` 产物后使用，记录分类、调用点、源码证据、判断理由和缺口。

需要脚本校验时，用 maintain export usage-analysis 导出到工程外新建的 `analysis.json`，依据真实材料填写，再传给 `maintain web usage validate --analysis`。Markdown 文件本身不能作为脚本输入；未填写的模板不是已完成分析，也不能放行修复。

使用 `xbot-cli maintain export usage-analysis --out <工程外新文件.json>` 获取当前版本的完整格式，依据真实材料填写。

<a id="identity-template"></a>
<!-- 用途：整理目标元素的业务身份、页面上下文和动作边界，作为定位修复的证据检查模板。 -->

### 元素身份契约模板

修复单元素定位前使用，按原调用与可信历史证据填写页面、记录、目标、frame/Shadow 层级、历史定位和动作后置条件。`null` 表示未采集，不能作为通配符。

导出的 JSON 只描述需采集的业务证据，不是 `--asset` 的运行时输入。helper 使用的真实资产应由 `capture` 生成；不能用当前候选反造历史身份。

使用 `xbot-cli maintain export element-identity --out <工程外新文件.json>` 获取当前版本的完整格式，依据真实材料填写。

<a id="repair-template"></a>
<!-- 用途：记录定位修复的候选方案、精确修改范围和实际验收结果，供 Agent 核对实施依据。 -->

### 定位修复方案模板

已有根因和候选定位后使用，填写故障、身份依据、旧新定位、受影响引用、预期原文、拟改内容及实际验证结果。保留未执行、未持久化和结果未知的真实状态。

导出的 JSON 是维护记录模板，不是自动执行配置，也不能直接传给 `revalidate --plan`；该参数使用 `propose` 实际生成的提议文件。模板中的授权字段不能代替用户授权。

使用 `xbot-cli maintain export repair-plan --out <工程外新文件.json>` 获取当前版本的完整格式，依据真实材料填写。

<a id="compatibility-template"></a>
<!-- 用途：登记定位的业务含义、适用范围及旧新版本兼容关系，供 Agent 维护共享定位时参考。 -->

### 定位兼容登记模板

维护多个定位或兼容旧新页面时使用，记录每个目标的用途、页面与区域、定位版本、实际匹配数，以及共存时是否为同一节点。

下面以搜索页面为例，复制后按真实业务替换。XPath 须来自实时页面，`verified=false` 的候选不能执行；该登记模板没有自动执行器，也不是影刀元素库的导入文件。

使用 `xbot-cli maintain export locator-registry --out <工程外新文件.json>` 获取当前版本的完整格式，依据真实材料填写。

<a id="collection-template"></a>
<!-- 用途：分析集合及父子定位的业务契约，记录成员身份、完整性依据、旧新兼容和验收缺口。 -->

### 集合完整性分析模板

原调用涉及遍历、计数、集合提取或先集合后单元素时使用。依据原源码填写成员键、字段、过滤/排序、空集语义、依赖定位和独立完整性基线，并区分事实、推断与缺口。

导出的 JSON 用于整理分析和验证要求，不会自动采集、修复或授权动作；历史数量和当前候选不能代替独立的全量成员依据。按实际接口要求另行准备运行数据。

使用 `xbot-cli maintain export collection-analysis --out <工程外新文件.json>` 获取当前版本的完整格式，依据真实材料填写。

<a id="acceptance-template"></a>
<!-- 用途：编写指令修复后的验收用例，明确输入、检查步骤、业务预期和需保留的证据。 -->

### 修复验收用例模板

按修复影响选择正常、边界、拒绝和兼容场景。下面是正常路径示例，复制后替换输入、步骤和预期；真实环境验证与故障注入分别记录。

此模板不会自动运行测试。动作回执成功之后仍须独立核验业务结果，实际结论按通过、失败、未执行、受阻或未知填写，不能将示例预期当作已通过证据。

使用 `xbot-cli maintain export repair-acceptance --out <工程外新文件.json>` 获取当前版本的完整格式，依据真实材料填写。
