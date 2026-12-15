# CHANGELOG

## 2026-12-15
- 立项：确认 6 页样图、精简清单 A1-A11、新增 B1-B7、WebDAV 同步、翻译轮换池、主题色、2925 预设、账号排序与颜色规则。
- 拉取 fork 源码 main 60fe348（=上游当日最新），建 lite 分支开始第一阶段精简与编译。
- C 组拍板：C1-C5、C7-C9 全砍，C6 本地备份快照保留。
- 新增需求：支持在线更新（WebDAV 更新通道，品牌配置可切换）。
- 第一阶段改动完成并本地提交 lite 分支：GPU 默认关、A/C 组入口隐藏、语言只留简中+英文、国内邮箱预设（含 2925 仅收信）、默认主题绿 #22C55E、branding.rs 集中品牌+在线更新通道预留。官方对照编译按要求停止、缓存复用。本机主 crate rustc 超 6GB 内存上限 OOM（check 亦然），二进制大小未实测，待 GitHub Actions 编译实测。
- 改道公开：全搬 soft 仓库 `flectar-mail-lite/` 子目录，改名 Flectar Mail Lite（注明基于 Flectar Mail 精简、非官方），应用 ID com.flectar.mail.lite，更新通道切 soft Release；项目文档进仓库 docs/lite/；编译在 soft Actions 跑，成品放 soft Release 只留最新版。
- 2026-12-15/16 第一阶段编译发布：soft Actions 编出 8 个免安装包并实测大小（Win/Linux/mac 比官方 beta.1 小 1.5-1.9 MiB，Android/iOS 大 0.7 MiB 左右，基线更新所致）；Android 签名 APK 验签+模拟器 JNI 测试过；质量门默认测试套件全过。成品发 soft Release flectar-mail-lite-v0.1.0-beta.1，只留最新版。
