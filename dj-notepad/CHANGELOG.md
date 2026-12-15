# Dj记事本 CHANGELOG

## V1.4 — 2026-12-15（已发布并验证）

- 去掉默认「备忘」标签，新用户首次打开只有「欢迎」标签
- 分类改进：菜单显示每个分类的标签数量、标签上显示分类标记、选到空分类时给出提示
- 新增：链接点击打开、标签置顶、Ctrl+Shift+T 恢复最近关闭的标签
- 新增：导出全部标签、每日自动备份（历史版本）、到期提醒
- 包含 V1.3 的 .wkbak 导入
- 状态：Release dj-notepad-v1.4 已发布，version.txt 已更新到 1.4，SHA256 与 Release exe 核对一致

## V1.3 — 2026-12-15

- 新增兼容导入悟空记事本 .wkbak 备份：文件 → 恢复数据可选 .wkbak，导入前弹窗确认覆盖
- 解析确认：.wkbak 为 AES-128-CBC 加密，密钥写死在原版程序内；用户备份含 9 个标签、3 个分类，可完整导入
- 状态：Release 曾自动发出，但在线更新 version.txt 当时停在 1.2（多次推送的自动发布冲突）

## V1.2 — 2026-12-15（已验证发布）

- 复刻版改名为 Dj记事本，发布到 GitHub djbadboy-56959566-qq-com/soft 仓库 dj-notepad/ 目录
- Release dj-notepad-v1.2 附 DjNotepad.exe；在线更新 version.txt 的 SHA256 与 Release exe 核对一致
- 功能：多标签 + 分类、代码高亮与行号、编码切换、跨标签搜索、导出 TXT/PDF、.djbak 备份恢复（LZMS 最大压缩）、标签与全局密码保护、在线更新、关闭自动保存
- 仓库通用自动发布流水线开通：工具目录放 release.json + build.sh，推送即自动编译发布
