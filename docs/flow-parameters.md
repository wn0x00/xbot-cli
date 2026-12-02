# 流程参数使用指南

适用于 CodeFlow 和 VisualFlow 的 In/Out 参数查询与批量维护（离线也可通过 `xbot-cli guide flow-parameters` 查阅）。  
CLI 会按实际 MCP 通道自动分流：**影刀 6.4（Copilot MCP）** 走客户端原生参数接口，**影刀 6.3（Legacy MCP）** 走本地元数据适配器，两者的命令与 JSON 输入格式完全一致。

---

## 1. 使用前提

- Windows x64，本机已安装影刀（原生读取本机客户端类型资源，无需 .NET 运行时或 SDK）。
- 执行写入前，影刀客户端已启动登录、以**编辑模式**打开目标应用，且没有正在运行的任务。
- 新建但尚未保存的流程请先执行 `xbot-cli app save --expect-app <app-id> --json`。
- 操作期间不要在客户端手动编辑或切换应用。

先确认当前应用 ID 和目标流程 ID：

```powershell
xbot-cli status --json
xbot-cli flow list --expect-app <app-id> --json
```

---

## 2. 查询可用类型与现有参数

```powershell
# 离线提取本机影刀客户端支持的参数类型目录（无需连接 Studio）
xbot-cli flow params types
xbot-cli flow params types --json

# 读取指定流程当前已声明的参数
xbot-cli flow params list process2 --expect-app <app-id> --json
```

`type` 必须使用 `flow params types` 返回的**完整真实 ID**（区分大小写），不要把集合或对象随手写成 `any`：

| 类别 | 常用类型 ID |
| --- | --- |
| 基础值 | `str`、`int`、`float`、`bool`、`any`、`bytes`、`datetime` |
| 集合 | `list`、`dict`、`table.row`、`table.column` |
| 路径 | `file`、`directory` |
| 网页 | `xbot._web.browser.WebBrowser`、`xbot._web.element.WebElement` |
| Windows | `xbot.win32.window.Win32Window`、`xbot.win32.element.Win32Element` |
| 办公与数据库 | `openpyxl.Workbook`、`Word.Document`、`xbot.database` |

> [!NOTE]
> 不提供 `password` 参数类型；新增未知类型会被拒绝，已有未知类型可同类型保留更新或删除。

---

## 3. 批量新增、更新与删除参数

准备 UTF-8 JSON 文件 `params.json`（数组或 `{"operations": [...]}` 包装均可）：

```json
[
  {
    "op": "upsert",
    "name": "keyword",
    "direction": "In",
    "type": "str",
    "kind": "Text",
    "value": "业务默认值",
    "description": "检索关键词"
  },
  {
    "op": "upsert",
    "name": "items",
    "direction": "In",
    "type": "list",
    "kind": "Expression",
    "value": "['A', 'B']",
    "description": "待处理列表"
  },
  {
    "op": "upsert",
    "name": "web_page",
    "direction": "In",
    "type": "xbot._web.browser.WebBrowser",
    "description": "由上游传入的网页对象"
  },
  {
    "op": "upsert",
    "name": "workbook",
    "direction": "Out",
    "type": "openpyxl.Workbook",
    "description": "流程输出的工作簿"
  },
  {
    "op": "remove",
    "name": "obsolete_parameter"
  }
]
```

先离线预览，再实际写入并回读（PowerShell 中 `@file` 必须加引号）：

```powershell
xbot-cli flow params set process2 --operations '@params.json' --expect-app <app-id> --dry-run --json
xbot-cli flow params set process2 --operations '@params.json' --expect-app <app-id> --json
xbot-cli flow params list process2 --expect-app <app-id> --json
```

也支持通过 `--operations -` 从标准输入传入 JSON。

---

## 4. 字段规则与默认值

| 字段 | 规则 |
| --- | --- |
| `op` | `upsert`（新增或更新）或 `remove`（按名称删除，仅传 `op`/`name`） |
| `name` | 参数名，须为合法 Python 标识符，不可为关键字或规范化重名 |
| `direction` | `In` 或 `Out`（`upsert` 必填） |
| `type` | 本机目录中的完整类型 ID（`upsert` 必填） |
| `kind` | `Text`（字面文本）或 `Expression`（Python 表达式源码，CLI 不求值） |
| `value` | 必须是字符串（如 `"True"`、`"[]"`、`"None"`），不要直接写 JSON 布尔或数组 |
| `description` | 可选参数说明 |

- **同名称、同类型、同方向更新**：省略的 `kind` / `value` / `description` 会自动保留旧值。
- **改变类型或方向**：省略的 `kind` / `value` 按新类型重置默认值，避免残留不兼容初值。
- **`any` 类型**：只要显式传入非空 `value`，就必须同时指定 `kind`。

| 新增参数类型 | Legacy 省略初值时的默认 `kind` / `value` |
| --- | --- |
| `str` / `file` / `directory` | `Text` / `""` |
| `int` / `float` / `bool` | `Expression` / `0`、`0.0`、`False` |
| `list`（含 `base=list`）/ `dict` / `bytes` | `Expression` / `[]`、`{}`、`b''` |
| `any` / `datetime` 及对象类型 | `Expression` / `None`（不自动创建真实对象） |
| 任意 `Out` 参数 | `Expression` / `""`（无初始化表达式） |

---

## 5. 6.4 原生路径与 6.3 适配路径差异

- **影刀 6.4（Copilot MCP，`backend: copilot-mcp`）**：
  - 直接调用客户端原生参数接口并保存工作区，不写磁盘元数据也不触发 reload。
  - 主流程 `In` 仅接受 `int/float/str/bool/file`；子流程以客户端注册类型为准。
  - 新增 `Expression` 参数若省略初值，服务端默认 `None`；需要 `0`、`False`、`[]` 等初值时请显式填写 `kind` 和 `value`。
  - 连续且不重名的 `upsert` 自动合批；失败时保留 `completed_count`、`results` 与 `cause`，核对后只补未完成项，不整批重试。
- **影刀 6.3（Legacy MCP）**：
  - 整批校验通过后，必要时先保存未保存编辑，仅替换 `.dev/*.flow.json` 的 `parameters` 字段，再调用一次 `app.reload` 并通过 MCP 回读确认。
  - 无净变化时不写盘也不 reload；返回字段中 `written`、`reloaded`、`readback_verified`、`runtime_verified` 分别标明写入、重载、回读与运行状态（参数写入命令的 `runtime_verified` 始终为 `false`，实际运行请另行执行 `flow check` / `flow verify`）。

---

## 6. 常见错误处理

- **应用切换 / 正在运行 / View 只读模式**：切回编辑模式并等待任务空闲后再试。
- **磁盘与客户端内存参数不一致**：先在客户端确认保留哪一份，避免覆盖未保存改动。
- **`written: true` 但 reload 或回读失败**：磁盘文件可能已写入生效，请先回读确认，不要直接整批重跑。
- **非默认安装路径或 MCP 地址**：可通过环境变量 `XBOT_SHELL_CLI` 与 `XBOT_MCP_ENDPOINT` 指定。
