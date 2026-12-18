# Dj记事本 PROJECT_STATE.md

> 本文件是 Dj记事本的唯一状态基线。任务开始先读 `~/workspace/your_files/MUSE_GLOBAL_BASELINE.md` 第 0 节规则，再读本文件。
> 最后更新：2026-12-18

## 1. 基本信息

- App 名称：Dj记事本（按用户截图复刻「悟空记事本 V1.1」后由用户改名）
- 形态：Windows 单个 exe，免安装，笔记数据压缩保存在 exe 本体里
- 技术栈：原生 Win32 C++ 单文件源码 `src/main.cpp`，无第三方库；zig 交叉编译（见 build.sh / build.bat）
- 源码根目录（云端）：`~/workspace/dj-notepad-repo/dj-notepad`
- GitHub 仓库：djbadboy-56959566-qq-com/soft，目录 `dj-notepad/`；推送源码后由通用 workflow（.github/workflows/soft-release.yml）自动编译、发 Release、更新在线更新文件
- 在线更新：A版读取仓库 `dj-notepad/update/version.txt`，B版读取 `dj-notepad/update/version-b.txt`（版本号 / 下载地址 / SHA256），各自独立升级
- 联系方式（写在 About 里）：TG @djkyc
- 专用旁聊：悟空记事本--搜索 Windows 单个 exe 软件

## 2. 当前状态（2026-12-18）

- 本地源码版本：**V1.5.16**（A/B 同修：修复整个窗口有时一闪一闪——重绘只刷变化区域、高亮/切标签关重绘一次画完、内容不变不重复高亮、菜单不变不重建；样式不变），用户 2026-12-18 要求先测 A/B（用户日常用 B 版）再云构建，本地实测正常后发布到 soft 仓库，只保留最新 Release。V1.5.15 为双击整串选中、标签任意拖动换位、标签栏对齐不露半截。
- 发布规则（用户 2026-12-15 确认）：一个项目只保留一个最新版本 Release，旧版自动删除；exe 资产名带版本号和版本别，如 `DjNotepad-V1.5.4-A.exe` / `DjNotepad-V1.5.4-B.exe`，升版本时同步改 release.json 的 assets/update_asset。
- 已验证发布：V1.2 已发布到 soft 仓库 Release `dj-notepad-v1.2`，在线更新 version.txt 的 SHA256 与 Release exe 一致，验证通过。
- V1.3：加入.wkbak 导入后曾自动发布 Release，但当时 version.txt 停在 1.2（连续推送触发的自动发布互相冲突）。
- V1.4：已发布并验证。Release `dj-notepad-v1.4`，version.txt 为 1.4，SHA256 `4984658c4b75a17f13a7baf5e0a0916e6ed571979368928f9b493907ef04353e` 与 Release exe、本地构建三者一致（2026-12-15 验证）。main.cpp 过大时改用 push-files 快照推送成功。
- 发布经验：一次只推触发编译的源码文件，文档类文件提交设为不触发编译，避免多个自动发布互相冲突。

## 3. 已确认功能（勿回滚）

- 多标签记事：新建 / 重命名 / 复制 / 关闭 / 左右移动，Ctrl+Tab 切换
- 分类管理：新建 / 重命名 / 删除分类，标签归入分类，按分类筛选；分类菜单显示数量，标签显示分类标记，空分类有提示
- 代码编辑高亮、行号、米色底
- 编码切换 UTF-8 / GBK / UTF-16 LE / UTF-16 BE，导入文件自动识别编码
- 跨标签搜索（Ctrl+Shift+F），当前标签查找 / 替换（Ctrl+F / Ctrl+H）
- 导出 TXT / PDF（Ctrl+Shift+S）；导出全部标签
- 备份 / 恢复数据（.djbak，LZMS 最大压缩）；兼容导入悟空记事本.wkbak 备份（AES-128-CBC，密钥在原版程序内；用户未设全局密码）
- 标签密码与全局密码保护（PBKDF2 + ChaCha20 + HMAC 真加密，密码忘记无法恢复）
- 在线更新：帮助菜单「检查更新」，下载、校验 SHA256、保留笔记数据替换并重启；更新地址可在程序内改
- 关闭窗口 / 关机时自动保存；手动备份/恢复（每日自动备份已于 V1.5.5 按用户要求去掉）
- 链接点击打开、标签置顶、恢复关闭的标签（Ctrl+Shift+T）、到期提醒
- 默认不带「备忘」标签（用户明确不要；已有用户数据里的备忘不自动删除，用户手动关闭）

## 4.

- 数据保存格式与 exe 本体存储方式（改动会让用户已有笔记读不出来）
- 密码加密方案（PBKDF2 + ChaCha20 + HMAC）与.wkbak 解密兼容逻辑
- 在线更新的 version.txt 格式与默认更新地址（指向 soft 仓库）
- release.json 的版本读取方式（从 src/main.cpp 的 APP_VERSION_A 读版本号）

以上改动前必须单独向用户确认。

## 5. 已知问题 / 待验证

- .wkbak 导入已实测成功；大标签高亮卡死已在 V1.4.2 修复（超 5 万字跳过高亮）。
- exe 未做数字签名，首次运行 SmartScreen 需点「更多信息 → 仍要运行」，README 已说明。
- exe 放在只读目录时数据改存 AppData 兜底（已实现，勿删）。

## 6. 工作约定（本项目）

- 用户已授权：软件开发、上传、发布到 soft 仓库全自动执行，做完汇报；系统审批卡片仍需用户点确认。
- GitHub 只用官方 OAuth 连接，永不接受聊天里发的 token；workflow 文件 Muse 应用无权限写入，新增流水线需用户手动贴一次。
- 用户说「先汇报等确认」时，停下不编译不推送，先汇报。界面改动先出样式图，用户确认后再编译（2026-12-15 用户明确要求）。
- 每轮结束更新本文件 + CHANGELOG.md，并提交到 soft 仓库。
