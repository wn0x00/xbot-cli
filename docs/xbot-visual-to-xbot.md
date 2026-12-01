# 影刀公共 Flow 指令 → xbot Python 调用对应清单

完整对照表已纳入 [开发 Skill 的共享参考](../skills/xbot-activity-dev/references/xbot-visual-to-xbot.md)，开发与维护 Skill 均可使用，正文统一在该文件维护。

文档包含 416 项可视化指令、42 组索引、xbot / Python 调用方法、差异说明和公开接口签名。Flow 转 Code 时按原指令 `name` 或 `xbot_visual.*` function 检索，结合目标客户端核对参数与行为。

执行 `xbot-cli install --skills` 后，完整文档随包安装到 `.agents/skills/xbot-activity-dev/references/xbot-visual-to-xbot.md`，无需依赖本仓库的 `docs` 或 `backups` 目录。
