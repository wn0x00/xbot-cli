---
name: xbot-activity-fix
description: 修复或维护已有影刀指令、指令集及调用流程，包括故障、文案和获准的名称、开关、分组调整。扩展业务能力用 xbot-activity-dev；只查命令或运行已有流程用 xbot-cli。
---

# 影刀指令维护

直接进入目标 → 读取受影响范围 → 最小修复 → 按影响验证 → 保存退出。本 Skill 是维护任务的主入口；按实际分支读取参考，不预先加载开发规范、CLI 全文或所有专题。

<a id="target"></a>
## 快速进入目标

| 用户提供的信息 | 第一条客户端命令 |
| --- | --- |
| 指令集 UUID | `xbot-cli activity open <id> --json` |
| 普通应用 UUID | `xbot-cli app open <id> --json` |
| 指定当前已打开工程 | `xbot-cli app current --json`，已在目标编辑模式就继续 |
| 只有普通应用名称 | `xbot-cli app list --search '名称' --page 1 --page-size 20 --json`，消歧后用真实 ID 打开 |

指令集只有名称时，已有开放平台凭据才用 activity list；否则先从当前工程确认，仍无法唯一定位再索取 UUID，不为打开编辑器申请 OAPI 凭据。open/current 返回的身份与 flows 直接复用；缺少流程列表才 flow list。账号／实例另有约束或现场变化时补必要核对。

不固定执行 Get-Command、version、全局 help/schema、info 诊断或磁盘扫描。只在命令不可用、用法或复杂载荷未知、参数不支持时查对应叶命令 help/schema；连接故障才查 info。目标冲突先 current，不能默认 force；超时先查实际状态，不盲目重发 open。

<a id="workflow"></a>
## 维护流程

以下 `<id>` 为已确认工程 ID。Studio 操作逐条完成；只记录本次变更必要证据，不创建额外报告或平台任务。

| 步骤 | 直接操作与完成依据 |
| --- | --- |
| 读故障 | `xbot-cli flow get <flow-id> --offset 1 --limit 200 --expect-app <id> --json`；已知行号从附近读起，只扩展必要调用链。核对原运行 ID、输入、故障版和编辑版；截断内容不能写回 |
| 最小修复 | 工程外备份受影响原文，写前回读合并漂移。优先 `xbot-cli flow source edit <flow-id> --old '@before.txt' --new '@after.txt' --expect-app <id> --json` 唯一替换；全文 write 前须取齐完整原文 |
| 查改动 | 回读并检查实际 diff 及写入返回的 static_errors；缺少有效静态结果或后续改动使其失效，才执行 `xbot-cli flow check <flow-id> --expect-app <id> --json` |
| 验业务 | 需要且已获授权时 `xbot-cli flow verify <flow-id> --expect-app <id> --timeout 600 --json`，核对原入口的输入消费、原 args 的 Out 及独立业务结果；纯文案／分组不运行业务 |
| 保存收尾 | 恢复临时值／接线并回读，完成本批修改后 activity save，普通应用用 app；selector/params 已完成的保存和 reload 不逐项重复。元数据变更按专题重开，最后执行[退出流程](#final-exit) |

修改 Python 代码前读[入口校验与异常规范](../xbot-activity-dev/references/code-contract.md)；涉及指令入口时只补读[模块结构](../xbot-activity-dev/SKILL.md#module-test)，保留业务／测试／main、环境判断及开发测试末尾 exit。局部修复不扩展为整模块重构或补齐无关契约。

原故障复现且根因明确，或有精确确定性静态缺陷时才修复；后者标明未动态复现。间歇问题按假设及预算有限调查，一次成功不能证明恢复。缺输入、未到路径、另一错误、未复现及必要证据缺失分别说明。

## 保护范围与运行输入

- 保留已有编码与调用身份：activity_code、namespace、filename、flow_id、function、原型身份键和绑定。改编码要求须拒绝并说明“已发布指令修改指令编码将影响线上调用”；不以改名、删除重建或改注册绕过。已有名称、开关、分组只按明确授权变更，包括测试暂改；已有授权不重复确认。
- 按实际客户端/provider、业务账号、页面／窗口和记录验证对象；expect-app 只确认工程。路径替换保留导致缺陷的格式、编码、大小、权限、表结构及字符条件，说明差异，未读文件不推定内容。
- 运行参数优先受支持接口；必要时在授权范围暂改参数或接辅助，样例不进入正式默认值，辅助须使用同一业务实现。保留正式指令的标准测试函数，普通应用临时辅助在结束后恢复；手工 UI 成功不能替代原调用验收。

<a id="元素故障分流"></a>
## 按故障分流

| 证据／变更类型 | 读取与处理 |
| --- | --- |
| 参数声明、默认值、说明 | [In/Out](../xbot-cli/references/operations.md#parameters)：params list → 必要的 set → 回读；新类型才查 types，新增参数补[完成清单](../xbot-activity-dev/SKILL.md#completion) |
| legacy VisualFlow 块 | [流程操作](../xbot-cli/references/operations.md#flows)：flow get 读取详情后按真实 block_id 修改；只需概览可加 --summary。copilot VisualFlow 用 flow get 读取源码，写入走 source，不混用载荷 |
| 网页 DOM、XPath、frame、Shadow | [Web 维护](references/web-repair.md)；先确认原页面对象及单元素／集合用途，Electron/WebView 的 DOM 同样适用 |
| 当前应用 Web 元素库 | [selector 流程](../xbot-cli/references/operations.md#selector-library)：search 精确 ID → 绑定原页面并 snapshot → update → 按 ID 回读；保留元素身份 |
| 原生窗口、控件、UIA | [Windows 维护](references/windows-repair.md)，从目标窗口限制遍历范围 |
| 文案、开关、分组或保存漂移 | [元数据参考](../xbot-activity-dev/references/metadata.md)的对应章节；缺受支持接口才关闭后维护磁盘，纯源码修复不走该循环 |

平台归属从失败 API、接收对象和调用链判断；不凭 XPath 字符串、exe 外壳或空快照猜。动作前按实际对象去重消歧，集合按业务身份和用途核对覆盖；不取首匹配或换定位重试。需要可视化动作对照时只查[对应条目](https://github.com/wn0x00/xbot-cli/blob/main/docs/xbot-visual-to-xbot.md)及签名。

## 异常与结果未知

flow 超时／unknown 先 `flow wait <run-id> --expect-app <id> --timeout 600 --json` 续查，必要时补 flow logs；发布版用原 task ID 查询。命令报错先读 applied/phase 并回读，动作后观察失败只补观察。不能以返回空结果、删失败步骤、换通道／定位重放或自动回滚掩盖未知；配置恢复不撤销业务副作用。

<a id="final-exit"></a>
## 收尾与交付

成功、失败、受阻、未知都按[退出流程](../xbot-cli/SKILL.md#exit)关闭本任务编辑器并独立确认。只恢复本任务临时资源，不清会话、不关闭无关窗口，不在运行工程初始化 Git 或自动提交推送。

交付根因、改动、实际验证及未覆盖项，区分静态检查、原入口运行和业务回执；必要证据不足就标未验证。保存、发布、使用方恢复、临时条件恢复及关闭结果分别说明；发布只按任务要求走[发布流程](../xbot-cli/references/operations.md#publishing)。
