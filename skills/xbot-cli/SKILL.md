---
name: xbot-cli
description: 查询或使用 xbot-cli 命令、参数、输出和客户端兼容，覆盖应用/流程、运行、依赖及 Web/Windows 操作。指令开发和维护分别使用 xbot-activity-dev、xbot-activity-fix。
---

# xbot-cli 使用

以现场叶命令 `help/schema` 为准，不从旧示例猜参数。仅查询或运行已有流程时，无须加载开发/维护规范。

```powershell
Get-Command xbot-cli | Select-Object Source
xbot-cli version --json
xbot-cli help
xbot-cli help flow source read
xbot-cli schema flow source read
```

| 能力 | 入口 |
| --- | --- |
| 离线帮助、版本及安装更新 | help/schema/version、install/update；重装覆盖内置 Skill，update 不隐式升级 |
| 客户端与工程 | info 一条命令汇总客户端/运行状态/通道健康；app、activity；核对实际 provider 与工程身份 |
| 源码、参数、运行、日志与依赖 | flow、task、python package |
| 浏览器/原生控件与底层工具 | web、win32、tool studio/browser；按各自前提发现能力，不一律要求打开设计器 |
| 元数据和定位维护 | maintain metadata/web/windows；模板及应用模块用 maintain resources/export，依赖和详细接口见 [maintain-runtime](https://github.com/wn0x00/xbot-cli/blob/main/docs/maintain-runtime.md) |
| SDK 与企业 API | Copilot 查实际 API；oapi 仅用户明确选择时用 |

命令批次、输入文件、MCP 差异、VisualFlow、运行任务及 Web/Windows 示例集中在 [操作参考](references/operations.md)，只读所需章节。缺命令时说明能力差异，不编造 flag；没有通用 `xbot-cli repair`。

<a id="sync"></a>
## sync 与关闭重开

`app sync` 可直接用于正常同步并关闭设计器，不发布；同步本身不改指令逻辑、In/Out、开关或分组，当前草稿按客户端正常同步。关闭设计器不影响指令使用，开发维护无须另问同步确认，当前 `confirmation:none`，无需 `--yes`。

```powershell
xbot-cli app save --expect-app <app-id> --json
xbot-cli app sync --expect-app <app-id> --json
xbot-cli info --json
# 直接维护磁盘配置前，必须独立确认 runtime.state.studio.opened=false。
xbot-cli app open <app-id> --json
```

先核对当前 app_id 和任务草稿；已关闭就继续，不为关闭再打开。读 `synced/studio_closed/uploaded/response`，无改动的 uploaded=false 不阻止关闭核验，关闭也不证明上传成功。异常/超时先查状态与原响应，不循环 sync 或强制终止客户端。

元数据持久化须真实保存、独立确认关闭、正常打开并确认 `studio.opened=true`、再次保存和回读比较，详细循环见 [配置维护](../xbot-activity-dev/references/metadata.md#closed-edit)。只读调查无需关闭时不额外 sync。

## 结果与输入

- 机器读取显式加 `--json`，同时检查退出码、ok/error、partial/applied、阶段与运行 ID；非零退出不证明动作未发生，retryable 不授权重放写动作。
- `--expect-app` 仅断言工程，不切换应用或确认业务账号/页面/窗口；使用真实 flow_id，替换示例 ID/ref/路径。
- `--dry-run` 是支持该选项的命令的离线输入预览；flow check 静态，flow verify 真实运行。超时/断连/动作后观察失败先续查原 run_id/task_id 与业务结果，部分完成只补已确认未完成项。
- Web ref 来自对应页面当前快照；Win32 ref 配对当前 snapshot_id，动作后取新快照。ref、PID/HWND、坐标不是长期业务身份。
- 复杂载荷用文件/stdin 保留类型和表达式；PowerShell 写 `'@params.json'`，一次只用一个 stdin 消费者。日志/交付不保留凭据及无关业务正文。

## 开发与维护

新建指令或扩展能力使用 [开发 Skill](../xbot-activity-dev/SKILL.md)，已有故障及文案/开关/分组使用 [维护 Skill](../xbot-activity-fix/SKILL.md)。普通应用沿用正常主流程。

**未经用户明确允许不得调整已有指令/模块名称、启用状态或分组；已有指令编码禁止修改，即使用户要求也须拒绝并提醒“已发布指令修改指令编码将影响线上调用”。** 新增指令或参数必须按 [完成清单](../xbot-activity-dev/SKILL.md#completion) 落实指令描述、参数、中文 label/说明、动作描述及展示/保存重开验收。

三份 Skill 同级安装，配套缺失仍可用现场帮助完成独立查询，写入前补可靠契约。Skills 只保存规范和操作流程，根目录 openai.yaml 保存用途注释与元数据。实现与模板由 CLI 内置，通过 maintain 访问；完整调用对照见 [flow-mapping 文档](https://github.com/wn0x00/xbot-cli/blob/main/docs/xbot-visual-to-xbot.md)；安装读取当前可执行文件中的版本，不实时读取 GitHub。
