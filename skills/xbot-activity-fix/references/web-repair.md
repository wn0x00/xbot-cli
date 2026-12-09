# Web 定位维护

进入前按 [维护主流程](../SKILL.md#元素故障分流) 核实失败对象属于 Web；连接和现场命令查 [操作参考](../../xbot-cli/references/operations.md#web)。本 Skill 只规定维护步骤和采用标准，实现由 CLI 内置。

## 选择路径

| 现场情况 | 路径 |
| --- | --- |
| 登录、权限、未就绪、业务或参数错误 | 还原原调用及前置，按根因维护，不先准备定位资产 |
| 普通站点 XPath 失效 | 用历史身份和真实 DOM 诊断，验证候选及旧新兼容，再最小修改 |
| 可信历史资产且满足 data-contract-v1 | maintain web 的用途分析、诊断、提议与即时复核 |
| 集合且有独立完整键清单及逐键字段 | 从 CLI 导出 collection-module，在应用真实 browser 对象上按集合合同验证 |
| 已发出动作或结果未知 | 先续查原运行与业务对账，禁止换定位重放 |

依赖、合同字段与模板用途按需查阅 [maintain-runtime](https://github.com/wn0x00/xbot-cli/blob/main/docs/maintain-runtime.md) 与 [locator-contracts](https://github.com/wn0x00/xbot-cli/blob/main/docs/locator-maintenance.md) 文档。普通故障不要求准备全部材料；受控工具不支持时继续可靠常规诊断，不伪造页面属性或历史身份。

## 诊断与身份

取得错误、run_id、原入口、失败调用点、输入消费和前置。空快照或旧 XPath 零匹配不能证明目标删除；相似候选不能证明根因。可信身份来自原代码、输入、旧资产、历史快照或业务记录，不能从当前候选反造基线。ROBULA+ 只为已确认节点生成路径，不能恢复业务意图。

同时核对页面、账号/租户、记录、区域、弹窗、frame/host、元素含义和动作后置条件；origin、标签名或数量不足以确认身份。旧新定位在动作前查询全部变体：同一实际 DOM 节点才能去重为一次；不同可见目标继续按业务键和区域消歧，仍不唯一拒绝；隐藏副本排除，业务目标禁用不能绕过；均失效只在有界预算内等待。

禁止 union 后取首项、无依据下标或捕获动作异常后换定位重放。共享资产保留有效历史，只改已确认引用；父子联动按真实数据流处理。唯一目标还须核对可见/启用、祖先状态、真实点击点遮挡及文档代次；导航、reload、ref 或资产变化使旧提议失效。frame 逐层确认，未知 transform/zoom、closed ShadowRoot 或不支持路径不自动采用。点击返回不证明业务成功。

## 用途分析与单元素提议

1. 用 `maintain web usage capture` 采集原流程、旧表达式和历史资产。限定 callsite 必须已对应真实失败调用，不能排除集合调用取巧。
2. Agent 读取完整调用链，用 `maintain export usage-analysis` 取得格式后填写逐行原文、调用点、分类、consumer、理由和缺口。采集器不调用模型，不执行待分析源码。
3. 用 `maintain web usage validate` 核对原文、AST 和资产绑定。分类为 single、collection、collection_then_single、mixed 或 unknown；历史数量为一不代表 single。集合过滤成单个仍走集合，位置选择另审。
4. 仅有效回执的 single_repair_allowed=true 才进入 `maintain web propose`。先有可信历史身份；capture 只在目标正常时建立真实基线，不能在失效后拿当前候选冒充历史。
5. `maintain web diagnose/propose/revalidate` 只输出证据，不点击、不改流程或元素库。propose/revalidate 必须带用途回执，后者使用前者实际生成的提议文件；原流程、分析或资产变化则重新采集。
6. 写前重读工程、源文、调用点与版本，按授权最小采用补丁；回读和静态检查后从原入口验证业务结果并恢复临时条件。

用途分析需要 Node 与 Python AST；单元素引擎另需支持 stripTypeScriptTypes 的 Node、固定哈希本地 ROBULA+ 源码、在线 Web 通道及 data-contract-v1。缺依赖、来源不符、观察截断或预算不足明确受阻，不联网替换算法或扩大身份。动态/封装调用和未适配 VisualFlow 保留人工分析，不能伪造自动放行。

USAGE_ANALYZED 仅表示证据一致；REPAIR_VALIDATED 是未持久化提议；ACTION_REVALIDATED 是当前文档即时预检。WAIT/REVIEW_REQUIRED/BLOCKED 保持零动作，按原因补证据，不清空缺口强行通过。

## 集合、父子定位与完整性

1. 从原调用还原区域、成员键、读取字段、排序/过滤/遍历、空集含义和依赖子定位。完整键清单及逐键字段来自独立输入、业务接口或可信台账，不能复制待修 DOM 自证全量。
2. 用 `maintain export collection-contract` 取得合同格式，collection-analysis 整理事实与缺口，collection-module 导出应用实现。按现场 SDK 在原 browser 对象上调用；演示 main 会新开页面，不能代替原登录态或对象来源。
3. 业务采用须使用 business 验证，逐键覆盖全部读取字段及租户、账期等身份。当前支持普通 DOM；iframe/Shadow、分页和虚拟列表需要独立适配，不能改标志降级为结构通过。
4. 先验证父集合，再逐成员验证全部旧新子路径。同一实际节点去重；重复键、错租户、字段互换、多区域镜像、漏成员、缺字段或多目标均拒绝。不因新版存在删除有效旧版。
5. 候选只能改定位，不能改身份和覆盖标准；两个不同区域均符合时保留歧义，不按分数或位置选。动作前重新验证并取新句柄，按业务键确定唯一目标。
6. 点击预检必须证明真实动作及后端记录绑定、可操作性、尚未执行或确定未生效；未知只对账。BUSINESS_ACTION_READY 不证明已执行或获授权，结构/DOM 观察不能代替后端语义。

只读解析与候选筛选不自动改源码。写前核对共享引用和 source/usage/asset 绑定；SDK 阻塞、同内容替换及查询到点击的竞态仍须目标环境验证。

## 验收与交付

按影响验证旧版、新版、同节点共存、隐藏副本、不同可见候选、全部失效、身份变化、登录/权限/就绪、遮挡、过期 ref、版本漂移、观察异常和超时。集合另验漏页、混合成员、父子独立变化、字段缺失/互换、同键错租户、镜像区域及后端绑定缺口。

分别记录探索、补丁、静态、原入口运行、独立业务回执和恢复；歧义/拒绝动作数为零，唯一成功只动作一次。不向生产页面注入旧按钮造场景，缺旧页面明确未覆盖。记录格式通过 `maintain resources/export` 按需取得，不要求额外创建整套报告文件。
