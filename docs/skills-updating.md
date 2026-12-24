# Skills 更新流程

从 0.14.0 起，三份 Skill 的唯一源码位于仓库 `skills/`，随 `@guanzhu.me/xbot-cli` npm 包分发：`xbot-cli`、`xbot-activity-dev`、`xbot-activity-fix`。npm 版安装 Skill 时读取已安装包内的文件；独立 EXE 使用构建时内置的副本。安装过程不实时拉取 GitHub，也没有独立的 Skill 版本或发布渠道。

## 使用者更新

先升级 CLI，再在需要更新 Skill 的目标目录执行安装。PowerShell 可使用 `.cmd` 入口：

```powershell
xbot-cli.cmd update --check
xbot-cli.cmd update
xbot-cli.cmd version --json

# 在目标项目根目录执行，更新该项目的 .agents/skills/
xbot-cli.cmd install --skills --dry-run --json
xbot-cli.cmd install --skills --json

# 如果使用的是用户级 Skill，则另外更新 ~/.agents/skills/
xbot-cli.cmd install --skills --global --json
```

首次安装或需要固定版本时，使用 npm：

```powershell
npm install -g '@guanzhu.me/xbot-cli@0.14.0' --registry=https://registry.npmjs.org
```

更新 CLI 不会自动覆盖已安装的 Skill；项目级和用户级安装也互不替代，每个使用项目级 Skill 的项目都要单独运行安装。检查退出码为 0、JSON 中 `ok=true`，并核对返回的三份 Skill 名称、目标路径与文件清单。让 Agent 重新加载更新后的 Skill；若客户端只在启动时发现 Skill，则重新开启会话。

安装会整体替换这三份同名目录，删除其中已不再分发的文件。自定义内容应提前备份并移到独立 Skill 或项目规范中；正常更新不保留同名目录里的手工修改。旧名称目录迁移产生的备份不能当作本次同名覆盖的备份。

独立 EXE 用户下载对应版本的 Windows ZIP，替换程序后，在目标目录运行 `xbot-cli.exe install --skills --json`；这种分发方式不提供 npm 启动器的 `update` 命令。npm 包内的 `skills/` 缺失或损坏时应重新安装完整 npm 包，安装器会报错，不会静默安装旧的内置副本。

## 贡献者修改

1. 从最新 `main` 建分支，只修改 `skills/` 中相应的 `SKILL.md`、根目录 `openai.yaml` 或 `references/*.md`。三份目录同级，引用须能在安装后解析；不加入可执行脚本、代码模板或 `agents/` 目录。
2. 首次运行 `npm ci --ignore-scripts`、`npm run build`。之后仅修改 Skill 时，在隔离测试项目中用当前分支的启动器安装：

   ```powershell
   # 先切换到一个隔离测试项目；将路径替换为本机源码仓库的绝对路径
   node C:/path/to/xbot-cli/bin/xbot-cli.cjs install --skills --json
   ```

   安装读取仓库包内当前的 `skills/`，无需为每次文字修改重编 EXE。核对三份目录、引用与新增/删除的参考文件，并按需在 Agent 中验读。
3. 运行 `npm run test:skill`、`npm run test:package`。前者检查资源、相对链接与锚点；后者验收真实打包、隔离 npm 安装、项目级/用户级安装、损坏资源拒绝及独立 EXE 的离线安装。仅这些离线检查通过，不代表影刀真实业务已验证。
4. 提交 PR，说明修改目的、影响的命令/规范、实际验证结果和未验证项。普通 Skill PR 不改版本号、不打 tag；维护者评审并 Squash 合并。

`npm pack` 在同版本 EXE 和原生构建输入指纹匹配时可复用已有程序；缺少记录、源码变化或 EXE 变化会触发构建。复用时独立 EXE 的内置 Skill 仍是上次完整构建的内容，因此发布 Windows ZIP 前必须完整构建。

## 维护者发布

Skill 修改仍使用统一的 CLI/npm 版本发布，不能覆盖已经发布的同版本 npm 包或移动旧 tag。维护者按[发布说明](releasing.md)执行：

1. 合并通过评审的 PR，根据影响选择新版本，运行 `npm run release:version -- <version>`，更新 `CHANGELOG.md` 及必要文档。
2. 运行 `npm run check`、`npm test`、`npm run test:package`。完整构建刷新独立 EXE 的内置 Skill；验证 npm 包中的独立文件与源码一致。
3. 将发版提交合入 `main`，等该提交的 CI 通过，再创建并推送唯一的 `v<version>` tag。由 `publish.yml` 构建、验证并通过 OIDC 发布 npm，随后创建 GitHub Release。
4. 核对工作流成功、npm 版本与 `dist.integrity`，以及 Release 的 `.tgz`、Windows ZIP、`SHA256SUMS.txt` 三个附件；用公开发布包做隔离安装，确认 CLI 版本和三份 Skill 安装成功。版本说明提醒用户升级 CLI 后重新安装所用范围内的 Skill。

需要回退 Skill 时，安装已发布的旧版 CLI/npm 包，再在对应项目或用户范围重新执行 `install --skills`。如果当前版本内容需要修正，修复后发布新版本。
