# 上游跟随说明

Flectar Mail Lite 基于 Flectar Mail（https://github.com/flectar/mail）精简，
非官方出品。源码放在 soft 仓库 `flectar-mail-lite/` 子目录；
mail 仓库（djbadboy-56959566-qq-com/mail）的 `lite` 分支保留作上游 fork 同步源。

## 跟随方式

1. 定期看上游 `flectar/mail` 的 `main` 有没有新提交。
2. 新提交先合进 mail 仓库的 `lite` 分支，冲突在这里解决，精简决定不丢
   （砍掉的功能不因合并恢复，默认主题绿 #22C55E 不变）。
3. 验证能编过后，把 `lite` 分支的源码同步到 soft 仓库 `flectar-mail-lite/`，
   在 soft 的 Actions 编 8 个免安装包，Release 只留最新版。
4. 每次同步在本文件下面的记录里加一行：日期、上游提交、新功能/修复、冲突处理。

## 记录

| 日期 | 上游提交 | 上游变化 | 冲突/处理 |
|---|---|---|---|
| 2026-12-15 | 60fe348（2026-12-15） | 基线：上游 main 当日最新，含 beta.1（2026-12-03）之后 882 个提交 | 第一阶段精简在此基线上完成 |
