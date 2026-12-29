# Changelog

## Unreleased

## [0.14.1](https://github.com/wn0x00/xbot-cli/compare/v0.14.0...v0.14.1) (2026-12-29)

- npm 启动器和独立 EXE 共用一份内嵌 Skill，npm 包移除重复的 `skills/` 目录。可用 `xbot-cli skills list` 查看清单，用 `xbot-cli skills read xbot-cli` 离线阅读内置说明。
- 新增 `skills check`、`skills install` 和 `skills update`，保留 `install --skills`。默认操作当前项目的 `.agents/skills/`，加 `--global` 操作用户目录的 `~/.agents/skills/`。升级 CLI 不会自动改写这些文件。
- **更新保护**。完整匹配 0.14.0 官方内容的旧目录可直接升级。检测到本地增删改或无法识别的同名目录时，整批停止，`--yes` 不会覆盖。明确加 `--force` 才会先将冲突目录备份到 `.agents/skill-backups/` 再替换，返回结果包含备份路径。
- 用户级更新可先运行 `xbot-cli skills update --global --dry-run`，核对后再运行 `xbot-cli skills update --global`。项目级更新去掉 `--global`。详见 [Skills 更新流程](https://github.com/wn0x00/xbot-cli/blob/v0.14.1/docs/skills-updating.md)。

## [0.14.0](https://github.com/wn0x00/xbot-cli/compare/v0.13.2...v0.14.0) (2026-12-24)

- 兼容旧版含非十六进制字母的应用/指令集 ID，在打开、发布及上下文核对等入口支持旧 ID；通过本机兼容组件完成旧客户端的打开与发布，其他严格 UUID 参数保持原有校验。感谢 @yougeqiu 的贡献（#76）。
- 三份 Skill 改为随 npm 包分发独立 Markdown/YAML 文件，安装时优先读取包内 `skills/`，新增参考文档无需维护 Rust 硬编码文件列表；保留独立 EXE 的离线内置副本。感谢 @yougeqiu 的贡献（#75）。
- npm 打包可复用构建输入及校验值匹配的同版本 EXE，减少纯 Skill 文案迭代的重复编译；正式发版仍完整构建，刷新 Windows ZIP 中程序的内置 Skill。
- 增加包内资源、工作区/用户级安装、损坏资源拒绝及独立 EXE 离线安装验收；npm 包的 `skills/` 缺失或损坏时明确报错，不静默安装旧副本。
- 新增 [Skills 更新流程](docs/skills-updating.md)，说明用户升级、源码修改、验证、统一发版与回退，并加入 README 和在线文档导航。**用户需在升级 CLI 后，重新执行 `xbot-cli install --skills --json`；使用用户级 Skill 时加 `--global`，更新前备份自定义内容。**
- 更新 Pages 上传 Action 至 5.0.1，保持固定提交引用（#72）。

## [0.13.2](https://github.com/wn0x00/xbot-cli/compare/v0.13.1...v0.13.2) (2026-12-23)

- 精简开发、维护与 CLI 三份 Skill 的任务入口，已知目标直接进入，按当前步骤加载参考；仅在用法、载荷未知或现场不支持时查询叶命令帮助，保留 `flow get` 统一读取入口。
- 新增共享入口校验、异常与默认值规范：Python 外部输入优先使用兼容的 Pydantic 校验，内部复用已验证契约；异常默认向上传播，禁止吞错及以默认值掩盖失败，交付前检查本次变更中的捕获与兜底。
- 复用有效静态诊断、回读及同批元数据保存和重开证据，减少重复查询与验证；保留编码保护、正式入口业务验收及最终退出要求，局部修复不扩展为无关重构。
- 将新增规范嵌入可执行文件的 Skill 安装资源，随三份 Skill 一起分发；明确安装清单以当前可执行文件为准，CLI 升级后按需重新安装 Skill。

## [0.13.1](https://github.com/wn0x00/xbot-cli/compare/v0.13.0...v0.13.1) (2026-12-18)

- 统一使用 `flow get` 读取流程，自动识别客户端协议和流程类型，支持 CodeFlow、新版 VisualFlow 源码及旧版 VisualFlow 块；减少重复的流程列表查询。
- 新增 `--offset`、`--limit`、`--block-nos` 和 `--summary`，支持分页读取、按新版可视化指令编号读取，以及旧版可视化流程块摘要；完善参数范围、互斥校验和 PowerShell 编号参数示例。
- 隐藏 `flow source read`、`flow code read` 和 `flow visual list` 历史读取入口，继续保留兼容调用，并将相关拼写纠错提示引导至 `flow get`；同步帮助、schema、操作手册及 Skills。
- 更新锁定依赖 `rustls-webpki` 至 0.103.16、`serde_json` 至 1.0.157，修复依赖审计报告的证书校验及 JSON 解析漏洞。
- **兼容性调整：** `flow get` 的分页位置统一从 1 开始，旧版 VisualFlow 返回的数值型 `next_offset` 同步转换，并拒绝未前进或无效的游标；历史读取命令保持原有分页规则。

## [0.13.0](https://github.com/wn0x00/xbot-cli/compare/v0.12.16...v0.13.0) (2026-12-11)

- 修复 `app publish` / `activity publish` 的上线确认：以版本 `Publish` 状态、`isOnlineVersion=true` 和指定更新日志共同判定成功，支持同一版本 ID 从 `Development` 晋升；仅上传开发版不再误报上线成功，历史在线版本也不能确认本次发布。
- 发布确认默认等待 600 秒，支持 `--timeout` 调整；整个过程只发出一次正式发布请求，不因延迟或结果未知自动重复发布。失败结果保留版本基线、候选版本、当前阶段及验证信息，便于继续核对。
- 发布前核对编辑器已关闭、客户端空闲及当前账号；新增本机发布互斥，拒绝并发发布。明确 `--expect-app` 的适用范围，完善错误提示、帮助、schema 及操作手册。
- 优化维护 Skill：已知工程 UUID 直接打开，将定位、读取、最小修改、验证、保存及退出绑定到明确命令；仅在缺信息或出错时发现能力，减少重复诊断、全量读取和保存重载。
- 开发和维护 Skill 统一要求：无论成功、失败、受阻或结果未知，均需在安全收尾后退出目标编辑器，并独立核实关闭状态；同步三份 Skills 的能力说明、参数用法及操作注意事项。
- **兼容性调整：** 发布前须独立保存、退出编辑器并确认客户端空闲；发布命令不代办保存或退出，不再以新增版本或上传完成代替正式上线确认。超时或未知结果应先核对版本状态，不自动重试发布。

## [0.12.16](https://github.com/wn0x00/xbot-cli/compare/v0.12.15...v0.12.16) (2026-12-11)

- Web 快照默认显示真实 DOM 标签名，区分语义角色、HTML 标签与显示名称；支持 AccTree、连接线树、紧凑层级、表格和 JSON Lines，使用 `--show-tag false` 隐藏标签。
- `web snapshot --filter` 支持按 DOM 标签名筛选；完整 JSON 的节点与元素保留 `tag`，原始文本不变，切换展示复用原快照和 ref。
- 补全 xbot-cli Skill 的各项能力、参数、默认值和使用示例，覆盖应用与指令、流程与运行、Web、元素库、Windows、依赖、底层工具和 OAPI；同步使用手册及维护 Skill。
- 验证 iframe、open ShadowRoot、旧采集器兼容与元素 ref 稳定性，保持 XPath 定位和元素操作正常。

## [0.12.15](https://github.com/wn0x00/xbot-cli/compare/v0.12.14...v0.12.15) (2026-12-11)

- 修复 Agent 跨 Shell 调用后无法操作快照元素的问题。
- 元素库按当前登录账号和应用 UUID 精确选择目录，避免操作其他账号的副本。
- 元素库结果增加 `user_id`、`project_dir`，便于核对。
- `info` 新增当前账号信息，支持终端和 JSON 输出。
- 同步 Skill、帮助及使用手册。

## [0.12.14](https://github.com/wn0x00/xbot-cli/compare/v0.12.13...v0.12.14) (2026-12-10)

v0.12.14 — 指令模块自动初始化与 Skills 精简

- 指令集中 `flow create <name> --kind code` 自动写入带使用提醒的业务函数、开发测试函数及 main 入口，同时声明 text（In str）和 result（Out str）流程参数；保留正式环境跳过测试、开发测试末尾 exit() 的规范。普通应用及可视化流程保留客户端默认内容。
- 移除 Skills 中的 templates.md，模板由 CLI 内置，Skills 仅保留规范和操作流程；创建后按实际业务维护源码、参数及面板。初始化失败保留已创建模块的 ID 和阶段进度，避免重复创建。
- selector 成功后只保留每个应用最近 5 份元素库 XML 备份，自动清理采集文件及成功回执；失败保留阶段回执，最多 5 份。
- 移除 maintain 命令及旧执行引擎，元素库统一使用 selector，三份 Skills 同步更新。

## [0.12.13](https://github.com/wn0x00/xbot-cli/compare/v0.12.12...v0.12.13) (2026-12-10)

v0.12.13 — 元素库管理、后台截图与快照输出优化

- 新增 `selector create/update/delete/search`，直接操作当前打开应用的元素库，支持元素 ID、完整名称、关键词查询及分组名称或 ID；新增和更新可直接使用当前快照 ref，无需手动填写工程目录。
- 支持常规定位与 XPath 定位、单元素与相似元素组，以及 iframe / open Shadow Root 上下文。完善相似组的样本覆盖与完整成员校验，增加文字、名称等语义条件，避免生成过于宽泛的定位。
- 新增省略 `--group` 时自动复用与网页标题同名的 Web 分组；多个同名分组按元素库顺序选择第一个，无匹配时才创建。更新省略分组时保留原组。
- 元素截图在后台执行；单元素截图保留 32 CSS 像素边距，相似元素组截取整页并标记全部匹配成员。红框使用 4px 小圆角，修复整页截图时的边框偏移，截图结束后清理红框并恢复滚动和临时样式。
- 元素库写入自动备份、保存、reload 和回读验证，无需关闭重开编辑器；保留元素 ID 及无关 XML 字段，并通过阶段回执区分已写入、已刷新和已持久化，便于判断部分失败。
- 优化 Chrome / Edge 管道持续占用时的连接：自动通过影刀 UIAutomation 共享接口转发，保留原浏览器和页面绑定；遇到确切权限不足时可请求 Windows UAC，由临时管理员连接助手打开管道，用户确认后继续原命令。
- 优化 `web open` 自动启动浏览器及仅后台进程、无普通窗口场景；未指定浏览器时优先选择支持影刀插件的系统默认浏览器。影刀 CEF 保留原协议，open 沿用原有页面信息观察后的返回时机。
- Web / Windows 快照默认使用 AccTree 展示，通过 `--snapshot-view acctree/tree/compact/table/jsonl` 切换样式。Web 默认输出页面概览和 iframe 目录，文本预算为 10000 字符，支持按 frame / root 展开、固定快照分页、筛选及显式完整展示，减少 Agent 上下文占用。
- 新增 `win32 screenshot`，按 HWND / PID 截取指定窗口，支持 PNG / JPEG、质量参数和文件输出，无需 UIA 或 Python，不自动激活窗口。
- 全面更新内置 Skills 的命令、路径及开发维护流程；普通 XPath 维护按 snapshot / xpath 和原调用验证。明确保留“业务函数 → 测试函数 → main”的指令模块规范，正式环境跳过测试，开发测试以 `exit()` 阻止后续业务重复执行；Skills 继续仅包含规范和操作流程。
- **兼容性调整：** `app sync` / `activity sync` 改为 `app exit` / `activity exit`，作用为退出编辑器返回主页面。仅显式 `web snapshot` / `win32 snapshot` 返回元素快照，其他操作不再自动附带快照；snapshot 在终端和管道中默认均输出 AccTree 文本，程序读取完整结构须显式传入 `--json`。

## [0.12.12](https://github.com/wn0x00/xbot-cli/compare/v0.12.11...v0.12.12) (2026-12-09)

v0.12.12 — Web 可视区域截图

- 新增 `xbot-cli web screenshot`：通过影刀协议 `browser.captureVisibleArea` 截取当前标签页可视区域，支持 PNG/JPEG 与质量参数；`--output` 必须是新文件不覆盖已有文件，截图前会激活目标标签页（preview effects 含 `activate-tab`），文本模式不打印 base64（#55）。
- `flow` 分组简述改为"读取、编辑、检查与运行应用/指令的流程"（#58）。

## [0.12.11](https://github.com/wn0x00/xbot-cli/compare/v0.12.10...v0.12.11) (2026-12-09)

v0.12.11 — activity 对齐 app、guide 命令移除与命令分组调整

- `activity` 对齐 `app` 除创建外的全部功能：新增 `view` / `current` / `save` / `sync` / `publish` / `versions` / `detail` / `recycle`，委托相同客户端通道；publish / recycle 保留 `--yes` 确认门禁，写操作前核对当前资源是指令（#54）。
- 移除 `xbot-cli guide`（breaking）：主题文档与已安装 Skill / 仓库 docs 重复；`install --skills` 的内嵌安装机制保留，错误提示与文档引用改指仓库 docs（#56）。
- 业务命令组排序为 app、activity、flow、python、task、maintain；`python` 描述覆盖应用与指令；`info` 帮助文案精简（#54）。

## [0.12.10](https://github.com/wn0x00/xbot-cli/compare/v0.12.9...v0.12.10) (2026-12-09)

v0.12.10 — info 取代 status / doctor / client

- 移除 `status`、`doctor`、`client` 命令入口（breaking）：`xbot-cli info` 成为客户端身份、运行状态与通道健康的唯一只读入口，位于原 `doctor` 所在的诊断分组位置；隐藏的 `state` / `diag` 兼容入口保留（#52）。
- 原 status 负载与 doctor 三通道探测改由 info 聚合；`DOCTOR_FAILED` 门禁错误码移除，通道失败在 info 中降级为 `runtime` / `health` 字段错误；info 文本输出新增运行状态与通道健康行（含修复提示）（#52）。
- 内嵌维护资产（locator-usage / locator-repair）改调 `info` 并读取 `runtime.state`；README、使用手册、文档站与内置 Skill 同步更新（#52）。

## [0.12.9](https://github.com/wn0x00/xbot-cli/compare/v0.12.8...v0.12.9) (2026-12-09)

v0.12.9 — info 聚合总览与 web open 无窗口自动恢复

- 新增 `xbot-cli info`：一条命令聚合 client info（客户端身份/版本/后端）、status（console/studio/当前应用）与 doctor（shell-cli / Studio MCP / View 通道健康），类似 `docker info`；任一通道失败降级为 `runtime` / `health` 字段级错误，整体仍返回 ok；`status` / `doctor` / `client info` 语义不变（#50）。
- `web open` 自动恢复无窗口浏览器：桥管道常驻时浏览器未运行/无窗口会导致 `chrome.create` 报 "No current window"，现在自动为当前管道对应的浏览器打开新窗口并在期限内重试；默认模式按管道前缀反查确切浏览器，影刀浏览器（cef）解析固定安装路径的 ShadowBot Browser 可执行文件；显式 `XBOT_WEB_PIPE` 不自动恢复，最终失败错误带 `retryable:true` 与操作 hint（#50）。

## [0.12.8](https://github.com/wn0x00/xbot-cli/compare/v0.12.7...v0.12.8) (2026-12-09)

v0.12.8 — 移除 wiki 命令

- 移除 `xbot-cli wiki`（list / search / read）：影刀 6.4 代客户端的 Copilot MCP 仅提供 `xbot-bash` / `execute_cell`，不再提供 `wiki.list` / `wiki.search` / `wiki.read`，该命令组在当前客户端上恒返回 `MCP_CAPABILITY_UNAVAILABLE`（#48）。
- 同步移除 schema 语义元数据、帮助示例与内置 Skill 中对 wiki 的描述；命令发现与叶子命令计数断言同步更新。

## [0.12.7](https://github.com/wn0x00/xbot-cli/compare/v0.12.6...v0.12.7) (2026-12-09)

v0.12.7 — 开发体验加固与依赖升级

- 升级依赖：`windows` crate 0.62.2 → 0.101.0（#45），GitHub Actions `setup-node` 7.1.0 → 7.2.0（#46）。win32 激活、`ReplaceFileW` 与 UIA 等真实链路已按发布流程完成本地故障与离线采集验证，真实影刀客户端链路仍需现场验收。
- 新增 `pretest:npm` 原生二进制版本守护：单独运行 `test:npm` 时，对缺失或过期的 `native/win32-x64/xbot-cli.exe` 直接给出明确的重建提示，不再以版本断言假失败。
- CI Windows 构建加入 Rust 依赖与 `target` 缓存（SHA 固定的 `actions/cache@v6`，按 `Cargo.lock` 与 `rust-toolchain.toml` 派生 key），缩短全量编译时间。
- 拆分超大源文件：`web/bridge.rs` 的管道发现与显式目标校验移入 `web/bridge/pipes.rs`，`flow_params_engine.rs` 的原始 JSON 扫描器与 AST 移入 `flow_params_engine/json_scan.rs`，行为零变更。
- 新增 panic hook：任何未预期 panic 通过 stderr 输出与常规错误一致的 JSON 信封（`ok=false`、`error.code=INTERNAL_PANIC`、`retryable=false`，附 panic 位置），替代默认静默 abort。
- 发版指南补充发版前 `cargo audit` 检查说明。

## [0.12.6](https://github.com/wn0x00/xbot-cli/compare/v0.12.5...v0.12.6) (2026-12-08)

v0.12.6 — CLI 内置维护能力，Skills 只保留规范与流程

- 新增 `xbot-cli maintain`，内置元数据基线与契约检查、Web 用途分析和定位诊断 / 修复提议、Windows 单控件定位与 UIA 维护；统一帮助、schema、预览和结果输出。
- 将原 Skill 中的 JS / Python 实现移入 CLI 内嵌资源，按次展开执行并清理；运行维护能力无需安装 Skills，保留解释器选择、超时和交互授权检查。
- 通过 `maintain resources/export` 查看并导出 13 项模板与应用模块；完整 VisualFlow 调用对照通过 `guide flow-mapping` 按需读取。
- 三份内置 Skill 精简为 10 个 Markdown / YAML 文件，仅保留规范、操作流程和根目录元数据；保留已有编码保护、名称 / 开关 / 分组授权及新增指令与参数的文案验收要求。
- 移除可选 `integrations/guanzhuagent/skills/guanzhuagent-task` 及文档入口，同步更新维护用法、打包验证和 CI 检查。

## [0.12.5](https://github.com/wn0x00/xbot-cli/compare/v0.12.4...v0.12.5) (2026-12-07)

v0.12.5 — 精简开发维护 Skill，强化编码保护与文案验收

- 收拢开发与维护流程，维护 Skill 专注指令诊断、修复、兼容和验收；guanzhuagent 平台任务协作拆为可选的独立 Skill。
- 明确已有指令 / 模块的名称、启用状态与分组须有用户明确授权；已有指令编码和调用身份禁止修改，收到改编码要求时拒绝并提示线上调用风险。
- 新增指令或任一 In/Out 参数时，逐指令完善指令描述、参数声明、中文 label / 说明及动作描述，核验真实面板、保存与完整重开。
- 将维护记录模板合并为带用途注释的 Markdown 参考，将开发入口、参数和检查策略示例就近内联，保留完整 Flow 调用对照及实际工具；离线测试移至 `tests/skill/`，不随 Skill 分发。
- 三份内置 Skill 与可选平台 Skill 的 `openai.yaml` 均存于各自根目录并注释用途，不建立 `agents/` 子目录；根目录 YAML 不保证被 Codex 自动加载为 UI 元数据。
- 同步内嵌资源清单、重装旧文件清理验证和 CI / 发布检查路径，保留新版目录原子替换及强制重装行为。

## [0.12.4](https://github.com/wn0x00/xbot-cli/compare/v0.12.3...v0.12.4) (2026-12-02)

v0.12.4 — Skill 更名精简、重装强制覆盖与源码按领域分层

- 将内置 Skill `xbot-cli-doc` 重命名为 `xbot-cli`，同步更新三份内置 Skill 的元数据与互链、CLI 帮助文案、文档及测试，并移除全部三份 Skill 下的 `agents/` 目录（#40）。
- 调整 `xbot-cli install --skills` 行为：重新安装直接按目录原子替换并强制覆盖现有 Skill（无需 `--yes`，不再返回 `SKILL_CONFLICT`，且自动清理旧版残留文件）；历史旧名目录（`xbot-app-dev`、`xbot-development-standards`、`xbot-cli-doc`）仍自动迁移备份至 `.agents/skill-backups/`（#40）。
- 按业务领域重构 `src/` 源码目录结构（`cli/`、`runtime/`、`studio/`、`web/`、`win32/`、`oapi/`），收拢内嵌 JS/PS1 资产至对应领域 `assets/` 目录并将公共输出类型 `CmdOut` 下沉至 `runtime`，对外 CLI 行为与协议零变更（#41）。

## [0.12.3](https://github.com/wn0x00/xbot-cli/compare/v0.12.2...v0.12.3) (2026-12-02)

v0.12.3 — 纯 Rust 移除 .NET Helper 依赖与文档精简

- 以纯 Rust 重写浏览器发现与流程参数引擎，彻底移除 `helpers/`、内嵌 `.dll` 资产及影刀 `.NET 6` 运行时依赖（#38）：
  - 原生 PE32/PE32+ 与 ECMA-335 `ManifestResource` 解析器及 FIPS 180-4 SHA-256 直接读取本机 `ShadowBot.Runtime.Development.dll` 类型目录，并修复影刀 6.4 版本子目录（如 `shadowbot-6.4.15`）下类型资源自动定位问题。
  - 流程参数引擎原生实现保留原始字节的 JSON 区间替换（完整保留超大整数、`1e400`、`-0`、BOM、CRLF/LF 与未知字段）、Windows `NormalizeString(NormalizationKC)` + PEP 3131 标识符校验、重解析点路径拦截与 `ReplaceFileW` 原子替换。
  - `web browser list` 改为直接读取 Windows 注册表（`App Paths` / `NativeMessagingHosts` / `Extensions`）与 `%LOCALAPPDATA%\ShadowBot\ChromiumBrowser.config` XML，去除多行 `<ExePath>` 空白并解码实体，不再依赖旧版 `ShadowBot.Common.dll`。
- 精简用户文档、在线文档站与 README：移除过时文档与在线文档站内的内置 Skill 展示，在 README 顶部提供可一键复制的 AI Agent 接入指令，并统一 Web 自动化“驱动影刀插件”文案（#34, #35, #36, #37, #38）。

## [0.12.2](https://github.com/wn0x00/xbot-cli/compare/v0.12.1...v0.12.2) (2026-12-02)

v0.12.2 — 依赖升级、空桌面枚举修复与 GitHub Pages 文档站点

- 升级核心 Rust 依赖：`ureq 3.5.2`（适配 `Agent` 配置、保留标准大小写请求头与 URL 脱敏错误分类）、`windows 0.62.2`、`base64 0.23.1`、`clap 4.6.10`、`url 2.5.9`，并为 `.github/dependabot.yml` 增加更新分组避免后续 `Cargo.lock` PR 冲突（#31）。
- 修复 `win32 list` 在无可见顶层窗口环境调用 `EnumWindows` 时因残留 `LastError` 误报 `WIN32_WINDOW_ENUM_FAILED` 的问题（#31）。
- 新增零外部依赖、零外链 CDN 的 GitHub Pages 帮助文档站（`npm run docs:build` / `docs:preview`）与自动部署工作流 `.github/workflows/pages.yml`，覆盖 CLI 参考、流程参数、Windows 原生激活、44 个 Open API 筛选目录、416 条 Flow 转 Code 速查表及三份内置 Skill，并移除历史 `backups/skills/` 目录（#32）。

## [0.12.1](https://github.com/wn0x00/xbot-cli/compare/v0.12.0...v0.12.1) (2026-12-01)

v0.12.1 — 开发与维护共用 Flow 转 Code 调用对照

- 新增 416 项可视化指令、42 组索引对应的 xbot / Python 调用参考，保留调用差异、对象上下文和公开接口签名附录。
- 开发与维护 Skill 共用同一份参考，按原指令 name、function 或中文标题检索，并核对参数、In/Out、返回对象及异常行为。
- 完整对照表通过 `include_str!` 内置到 CLI，随 `install --skills` 离线安装；原 docs 路径保留入口，不依赖本机归档目录。

## [0.12.0](https://github.com/wn0x00/xbot-cli/compare/v0.11.5...v0.12.0) (2026-11-26)

v0.12.0 — CLI、指令开发与指令维护三份 Skill

- 更新 npm/Rust 包描述、CLI 帮助和 README，明确应用与指令集开发维护、流程运行、Web/Windows 自动化及三份内置 Skill 的职责。
- 将活动 Skill 改为 `xbot-cli-doc`、`xbot-activity-dev`、`xbot-activity-fix`：分别提供 CLI 用法、指令开发与维护，包含 sync 关闭说明、开发/维护任务清单，以及文案、启用禁用和分组操作步骤。活动资源压缩为 7 个 Markdown。
- 原两份 Skill 的 68 个文件完整备份至 `backups/skills/2026-11-26/`，不再嵌入活动安装清单。安装器将目标范围内的旧目录整体移入 `.agents/skill-backups/`，保留定制与附加文件；先统一检查冲突，安装失败时尝试恢复，`--dry-run` 不写入或迁移。
- 安装结果增加 `data.backups`；`data.path/files` 现指向第一份 `xbot-cli-doc`，原先依赖旧路径的调用方需改按 `data.skills[].name` 选择。增加四个新 guide 主题，保留旧主题作为合并资料的兼容入口。
- 同步 CLI 内嵌资源、Win32 worker 路径、文档、CI 与验包测试；修复安装备份文件被占用时回滚可能删除原文件的问题，并覆盖目录迁移、冲突和失败恢复。

## [0.11.5](https://github.com/wn0x00/xbot-cli/compare/v0.11.4...v0.11.5) (2026-11-23)

v0.11.5 — 安全边界、传输治理与交付可靠性

1. **收窄安装与凭据风险**
   - `preinstall` 只清理当前 npm 目录中属于本包的旧 `xbot` shim，不再移动 PATH 中的其他同名程序。
   - 新增 `oapi auth login --ak <id> --sk-stdin`，避免密钥进入命令行；旧双位置参数和 `--sk` 保持兼容。
   - 本地凭据使用当前 Windows 用户 DPAPI 加密、64KB 文件上限和原子替换；旧明文 JSON 在下次登录或 token 刷新时迁移。
   - 损坏、不可读或无法解密的凭据文件返回明确错误；注销失败不再被静默忽略。

2. **统一资源、进程与超时治理**
   - shell 后端 stdout/stderr 分别最多保留 16MB 尾部并记录丢弃字节数，MCP 响应限制为 16MB。
   - shell、DLL 查询和 UIA worker 使用 Windows Job Object，超时后清理整棵进程树，并保留结果未知语义。
   - Web 的 60/120 秒预算现在会传到命名管道并按剩余时间执行；`app open` 尊重用户指定的超时。
   - Win32 快照按 24 小时、64 份和 256MB 上限回收；Skill 多文件安装增加暂存、失败回滚和临时文件清理。

3. **收紧契约并优化执行路径**
   - 流程创建缺少可确认的真实 ID 时返回 `FLOW_CREATE_UNKNOWN`，不再把名称伪装成 `flow_id`。
   - npm 启动器改为异步启动原生进程，更新检查可真正并行；MCP 复用 HTTP Agent，发布确认立即进行首次查询。
   - 浏览器命名管道、凭据存储和进程 Job 拆为独立模块；167 个命令入口纳入 effects/context/confirmation 审查。

4. **加强测试与发布供应链**
   - 验包实际执行隔离的 `preinstall`；CI 增加 Node.js 22 测试及无 UI 的原生故障测试。
   - GitHub Actions 固定提交 SHA，Rust 固定为 `1.93.1`；新增 Dependabot 和每周 `cargo audit` 工作流。
   - 自动化测试、静态检查和 npm 安装验包覆盖当前变更；真实影刀 6.3/6.4 业务链路仍需按发布文档现场验收。

## [0.11.4](https://github.com/wn0x00/xbot-cli/compare/v0.11.3...v0.11.4) (2026-11-23)

v0.11.4 — Skill 当前规则与验收边界优化

1. **明确两个 Skill 的分工**
   - `xbot-app-dev` 负责运行、客户端操作、故障复现和自动化任务路由。
   - 新建、修改或验收时同时加载 `xbot-development-standards`，单纯运行不加载开发规范。
   - 普通应用不再被引导执行指令集四层公开集合检查，按主流程和业务结果验收。

2. **修正当前操作与验收规则**
   - CodeFlow 和 Windows helper 默认使用统一的 `python package` 依赖管理入口。
   - 统一先通过 `client info` 发现实际 MCP provider，连接异常再查 `doctor`。
   - Web 验收按探索、写入、静态、运行和业务分别记录状态，不再把“未验证”作为顺序等级。
   - 刷新和页面历史导航不再一概视为只读；定位失效前继续排除权限、渲染和上下文问题。
   - 任务契约模板改为按需使用，普通应用不新增指令集式测试分组。

3. **移除 Skill 历史资料**
   - 删除 `UPDATE-RECORD.md` 和版本实验记录，不再随 Skill 安装。
   - 移除对应的 `guide skill-updates` 主题及安装映射；当前能力以 Skill 和现场 help/schema 为准。
   - 清理旧版实测回顾、固定工具数量及历史通道路由，保留当前支持的兼容路径和能力边界。

4. **同步文档与验包覆盖**
   - 更新 README、CLI 参考、Skill 提示和离线指南资源。
   - 验包继续核对安装文件与当前源码一致，并验证保留的离线指南内容。

## [0.11.3](https://github.com/wn0x00/xbot-cli/compare/v0.11.2...v0.11.3) (2026-11-20)

v0.11.3 — 影刀 6.4 兼容与 Python 依赖管理

1. **兼容新旧 MCP**
   - 自动识别影刀 6.3 Studio MCP 和 6.4 Copilot MCP。
   - 完善新版协议初始化、会话及请求头处理。
   - 支持 `XBOT_MCP_MODE=auto|legacy|copilot` 和自定义端点。
   - 写入、运行失败或会话失效时不跨接口重放操作。

2. **新增客户端信息查询**
   - 新增 `client info`，返回客户端版本、安装目录、进程、CLI 信息、后端路径、运行状态及实际 MCP 通道。
   - 支持文本和 JSON，无需打开应用。
   - 区分正在运行的客户端与手动指定的后端，部分查询失败时保留可用信息。

3. **新增流程源码编辑入口**
   - 新增 `flow source read/write/edit`。
   - 6.4 支持 VisualFlow 和 CodeFlow；旧版同一入口支持 CodeFlow。
   - 支持源码分页、按可视化指令编号读取、文件或标准输入写入、精确文本替换。
   - 写入和替换支持 `--dry-run`，保留编译结果、源码差异和静态检查信息。

4. **适配新版流程参数与运行能力**
   - 6.4 流程参数改用原生接口，旧版保留原适配方式。
   - 保留既有参数的省略字段，混合设置和删除按顺序执行，失败返回已完成结果。
   - 适配新版运行、等待、日志和停止状态，保留运行 ID、结构化输出、错误行号及 Python 堆栈。
   - 等待超时继续关联原运行；运行记录被替换时明确返回 `FLOW_RUN_MISMATCH`。

5. **新增 Python 依赖管理短命令**
   - 新增 `python package list/install/uninstall`，自动适配两版 MCP。
   - 支持多个包、精确版本及安装源 `--index-url`。
   - 依赖作用于当前应用工作区，成功后由客户端更新应用依赖配置。
   - 支持 `--expect-app`、安装/卸载预览、日志详细度和等待超时。
   - 保留 pip 日志及部分完成结果，失败或超时不自动重复执行。

6. **完善动态工具与异常处理**
   - `tool studio list/schema/call` 使用当前客户端实际提供的工具与参数。
   - 适配新版资源文件、选择器及流程管理接口。
   - 支持传递 `xbot-bash`、`execute_cell` 原始参数及非文本结果。
   - 新版缺少旧接口时明确说明能力边界和可用替代入口。
   - `doctor` 展示实际 MCP 通道，区分未打开应用与服务不可达。

7. **同步文档与内置 Skill**
   - 保留 `xbot-app-dev`、`xbot-development-standards` 原名称。
   - 同步客户端信息查询、新旧 MCP 分流、源码编辑和依赖管理指引。
   - 新增 `guide mcp`、`guide python-packages`，更新帮助、schema 和 CLI 文档。

8. **完成测试与构建验证**
   - 格式检查、Clippy、270 项 Rust 测试、52 项 npm 测试、17 项 Skill 测试通过；另有 4 项 Rust 测试默认跳过。
   - Windows 构建及 npm 独立安装验包通过。
   - 6.4.14 实测通过源码编辑、参数操作、流程运行、异常处理、资源管理及依赖安装/查询/卸载，临时应用已清理。

兼容说明：旧版通过 6.3.39 契约与自动化回归验证，本轮未切换旧客户端实测。`execute_cell` 需要绑定工作区的 MCP 端点，通用端点不保证可用。

## [0.11.2](https://github.com/wn0x00/xbot-cli/compare/v0.11.1...v0.11.2) (2026-11-20)

v0.11.2 — Windows 自动化增强与 Skill 维护优化

1. 完善 32 位与 64 位应用激活

   - 自动识别目标架构

2. 新增企业微信专用激活适配

   - 新增 --provider auto|wework|shadowbot。
   - 符合条件的 x86 企业微信可使用内置适配

3. 默认使用物理点击

   - win32 click 默认改为 physical，点击目标控件实时中心。
   - 保留 --method invoke，两种方式不自动回退。
   - 点击、双击和悬停返回目标控件、实时范围、实际方法及坐标。

4. 修复元素树采集不完整

   - 修复空 RuntimeId 被误判为重复节点、导致子树截断的问题。
   - 保留相关节点和子树；身份不足时明确提示动作限制。

5. 完善激活结果与异常处理

   - 校验窗口、进程实例和架构，避免重复安装。
   - 区分架构不支持与 E_NOTIMPL。
   - 分别报告激活核验和元素树核验，结果未知时避免重复注入。

6. 同步优化两份内置 Skill

   - 保留原名称，整合任务分流、故障前置分析、版本环境和输入消费路径核对。
   - 完善临时测试恢复，统一普通应用与指令集交付规则。
   - 更新 Web/Windows 指引，新增 guide maintenance、`guide element-preconditions`、`guide run-existing`。

7. 同步文档与测试

   - 格式检查、Clippy、358 项自动化回归、Windows 构建及 npm 独立安装验包通过。
   - 另有 4 项按默认配置标记跳过。

升级后，依赖 InvokePattern 的调用需显式添加 --method invoke。CLI 仍面向 Windows x64；支持 x86 应用不代表支持 32 位 Windows。


## [0.11.1](https://github.com/wn0x00/xbot-cli/compare/v0.10.3...v0.11.1) (2026-11-19)

v0.11.1 — Windows 自动化能力补全

1. 新增窗口搜索

   - win32 list 支持标题包含、完整标题及 PID 筛选。
   - 表格展示 PID、十进制/十六进制 HWND、进程名、窗口状态和标题。

2. 新增元素树激活

   - win32 activate 直接调用影刀原始 DLL 激活应用元素树，便于后续UIAutomation读取窗口元素结构

3. 优化快照展示

   - win32 snapshot 改为与 Web 快照一致的树形结构。
   - 展示控件类型、名称、ref、AutomationId、类名及状态。
   - 保留无名称节点，明确提示采集不完整的原因；JSON 保留完整属性。

4. 补齐 UIA 操作

   - 新增 inspect 查看控件实时属性及支持的操作。
   - 支持点击、双击、填写、输入、按键、勾选、取消勾选、选择、展开、折叠、滚动、聚焦和悬停。
   - 支持文件或标准输入传入文本，修改动作支持 --dry-run。

5. 完善定位与执行结果处理

   - 动作使用明确的快照 ID 和 ref，执行前核对窗口、进程及控件身份。
   - 动作后自动返回新快照，阻止旧快照重复执行。
   - 超时或结果未知时明确返回状态；后续快照失败保留已执行动作的结果。

6. 同步文档与测试

   - 更新帮助、schema、Windows 指南和内置 Skill。
   - 补充实际控件动作、失效定位、并发、超时和故障测试。
   - 格式检查、Clippy、测试、Windows 构建及 npm 独立安装验包均已通过。

## [0.10.3](https://github.com/wn0x00/xbot-cli/compare/v0.10.2...v0.10.3) (2026-11-10)

### 修复指令分页数量

- 修复 `activity list` 先对普通应用与指令的混合列表分页、再过滤指令，导致实际返回条数少于 `--page-size` 的问题。现在先筛选指令再分页，除末页外返回指定数量的指令，连续页不会因为混合资源占位而缺项。
- `page.page/size/offset` 统一使用指令分页口径，不再透传混合资源的总数和页数。只有扫描完整个底层列表后，`page.total/pages` 才返回准确的指令总数和总页数；尚未算出时返回 `null`。
- 优先依据服务端总页数判断是否继续读取，避免服务端返回较短批次时提前停止；缺少总页数时按实际页大小判断。

### 兼容与迁移

- `--page` 现在是筛选后的指令页码，`--page-size` 是每页指令数；`--all` 返回从指定指令页开始的全部剩余指令。名称、所有者过滤在所有底层请求中保持一致。
- 开放平台接口未提供类型过滤参数，因此填满一个指令页可能需要读取多页应用列表；每批最多 100 条，一次命令最多扫描 100 页。默认仍只返回一页指令，不默认返回全部指令。
- 新增 `truncated`，表示触及扫描上限而未扫描完整。普通分页达到上限且无法填满请求页时返回 `ACTIVITY_PAGINATION_LIMIT`，不再将不完整结果伪装成末页；可用 `--search`、`--owner` 缩小范围，或使用 `--all` 获取上限内的部分结果并检查 `truncated`。
- **调用方请注意**：`page.total/pages` 需允许 `null`，不能再将平台应用总数当作指令总数；`complete=true` 表示本次返回结果之后没有剩余指令，`complete=false` 时需结合 `truncated` 区分后续结果与扫描上限。

### 验证

- 补充混合资源、跨底层页补齐、指定指令页、末页与越界页、显式全量、缺失分页信息、过滤参数传递和扫描上限的回归覆盖。
- 已在真实环境只读验证连续页数量、跨页无重复、全量数量一致，以及末页和越界页行为。

## [0.10.2](https://github.com/wn0x00/xbot-cli/compare/v0.10.1...v0.10.2) (2026-11-10)

### 指令清单分页

- `activity list` 默认只获取 `--page` 指定的一页（默认第 1 页），与 `app list` 一致；`--page-size` 控制每页数量。
- 新增 `--all`，从 `--page` 开始自动翻页，最多 100 页；输出增加 `all`，`complete=false` 表示仍有后续页或达到全量上限。
- **迁移说明**：原先依赖默认全量拉取的调用需改为 `xbot-cli activity list --all`。
- 更新帮助、schema 示例和分页文档，覆盖默认单页、指定页和显式全量请求。

## [0.10.1](https://github.com/wn0x00/xbot-cli/compare/v0.10.0...v0.10.1) (2026-11-10)

### 指令清单输出

- `activity list` 与 `app list` 复用相同的精简行和四列表格，每项仅保留 `appId`、`appName`、`appType`、`updateTime`。
- **迁移说明**：JSON 清单字段由 `data.instructions` 改为 `data.activity`，不再返回 `data.instructions`；读取清单的程序需改用 `data.activity`。
- 同步更新指令类型不匹配时的恢复提示和 CLI 文档。

## [0.10.0](https://github.com/wn0x00/xbot-cli/compare/v0.9.3...v0.10.0) (2026-11-10)

### 指令管理

- 新增 `xbot-cli activity list`，通过开放平台 `app.list` 查询并筛选 `appType=activity`，支持名称、所有者、页码和页大小参数。
- 清单自动有界翻页，最多 100 页，返回 `instructions`、`count` 和 `complete`，避免只返回第一页中的指令。
- 未配置开放平台凭据时返回 `PLATFORM_AUTH` 和明确的配置引导。
- 新增 `xbot-cli activity open`，通过本机客户端打开指令并校验 `robot_type=activity`，防止误开普通应用。
- 补充命令 schema、帮助、迁移文档和真实指令清单及打开验证；`flow list/get` 继续复用现有流程源码读取能力。

## [0.9.3](https://github.com/wn0x00/xbot-cli/compare/v0.9.2...v0.9.3) (2026-11-05)

### 流程参数能力增强

- 新增 `xbot-cli flow params types`，直接读取本机影刀客户端 DLL 中的类型资源，不调用客户端 MCP，支持表格与 JSON 输出。
- 参数写入改用 CLI 本地元数据适配器，不再依赖原生 MCP 的 `flow.write_parameters` 接口，避免该接口仅支持 6 种类型、拒绝其他类型写入的限制。写入后仍通过 MCP 执行 reload 和回读确认。
- 扩展 `flow params set`，支持列表、字典、网页、Excel、窗口等真实类型，不再需要统一声明为 `any`；支持 CodeFlow、VisualFlow 的 In/Out 参数批量新增、更新和删除。
- 参数修改后自动调用 reload，并回读确认参数契约；无实际变化时不写入、不 reload。
- 完善默认值处理：同类型、同方向更新保留未指定字段，类型或方向变化时重置不兼容初值。

### 安全与修复

- 增加应用身份、编辑模式、运行状态、并发修改及磁盘与内存一致性检查。
- 整批操作校验通过后再写入，仅修改目标流程的参数区域。
- 修复未初始化 Out 参数被无意义改写的问题。
- 失败结果保留写入、reload 和回读阶段状态，避免盲目重复执行。

### 文档与 Skill

- 新增流程参数使用文档及离线指南：`xbot-cli guide flow-parameters`。
- 更新应用开发 Skill 的参数类型、默认值和故障处理说明。
- 补充开发规范：业务函数在关键阶段前适当添加中文业务注释，不加序号、分割线或装饰性标题，不逐行复述代码。

### 验证与限制

- 已在影刀 6.3.39 子流程验证 62 种类型、124 项 In/Out 参数的写入、回读及默认值传递。
- 对象类型仅验证类型契约与空值占位，不代表真实对象的业务操作已验证；其他客户端版本与动态扩展类型仍需单独验证。
- CodeFlow 参数元数据与 Python 文件不被改写由离线测试覆盖，真实 CodeFlow 运行不在本次验证范围内。

## [0.9.2](https://github.com/wn0x00/xbot-cli/compare/v0.9.1...v0.9.2) (2026-11-05)

### 新增浏览器管理

- 新增 `xbot-cli web browser list`，通过已安装影刀 DLL 的公开接口查询浏览器插件状态和自定义浏览器注册信息，以与 `app list` 一致的表格展示；JSON 保留程序路径、管道标识等完整字段。
- 默认列出已安装插件或已注册的浏览器，始终排除 `exePath` 为空的项；`--all` 可额外查看有程序路径的未安装项。`installed` 是 DLL 判定，`registered` 只代表自定义浏览器已注册，不代表插件已启用或已连接。
- Web 操作新增 `--browser <id>`，支持按列表中的 ID 选择 Chrome、Edge 或有兼容管道的自定义浏览器；页面会话、快照和 ref 按浏览器隔离，显式选择失败时不再悄悄回退其他浏览器。
- `web open --browser <id>` 在指定浏览器未运行时，使用 DLL 返回的有效 `exePath` 启动浏览器，等待最多 20 秒连接其影刀插件，再打开目标 URL。已运行的程序不重复启动，失败不切换浏览器、不重放网页动作。
- 浏览器进程不继承 CLI 的输出句柄，避免自动启动后 PowerShell 或捕获输出的调用方一直等待。

```powershell
xbot-cli web browser list
xbot-cli web open yingdao.com --browser chrome
xbot-cli web snapshot --browser chrome
# e7 需替换为该浏览器最新快照中的实际 ref
xbot-cli web click e7 --browser chrome
```

### 新增指令集、应用开发规范 Skill

- 内置 `xbot-development-standards`，完整包含 13 个文件：规范入口、UI 元数据、应用与指令集参考资料、只读元数据检查器、52 项回归测试及验收/策略模板。
- `xbot-cli install --skills` 同时安装 `xbot-app-dev` 和 `xbot-development-standards`，支持当前工作区或 `--global` 用户目录；全部文件写入前统一检查冲突，覆盖仍需显式 `--yes`。
- 新增离线指南 `xbot-cli guide development-standards`。JSON 结果新增 `data.skills` 返回各 Skill 的 `name/path/files`，原 `data.path/files` 保持兼容。
- 明确普通应用与指令集的不同约定：普通应用由主流程进入主运行模块的 `main(args)`，不新增测试入口、测试函数或测试流程；正式默认值在流程参数中配置。指令集另行维护公开契约、中文面板、分组、启用状态和兼容性。
- 更新原有应用开发 Skill 的引用、CodeFlow 示例及流程组织说明，避免测试入口和代码默认值示例与新规范冲突。

```powershell
xbot-cli install --skills --json
xbot-cli guide development-standards
```

### 兼容与说明

- 未指定 `--browser` 时沿用原默认上下文；原 `browser` 别名及 `web open --mode` 保持兼容。`--dry-run` 仍离线预览，不启动浏览器。
- 自动启动仅用于显式指定浏览器的 `web open`；显式设置 `XBOT_WEB_PIPE`、使用 `cef` 或其他网页动作时不自动启动。选择浏览器后请重新采集快照，不跨浏览器复用 ref。
- DLL 查询适配器依赖影刀自带的 .NET 6 Windows Desktop 运行时，已在影刀 6.3.39 验证，不是稳定 SDK；升级影刀后可能需要重新适配。Firefox 的插件状态可查询，但目前不能通过 Web 管道操作。
- 附件提供 Windows x64 ZIP、同版 npm `.tgz` 和 `SHA256SUMS.txt`。完整中文说明与验证范围见 [0.9.2 更新说明](https://github.com/wn0x00/xbot-cli/blob/v0.9.2/docs/updates/2026-11-05-browser-development-standards.md)。

## [0.9.1](https://github.com/wn0x00/xbot-cli/compare/v0.9.0...v0.9.1) (2026-10-30)

### Added

- Return ShadowBot Python alongside supported web action results and snapshots. Ordinary DOM actions use semantic XPath; iframe actions use ordered `Selector.xpath.segments` with `web_page.find`. Text output is headed `影刀 Python：`; JSON exposes `data.python`, including dependencies, locator evidence, warnings and validation status. Use `--no-python` to disable generation independently of `--no-snapshot`.
- Add `xbot-cli web xpath <ref...>`: return up to five single-element alternatives, or shared similar-element rules for multiple refs. Reject incompatible element types or contexts; retain match counts and review warnings for ambiguous candidates.
- Generate ordered iframe XPath lists and open-ShadowRoot proposals, labeled as ShadowBot syntax requiring validation in ShadowBot. Explicitly refuse XPath and equivalent Python when the target or an outer context crosses a closed ShadowRoot.
- Preserve the complete snapshot element tree with clearer branch layout, refs, names and states. Filtering and pagination are explicit rather than silently hiding nodes.

### Fixed

- Keep refs bound to the selected browser tab across CLI invocations, including short-lived npm launchers; changing the active tab no longer silently redirects ref actions.
- Discover non-default ShadowBot installations from the running client, registry and known directories. Report the actual backend path, discovery source and targeted repair advice instead of blindly using the default path or only suggesting startup/login.
- Preserve successful web actions when code generation or the follow-up snapshot fails; do not replay an action to recover generated output.

### Upgrade notes

- Reattach with `web active` or open a page before using fresh refs. Browser bindings now live in `%LOCALAPPDATA%\xbot-cli\web-sessions`; independent-preview bindings are not imported.
- Generated code and candidates are proposals, not completed ShadowBot runtime verification (`runtime_verified: false`). iframe lists are Selector segments, not a single XPath for `find_by_xpath`; open ShadowRoot expressions must be tested in ShadowBot. Closed ShadowRoot elements cannot be used.
- Page-keyboard and arbitrary-script operations do not yet emit equivalent Python. Some pure open-ShadowRoot operations use explicitly labeled JavaScript synthetic-event adapters rather than trusted native input.
- Explicit `XBOT_SHELL_CLI` / `XBOT_LAUNCHER` overrides remain authoritative; an invalid override is reported instead of silently falling back.
- The bundled Skill remains v10 with updated Web and diagnostic guidance. See the [Chinese release notes](docs/updates/2026-10-30-web-python-xpath.md) for examples and verification scope.

## [0.9.0](https://github.com/wn0x00/xbot-cli/compare/v0.8.3...v0.9.0) (2026-10-29)

- Replace browser-use-mcp with Chrome Bridge named-pipe transport for all Playwright-style web commands, including navigation, element interaction, snapshots, and read-only evaluation.
- Add CDP trusted input, ARIA refs, on-demand browser engine initialization, multi-browser pipe discovery, bounded reads, and `XBOT_WEB_PIPE` selection.
- Preserve action/snapshot recovery contracts and structured errors, and add isolated named-pipe contract tests alongside real Chrome and ShadowBot Browser verification.
- Update browser documentation and Windows dependencies; Studio MCP behavior is unchanged.

### Upgrade notes

- Browser automation now requires Chrome, Edge, or ShadowBot Browser with a compatible ShadowBot extension and named pipe. Set `XBOT_WEB_PIPE` to select a pipe explicitly; pipe prefixes are not browser product identities.
- The legacy `--name` option is accepted for compatibility but no longer stores selectors in the element library.
- Raw browser compatibility is limited to `web_create`, `web_get_active`, `web_snapshot`, `web_action`, and `web_evaluate_playwright` implemented by Chrome Bridge.

## [0.8.3](https://github.com/wn0x00/xbot-cli/compare/v0.8.2...v0.8.3) (2026-10-23)

- Reorder root help: business commands (app, flow, task, web, win32, tool, wiki, oapi) come first, followed by discovery, diagnostics and self-management (schema, guide, install, status, doctor, version, update, help).
- Simplify the `oapi` summary line to describe the Open API surface: auth, apps, robots, dispatch and logs.

## [0.8.2](https://github.com/wn0x00/xbot-cli/compare/v0.8.1...v0.8.2) (2026-10-23)

- Keep only the `xbot-cli` entry point; the `xbot` shim is no longer created. A stray older native program earlier in PATH (for example a manually copied `xbot-cli.exe`) used to shadow the npm shim and diverge command output between `xbot` and `xbot-cli`.
- Add a `preinstall` cleanup that removes legacy `xbot` shims belonging to this package and quarantines conflicting `xbot-cli` programs outside the npm bin directory to `.bak`, so the command always resolves to the current install. Set `XBOT_CLI_SKIP_CLEANUP=1` to opt out.
- Documentation and built-in examples now consistently use `xbot-cli`.

## [0.8.1](https://github.com/wn0x00/xbot-cli/compare/v0.7.6...v0.8.1) (2026-10-23)

- Add `xbot-cli update`: the npm launcher checks the registry for the latest release and runs the global npm upgrade before the native process starts, since Windows cannot replace a running executable. `xbot-cli update --check` only reports whether a newer version exists.
- The native `update` subcommand keeps the command discoverable in help and schema; invoked on the bare executable it returns `UPDATE_REQUIRES_LAUNCHER` pointing at the npm entry point. The update notifier now recommends `xbot-cli update`.
- Rename the enterprise entry point to `xbot-cli oapi` (`platform` remains a compatibility alias). One-line login `xbot-cli oapi auth <AccessKeyId> <AccessKeySecret>` verifies and stores credentials locally; the token is cached, reused until expiry and refreshed automatically with the stored keys. `oapi auth logout` clears the current authorization; `XBOT_OAPI_*` environment variables take precedence and legacy `XBOT_PLATFORM_*` names keep working.
- Wrap the full Open API with friendly commands: `robot list/groups/detail`, `app list/detail/versions/flows/transfer/records`, `job start/stop/retry/list/status/logs`, `task start/stop`, `user list/create/modify/delete/reset-password` and the complete `queue` group. All 44 registered endpoints remain reachable through `oapi api call`; mutating operations require `--yes` and support offline `--dry-run` previews.

## [0.7.6](https://github.com/wn0x00/xbot-cli/compare/v0.7.5...v0.7.6) (2026-10-23)

- Fix command routing so application runs and diagnostics continue to use the existing client CLI by default. Enterprise `platform` API operations require explicit selection and never become an automatic fallback.
- Update help, schema, README and the bundled Agent Skill to describe `platform` as an optional enterprise entry point; add regression coverage for default routing.
- Deprecate 0.7.5 because of an issue in the newly added Open Platform API execution logic. Upgrade to 0.7.6.

## [0.7.5](https://github.com/wn0x00/xbot-cli/compare/v0.7.4...v0.7.5) (2026-10-23)

> Deprecated: the newly added Open Platform API execution logic had an issue. Upgrade to 0.7.6.

- Add the `platform` command group for the official enterprise Open API, independent of the local ShadowBot client. Bundle 68 documentation references and 44 endpoint contracts covering authentication, accounts, applications, robots, dispatch, logs, queues, files and run records.
- Add schedule history, task results, job status and paginated log queries for investigating dispatch failures. Support synchronous log search and bounded notify-and-poll queries that retain the request ID on timeout.
- Support environment-based API keys or access tokens and private-cloud HTTPS origins. Redact credentials and password fields, encode query/path parameters, preserve server error codes and pagination, and require confirmation for mutating endpoints.
- Add offline API discovery and schemas, a reusable platform troubleshooting guide, seven-day validation for run-record queries and multipart file uploads.
- Verify authentication, dispatch filters, cursor precision, log polling, timeout recovery, redaction, upload encoding and installed package resources with local HTTP fixtures. Live enterprise API permissions and production logs remain unverified.

## [0.7.4](https://github.com/wn0x00/xbot-cli/compare/v0.7.3...v0.7.4) (2026-10-22)

- Add Skill v10 Web and Windows modules, with Agent routing based on the failed call and its actual target. Embed and install all 38 Skill resources and expose the corresponding offline guides.
- Add ref-to-XPath generation using the weighted DOM generator and a hash-pinned, externally supplied ROBULA+ source. Verify that generated paths identify the original node; support segmented iframe/open Shadow paths within the documented limits.
- Add workflow-usage analysis and read-only repair proposals for single elements. Add ordinary-DOM collection contracts, dependent child locator checks, dense-page candidate screening and compatible old/new locator variants.
- Add an experimental Python UIA single-control repair helper and `win32 snapshot --hwnd --pid`. Keep native observation separate from ShadowBot selectors; preserve original assets and reject ambiguity, incomplete observation and unproven identities.
- Document real test results and remaining limits, including same-content node replacement, Windows collection repair and uncertain WeChat send results. These helpers are not an unattended repair service.
- Extend offline helper regressions and package verification to cover the complete installed Skill, current embedded guides and the Windows snapshot discovery contract. ROBULA+ source, UIA dependencies and business runtime data are not bundled.

## [0.7.3](https://github.com/wn0x00/xbot-cli/compare/v0.7.2...v0.7.3) (2026-10-21)

- The npm launcher now reminds interactive users when a newer release is available, printing a one-line upgrade hint to stderr without touching stdout or JSON output.
- The registry check runs at most once every 24 hours with a local cache, reminds at most once per new version, times out silently after one second, and stays off in CI. Set `XBOT_NO_UPDATE_NOTIFIER=1` to disable it completely.

## [0.7.2](https://github.com/wn0x00/xbot-cli/compare/v0.7.1...v0.7.2) (2026-10-20)

- Ship Agent Skill v9 with exploration, development, acceptance and maintenance modes; add task contracts, locator records, business evidence, action risk guidance, bounded waits and a minimal repair/regression workflow.
- Prefer verified XPath in VisualFlow and CodeFlow. Document element-library naming, configuration/business/test flow organization, English snake_case code variables, and compatibility checks for old and new elements that coexist.
- Install all 14 Skill resources, including the new references and descriptive templates. Verify complete content, isolated local/global installs, repeat installation and conflict-before-write behavior; validate the same resources through the packaged Windows executable.
- Browser automation still uses the shared active-page context; this release does not add multi-session isolation or an automatic template executor.

## [0.7.1](https://github.com/wn0x00/xbot-cli/compare/v0.7.0...v0.7.1) (2026-10-19)

- Show the actual backend error when a browser action fails; selector-storage messages no longer hide fill failures. Keep the complete response and call log in JSON while showing a concise error and snapshot guidance in text.
- Add offline `xbot version` and `xbot-cli version` commands, with the same JSON result as `--version`.

## [0.7.0](https://github.com/wn0x00/xbot-cli/compare/v0.6.1...v0.7.0) (2026-10-19)

- Add the `xbot` command and a `web` interface with direct element actions, keyboard input and navigation backed by ShadowBot; retain `xbot-cli` and `browser` aliases.
- Show page snapshots after successful web actions, preserve action success when a snapshot fails, and allow saving snapshot text without overwriting files.
- Fix browser commands reporting `MCP_BAD_RESPONSE` after a successful action when the service returns a numeric JSON-RPC ID such as `1.0` instead of `1`. JSON and SSE responses accept equivalent numeric IDs while rejecting unrelated or string IDs.
- Publish from manually pushed version tags, with a helper to synchronize npm and Rust versions.

### Upgrade notes

- Install `@guanzhu.me/xbot-cli@0.7.0` to receive these changes; `0.6.1` does not contain the response-ID fix or the `xbot web` interface.
- Existing `xbot-cli browser` command names remain supported. Open and navigation URLs now accept HTTP(S), bare domains (normalized to HTTPS), and `about:blank`; other schemes are rejected locally.
- High-level open, attach, navigation and element/keyboard commands fetch a snapshot after success. Use `--no-snapshot` when only the action result is needed; raw tool calls keep their existing behavior.

## [0.6.1](https://github.com/wn0x00/xbot-cli/compare/v0.6.0...v0.6.1) (2026-10-19)


### Bug Fixes

* **release:** automate trusted npm and GitHub publishing ([bd12480](https://github.com/wn0x00/xbot-cli/commit/bd12480b7d1325ca8658c2cf42735a790a40b98c))
