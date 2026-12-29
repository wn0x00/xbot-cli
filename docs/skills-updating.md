# Skills 更新流程

仓库 `skills/` 是三份 Skill 的唯一源码。构建时将 `xbot-cli`、`xbot-activity-dev`、`xbot-activity-fix` 嵌入 EXE。从 0.14.1 起，npm 包通过启动器调用同一程序，不再附带单独的 `skills/` 目录。两种安装方式都可以离线读取和安装内置版本。

## 使用者更新

升级 CLI 只更新程序。已安装的项目级和用户级文件分别保留在各自的目录中。

首次使用 npm 时运行 `npm install -g '@guanzhu.me/xbot-cli'`。已安装的用户可以在 PowerShell 中检查并升级。

```powershell
xbot-cli.cmd update --check
xbot-cli.cmd update
xbot-cli.cmd version --json
```

独立 EXE 用户下载对应版本的 Windows ZIP，替换程序。以下命令将 `xbot-cli.cmd` 换成 `xbot-cli.exe` 即可。

```powershell
# 无需先安装 Skill 即可查阅内置版本。JSON 正文在 data.content
xbot-cli.cmd skills list --json
xbot-cli.cmd skills read xbot-cli --json
xbot-cli.cmd skills read xbot-cli references/operations.md --json

# 项目级，在项目根目录执行，写入 .agents/skills/
xbot-cli.cmd skills install --json

# 用户级，写入 ~/.agents/skills/，与项目级按需选择
xbot-cli.cmd skills install --global --json
```

已有安装可先检查再更新。下面以用户级为例。更新项目级时，在对应项目根目录执行并去掉每条命令的 `--global`。

```powershell
xbot-cli.cmd skills check --global --json
xbot-cli.cmd skills update --global --dry-run --json
xbot-cli.cmd skills update --global --json
xbot-cli.cmd skills check --global --json
```

`skills check` 在 `data.skills[].status` 中分别报告三份 Skill 的状态。安装器用同一作用域的 `.agents/xbot-cli-skills.json` 记录已安装的官方内容摘要。

| 状态 | 含义 | 默认动作 |
| --- | --- | --- |
| `missing` | 整个 Skill 目录不存在 | 补齐 |
| `current` | 与内置内容相同 | 跳过 |
| `outdated` | 已识别的官方旧版，内容未被修改 | 更新 |
| `modified` | 相对安装记录改过、新增或删除了文件 | 停止整批写入 |
| `unmanaged` | 没有安装记录，且既不匹配内置版本也不匹配 0.14.0 官方版 | 停止整批写入 |

`skills install`、`skills update` 和兼容命令 `install --skills` 采用相同规则。只要有一项冲突，其他项也不会写入。`--yes` 不会绕过保护。`--dry-run` 只预览，不写入或迁移目录。

### 迁移旧版与保留定制

从 0.14.0 升级时，旧目录通常没有安装记录。安装器会逐份比对完整目录摘要，所有文件名和内容都与 0.14.0 官方版一致时即可正常迁移。与当前内置版本相同的显示 `current`，有新版的显示 `outdated`，两者都无需 `--force`。

如果安装记录损坏，检查会报错，安装和更新也会停止写入。请先检查报错指向的文件，将它移到其他位置留存，再用相同范围的 `skills check` 重新检查。项目级记录为 `.agents/xbot-cli-skills.json`，用户级为 `~/.agents/xbot-cli-skills.json`。只移动损坏的记录文件，保留 `skills/` 目录。失去记录后，无法识别的旧版本会显示 `unmanaged`。

遇到 `modified` 或 `unmanaged` 时，打开 `~/.agents/skills/<名称>/` 或项目的 `.agents/skills/<名称>/` 查看本地文件，对照 `skills read` 返回的内置内容。可将个性化规则放在单独的 Skill（例如 `~/.agents/skills/my-xbot-rules/SKILL.md`）或项目的 `AGENTS.md` 中，今后更新官方目录不会触及这些规则。

确定可以替换该范围内所有冲突目录后，先预览再执行。

```powershell
xbot-cli.cmd skills update --global --force --dry-run --json
xbot-cli.cmd skills update --global --force --json
```

`--force` 会先把冲突目录整体移到同一作用域的 `.agents/skill-backups/<批次>/` 再替换，写入失败时回滚。更早的旧名称目录 `xbot-app-dev`、`xbot-development-standards`、`xbot-cli-doc` 会在安装时自动归档。核对回执中的 `data.backups`，需要恢复定制时从备份中取回文件。完成后再运行 `skills check`，确认三份均为 `current`，并让 Agent 重新加载 Skill。

## 贡献者修改

1. 从最新 `main` 建分支，修改 `skills/` 中相应的 `SKILL.md`、根目录 `openai.yaml` 或 `references/*.md`。三份目录同级，引用须能在安装后解析。不加入可执行脚本、代码模板或 `agents/` 目录。
2. 首次运行 `npm ci --ignore-scripts`。每次修改 Skill 后运行 `npm run test:skill` 检查资源、相对链接和锚点，再运行 `npm run build` 刷新内置版本。
3. 在隔离测试项目中运行 `node C:/path/to/xbot-cli/bin/xbot-cli.cjs skills install --json`，将路径替换为本机仓库的绝对路径。核对三份目录和新增或删除的参考文件。回到仓库运行 `npm run test:package`，验证 npm 包和独立 EXE。离线验装不涵盖影刀真实业务。
4. 提交 PR，说明修改目的、影响的命令或规范、实际验证结果和未验证项。普通 Skill PR 不改版本号、不打 tag。维护者评审并 Squash 合并。

## 维护者发布

Skill 与 CLI 使用统一版本。按[发布说明](releasing.md)选择新版本，运行 `npm run release:version -- <version>`，更新 `CHANGELOG.md` 及必要文档。运行 `npm run check`、`npm test`、`npm run test:package`，核对两个渠道安装的内容与源码一致。

将发版提交合入 `main`，等该提交的 CI 通过后推送唯一的 `v<version>` tag。核对 `publish.yml`、npm 版本与 `dist.integrity`，以及 GitHub Release 的 `.tgz`、Windows ZIP、`SHA256SUMS.txt`。用公开发布包隔离验装，确认 CLI 版本和三份 Skill 的安装状态。

需要回退时，先备份现有 Skill 及安装记录，再在隔离目录验装目标旧版。0.14.0 等旧版重装会覆盖同名目录。修正已发布的内容需发布新版本，不覆盖原包或移动旧 tag。
