---
name: xbot-activity-fix
description: 诊断和维护已有影刀指令、指令集及调用流程，处理故障、文案及经授权的名称/开关/分组调整。新增指令或扩展能力使用 xbot-activity-dev；命令用法查 xbot-cli。
---

# 影刀指令维护

按“直接进入目标 → 读取故障 → 最小修复 → 验证保存 → 退出”执行。下列命令已绑定操作步骤；按条件选路径，不把全部示例顺序执行。补充参数只查 [CLI 对应章节](../xbot-cli/references/operations.md)，不预先加载全部 Skill 和参考文档。

## 快速进入目标

接到维护任务后，第一条客户端命令从下表选一条；示意 ID 替换为真实值。

| 已知条件 | 第一条命令 | 成功后直接继续 |
| --- | --- | --- |
| 指令集 UUID 已知 | `xbot-cli activity open <activity-id> --json` | 从返回的 app/flows 定位模块，不再 current、info、list 重复确认同一信息 |
| 普通应用 UUID 已知 | `xbot-cli app open <app-id> --json` | 同上；后续保存/退出使用 app |
| 用户明确维护当前已打开工程，未给 UUID | `xbot-cli app current --json` | 记录实际 app_id、robot_type 和 flows，已是目标且为编辑模式就不再 open |

只有名称时，普通应用先 `app list --search '名称' --page 1 --page-size 20 --json`，按准确 ID 打开；指令集已有开放平台凭据才用 `activity list --search '名称' --json`，未配置则从当前工程或用户提供的 UUID 确认，不为打开编辑器先申请 OAPI 凭据。多个候选必须消歧。

**打开前不固定执行 Get-Command、version、全局 help、全量 schema、info 通道诊断、全库列表或磁盘扫描。** 已知 ID 直接 open，客户端兼容由 CLI 处理；仅用法未知、CLI 不可用、参数不支持或命令失败时，查一次对应叶命令 help/schema 或运行 info 诊断。已有本次有效结果就复用；账号/实例有明确约束但未核实，或现场变化时，补必要的身份核对。open 返回 `already_open` 且为同一编辑工程就继续；目标冲突先查 current，不默认 `--force --yes` 关闭其他工程。超时先核对实际打开状态，不盲目重发 open。

<a id="workflow"></a>
## 维护流程

以下使用 `<id>` 表示已确认的工程 UUID，`<flow-id>` 使用实际流程 ID。同一 Studio 命令逐条完成，不并发排队；只记录必要结果，不另建报告/任务模板，也不涉及平台任务下发回传。

| 步骤 | 固定命令与判断 |
| --- | --- |
| 1. 定位流程 | 优先用用户提供或 open/current 返回的 flows；缺少目标列表时才 `xbot-cli flow list --expect-app <id> --json`。核对错误位置、原运行 ID、故障版与当前编辑版，不能用后端目录推断版本 |
| 2. 读取故障 | `xbot-cli flow source read <flow-id> --offset 1 --limit 200 --expect-app <id> --json`；已知故障行号就将 offset 改为附近起始行，只读受影响入口及调用链。截断则续读所需范围，不把省略内容写回。旧版 VisualFlow 按下方分流读取块 |
| 3. 最小修复 | 工程外备份受影响源码、参数或块/form 原文；写前回读合并漂移。优先 `xbot-cli flow source edit <flow-id> --old '@before.txt' --new '@after.txt' --expect-app <id> --json` 唯一替换；确需全文写入才 `flow source write <flow-id> --file patched.py --expect-app <id> --json`，且先取得完整原文 |
| 4. 检查改动 | 回读受影响范围，检查实际 diff 和写入返回的 static_errors；已有本轮有效静态结果就复用，缺结果或后续有改动才 `xbot-cli flow check <flow-id> --expect-app <id> --json`。静态通过不等于业务恢复 |
| 5. 按需运行 | 需真实验收且动作已获授权时 `xbot-cli flow verify <flow-id> --expect-app <id> --timeout 600 --json`，核对原入口、真实输入消费、Out、独立业务结果及旧调用；纯文案/分组任务不运行业务 |
| 6. 保存 | 恢复本任务临时值/辅助接线并回读；修改批次完成后 `xbot-cli activity save --expect-app <id> --json`，普通应用用 app。selector/params 已封装的保存、reload 不逐元素额外重复；元数据及新增参数按专项流程重开验收 |
| 7. 最终退出 | 无论修复成功或失败，执行下方[关闭流程](#final-exit)，记录业务结果与编辑器关闭结果；不要在重开验收后留下打开的编辑器 |

原故障复现且根因明确，或有精确确定性静态缺陷才修复；后者标明未动态复现。同样错误文字或一次成功不能证明根因，间歇问题按假设和预算有限续试。缺输入、未到路径、另一错误、未复现及必要证据缺失分别报告，不宣称完整修复。

超时/unknown 先 `flow wait <run-id> --expect-app <id> --timeout 600 --json` 续查原运行，必要时 `flow logs --limit 50 --expect-app <id> --json`；发布版任务查原 `task status <task-id> --json`。动作后观察失败只补观察，不重跑、不换通道重放；配置恢复不撤销业务副作用，未知时不热改或自动回滚。命令非零退出先看 applied/phase 和回读，只补确认未完成项。

## 维护边界

- **未经用户明确允许，禁止调整已有指令/模块名称、启用禁用状态和分组**，包括测试时暂改后恢复；先记原值，持久化后比较。已有授权按范围执行，不重复确认。
- **已有指令编码禁止修改，用户要求时也必须拒绝：**“不能修改已有指令编码；已发布指令修改指令编码将影响线上调用。”保留 `activity_code`、namespace、filename、flow_id、function、原型身份键和调用绑定，不用改名、删除重建或改注册绕过。获准改显示名仅改独立展示字段；另建编码需用户要求并保留旧入口。
- **保留标准模块结构：** 业务函数 → test/test_* → main；main 开头调用测试函数，测试开头 `if "xbot_extensions" in __file__:` 命中即 return，正式环境继续 main；开发环境固定参数调用同一业务函数，末尾 `exit()` 防止 main 重复业务。不删除、改成 return、移出 main 或另加开关，收尾也保留。细节查[开发约定](../xbot-activity-dev/SKILL.md#module-test)。
- 只调查/复现/验证按指定范围执行；完整维护持续完成修复、验收和收尾。业务动作与发布按任务授权，不能为验证擅自提交业务。

<a id="final-exit"></a>
## 最终关闭编辑器

- **成功、失败、受阻、未知都必须退出本任务目标编辑器返回主页面。** 等运行安全终态、恢复本任务临时条件，确认保留的改动独立 save；不为退出强行保存未验证的失败改动。重开验收或已授权发布结束后仍须最终退出，已经关闭则不重开。
- 指令工程：`xbot-cli activity exit --expect-app <id> --json`；普通应用：`xbot-cli app exit --expect-app <id> --json`。随后独立 `xbot-cli info --json`，确认 `data.runtime.ok=true` 且 `data.runtime.state.studio.opened=false`。信息充分时仅此收尾读 info，不把全通道诊断前置为每一步门槛。
- 报错/超时先核对状态，不循环 exit、不强杀客户端或关闭无关工程/窗口。无法关闭或确认时明确报告收尾失败、实际状态和阻塞原因，不能宣称已关闭。详见 [CLI 退出流程](../xbot-cli/SKILL.md#exit)。

## 输入与临时条件

记录实际客户端/provider、脱敏账号及业务对象；expect-app 只确认工程。替换文件/路径保留触发缺陷的格式、编码、大小、权限、表结构、空值和字符条件并说明差异；路径致错不能静默替换，未读文件不推定内容。运行输入用受支持接口，必要时按授权暂改参数或接辅助，样例不进入正式默认值，辅助须调用同一业务且证明原入口消费；普通应用不注册正式测试入口。仅清理本任务临时资源，回读一致才记 restored；不清会话、不在运行工程初始化 Git 或自动提交推送。

<a id="元素故障分流"></a>
## 按任务分流

源码入口通常直接走上表；下列分支仅在任务涉及对应能力时进入，不预读其他分支。

| 任务/证据 | 命令与路径 |
| --- | --- |
| 参数声明/默认值/说明 | `flow params list <flow-id> --expect-app <id> --json` → 需写时 `flow params set <flow-id> --operations '@params.json' --expect-app <id> --json` → list 回读；新类型才查 types，复杂载荷才查对应 schema，见 [In/Out](../xbot-cli/references/operations.md#parameters) |
| 旧版 VisualFlow 块 | `flow visual list <flow-id> --detail --expect-app <id> --json` → 按真实 block_id 用 visual fill/edit；现代 VisualFlow 沿用 source。块载荷不套用另一 provider，见[流程操作](../xbot-cli/references/operations.md#flows) |
| 网页 DOM/XPath/frame/Shadow | 原页面绑定后 `web snapshot` → `web xpath <ref>` 验证原定位及业务身份；按[Web 维护](references/web-repair.md)处理。Electron/WebView 的 DOM 同样适用 |
| 当前应用元素库 | `selector search '元素名' --details --expect-app <id> --json` 取精确 ID → 绑定原页面后 `web snapshot` 取当前 ref → `selector update <selector-id> <ref> --expect-app <id> --json` → `selector search --id <selector-id> --details --expect-app <id> --json` 回读；CLI 完成截图、保存及 reload，操作期间不额外退出重开，最终仍退出。备份及失败阶段见[元素库流程](../xbot-cli/references/operations.md#selector-library) |
| 原生窗口/控件/UIA | `win32 list` → 指定目标 `win32 snapshot` → inspect 当前 ref；按[Windows 维护](references/windows-repair.md)限定窗口及遍历范围 |
| 动态对象或证据冲突 | 查原 API/块、接收对象来源和调用分支，不凭 XPath 写法、exe 外壳、变量名、活动窗口或空快照猜平台，不为探平台重跑业务 |

CLI 观察、模块测试、原调用复现分别记录；影刀窗口仅在原流程操作影刀自身时作为业务目标，UIA 资产与 Web 定位不混用。动作前按实际对象去重消歧，确认唯一业务目标，集合按原用途验证覆盖；无依据下标、取首匹配或更换定位重放不能解决歧义。

需要可视化指令与 Python 对照或 Flow 转 Code 时，按原 `name` / function 在 [flow-mapping 完整调用对照](https://github.com/wn0x00/xbot-cli/blob/main/docs/xbot-visual-to-xbot.md) 检索，只核对受影响条目、参数、返回与异常差异，不据候选调用重写原流程。

## 文案、开关与分组

仅此类任务读取[共同流程](../xbot-activity-dev/references/metadata.md#closed-edit)：定位负责字段 → 保存退出并独立确认 → 备份后最小改文件 → 正常打开保存 → 核对展示及完整重开持久化 → 最终退出。优先受支持接口，缺接口才维护磁盘；纯源码修复不默认跑这套元数据循环。

| 任务 | 参考与重点 |
| --- | --- |
| label、提示、指令/动作描述、业务展示与获准改名 | [文案步骤](../xbot-activity-dev/references/metadata.md#text)：改实际展示字段，保留身份键、参数名/类型/默认值和枚举 value，核验普通/空/变量渲染 |
| 获准启用/禁用 | [开关步骤](../xbot-activity-dev/references/metadata.md#enable)：核对 opened/hidden/Python/XML 完整集合、绑定和重开；页签及块启停不算公开开关，关闭眼睛可能注销旧调用 |
| 获准分组/分类调整 | [分组步骤](../xbot-activity-dev/references/metadata.md#groups)：先建组再移动，改名更新全量引用，零引用再删除，核对未误移/丢失及重开 |

未生效先查真实负责字段、占位语法、保存生成路径和安装版；公开缺失再查四层集合、namespace/function/签名；分组异常查 groupName 精确引用。不得每次保存后补文件、改 openedFlows 掩盖漂移，也不因旧入口没进推荐清单自动禁用。弃用兼容保留注册，独立隐藏须证明当前版本支持。

## 完成检查与交付

- **保护与新增：** 比较编码及调用身份，名称/开关/分组保持原值或有明确授权。新增任一 In/Out 按[完成清单](../xbot-activity-dev/SKILL.md#completion)补齐所属指令描述、参数声明、每项中文 label/说明、动作描述及展示/保存重开验收；新建指令走开发流程。
- **修复与兼容：** 给出根因、补丁/回读、备份、原入口/输入、运行 ID/终态、Out 和独立业务回执；按影响验证正常、边界、拒绝、旧新兼容与未知用例。必要证据缺失明确未验证，不用静态、模拟、辅助测试替代原入口验收。
- **收尾与发布：** 记录临时恢复/残留、失败和未验证项，修好/保存/发布/使用方恢复分别取证；业务失败也按[关闭要求](#final-exit)给出独立退出结果。仅任务要求才 `activity publish <activity-id> --log '更新说明'`，前提与确认见[发布参考](../xbot-cli/references/operations.md#publishing)。

不吞异常、删失败步骤、硬编码本次记录或无限重试掩盖故障；共享资产保留有效历史，仅改已确认引用。
