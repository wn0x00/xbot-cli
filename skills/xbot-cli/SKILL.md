---
name: xbot-cli
description: 查询和执行 xbot-cli 命令，处理参数、输出、客户端兼容，以及已有流程运行、Web、Windows 和元素库操作。新建或扩展指令用 xbot-activity-dev，维护已有指令用 xbot-activity-fix。
---

# xbot-cli 使用

已知任务和命令就直接执行；开发／维护 Skill 已给出操作路径时继续该路径。用法不明、复杂载荷未知或现场不支持时，只查对应叶命令 help/schema，同一会话有效结果直接复用。安装路径、版本及通道诊断按实际故障或升级需要检查，不作为固定前置步骤；退出核验按下文执行。

## 按需查命令

只读取[操作参考](references/operations.md)中当前所需章节；示例是独立操作，替换真实 ID、ref 和路径后选择执行，不整段顺序运行。

| 当前任务 | 对应章节 |
| --- | --- |
| 命令发现、公共参数、输入文件 | [help/schema 与结果契约](references/operations.md#discovery) |
| 打开工程、读写源码、VisualFlow | [应用与流程](references/operations.md#flows) |
| 声明／修改流程 In/Out | [参数](references/operations.md#parameters) |
| 静态检查、运行、等待、日志 | [flow 编辑版与 task 发布版](references/operations.md#runs) |
| 网页观察／操作、元素库 | [Web](references/operations.md#web)／[selector](references/operations.md#selector-library) |
| 原生窗口和 UIA | [Windows](references/operations.md#windows) |
| 缺少已封装能力或协议差异 | [底层工具与兼容](references/operations.md#mcp) |
| 应用依赖、CLI 安装升级 | [依赖与安装](references/operations.md#environment) |
| 用户要求发布／企业接口 | [发布](references/operations.md#publishing)／[OAPI](references/operations.md#oapi) |

## 输入与结果

- 机器读取显式加 --json，同时检查退出码、ok/error、partial/applied、phase 及原运行 ID。非零退出不证明未执行，retryable 不表示可以重放写动作；超时或动作后观察失败先查询原结果，只补确认未完成项。
- --expect-app 只传给 schema.requires_studio／supports_expect_app 为 true 的叶命令；它断言工程，不切换工程或确认业务账号。open、publish、task、Web、Win32、oapi、info 等不接受，详见通用参数章节。
- flow check 是静态检查，flow verify 会真实运行；--dry-run 仅用于支持该选项的命令，不证明权限、资源存在或业务成功。写入、保存、发布、业务生效分别核验。
- Studio 写入、params、selector、save、reload、exit 逐条完成。只读结果复用本轮仍有效的信息，时效不足、现场变化或证据矛盾时补查受影响部分；独立只读观察可按工具契约并行。
- 复杂载荷用文件或 stdin 保留类型；PowerShell 写 `'@params.json'`，--file 按叶命令传普通路径，一次仅一个 stdin 消费者。日志不保留凭据及无关正文。
- 只有 web/win32 snapshot 返回当前元素树；Web ref 属于对应会话和页面，Win32 ref 配对 snapshot_id，动作或现场变化后按协议重取。折叠、截断、空快照不证明不存在，ref、PID/HWND 和坐标不作持久业务身份。

<a id="exit"></a>
## 退出与持久化

本节是开发／维护任务退出操作的统一依据：无论业务成功、失败、受阻或未知，最终都关闭本任务目标编辑器返回主页面；独立只读查询不额外打开或关闭编辑器。

1. 确认当前目标及运行状态；未知先续查原运行 ID，等运行安全终态后恢复本任务临时条件并回读。需保留的改动独立 save，不为退出强行保存未验证的失败改动。
2. 指令集执行 `xbot-cli activity exit --expect-app <id> --json`，普通应用用 app。已关闭则不重开；不关闭无关工程或窗口，不以 sync、force open、强杀客户端代替 exit。
3. 独立 `xbot-cli info --json`，确认 `data.runtime.ok=true` 且 `data.runtime.state.studio.opened=false`。异常／超时先核对实际状态，不循环 exit；确实无法关闭或确认时报告收尾失败、实际状态和原因。

源码修改完成后保存即可，重开只在新增指令／参数、元数据修改或持久化故障需要时执行；CLI 已封装的 selector/params 保存和 reload 不逐项重复。必须重开的配置变更按[持久化流程](../xbot-activity-dev/references/metadata.md#closed-edit)，同批共用验收，结束仍须最终退出。发布还须按发布参考单独核对 shell_cli 门槛。

## 开发与维护分工

新增能力走[开发](../xbot-activity-dev/SKILL.md)，已有故障或配置维护走[维护](../xbot-activity-fix/SKILL.md)；只查命令或运行已有流程无需加载这两份。已有编码和调用绑定保持不变，名称、开关、分组仅按明确授权修改；新增参数须完成开发 Skill 的面板及正式入口验收。

三份 Skill 同级安装，npm 版和独立 EXE 均从可执行文件离线读取。升级 CLI 不改已安装的 Skill。同步前用 `skills check` 核对本地改动，冲突时保留原文，不自动加 `--force`。缺配套时仍可借叶命令帮助完成独立查询，写入前须补齐必要契约。升级、安装、发布及平台任务按用户实际要求执行，不作为普通维护的前置操作。
