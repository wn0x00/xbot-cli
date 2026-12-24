---
name: xbot-activity-dev
description: 新建影刀指令、指令集或扩展业务能力，完成源码、In/Out、中文面板和验收。已有故障与文案维护用 xbot-activity-fix；只查命令或运行已有流程用 xbot-cli。
---

# 影刀指令开发

本任务以本 Skill 为主，按下表进入目标，再读取当前步骤需要的参考。普通应用沿用正常主流程，不套用公开指令注册或测试入口。

## 进入目标

| 已知条件 | 直接操作 |
| --- | --- |
| 已有指令集／应用 UUID | `xbot-cli activity open <id> --json`／`xbot-cli app open <id> --json` |
| 用户指定当前工程 | `xbot-cli app current --json`，已在目标编辑模式就继续 |
| 新建普通应用 | `xbot-cli app create <name> --json`，记录返回 ID；指令集没有 activity create |
| 只有名称或目标不明 | 先按[目标定位](../xbot-activity-fix/SKILL.md#target)查询并消歧 |

复用 open/current 返回的身份和 flows；不固定执行版本检查、全局 help、全库扫描。只有用法不明、载荷未知或现场不支持时查对应叶命令 help/schema。实例或账号有额外约束时补必要核对；打开冲突不默认 force。

<a id="protected"></a>
## 变更边界

- 已有指令编码及调用身份保持不变，包括 activity_code、namespace、filename、flow_id、function、原型身份键与绑定。要求改编码时说明“已发布指令修改指令编码将影响线上调用”，拒绝该部分；不能通过改名、删除重建或改注册绕过。确需另一编码时由用户指定新建独立入口并保留旧入口。
- 已有名称、启用状态和分组只按明确授权修改，包括测试时暂改；新建对象未指定时保留客户端默认状态和归属。获准改显示名仅改独立展示字段。已有授权持续有效，不重复询问。

<a id="tasks"></a>
## 开发流程

1. 只读目标及必要调用链，记录实际引擎、受影响 In/Out、消费者与可恢复原文，确定成功、失败及未知语义。多目标保留简短进度，小任务不另建清单或报告文件。
2. 编写或修改代码前读[入口校验与异常规范](references/code-contract.md)；指令模块按下方 CodeFlow 约定实现。写前回读合并漂移，最小写入，检查实际 diff、回读及返回的静态诊断。
3. 声明参数并完善下方完成清单。相同工程的修改合并成批，Studio 写入、保存、reload 逐条完成；已有效的静态结果和回读证据直接复用，后续改动使其失效才重查。
4. 按影响从正式入口验证输入消费、Out、独立业务结果和旧调用；恢复本任务临时条件，完成保存及必要重开后[最终退出](#final-exit)。缺条件明确未验证，不能用模拟、静态通过或辅助入口替代正式验收。发布只在用户要求时执行。

<a id="contract"></a>
## 参数与面板

内部标识及新 In/Out 用英文 snake_case，新增名称、label 和说明用中文；保留既有外部命名。未确认引擎时采用 Python 3.7 兼容语法，依赖按实际解释器选择。

每项参数明确方向、类型、必填／条件、正式默认值、空值、单位及上下游用途。流程 In 是正式默认值的配置来源，原型与之保持一致；样例只放测试函数。缺失、None、空串、空列表、0、False 和未知分别处理，不用当前时间补原始时间。固定枚举、布尔、数值及文件使用当前版本已验证的编辑器，中文展示与稳定 value 分离。删除参数或改变类型、输出、异常语义前核对旧消费者。

<a id="completion"></a>
## 新增指令与参数的完成清单

新建指令或新增任一 In/Out 时逐项落实；字段与持久化操作按[文案维护](references/metadata.md#text)。多个变更共用一轮保存和重开证据，不逐参数重启编辑器。

| 必检项 | 完成依据 |
| --- | --- |
| 指令描述 | 实际负责字段说明功能、范围、前置、结果及必要副作用，不能用 docstring 代替 |
| 参数声明 | 真实 In/Out 已声明并消费／回填，类型、方向、编辑器、必填和默认值一致 |
| 中文 label | 每个新增输入／输出的原型与实际面板一致 |
| 参数说明 | 业务含义、格式／单位、默认／空值及约束清楚，流程说明与原型提示分别核对 |
| 动作描述 | 使用真实内部参数名及当前占位语法，按影响核验普通值、空值和变量渲染 |
| 保存与保护 | 回读对应字段及真实面板，保存并完整重开复核；编码及未获准配置无变化 |

按指令记录字段与证据，缺必需项就标未完成／受阻；无参数指令可注明参数项不适用。

<a id="codeflow"></a>
## CodeFlow 与同源测试

指令集中 `flow create <name> --kind code` 会初始化业务／测试／main 及示例 In/Out；记录返回 flow_id，回读后替换为真实业务。初始化部分失败只补该 ID 的未完成项，不重复创建；已有模块最小维护，不重新套模板。

<a id="module-test"></a>
指令模块顺序为业务函数 → test/test_* → main(args)。main 开头无条件零参数调用测试函数；测试开头 `if "xbot_extensions" in __file__:` 命中立即 return，正式扩展环境继续 main。开发环境在测试函数内设固定参数，经过与正式入口相同的输入校验，调用同一业务函数，末尾 `exit()` 阻止 main 再执行业务。保留该结构及 exit，不增加测试开关、不回调 main、不另注册测试为公开指令；静态检查不运行 main。

正式路径从 args 提取已声明 In，校验后调用业务函数，将 Out 写回**原 args**；return 不能代替 Flow Out。不用 `args or {}` 替换调用方空容器；仅 args 为 None 时可创建容器，必填缺失仍由入口校验报错。业务函数接收已验证数据，应用内用包相对导入，不在 import 执行业务，只为职责或复用拆模块，关键阶段写简短中文目的注释。

## 按需深入与验收

| 涉及内容 | 读取范围 |
| --- | --- |
| 文案、公开注册、开关、分组或保存漂移 | [元数据参考](references/metadata.md)的对应章节；普通源码修复不走磁盘元数据流程 |
| Web／Windows 定位及业务动作 | [Web](../xbot-activity-fix/references/web-repair.md)／[Windows](../xbot-activity-fix/references/windows-repair.md)，只读实际涉及的一类 |
| 当前应用 Web 元素库 | [selector 流程](../xbot-cli/references/operations.md#selector-library)，复用其截图、保存和 reload 回执 |
| 可视化动作的 Python 写法 | 按原 name/function 检索[调用对照](https://github.com/wn0x00/xbot-cli/blob/main/docs/xbot-visual-to-xbot.md)的受影响条目及签名，不预读全表 |
| 依赖／发布 | [应用依赖](../xbot-cli/references/operations.md#environment)／[发布](../xbot-cli/references/operations.md#publishing)，仅任务涉及时读取 |

验证用例随变更选择正常、非法输入、边界和兼容场景；外部写动作未知时先对账，不换通道重放。全量读取须证明分页终止、稳定排序与身份覆盖，不能靠大 limit。文件核对真实格式和编码，保留已有文件；临时资源说明生命周期。优先公开 API，内部适配明确版本范围，不改上游数据库。

<a id="final-exit"></a>
## 收尾与交付

成功、失败、受阻、未知均按[退出流程](../xbot-cli/SKILL.md#exit)关闭本任务目标编辑器并独立确认。交付简述改动、必要验证证据和未验证项；业务结果、保存、发布、使用方恢复、临时资源恢复及关闭结果分别说明，复用本轮已有记录。
