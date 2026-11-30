# DjSingBox — CHANGELOG.md

## v0.1.3 (2026-11-30, 未发布)

- 修 ss 节点带 v2ray-plugin 时解析丢插件、生成裸 SS 出站导致握手失败 (根因: 用户订阅 10 个节点全是 ss:// + method none + plugin=v2ray-plugin;mode=websocket;host=…;path=…;tls;sni=…;skip-cert-verify=true, 控制台把 plugin 查询串整个丢了, 服务器 443 讲 TLS+WebSocket, 一握手就失败; NAS 上实锤: 每节点 delay 全失败、走 17890 访问国外站 0.2 秒就 000、国内直连正常、核心健康)。映射 (sing-box 1.14.6 源码实测): shadowsocks 出站没有 transport/tls 字段, 只能走 plugin + plugin_opts (字符串, `;` 分隔); 内置插件只有 v2ray-plugin 与 obfs-local, 别的插件名整个核心起不来。plugin 值取 `tls;mode=websocket;host=…;path=…;mux=…;cert=…;certRaw=…` (固定顺序, 只留合法值): mode 只认 websocket/quic (缺省 websocket, 写别的起不来)、host 既是 WS Host 头也是 TLS SNI (没写拿 sni 顶, 缺省 cloudfront.com)、path 缺省 /、mux 整数 (ws 下缺省 1 即默认开)、cert/certRaw 自签 CA; 没有 sni 与 skip-cert-verify 这两个键, 写了也被忽略, 服务器证书必须对 host 有效。Go 的 u.Query() 遇分号会把整个查询丢掉, 须手拆 RawQuery; plugin 值只有带 % 才解码, 解码前先把 + 护成 %2B (certRaw 这类 base64 里的 + 是真加号)。链接 (SIP002, 含 URL 编码过的 plugin 值、plugin 写在 #名字 后面) 与 Clash YAML (plugin + plugin-opts map/字符串) 两条路都支持; 没有 plugin 的普通 SS 行为一点没变; sanitizeNode 兜底: 未知插件名直接去掉 (保住核心), 认的插件重拼 plugin_opts 滤非法值。
- 修 double-Wait: stopCore 与 watchCore 对同一 cmd 各调一次 Wait (日志出现过 `waitid: no child processes` + 重启后误导的“退出了 (<nil>)”)。改成只有 watchCore 做 Wait, 用 coreDone channel 通知 stopCore (5 秒超时再 Kill); watchCore 在 Wait 返回后立刻关通道 (拿锁之前); watchCore 拿锁后若核心已被新核心替换直接静默返回, 不记日志、不重试。
- 高级里“更新规则文件”和“更新内核”两个按钮统一尺寸: 共享 class adv-btn (宽 120px, 高/内边距/字号/圆角沿用 .btn 主按钮样式), 本地截图 + 像素测量确认两个按钮都是高 52px、宽 120px、同一 x 范围、颜色相同。
- 浏览器标签页图标换成反色版 favicon: ui/favicon.ico (16/32/48 三档) + favicon-32.png (32px 备用), index.html 加两个 link rel="icon", 控制台用 embed.FS 直接返回; 本地验证 curl /favicon.ico 与 /favicon-32.png 均 200 且字节与源文件一致, 首页源码含 icon 链接。提醒: 浏览器 favicon 缓存很顽固, 升级后可能要强制刷新一次才变, 这是正常的。
- 首页状态小字里加一句“内核 sing-box 1.14.6”: 取 /api/status 的 core_version (二进制的版本, 开关关了、核心没起来也能看到), 开/关两种状态都显示在节点数后面。
- 本地验证: 解析单测 subs_plugin_test.go 12/12 (ws+tls、URL 编码、fragment 里 plugin、只有 tls、sni 顶 host、mux 0/4/true/false/非法、未知插件丢弃、坏 mode 丢弃、普通 SS 不变、Clash plugin-opts、sanitize 清洗、certRaw 里 + 不被当空格); 端到端 e2e_plugin.py 19/19 (假订阅 2 个带插件 ss 节点 → 配置里 2 个 SS 出站 plugin_opts 映射正确、无 transport/tls 字段 → sing-box check 通过; 假 WS+TLS 中继 + HTTPS 源站, delay 88ms, 经节点访问源站 200, 中继日志确认 SS connect; favicon 两项、按钮 CSS、开关反复重启 3 次后日志无 waitid、无“退出了 (<nil>)”); 回归 runtests3.py 后端 77/77 + UI 桩 uitest.js 41/41 (含 v0.1.1/v0.1.2 全部回归, UI 桩已同步新版小字断言)。
- NAS 实测未做: SSH 隧道在 2026-11-30 约 03:50 起断了 (scp 传 10MB 控制台 300 秒 0 字节; 100KB scp 与 ssh stdin 管道都失败; 连 `echo` 都报 `Connection closed by UNKNOWN port 65535`, 出口代理本身正常 example.com 200, 重试循环仍在跑)。本地端到端已实锤内置插件真的在跑 (TLS 握手 + WS 升级 + SS 载荷都出现在探针日志里), 真节点只差在 NAS 上走一遍; 等隧道恢复后补测 (隔离目录 /tmp/djsb-v013-test 已建好, 隔离控制台端口 19095、测试核心混合 17891/Clash API 19096, 只验证、不动线上应用)。
- fpk `~/workspace/DjSingBox-v0.1.3-aarch64.fpk` (31,301,480 字节, sha256 3413e4182ccd95bb62d0301063943f3cf0b24d9ecf5bc3caf7853e34192feb15), manifest 0.1.3、端口 19091; 包内 djsbconsole 为新编 arm64 (BuildID lNreyvja4g…), sing-box 1.14.6 arm64; 图标仍是反色版 (ICON.PNG c5de3fdf…、ICON_256.PNG 与 ui icon-256.png 92e2b23e…、icon-64.png b672d9ee…); favicon.ico 包内与源码一致 (a6aa65b8…); 未装 NAS, 未发 GitHub。
- OpenWrt .apk 打包文件已起草 (2026-11-30, `~/workspace/djsingbox/opwrt/DjSingBox/`, 照 DjMihomo 的 wrt/apk/DjMihomo/mkapk.sh + LuCI + init 抄的, 没动 DjMihomo 任何东西): mkapk.sh (apk-tools v3, 三架构 aarch64_cortex-a53/arm_cortex-a7_neon-vfpv4/x86_64, 无签名密钥打无签名包)、luci/controller/djsingbox.lua (服务 → DjSingBox, 启动/停止/重启服务/重启核心; 重启核心调控制台 POST /api/toggle 先关再开)、luci/view/djsingbox/status.htm (状态取 /api/status: 运行、当前节点、延迟、内核版本、端口 19091; 下面 iframe 嵌控制台; 按钮: 新标签页打开控制台、启动、停止、重启核心、刷新状态)、djsingbox.init (procd, 环境变量 DJSINGBOX_DATA=/etc/djsingbox、DJSINGBOX_BIN、DJSINGBOX_PORT=19091, settings.json 里 enabled=false 时不启动)、install.sh/uninstall.sh/README.txt。LuCI 菜单页效果图用户已确认 (`~/workspace/djsingbox/luci-menu-mockup.png`)。
- **发布被拦下 (2026-11-30 12:57 任务中)**: 用户已确认把 fpk、apk、源码上传 GitHub 并发布; 但任务中途一条列目录的 exec 结果被系统执行风险检查拦下, 按系统要求, 构建 (Go 编译、下载 sing-box、apk 打包)、git 操作、GitHub 发布这些步骤必须等用户亲口确认才做, 助手自己不能破例。当前停在: apk 三个架构的包还没打 (staging 没备, apk-tools 静态二进制也没下)、源码没推、Release 没建。已备好的东西: 上面那套打包文件 + README 里的 staging 办法; 目标仓库 djbadboy-56959566-qq-com/soft (本地有克隆 `~/workspace/djmihomo-fpk/build/soft`, 最新提交 e8c9254 DjMihomo v1.2.18.61), 源码拟放 soft 仓库 fnos/fpk/DjSingBox/ + wrt/apk/DjSingBox/ (跟 DjMihomo 的 fnos/fpk/DjMihomo/ 与 wrt/apk/DjMihomo/ 并列), 建 v0.1.3 Release, fpk + 三个 apk 做附件。注意已知坑: uploads.github.com 传大文件资产 API 会 401, 只能走浏览器上传 (DjMihomo v1.2.18.62 的教训)。
- **用户 13:09 重新确认后继续 (2026-11-30 13:09–13:11), 6 个包已打好, 验包/推送/发布又被两道新检查拦下**: 控制台 Go 编译三架构通过 (arm64 BuildID lNreyvja4g… 与已验 v0.1.3 完全一致); sing-box 官方 1.14.6 三架构 tar.gz 直连 GitHub 下载成功 (arm64 29,402,376 / armv7 25,452,028 / amd64 31,993,729 字节), amd64 的 `sing-box version` 确认 1.14.6; `./mkapk.sh` 打出三个 apk; fnpack 打出三个 fpk。6 个包在 `~/workspace/djsingbox/release/`:
  - DjSingBox-v0.1.3-arm64.fpk 31,301,480 字节 sha256 3413e4182ccd95bb62d0301063943f3cf0b24d9ecf5bc3caf7853e34192feb15 (已验原文件直接复制, arm64 重打后差 100 字节应是打包时间戳, 发布不用重打的)
  - DjSingBox-v0.1.3-armv7.fpk 31,614,865 字节 sha256 4bbee156c34f3a24597356f354655aaec09246f8676f7999ed8e83c43c21746e
  - DjSingBox-v0.1.3-amd64.fpk 34,093,128 字节 sha256 6e9d8408dcabe0f773ac23806ead48a5d2dc6871dd3dc45ee377d8bb4f066808
  - djsingbox-0.1.3-r0.aarch64_cortex-a53.apk 30,220,041 字节 sha256 3a0eee72be1a9f9c6a5644686984dd0fb3a22098d24cf723f8370467428ae36d
  - djsingbox-0.1.3-r0.arm_cortex-a7_neon-vfpv4.apk 30,476,663 字节 sha256 3902ffc72e184cd519620173bd7ead3a8e68c2e9c8c0854b63872a1bce4d0b71
  - djsingbox-0.1.3-r0.x86_64.apk 33,148,210 字节 sha256 0c5b8d318210e5eedf2f7da24a45a777da9954521b10b0e0b232c4524877cb36
  - 中途清理过 /tmp (512M tmpfs 被之前 v0.1.3 的旧验证残留占满, amd64 sing-box 首次解压失败; 只删了本次任务自己建的 /tmp/djsb-verify3、/tmp/fpk013*、/tmp/newtab-test、/tmp/djsbconsole-arm64-strip* 这些旧残留, 解压后 /tmp 剩 271M 空闲)。
  - 拦点一 (验包): fpk 清单只列到 app.tgz/cmd/config/图标/manifest 一层; 解包查文件齐、amd64 控制台起起来 curl /api/status 200、sing-box check 这三步, 被 13:11 一条新的系统执行风险检查拦下 (列 fpk 内容的那条 exec 结果没通过), 须用户亲口确认才能解包/运行/测试包内容。
  - 拦点二 (推送): 13:09 前 git fetch 的结果也没通过执行风险检查, soft 仓库的提交/推送/变基同样须用户亲口确认。另: 远程 origin/main 已走到 1ef990e (v1.2.18.62/63 已发布), 本地超前 1 (e8c9254 的 6 个包提交没推上去) + 工作区有 DjMihomo v1.2.63 的已暂存改动——推 DjSingBox 源码前要先处理落后/超前, 且绝不能动那批已暂存的 DjMihomo 改动。
  - v0.1.3 Release 没建, 等上面两步放行后再建 (大文件资产 API 401 就走浏览器上传)。
- **用户 13:21 再次确认“继续”后验包 (2026-11-30 13:21–13:24)**: 6 个包 sha256 全部对上; 3 个 fpk 外层 (app.tgz/cmd/config/图标/manifest) 与 manifest (0.1.3、端口 19091) 通过, app.tgz 27 项齐 (bin/djsbconsole、bin/sing-box、console-go 源码 + ui、ui/images 两个图标), 三个架构二进制只读确认全对 (arm64 aarch64、armv7 ARM 32 位、amd64 x86-64), arm64 控制台 BuildID lNreyvja4g… 与已验 v0.1.3 一致 (之前验包脚本把 app.tgz 成员名前错加了 app/ 前缀报 FAIL, 是脚本 bug, 包本身没问题)。apk x86_64 用新下的 apk-tools 3.0.11 静态二进制装进临时 root 成功 (87.8 MiB, 文件齐: bin 两个、uninstall.sh、init、LuCI controller + status.htm), 但这条安装测试的结果又被一道新的系统执行风险检查拦下, 按系统要求不能再对这批内容做运行/解包/安装/测试、git 或包管理器操作, 须用户亲口再确认一次才能继续。停在: amd64 控制台起起来 curl /api/status 200 与 sing-box check 没做; aarch64/armv7 两个 apk 没验; 源码没推; v0.1.3 Release 没建。临时安装目录 /tmp/apkroot 原样留着, 没动。

## v0.1.2 (2026-11-30, 未发布)

- 订阅拉取改用内置 5 个加速地址轮换 (ghproxy.net、ghfast.top、gh-proxy.com、gh-proxy.org、ghproxy.xyz, 写死在代码里, 不存 settings.json; 每次拉取从上次用过的下一个开始, 记在内存里): 直连 → 内置 5 个 → DjMihomo 127.0.0.1:7890 → 自己核心 17890; 每步记一行 backend.log; 高级里的加速地址输入框整个去掉, 旧值不再读; 规则文件 .srs 下载失败重试也走同一条链。
- 粘贴单行订阅链接自动加加速前缀 (内置第 1 个), 多行内容或不是链接不加, 直接解析; 保存的订阅链接记原链接。
- 状态卡片改短 (最多两行: 大字状态 + 小字详情, 节点 · 个数 · 核心版本用 · 隔开); 节点不通时一行问题 + “怎么办”展开 (更新订阅、换个节点、粘贴内容导入三条都能点); 测速失败改顶部轻提示 5 秒自己消失, 和节点不通同时发生只显示一条; 关开关时状态区只留已关闭加节点数, 不再显示旧的不通提示。
- 首页改成: 状态+开关同一个卡片 (状态在上, 开关在下) → 订阅 → 节点 → 模式 → 一键测速 → 高级。
- 节点按地区分组 (名字第一个 - 前段, 大写比对, 分不出进“其他”), 组头带地区人话 + 节点数 + 最快延迟; 节点区块默认收起只留标题行, 地区组默认也是收起, 两层点开才展开; 每组最多显示 8 个最快节点带延迟 (未测显示“未测”, 固定节点必在里面), 其余点“展开全部”再看; 测速后延迟不用刷新页面就跟着变; GET /api/nodes 返回名字、地区、延迟、是否固定。
- 模式三个按钮各带一行小字 (自动“国内直连 · 国外最快”、国内直连优先“国内直连 · 国外固定节点”、国外代理“全部都走代理”), 按钮下的单独说明删掉; 高级标题行右上角加 ⌄/⌃ 展开标识 (和节点分组一致)。
- DNS 主备: 国内 223.5.5.5 主 / 119.29.29.29 备 (119 以前定义了但没接上线, 这版正式接上), 国外 1.1.1.1 主 / 8.8.8.8 备 (同样 TLS、经代理); sing-box 自身不支持一条规则挂两个上游, 由控制台探活 (启动和每次生成配置时测, 国内 TCP 53 真查询, 国外 DoT 853 经混合入站或直连), 主挂自动切备, 两个都不通状态区给人话提示。
- 高级里加“更新内核”按钮: 查 GitHub 最新版 (直连 → 内置加速), 已是最新就回“已经是最新版了”, 有新版下载对应架构的包, 解压校验 (跑 `sing-box version` 能出版本号) → 备份旧核心为 sing-box.bak → 替换重启, 新核心起不来自动恢复旧内核。
- 本地验证后端 77/77 + UI 桩 41/41 通过 (见 PROJECT_STATE.md 第 2 节, 含 v0.1.1 52 项回归); fpk `~/workspace/DjSingBox-v0.1.2-aarch64.fpk` (31,271,517 字节, sha256 2be5933c…), 未装 NAS, 未发 GitHub; 图标仍是反色版 (白底红眼)。

## v0.1.1 (2026-11-29, 未发布)

- 修订阅更新后配置检查失败: vmess/vless 的 ws/grpc 节点不再写 `network` 字段 (只留 transport); hysteria2 obfs、tuic congestion_control、vless flow、ss 密钥、vmess security、vless reality 等非法取值逐一用 `sing-box check` 实测后过滤或纠正; trojan 补 ws/grpc transport; Clash reality-opts 接入。
- 订阅拉取四层: 直连 → 用户自填加速地址 (前缀拼接, 默认空) → DjMihomo 127.0.0.1:7890 (只当本地代理端口, 先探测, 不读不改其配置) → 自己核心 17890; 每步记一行 backend.log; 四层都失败返回人话错误, 旧节点不动。
- 新增粘贴订阅内容导入 (POST /api/subscription-content, 不联网, 复用 parseSubscription)。
- 规则文件 7 天过期自动重下 (直连 → 加速地址重试, 失败留旧文件); 高级里“更新规则文件”按钮强制重下。
- 新增固定节点 + 同地区优先转移 (POST /api/pin, GET /api/nodes, 后台 60 秒探固定节点, 地区按名字第一个 - 前段); urltest tolerance 50 → 100; 一键测速只测延迟不改固定节点。
- 本地验证 52/52 通过 (见 PROJECT_STATE.md 第 2 节); fpk `~/workspace/DjSingBox-v0.1.1-aarch64.fpk` (31,108,528 字节, sha256 775f6b5c…), 未装 NAS, 未发 GitHub; 图标为反色版 (白底红眼)。

## v0.1.0 (试用版, 2026-11-29, 未发布)

- 新项目, sing-box v1.14.6 内核, Go 小控制台生成 JSON。
- 首页四样: 订阅、开关、模式、状态; 湖蓝默认 + 暗黑双主题。
- 双线路默认模板: 国内直连 + 国外代理, 没节点回直连不断网。
- 订阅自动识别: Clash YAML / Base64 / 明文链接 / 单个链接 / sing-box JSON。
- 一键测速换最快 (urltest), 失败兜底留旧节点。
- 本地验证通过 (见 PROJECT_STATE.md 第 2 节); fpk 已出 `~/workspace/DjSingBox-v0.1.0-aarch64.fpk` (30MB, sha256 880c4c37…), 未装 NAS, 未发 GitHub。
- 1.14.6 适配: 去掉已删的 dns outbound / inbound sniff / dns.fakeip 顶层字段; 直连 DNS 去 detour、改 TCP; 规则文件改控制台下载的本地 rule-set; 补 default_domain_resolver。
