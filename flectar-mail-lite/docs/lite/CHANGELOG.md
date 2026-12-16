# CHANGELOG

## 2026-12-15
- 立项：确认 6 页样图、精简清单 A1-A11、新增 B1-B7、WebDAV 同步、翻译轮换池、主题色、2925 预设、账号排序与颜色规则。
- 拉取 fork 源码 main 60fe348（=上游当日最新），建 lite 分支开始第一阶段精简与编译。
- C 组拍板：C1-C5、C7-C9 全砍，C6 本地备份快照保留。
- 新增需求：支持在线更新（WebDAV 更新通道，品牌配置可切换）。
- 第一阶段改动完成并本地提交 lite 分支：GPU 默认关、A/C 组入口隐藏、语言只留简中+英文、国内邮箱预设（含 2925 仅收信）、默认主题绿 #22C55E、branding.rs 集中品牌+在线更新通道预留。官方对照编译按要求停止、缓存复用。本机主 crate rustc 超 6GB 内存上限 OOM（check 亦然），二进制大小未实测，待 GitHub Actions 编译实测。
- 改道公开：全搬 soft 仓库 `flectar-mail-lite/` 子目录，改名 Flectar Mail Lite（注明基于 Flectar Mail 精简、非官方），应用 ID com.flectar.mail.lite，更新通道切 soft Release；项目文档进仓库 docs/lite/；编译在 soft Actions 跑，成品放 soft Release 只留最新版。
- 2026-12-15/16 第一阶段编译发布：soft Actions 编出 8 个免安装包并实测大小（Win/Linux/mac 比官方 beta.1 小 1.5-1.9 MiB，Android/iOS 大 0.7 MiB 左右，基线更新所致）；Android 签名 APK 验签+模拟器 JNI 测试过；质量门默认测试套件全过。成品发 soft Release flectar-mail-lite-v0.1.0-beta.1，只留最新版。

## 2026-12-16
- 实机验收发现界面与样图不一致（统一收件箱/全部账户/配置文件分组还在、官方蓝、日历提醒、DeepL 等翻译选项残留），按样图改主界面：去统一收件箱与全部账户、账号手风琴展开文件夹、默认流行绿真正生效（含存量配置迁移）、验证码置顶卡、关键词到期/续期/账单置顶红标、全部已读/清理垃圾箱按钮、调色盘入口、2925 显示仅收信。
- 删除清单残留清理：配置文件分组入口、日历提醒设置块、设置里日历卡/账号日历/通讯录行/Profile 行、JMAP 添加按钮；翻译换免费轮换池 Bing→Edge→Google（失败自动换下一个，免钥匙）。
- 本次只编 Windows x64 免安装 ZIP 发布替换，其他平台下次补。
