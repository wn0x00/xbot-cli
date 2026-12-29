# 发布与验包指南

源码仓库为 [`wn0x00/xbot-cli`](https://github.com/wn0x00/xbot-cli)，npm 包为 [`@guanzhu.me/xbot-cli`](https://www.npmjs.com/package/@guanzhu.me/xbot-cli)（Windows x64 预编译可执行文件随包发布）。

## 发布渠道

| 渠道 | 说明 |
| --- | --- |
| [npmjs](https://www.npmjs.com/package/@guanzhu.me/xbot-cli) | 正式安装源：`npm install -g '@guanzhu.me/xbot-cli'`（通过 GitHub Actions OIDC Trusted Publishing 发布，无长期 `NPM_TOKEN`） |
| [GitHub Releases](https://github.com/wn0x00/xbot-cli/releases) | 自动附带 `CHANGELOG.md` 对应版本说明、`.tgz`、Windows `.zip` 与 `SHA256SUMS.txt` |

## 日常发版步骤

仅修改 Skill 也按统一版本发布。构建时将仓库 `skills/` 嵌入 EXE，npm 包不另带 `skills/` 目录。验包时核对 npm 启动器和独立 EXE 安装出的三份 Skill 与仓库源码一致。具体维护和用户更新步骤见 [Skills 更新流程](skills-updating.md)。

普通功能 PR 不改版本号；维护者决定发版时按以下步骤操作（以 `0.12.2` 为例）：

```powershell
# 1. 从最新 main 拉取发版分支并同步四个文件中的版本号
git switch main
git pull --ff-only origin main
git switch -c release/v0.12.2
npm run release:version -- 0.12.2
```

2. 编辑 `CHANGELOG.md`，在 `## Unreleased` 下新增 `## [0.12.2](...) (YYYY-MM-DD)` 章节（`publish.yml` 会直接提取该章节作为 GitHub Release 正文）。
3. 本地执行全量静态检查、测试与隔离安装验包：

```powershell
git diff --check
npm run check
npm test
npm run test:package
```

如本地已安装 `cargo-audit`，发版前再执行一次 `cargo audit` 确认锁定依赖无已知漏洞（CI 每周定时审计可能滞后一周）。

4. 提交仅包含 `Cargo.toml`、`Cargo.lock`、`package.json`、`package-lock.json`、`CHANGELOG.md` 的发版准备 PR，CI 通过后 Squash 合并到 `main`。
5. 回到本地同步 `main`，在该提交上创建并推送稳定版注释 tag（不推 `--tags`，不移动已发布 tag）：

```powershell
git switch main
git pull --ff-only origin main
git tag -a v0.12.2 -m 'Release v0.12.2'
git push origin v0.12.2
```

推送 tag 后自动触发 [.github/workflows/publish.yml](../.github/workflows/publish.yml)：校验 tag 与 `main` 祖先关系 → 构建并验包 → OIDC 发布到 npm → 创建 GitHub Release 并上传三个校验制品。

## OIDC Trusted Publisher 绑定要求

GitHub 仓库需保留名为 `npm` 的 Environment（仅允许 `v*` tag 部署），并在 npm 包设置中绑定如下信息（区分大小写）：

| 字段 | 值 |
| --- | --- |
| 包名 | `@guanzhu.me/xbot-cli` |
| GitHub owner / repository | `wn0x00/xbot-cli` |
| Workflow filename | `publish.yml` |
| Environment name | `npm` |

## 失败恢复

- 优先在 GitHub Actions 页面对失败 job 点击 **Re-run failed jobs**，复用同次构建产物。
- 重试逻辑具备幂等完整性校验：npm 或 Release 已存在且 SHA 校验一致时自动跳过，内容不一致则拒绝覆盖；若需改动代码，请发布新版本号，不要覆盖旧 tag。
