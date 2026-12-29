# xbot-cli

面向 AI Agent 的影刀（ShadowBot）RPA 命令行工具。

[![npm 版本](https://img.shields.io/npm/v/%40guanzhu.me%2Fxbot-cli?label=npm&color=blue)](https://www.npmjs.com/package/@guanzhu.me/xbot-cli)
[![CI](https://github.com/wn0x00/xbot-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/wn0x00/xbot-cli/actions/workflows/ci.yml)
[![GitHub Release](https://img.shields.io/github/v/release/wn0x00/xbot-cli?label=release)](https://github.com/wn0x00/xbot-cli/releases/latest)
[![许可证](https://img.shields.io/badge/license-MIT-green)](LICENSE)

[在线文档](https://wn0x00.github.io/xbot-cli/) · [CLI 使用手册](docs/cli-reference.md) · [Skills 更新流程](docs/skills-updating.md) · [Issues](https://github.com/wn0x00/xbot-cli/issues) · [发布说明](docs/releasing.md)

**给 AI Agent 使用**（点击右上角复制，直接发给 Codex / Claude Code / Cursor 等任意 Agent）：

```text
请全局安装 npm install -g '@guanzhu.me/xbot-cli' 并在当前项目运行 xbot-cli install --skills --json 导入内置 Skill，先用 xbot-cli info --json 检查环境，再按 help / schema / --dry-run / --json 规范帮我操作影刀 RPA（发布、回收等高风险操作须先经我确认）。
```

## 核心特性

- **Agent 优先契约**：离线逐层 `help` / `schema`，统一 `--json` 信封与退出码，支持 `--dry-run` 预览、`--expect-app` 断言与 `--yes` 高风险确认。
- **应用与流程全周期**：自动兼容影刀 6.3 / 6.4 MCP，覆盖应用管理、`app exit`、流程源码与 In/Out 参数、静态检查运行及 `python package` 依赖管理。
- **Web 浏览器自动化**：驱动影刀插件，支持快照、`ref` 交互、XPath 与等价影刀 Python 代码生成。
- **Windows 桌面自动化**：窗口搜索、企微与影刀原生元素树激活、UIA 快照及基于实时控件校验的桌面交互。
- **企业开放平台（可选）**：`oapi` 支持 Windows DPAPI 加密保存凭据与自动刷新 Token，离线内置 44 个 Open API 契约。
- **元素库直接操作**：`selector create/update/delete/search` 默认操作当前应用，支持分组名称或 ID，自动采集定位与截图、保存并刷新编辑器；成功清理中间文件，每个应用保留最近 5 份 XML 备份，失败保留回执。
- **内置 Agent Skill**。npm 版和独立 EXE 都可离线阅读、安装和更新 CLI 手册、指令开发与指令维护三份 Skill。安装器默认保护本地修改。Skill 仅包含规范和流程，不安装代码模板或可执行辅助脚本。指令集中 `flow create <name> --kind code` 自动初始化业务/测试/main 和 In/Out 参数。开发维护保护已有编码、名称、开关及分组，并检查新增指令与参数的文案和面板。

## 安装与升级

**环境要求**：Windows x64、Node.js 22+（内置预编译原生可执行文件，无需安装 Rust）。

```powershell
npm install -g '@guanzhu.me/xbot-cli'
xbot-cli version
xbot-cli skills install --json        # 安装到当前项目 .agents/skills/，加 --global 安装到用户目录
```

升级或免安装试用：

```powershell
xbot-cli update                       # 升级到最新版本（--check 只检查不升级）
npx --yes --package '@guanzhu.me/xbot-cli' xbot-cli --help
```

升级 CLI 不会改动已安装的 Skill。在目标项目运行 `xbot-cli skills check --json` 检查差异，再用 `xbot-cli skills update --json` 更新。用户级安装在这两条命令上都加 `--global`。

旧命令 `install --skills` 仍可用。即使没有安装记录，只要目录里的文件名和内容与 0.14.0 官方版完全一致，就能正常更新。遇到本地改动或无法确认来源的不同版本，安装器会停止整批写入。确认替换时，`--force` 会先备份冲突目录。

若安装记录损坏，请检查并移开对应的 `.agents/xbot-cli-skills.json`，再运行 `skills check`。详见 [Skills 更新流程](docs/skills-updating.md)。

## 快速上手

```powershell
# 1. 环境诊断、应用与流程
xbot-cli info --json
xbot-cli app open <app-id> --json
xbot-cli flow verify <flow-id> --expect-app <app-id> --json
xbot-cli app exit --expect-app <app-id> --json
xbot-cli python package list --expect-app <app-id> --json

# 2. Web 自动化（支持 --browser edge / chrome 等）
xbot-cli web browser list --json
xbot-cli web open baidu.com --browser edge
xbot-cli web fill e4 "影刀 RPA" --browser edge
xbot-cli web xpath e4 --browser edge --json

# 3. Windows 桌面自动化
xbot-cli win32 list --title "企业微信"
xbot-cli win32 activate --hwnd <HWND> --pid <PID> --json
xbot-cli win32 snapshot --hwnd <HWND> --pid <PID> --format text

# 4. 企业开放平台 Open API（可选）
xbot-cli oapi auth login --ak <AccessKeyId> --sk-stdin
xbot-cli oapi robot list --json
xbot-cli oapi job start --app <appId> --robot <账号> --yes --json
```

裸调用 `xbot-cli` 或任意命令组可查看帮助，`xbot-cli help <path>` / `schema <path>` 查看详细参数契约。

## 文档

- [在线帮助文档（GitHub Pages）](https://wn0x00.github.io/xbot-cli/)：带全文搜索、目录导航与 Open API 速查
- [CLI 使用手册](docs/cli-reference.md)：完整命令、退出码、传参规范与常用环境变量
- [流程参数使用指南](docs/flow-parameters.md)：类型查询、批量增改删 JSON 示例与 6.3/6.4 差异
- [Windows 控件树激活指南](docs/windows-native-components.md)：企微内置适配、影刀原生激活与支持边界
- [发布与验包指南](docs/releasing.md) · [贡献指南](CONTRIBUTING.md) · [变更日志](CHANGELOG.md)

## 本地开发

```powershell
npm run build          # 编译 Rust release 并准备 npm 原生程序
npm test               # 运行 Rust / npm / Skill 全部自动化测试
npm run test:package   # 打包并在隔离环境验证 npm 安装
npm run docs:preview   # 本地预览 GitHub Pages 文档站点
```

## 许可

本项目基于 [MIT License](LICENSE) 开源。
