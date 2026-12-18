# Flectar Mail Lite — PROJECT_STATE

- 基线日期：2026-12-15
- 源码：`~/workspace/flectar-mail-lite/mail`，fork `djbadboy-56959566-qq-com/mail` main `60fe348`（= 上游 flectar/mail main，2026-12-15）
- 分支：`lite`（精简改动只进此分支，main 保持跟随上游）
- 定位：2026-12-15 改为公开版 Flectar Mail Lite（基于 Flectar Mail 精简、非官方），源码与成品全放 soft 仓库 `flectar-mail-lite/` 子目录，Release 只留最新版；mail 仓库 lite 分支保留作上游 fork 同步源。品牌集中 src/branding.rs
- 平台：只做免安装 8 包（Win x64/arm64 ZIP、macOS Apple/Intel ZIP、Linux x64/arm64 AppImage、Android arm64 APK、iOS 未签名 IPA）

## 已确认规格（2026-12-15 样图 6 页）
1. 主界面：账号按加入顺序、可拖动排序，同厂商同色系深浅；点账号展开文件夹（收件箱/星标/已发送/归档/垃圾邮件/回收站/草稿箱，官方彩色图标，只展开一个）；验证码置顶一键复制；到期关键词红标置顶；官方列表手感保留（大字母头像、今天/昨天/上周分组、悬停变化+快捷操作、点击过渡、未读蓝点、标签牌）；一键全部已读、清理垃圾箱；读信区翻译条+附件。
2. 写邮件：发件账号可选（仅收信账号不出现）、模板、翻译；无拼写、无 AI；定时发送、存草稿。
3. 添加账号：QQ/163/126/新浪/2925/Gmail/Outlook-Hotmail/自建域名预设，填授权码自动配服务器；2925 默认关闭发件仅收信；自建域名跟官方；高级可开每账号代理。
4. 账号设置：授权码、IMAP/SMTP、发件开关、账号颜色；TG/微信推送、附件自动下载、关键词置顶、代理、纯文字签名开关（每账号单独）。
5. 全局设置：WebDAV 坚果云主 https://dav.jianguoyun.com/dav/ + TeraCloud 备 https://higa.teracloud.jp/dav/（加密同步账号/设置，两边写读最新）；翻译轮换池 Bing ttranslatev3 → Edge translatetext → Google gtx；TG/微信推送凭据；附件目录；关键词；自启托盘；远程图片。
6. Theme Color：取色板+色相+HEX+预设，默认流行绿 #22C55E，全界面跟色，WebDAV 同步；账号色点/到期红标不跟。

## 精简清单
- A1-A11 全砍：日历/CalDAV、通讯录/CardDAV、文件浏览、AI/agent、拼写、PDF 预览、OpenPGP、官方跨设备同步、GPU 渲染（CPU only）、多语言（只留简中+英文）、导入。
- C 组已拍板（2026-12-15 15:44）：C1 配置文件、C2 自动回复、C3 大附件转链接、C4 已读回执、C5 官方更新检查、C7 布局切换、C8 JMAP、C9 模板变量/签名图片全砍；C6 本地备份快照保留（POP3/本地邮件快照+同步回滚底）。B4 每账号代理、B7 批量已读官方已有，只摆明入口+补清理垃圾箱。
- 两阶段：先隐藏入口+停后台同步+GPU 关+语言精简，实测大小，再决定深砍核心（保上游合并容易）。
- 上游跟随：定期合并上游到 lite，仓库内中文文档记录上游日期/提交/新功能/冲突。

## 当前状态
- 2026-12-15 15:38 用户批准开工，15:39 确认继续编。
- 本机无 cargo，需装 Rust 1.95（edition 2024）；内存 8GB，编译限并行。
- 推送：用组织成员账号经 GitHub API 推送，不在仓库或文档里写任何凭据。
- 在线更新（2026-12-15 用户补充）：Lite 自有在线更新，砍的只是官方更新检查。公开版走 soft 仓库 GitHub Release 更新通道（品牌配置已切换），查版本→下载免安装包→替换、数据保留，第二阶段实现。全局设置加自动检查开关+立即检查。

## 第一阶段实施记录（2026-12-15）
- 环境：rustup stable 1.100.1 装 ~/.cargo；Linux 依赖按 .github/actions/linux-build-setup 装齐。
- 官方原版对照编译按用户要求中途停止（已编 629 个 crate，target 缓存 2.7G 保留复用，现 4.2G）；大小对照改用官方已发布包（Win x64 ZIP 61.1MiB 等）。
- lite 分支已改（27 文件，含删 10 个语言目录约 14 万行翻译）：
  - GPU 默认关（default features 只留 remote-content，gpu-renderer 改 opt-in）。
  - 隐藏入口：导航日历/文件/通讯录；设置 Sync/Contacts/AI/Agents/Services 分区；大附件转链接卡；导入按钮（导出/备份保留，C6 不动）；账号页 OpenPGP/自动回复标签；配置文件卡；JMAP 按钮；AI 总结菜单；布局切换；已读回执；拼写开关。PDF 预览改为提示下载本地看。
  - 语言只留 en + zh_Hans（删 da/de/es/fr/it/ja/nl/pt_BR/ru/tr，改 UI_LANGUAGES 及相关测试、number_format 数组长度）。
  - 国内预设顺官方 suggested_mail_transport 机制加：QQ/foxmail、163、126、新浪（sina.com/.cn）IMAP 993 + SMTP 465；2925 IMAP 993、SMTP 主机留空=仅收信（官方 receive-only 机制，smtp.2925.com:465 可手动填）；含单元测试。
  - 主题默认绿：green 色板主色改 #22C55E，default_theme_preset 改 green，相关测试同步（注：白字在 #22C55E 上对比度可能低于 theme.rs 的 WCAG AA 4.5 断言，该测试未跑通验证，待 CI 确认）。
  - 品牌集中：新增 src/branding.rs（APP_NAME/APP_ID/APP_SLUG + update channel 预留 webdav/地址/开关，默认关）；XDG app id、窗口标题、关于页已接。未集中：打包脚本/图标/autostart/默认邮件应用/agents 里的 app id，第二阶段打包时处理。
  - C9 模板变量/签名图片未单独隐藏；后台模块（日历/通讯录/同步/AI）只藏入口、未深删、未证停后台同步。
- 编译结果：本机编不出主 crate——flectar-mail lib 单个 rustc 内存超 6GB cell 上限，jobs=1、codegen-units 16/64、opt-level 0/1、cargo check 四种都 OOM SIGKILL（核心 crate 与全部依赖已编过，Slint UI 编译已过，修掉拼写行注释吃元素、语言数组长度两处真错误）。Lite 二进制大小未实测，禁止估算。下一步：推 lite 分支到 fork，用 GitHub Actions（16GB）编 8 包并实测大小。
- 测试：主 crate 测试本机编不了未跑；core 子集见 CHANGELOG。
- 2026-12-15 晚：lite 分支已推 mail 仓库；用户改主意全搬 soft 仓库公开，改名 Flectar Mail Lite，编译改在 soft Actions，成品放 soft Release 只留最新版。

## 第一阶段编译与发布结果（2026-12-15 至 12-16）
- 源码：soft 仓库 `flectar-mail-lite/` 子目录；mail 仓库 `lite` 分支保留作上游同步源。品牌名 Flectar Mail Lite（用户 2026-12-15 18:15 明确不改名）。
- 编译：soft Actions workflow `flectar-mail-lite.yml`（手动触发，可选平台；rust-cache 已配子目录 workspace，增量复用）。
  - Windows/Linux：run 49527987048 成功（preflight、Win x64/arm64、Linux x64/arm64）。
  - macOS/iOS：run 49585586223 成功（mac Apple/Intel、iOS 未签名 IPA）。
  - Android：run 49658819553 成功（签名 APK、验签、模拟器 JNI 测试全过）。
  - 质量门：mail run 49635803822 Format/lint/默认测试套件全过；其余 job 全过，仅 Lint macOS/iOS 被 chooser 取消。
- 实测包大小（对照官方 beta.1）：
  - Windows x64 ZIP 59.50 MiB（官方 61.1）；arm64 54.97（56.7）
  - macOS arm64 ZIP 48.96（50.5）；x64 53.58（55.2）
  - Linux x64 AppImage 52.97（54.9）；arm64 50.57（52.4）
  - Android arm64 APK 52.64（51.9，大 0.74；基线是 beta.1 后 882 提交的 main，非同基线）
  - iOS arm64 IPA 48.66（47.9，大 0.76；同上）
- 成品：soft Release `flectar-mail-lite-v0.1.0-beta.1`（只留最新版，8 个免安装包，上传 run 49667607174）。
  https://github.com/djbadboy-56959566-qq-com/soft/releases/tag/flectar-mail-lite-v0.1.0-beta.1
- 签名：Android 自有密钥签名（密钥只在 soft 仓库 Secrets，证书指纹钉在 platform/android/），可直接安装，包名 com.flectar.mail.lite 与官方并存。Windows 未代码签名（SmartScreen 可能提示）；macOS ad-hoc 签名未公证（右键打开）；Linux AppImage 未签名； iOS 未签名 IPA 只能侧载。
- 未验证/第二阶段：后台模块只藏入口未深删、后台同步是否真停未证；C9 模板变量/签名图片未单独隐藏；WebDAV 同步、翻译轮换池、TG/微信推送、验证码置顶、关键词置顶、附件自动下载、全部已读按钮+清理垃圾箱、Theme Color 完整取色器、在线更新、账号拖动排序均未做；图标/desktop 文件名仍官方；pdfium 仍打包。

## 2026-12-16 界面对样图
- 主界面按样图：无统一收件箱/全部账户/配置文件分组，账号按加入顺序、点账号手风琴展开其文件夹，启动进第一个账号收件箱；默认流行绿 #22C55E（存量 "default" 蓝配置启动时映射为绿）；验证码置顶卡一键复制；关键词到期/续期/账单置顶红标；全部已读/清理垃圾箱按钮；调色盘入口进设置外观（取色板+色相+HEX+预设官方已有）；2925 显示仅收信。
- 翻译：免费轮换池 Bing ttranslatev3→Edge translatetext→Google gtx，失败自动换下一个，免选服务免钥匙。2026-12-16 真实接口实测：Edge 通；Bing 修 data-iid 取值与 POST 域名（www 通，cn 301 空 body）；Google 本机数据中心 IP 429（已知）。读信区右键「翻译」选中译选中/未选中译整封，AI 入口残留已清；设置「翻译为」下拉 init 刷新修复，默认简体中文可选并保存。
- 删除残留审计：日历/通讯录/文件/AI/拼写/PDF/OpenPGP/官方同步/导入/自动回复/大附件转链接/已读回执/官方更新/JMAP/布局切换/配置文件入口均已隐藏或删除；签名页签保留（纯文字签名，图片入口未单独核）；后台模块仍只藏入口未深删。
- 本次只发 Windows x64 免安装 ZIP，其他平台旧包随旧版删除、下次补。账号拖动排序在设置-账号里已有（拖动保存），侧边栏内拖动未做。

## 2026-12-16 界面第二棒
- 账号展开/收缩切换、侧边栏添加账户入口、侧边栏拖动排序（与设置共用保存）、同厂商色系深浅（改过的颜色优先）、国内预设芯片（设置+首次运行）、2925 填充发信开关修复、账号代理入口说明、拼写真正关闭、主题重置回绿、C9 签名图片/模板变量隐藏。详见 CHANGELOG 2026-12-16 末条。
- 预留未做（第三棒）：WebDAV 状态行（侧边栏添加账户按钮上方）、附件自动下载提示（读信区附件标题下）、WebDAV 同步/TG/微信推送/在线更新。设置入口现存：通用/账户/规则/翻译/通知/快捷键/存储/网络/关于（同步页仍隐藏）。
- 验证：Slint 独立编译过、账号色测试 2 过；主 crate 未编（本机 OOM），拖动/收缩等交互未实机验证。

## 2026-12-16 后端第三棒
- WebDAV 同步：全局设置-系统新增四卡（WebDAV/推送/附件/关键词与更新）。主坚果云+备 TeraCloud+自定义，每处账号+应用密码，可选专用同步密码（留空用主应用密码派生）。文件 `flectar-mail-lite/sync.json`，AES-256-GCM 加密，PBKDF2-HMAC-SHA256 210k 轮派生（ring，无新依赖）；同步账号（含授权码/代理密码，加密内）/设置/模板/规则/主题色/账号顺序与颜色，邮件不同步；本机 WebDAV/TG/微信凭据与附件目录不进 payload。两边都写、读最新：信封带 version+updatedAtMs+deviceId，每轮读全部服务器取最新，冲突时改动较新者整包胜（相等远端胜），应用/推送后写回全部服务器修复过时备份。启动自动拉、60 秒哈希轮询防抖推、立即同步按钮；侧边栏添加账户按钮上方状态行真实显示未配置/同步中/已同步时间/失败原因。OAuth 账号只同步配置，另一台需重新登录并在状态里提示。
- 推送：TG Bot Token+Chat ID、微信 WXPush（地址已带 ?token= 原样 POST；地址与 token 分开填则拼 ?token= 且 body 带 token，兼容读任一位置的服务器），内容含账号/发件人/主题/验证码/关键词；每账号推TG/推微信开关，只推验证码或关键词选项，测试推送按钮。钩 CoreEvent::MailNew，只推新到达，message id 去重。
- 代理：账号卡内直接显示跟随全局/直连/自有 SOCKS5·HTTP（复用 Network 编辑器），添加/编辑账号高级区真设置并落到该账号，代理密码进钥匙串。
- 附件：全局目录（空=D:\Mail附件\，非 Windows 为 ~/Mail附件）+按账号子文件夹+每账号开关；新邮件真实附件自动落盘，同名加序号不覆盖；读信区附件标题下显示已自动下载到哪。下载记录存 data/lite-state.json（无密钥）。
- 在线更新：soft Release（tag 前缀 flectar-mail-lite-），自动检查（启动+开关）/立即检查/下载并更新；Windows ZIP 解压校验含 exe 后脚本等进程退出、旧 exe 留 .bak、覆盖替换保留数据、重启，失败提示手动下载。版本号不变判定：Release 版本更高，或同版本 ZIP 上传时间晚于构建戳+30 分钟；已安装的 asset 时间记入 lite-state.json 防反复提示。第四棒 workflow 必须注入 FLECTAR_LITE_BUILD_STAMP（Unix 毫秒），否则旧构建首次可能提示更新到同构建一次。
- 账号卡补齐：推TG/推微信/附件自动下载/关键词置顶开关、账号颜色圆点（+恢复厂商色）、代理明摆；关键词全局可改并按账号开关置顶。
- 验证：core lite 单测 7 过（独立 harness 跑同一文件；core 全 crate 本机 OOM），Slint 全图独立编译过。未实测：真实坚果云/TeraCloud 同步、真实 TG/微信推送、真实新邮件附件落盘、Windows 一键替换/回滚、主 crate 完整编译（第四棒 Actions）。

## 2026-12-16 第四棒编译发布（全部剩余项 Windows 版）
- 三棒源码已推 mail lite 分支并同步 soft `flectar-mail-lite/`；workflow 已注入 FLECTAR_LITE_BUILD_STAMP（构建时 Unix 毫秒）。
- 编译四轮：run 49736384832 失败 5 错（AccountDragApi 未从 app.slint 导出、HashSet::new 进 static、watcher 少 &）批量修；run 49739197230 失败 1 错（core Arc 被 spawn 闭包 move 后再用）clone 修；run 49741697548 成功，但发现构建戳到 ZIP 上传约 59 分钟超过在线更新 30 分钟 slack、装上会提示更新到自己一次，slack 改 3 小时重编；run 49750302004 成功（preflight+Windows x64，其他平台按要求跳过），包内含 flectar-mail.exe+pdfium.dll，zip 完整性验过。
- 发布：删旧 Release+标签重建，只留最新 Lite 版；资产经 upload workflow run 49759624130 上传（本机直传 uploads.github.com 401，凭据未注册该 host，沿用既有 upload workflow）。Release flectar-mail-lite-v0.1.0-beta.1 只有 Windows x64 ZIP 62,818,244 B（59.91 MiB，上版 59.25），下载链接 HEAD 200 且 Content-Length 一致。未签名，SmartScreen 仍要运行。
- 说明 plain language：用法+逐项新增/修复（右键翻译、账号收缩、添加账号入口、侧边栏拖动、同厂商色系、翻译下拉、WebDAV 同步、TG/微信推送、每账号代理、附件自动下载、在线更新），写明只有 Windows 包、WebDAV/TG/微信需填自己凭据；无构建信息/哈希。
- 未实测（需用户实机）：真实坚果云/TeraCloud WebDAV 同步、真实 TG/微信推送、真实新邮件附件自动落盘、在线更新一键替换/回滚、侧边栏拖动/收缩等交互手感。后台模块仍只藏入口未深删、后台同步是否真停未证。

## 第五棒（2026-12-16 晚，用户批准样图）
- 7 项：同厂商同色+深浅渐变核对（手动改色优先）；分组 C/B/A 列表残留彻底隐藏；全中文化（153 条缺译补+15 条 fuzzy 错译修）；窗口标题 Flectar Mail Lite 0.1.0-beta.1、标签「邮箱地址 · 文件夹名」；设置-账户小卡网格一排 3 个同厂商排一起（点卡展开设置、拖柄排序）；国内预设 6 框等宽；WebDAV 挪设置-常规顶部。
- 编译：soft run 49773638105 成功，总约 55 分钟，rust-cache 全命中（814MB）但主 crate 重编 51 分 35 秒；包 59.95 MiB（62,862,921 B），upload run 49783907457 替换资产，Release 只留 Windows ZIP。源码 soft fe342ba3、mail lite 6d9d1246。
- 未实测：小卡网格/拖动/标签/中文/WebDAV 位置待用户实机；真实 WebDAV/TG/微信/附件落盘/在线更新替换仍待凭据实机。

## 基线（2026-12-16 用户强调：全部要求以此为准，交付前逐项审计）
1. 样图 6 页：主界面（无统一收件箱、点账号展开文件夹、验证码置顶、到期红标、全部已读/清理垃圾箱、添加账号入口、WebDAV 状态行）/写邮件（发件可选、仅收信不出现、模板、翻译、无拼写无 AI）/添加账号（国内预设+授权码+高级代理）/账号设置（每账号开关/颜色/代理/纯文字签名）/全局设置（WebDAV、翻译池、推送凭据、附件目录、关键词、托盘自启、远程图片、在线更新）/主题色（取色板+色相+HEX+预设，默认绿 #22C55E，全界面跟色，账号色点/红标不跟）。
2. 删除 A1-A11：日历/通讯录/文件/AI/拼写/PDF/OpenPGP/官方同步/GPU/多语言（简中+英文）/导入。C1-C5、C7-C9 砍（配置文件分组、自动回复、大附件转链接、已读回执、官方更新、布局切换、JMAP、模板变量/签名图片），C6 本地备份快照保留。
3. 新增 B1-B7：验证码一键复制、国内预设（QQ/163/126/新浪/2925 仅收信）、TG/微信推送、每账号代理、关键词置顶、附件自动下载、全部已读+清理垃圾箱。翻译 Bing→Edge→Google 免费轮换池，右键翻译。
4. WebDAV 同步在设置「存储」页，可收缩（标题行+状态常显，点开填），默认主坚果云 https://dav.jianguoyun.com/dav/、备 TeraCloud https://higa.teracloud.jp/dav/，自定义保留，加密同步，两边写读最新。
5. 设置页滚动条加宽好拖（12px 自绘拇指，可拖动）。
6. 设置-账户账号恢复原来列表（不要小卡网格），只去分组 C/B/A，其他保留：同厂商同色深浅渐变（手动改色优先）、拖动排序、仅收信标、点账号展开设置。
7. 添加账号国内预设 6 框统一等宽等高（固定等分宽度，不随文字长短），整齐两行一排 3 个。
8. 托盘 4 项在设置-常规→System→系统集成卡（置于该页顶部）：显示托盘图标、关闭时最小化到托盘、自动启动、启动时最小化到托盘，全中文；桌面平台按系统能力（移动端无托盘/自启）。
9. 顶栏右侧常显「Flectar Mail Lite 0.1.0-beta.1」（桌面顶栏，调色盘按钮左侧）；窗口标题同名；顶部标签显示「邮箱地址 · 文件夹名」。
10. 全中文界面（简中），英文残留补齐。
11. 在线更新：soft Release，自动检查+立即检查+一键替换保留数据。
12. 8 包免安装功能一致（同一源码同一功能集）：Win x64/arm64 ZIP、macOS arm64/x64 ZIP、Linux x64/arm64 AppImage、Android arm64 APK（自有密钥签名可直接安装）、iOS arm64 IPA（未签名侧载）。平台差异仅签名/安装方式与系统能力（托盘/自启桌面独有，移动端无；在线更新一键替换 Windows 实现，其他平台查到新版提示手动下载）。Release 只留最新版。
- 同厂商识别按邮箱域名：自建域名同域名算同厂商（如 aff@v.cd 与 djcf@v.cd 同色系深浅渐变，第一个深第二个浅）；旧配置文件分组色不得覆盖厂商色（C1 已砍）；手动改色不被覆盖。
- 顶栏名称+版本位置：顶栏右侧、调色盘按钮左侧、窗口最小化/最大化/关闭按钮前面，常显「Flectar Mail Lite 0.1.0-beta.1」固定宽度药丸底，窄窗口优先保留不被挤掉/隐藏（z 层在标签条之上）。

## 逐页模拟确认基线（2026-12-16 20:59 用户下令生产打包，一页一个菜单改、不要混页）
1. 主页：顶栏右上顺序「Flectar Mail Lite 0.1.0-beta.1」在前面、Ⓓ（主题色入口）在后面、再后面最小化/最大化/关闭；点 Ⓓ 开主题色；悬停动画/源码图标/列表手感保留；标签「账号 · 文件夹」；验证码置顶、到期红标、全部标为已读/清空回收站、＋添加账户、WebDAV 状态行。
2. 常规：外观/阅读/撰写/System 四页签源码结构，Appearance 显示中文「外观」，功能图标全保留，只去分组；托盘 4 项在 System 全中文；阅读页统一收件箱行删除；主题色保持源码效果默认绿。
3. 账户：如截图只去 C/B/A 分组，添加 Gmail/Outlook/邮件账户、国内邮箱 6 框等宽等高两行、账号列表拖动/编辑/删除/刷新/展开、OAuth 配置；同厂商/同域名同色深浅渐变。
4. 规则：原样不动。5. 翻译：按截图，轮换池 Bing→Edge→Google，「翻译为」下拉默认简体中文，右键翻译。
6. 通知：原通知卡 + TG/微信推送卡（在通知页），微信地址自建/第三方可填；去掉「只推验证码和关键词」开关及过滤，新邮件都推；无日历提醒。
7. 快捷键：全中文（单键快捷键/标记已读或未读/加星标或取消星标等）。
8. 存储：WebDAV 卡在上、本地存储在下，可收缩；下拉坚果云/InfiniCLOUD（地址 https://higa.teracloud.jp/dav/，名字必须 InfiniCLOUD 不是 TeraCloud）/自建；备份到 WebDAV/测试连接/从 WebDAV 恢复三按钮，按钮绿色不许红色；跨版本同步（下拉形态与自动同步引擎并存：填好的每处都写、读最新）；数据库快照/迁移账户配置保留。
9. 网络：按截图源码（连接方式系统设置/不使用代理/此代理、每账号、按流量计费暂停下载）。
10. 关于：源码原样 + 在线更新卡（自动检查开关+立即检查更新），走加速 gh-proxy→ghfast→直连，自动覆盖保留数据。
11. 添加账号：账户里入口，连接邮件账户对话框和源码一样，国内预设授权码自动填服务器，2925 仅收信。
12. 写邮件：默认发件账号为空自己选择（未选发送时提示选），2925 不进发件列表，其余源码形态。
13. 全局：所有滚动条稍加宽 12px、颜色不动；按钮绿色主题；图标源码原样；全中文。

## 体积最小化基线（2026-12-16 21:00 用户指令，8 包都做）
- release profile：opt-level="z"、lto="fat"、codegen-units=1、strip="symbols"、debug=false、incremental=false。
- panic 保持 unwind：渲染器多处 catch_unwind，panic="abort" 不兼容，不采用（评估结论）。
- 已砍模块不进包：GPU/AI/日历等入口已藏且不编默认 feature；PDF 预览已砍，Windows 包不再带 pdfium.dll（workflow 去 staging 与 PDF 预览测试步）。
- 压缩最高：Windows ZIP CompressionLevel Optimal、Linux AppImage --comp zstd（appimagetool 的 mksquashfs 只支持 zstd，xz 实测失败）；macOS/Android/iOS 按各自打包工具默认（签名后不可再压）。
- 不砍功能、不破坏签名/安装/在线更新覆盖；逐包报优化前后 MiB 与实际采用项，说明编译时间与体积权衡（fat LTO+z 编译更久、链接内存更高，靠 CI swap 与缓存）。

## 2026-12-17 八包发布结果（逐页改动+体积最小化）
- 8 包已发布 soft Release Flectar-Mail-Lite-v0.1.0（tag flectar-mail-lite-v0.1.0，2026-12-17 由 flectar-mail-lite-v0.1.0-beta.1 改名，旧 tag 已删），只留最新 Lite 版，旧 Windows 单包已被 8 包替换。
  https://github.com/djbadboy-56959566-qq-com/soft/releases/tag/flectar-mail-lite-v0.1.0
- 体积（优化前→后 MiB）：Win x64 59.95→37.10、Win arm64 54.97→35.36、mac arm64 48.96→33.78、mac x64 53.58→36.44、Linux x64 52.97→38.17、Linux arm64 50.57→37.17、Android 52.64→39.09、iOS 48.66→34.39。采用项：桌面/Android opt-level=z+fat LTO+codegen-units=1+strip+debug=false，iOS 去调试信息，Windows ZIP 最高压缩且不带 pdfium.dll，Linux AppImage zstd 压缩；panic 保持 unwind（catch_unwind 不兼容 abort）。代价：编译明显变久（mac/iOS 单包 2-3 小时级），换体积约减三成。
- 构建 run：Win/mac x64 49805212567、Linux 49824451233、Android 49839524500、iOS 49876610848、mac arm64 49908240732；发布 upload run 49936093126。mac arm64 排队多次被取消，最终单独跑成。
- 签名：Android 自有密钥签名+验签+模拟器 JNI 测试过；Windows 未签名；macOS ad-hoc 未公证；Linux 未签名； iOS 未签名侧载。
- 未实测（需实机）：WebDAV 备份/测试/恢复与同步、TG/微信真实推送、附件自动下载、在线更新加速下载与覆盖替换、拖动/收缩/右键翻译手感、opt-z 运行流畅度。

## 发布命名与后续基线（2026-12-17 用户指令）
- 当前发布名：Flectar-Mail-Lite-v0.1.0；tag 保持小写 flectar-mail-lite-v0.1.0——在线更新代码按小写前缀 `flectar-mail-lite-` 识别 Lite 发布（branding.rs TAG_PREFIX，strip_prefix 大小写敏感），tag 用大写会让已装版本查不到更新，故标题大写、tag 小写。
- 下次编译：版本号用正式版三段版本号（不再 beta 形式，具体号待用户确认，不要自行假设），顶栏名字后与关于页「版本」显示跟着发布版本号走，Release 名同步。
- 每次发布带上最初第一版精简版 OEM 存档包 `OEM-flectar-mail-lite-v0.10-B.7z`（39.7 MB，用户已上传到当前 Release；这是“只留最新版”的例外，不删；网页上传单文件限 25MB，OEM 包走 Release 附件上传）。

## 下次编译必修 4 处 bug（2026-12-17 用户实机截图发现，已确认进基线）
1. 写邮件报 `account-1` 红字：默认发件为空时加载不存在的 account-1 偏好，选了 QQ 发件账号红字仍在、偏好没加载。修法：没选发件账号时不加载、不报错；选了重新加载该账号偏好并清掉红字。
2. 设置-常规页签 `System` 没变中文，改「系统」（外观/阅读/撰写/系统四页签全中文）。
3. 存储页 WebDAV 备份/同步行右边加展开图标 ⌄（展开变 ⌃），样式已贴用户看过。
4. 设置-账户页标题下面大块空白，添加账号和账号列表被顶到下面；内容往上移紧跟标题，不留空块，样式已贴用户看过。注：截图左边菜单重复是长截图拼接，不是程序问题，不修。

## v0.1.1 发布结果（2026-12-17）
- 4 处必修 bug 已修并进包：写邮件未选发件人不加载 account-1 偏好、不报红字，选发件人后重加载偏好并清 notice，未选发送给中文提示（默认发件仍空、2925 不进发件列表）；设置-常规页签 System 译「系统」（po msgctxt "settings tab"）；存储页 WebDAV 行加 ⌄/⌃ 展开收起图标；设置-账户页隐藏分组卡改 if false 不占高，标题下大块空白去掉。预审：Slint 全图编译、core lite 单测 8/8、rustfmt、cargo metadata 全过；实机手感待用户验收。
- 版本号正式三段 0.1.1（Cargo.toml/app.slint 标题与关于页/Android versionName+versionCode 1019999/iOS MARKETING_VERSION/三处 Cargo.lock 同步）；在线更新 version_newer 能识别 beta.1→0.1.1，Windows 更新包按架构选。
- Android 正式版构建门槛修复：改正式版本号后生产构建强制微软注册 ID（FLECTAR_MICROSOFT_ANDROID_CLIENT_ID）+重定向 URI，Lite 没有内置注册、v0.1.0 APK 本就是无内置微软登录构建的。build-android-release.sh 改为没配 ID 时照常构建（与 v0.1.0 一致），配了仍严格校验。
- 编译 run：主 run 49997157422（Linux x64 27 分、Linux arm64 36 分、Win x64 46 分、Win arm64 43 分、mac Intel 89 分、mac Apple 140 分、iOS 149 分全 success；Android 首跑因上述门槛 1 分钟失败），Android 单独重跑 run 49998831635（38 分 success，含验签+模拟器 JNI 测试）；上传 run 50022880509。源码 mail lite cdfad337（4 bug+0.1.1 在 b66e3174，Android 门槛修复 cdfad337），soft 同步 db007f28，上传 workflow 加 OEM 搬运步（旧 tag 下载→sha256 校验→传新 tag）b43d0f04。
- 发布：soft Release Flectar-Mail-Lite-v0.1.1（tag flectar-mail-lite-v0.1.1），9 资产=8 包+OEM 存档（OEM 41,596,329 B，CI 内 sha256 校验与保全值一致）。8 包 MiB：Win x64 37.08、Win arm64 35.35、mac arm64 33.76、mac x64 36.43、Linux x64 38.15、Linux arm64 37.15、Android 39.08、iOS 34.38。8 包直链 HEAD 全 200。旧发布 v0.1.0（id 484509918）与旧 tag 已删，Lite 发布只剩 v0.1.1。
- 签名：Android 自有密钥签名（CI 验签过）；Windows 未签名；macOS ad-hoc 未公证；Linux 未签名；iOS 未签名侧载。
- 未实测（需实机）：4 处修复的实机手感、WebDAV 真同步、TG/微信推送到达、附件自动下载、在线更新覆盖替换、Android 真机、opt-z 流畅度。

## v0.1.2 发布结果（2026-12-18）
- 包格式与官方 beta.1 对齐：Windows x64/arm64 ZIP+setup.exe、macOS arm64/x64 ZIP+DMG、Linux x64/arm64 AppImage+Flatpak+RPM+DEB、Android APK、iOS IPA、SHA256SUMS，再加 OEM 存档共 20 资产。官方 altstore-source.json 未复制。复用上游打包脚本，全部去 pdfium/gpu-renderer（DEB/RPM/Flatpak/AppImage/macOS 脚本同步），setup.exe 用上游 Inno Setup 流程（Lite 品牌+独立 AppId，CI 无人值守安装/卸载验证过）。
- 2 bug 修复：①WebDAV 展开图标原是 ⌄/⌃ 文本字符、UI 字体无此字形实机空白，换源码 Lucide chevron-down/up.svg 图标 24px、heading 色常显行右侧。②在线更新下载失败根因是共享 http 客户端 30 秒总超时，37MB ZIP 每条线路都中途断、报 error decoding response body；改专用客户端流式落盘（连接 15s、读 60s、无总超时）、Accept-Encoding: identity、校验 >1MiB 与 ZIP 魔数、gh-proxy→ghfast→直连自动切换。下载由旧版本执行，修复从 v0.1.2 往后生效，v0.1.1→v0.1.2 可能仍失败一次需手动下载。
- 编译 run：主 50031806571（Win/Android/RPM/Flatpak/mac arm 成功；Linux AppImage 因残留 PDF 测试失败、iOS 排队取消、mac Intel DMG 因 hdiutil 临时卷过小失败且被 tee 掩盖）；Linux+iOS 重跑 50039921416 成功；mac Intel 修复 hdiutil 显式 -size 后重跑 50094157882 成功；主 run 产物被仓库清理工具删除后 Win/Android/RPM/Flatpak/mac arm 重编 50119402996 成功；上传 50139658880。源码 mail lite 492d9f22。
- 发布 soft Release Flectar-Mail-Lite-v0.1.2（tag flectar-mail-lite-v0.1.2），20 资产直链 HEAD 全 200，OEM sha256 与保全值一致，旧 v0.1.1 发布/tag 已删，Lite 只剩 v0.1.2。
- 大小 MiB：Win x64 ZIP 37.08/setup 26.35、Win arm64 ZIP 35.35/setup 24.83、mac arm64 ZIP 30.37/DMG 33.21、mac x64 ZIP 32.76/DMG 36.83、Linux x64 AppImage 34.72/DEB 28.07/RPM 27.56/Flatpak 25.55、Linux arm64 AppImage 33.87/DEB 29.12/RPM 28.38/Flatpak 24.80、Android 39.08、iOS 34.38、OEM 39.67。
- 签名：Android 自有密钥（CI 验签+模拟器 JNI）；Windows 未签名；macOS ad-hoc 未公证；Linux 未签名（RPM 未签名）；iOS 未签名侧载。
- 未实测：WebDAV 图标实机、setup.exe/DMG/DEB/RPM/Flatpak 实机安装、v0.1.1→v0.1.2 与 v0.1.2 起在线更新、账户页空白、WebDAV 真同步、TG/微信推送、附件自动下载、Android 真机。

## 下次编译新增：云端备份列表（2026-12-18 12:10-12:13 用户确认，进基线）
- 用户实机问题（v0.1.2 存储页截图）：点「从 WebDAV 恢复」直接读最新一份，不知道有几份、不知道选哪一份恢复、没提示放在什么目录下、也不能手动删除云端不要的备份。坚果云与 InfiniCLOUD 两处都是这样。
- 已确认方案（样式已贴用户看过）：WebDAV 卡下加「云端备份」可收缩行（右边展开/收起图标用源码 Lucide chevron，不用 ⌄/⌃ 文本字符——字体缺字形实机空白，v0.1.2 已踩过），默认收起，点开看列表。
- 两个服务器分开标清：坚果云一份列表、InfiniCLOUD 一份列表（自建同理），各显示存放目录（如坚果云 `/flectar-mail-lite/`）、每份的时间、哪台设备、几个账号、大小，最新一份标绿。
- 每份右边两个按钮：恢复这一份、删除。删除弹确认，只删云端那一份，不删本地账号。恢复前自动备份当前设置，恢复错了能退回。
- 每处自动保留最近 5 份，旧的自动清，不用手动管。
- 其它版本一样：Windows、macOS、Linux、Android、iOS 全都有云端备份列表，功能一致（用户 2026-12-18 12:13 明确）。
- 实现注意：现引擎每处只写一个 `flectar-mail-lite/sync.json` 覆盖最新，没有历史份；做列表需改成带时间/设备的多份文件（或 sync.json 保留为最新指针 + 历史份另存），列表读取要能拿到时间/设备/账号数/大小（信封已有 updatedAtMs+deviceId，账号数需在信封或列表元数据里带上，不要为列目录解密整包才数得出），删除走 WebDAV DELETE，保留 5 份的清理只删超出份数且不删最新一份。自动同步的「两边写、读最新」语义不变。
- 用户原话：「基线不用提示了吧。下次编记得。」——下次编译自动带上，不用再问他确认。

## v0.1.3（2026-12-18 用户确认样式后一次性修好）
- 云端备份列表：存储页 WebDAV 卡下可收缩行（Lucide chevron，默认收起，点开自动刷新）；坚果云/InfiniCLOUD/自建分开标题行显示真实目录 `/flectar-mail-lite/history/` 与最新指针 `/flectar-mail-lite/sync.json`；每份时间/设备/账号数/大小，最新标绿；恢复这一份（恢复前当前设置自动另存历史份可退回，恢复后写回为新最新防下次同步撤销）、删除（二次确认，只删云端不删本地）；每处自动保留最近 5 份。实现：每次写入 sync.json 同时写带时间戳历史份 `history/backup-<ms>-<version>-<device>.json` 并修剪；信封新增 deviceName/accountCount 明文字段（旧信封无此字段照常读，旧 sync.json 单份在列表里显示账号数未知）；全部平台一致。
- HTML 正文空白：正文纯文本有内容但原版式布局高度塌陷（≤160px，Koofr MJML 欢迎邮件实机）时自动切阅读模式显示，不再空白；渲染报错原有纯文本兜底保留。
- 关于页：名字/介绍与版本之间加精简版声明框「精简版声明 / 本精简版为个人爱好 DIY 使用，不涉及商业用途。」（用户确认样式），版本跟随 0.1.3。
- v0.1.3 发布结果（2026-12-18）：soft 邮箱编译 run 50252466404（主轮，Android 因 platform/android/Cargo.lock 的 flectar-mail-android 条目漏改 0.1.3 在 --locked 下秒失败，修后 Android 单独 run 50252839699 成功 39 分钟，其余平台主轮全成功：Win x64 32/arm64 43、Linux 42/45、RPM 26/40、Flatpak 32/42、iOS 66、mac Intel 98/Apple 125 分钟），邮箱发布 run 50273291817 拼包上传成功。发布 Flectar-Mail-Lite-v0.1.3（tag flectar-mail-lite-v0.1.3）20 件全 HEAD 200：Win x64 ZIP 37.17/setup 26.39、arm64 ZIP 35.42/setup 24.88；mac arm64 ZIP 30.43/DMG 33.27、x64 ZIP 32.82/DMG 36.86；Linux x64 AppImage 34.78/DEB 28.07/RPM 27.61/Flatpak 25.59，arm64 33.96/29.20/28.43/24.82；Android 39.14；iOS 34.43；OEM 39.67（sha256 校验带走）；SHA256SUMS。旧 v0.1.2 发布与 tag 已删，只剩 v0.1.3。未实测：云端备份列表真 WebDAV 恢复/删除/修剪、Koofr 邮件空白兜底、关于声明截图、v0.1.2→v0.1.3 在线更新下载解码（本版即验证）、各安装包、Android 真机。
