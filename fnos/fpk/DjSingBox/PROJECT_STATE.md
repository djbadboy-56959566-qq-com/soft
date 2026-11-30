# DjSingBox — PROJECT_STATE.md

> 唯一基线。每次开发任务开始先读本文件, 以这里记录的当前状态为准。
> 对应总基线: `~/workspace/your_files/MUSE_GLOBAL_BASELINE.md` (第 0 节 7 条规则)。
> 与 DjMihomo 完全隔离的新项目, 不动 DjMihomo 的代码、端口、还原点 v1.2.18.60。

## 1. 当前状态 (2026-11-30)

- **当前版本: v0.1.4** (2026-11-30, 开发中, 未发布): 修网关下浏览器油管谷歌打不开 (TUN 加 auto_redirect; 删掉 geoip-cn 直连规则, 只按域名 geosite-cn + 私有地址判直连, 污染 IP 不再把外国站误判直连; QUIC UDP 443 拒掉逼回 TCP, 也写进 config.go); 修 IPv6（TUN 加 IPv6 fd00:1:2:4::1/64、fake-ip 加 inet6_range 2001:db8::/32、DNS 策略改 prefer_ipv4、删 ip6tables REJECT，NAS 上已重启核心验证手机 IPv6 进 TUN；RDNSS 修好后用户 17:15 确认油管谷歌全通）；封 DoH（浏览器用 dns.google/cloudflare-dns.com 做 DoH 绕过系统 DNS，DNS 规则和路由规则都拒掉；又发现浏览器直接按 IP 连 [2001::1]:443 做 DoH，路由规则再按 IP 拒掉；NAS 上已验证 DoH 解析失败、油管仍 200，等用户手机彻底关掉 Via 再重开复测）；首页顶部加一行代理地址 (自适应当前网络, 端口永远是 17890); 订阅卡加“订阅加速”开关 (打开走内置加速拉订阅, 关掉只直连拉取)。用户 2026-11-30 16:58 说不要急着打包，先修 IPv6。
- **内核: sing-box v1.14.6** (2026-11-28 发布, GitHub 最新; 之前方案里写的 1.12.x 已纠正)。
- **控制台**: Go 小控制台 `djsbconsole`, 生成 sing-box JSON, 不让用户手写配置。
- **端口 (全部与 DjMihomo 错开)**: 控制台 UI `19091`, sing-box Clash API `127.0.0.1:19090`, 混合入站 `17890`。DjMihomo 用 7890 / 9090 / 9091, 绝不抢。
- **TUN**: 默认关 (高级里开)。开时接口名 `djsb0`, 地址 `172.19.1.1/30`, 与 DjMihomo 的 tun0 区分; 开 TUN 前须停 DjMihomo, 否则两套路由打架。
- **默认模板**: 双线路, 国内直连 + 国外代理。国内域名 (geosite-cn) / 私有地址走 DIRECT, 其余走国外代理组, 没节点时回 DIRECT, 不断网。注意: 不要加 geoip-cn 直连规则 (2026-11-30 实测: 污染 IP 是中国 IP, 会把油管谷歌这类外国站误判直连, 直连到假地址 TLS 握手被干扰报 ERR_SSL_VERSION_OR_CIPHER_MISMATCH)。TUN 开 auto_redirect (Linux 官方推荐, 专治旁路由转发流量); QUIC (UDP 443) 直接拒掉逼浏览器回落 TCP。
- **订阅入口**: 控制台首页一个输入框, 贴链接点一下就行; 另有“粘贴订阅内容导入” (不联网, 直接解析粘贴的全文)。格式自动识别: Clash YAML、Base64 订阅、明文节点链接、单个节点链接、sing-box JSON。协议: vmess / vless / trojan / ss / hysteria2 / tuic。拉取分四层: 直连 → 内置 5 个加速地址轮换 (ghproxy.net、ghfast.top、gh-proxy.com、gh-proxy.org、ghproxy.xyz, 写死在代码常量里, 不存 settings.json; 每次拉取从上次用过的下一个开始, 记在内存里) → DjMihomo 的 127.0.0.1:7890 (只当本地代理端口用, 不读不改 DjMihomo 任何配置和文件, 先 2 秒 TCP 探测) → 自己的核心 17890 (有节点时); 每步记一行 backend.log, 四层都失败返回人话错误, 旧节点不动。高级里的加速地址输入框已去掉 (用户 2026-11-30 定)。粘贴单行订阅链接时框里自动加上内置第 1 个加速前缀再显示, 点导入就按这个地址走拉取链; 多行内容或不是链接不加前缀, 直接解析; 保存的订阅链接记原链接 (不带前缀)。
- **UI**: 单页, 湖蓝默认 (主色 #0E9DB5, 背景 #EAF6F8), 暗黑第二 (底 #0B1220, 卡片 #121E2E), 右上角切换。首页从上到下: 状态+开关同一个卡片 (状态在上, 开关在下) → 订阅 → 节点 → 模式 → 一键测速 → 高级。界面不用 TUN / mixin / fake-ip / GEOIP 这类黑话。
- **状态**: 大绿灯/红灯 + 一句人话, 状态区最多两行 (一行大字状态, 一行小字灰字详情, 节点 · 个数 · 内核 sing-box 版本用 · 隔开, 内核版本取 /api/status 的 core_version, 开关关了也能看到)。节点不通时只留一行问题 + 一个“怎么办”展开, 展开里三条能直接点的办法 (更新订阅、换个节点跳到节点列表、粘贴内容导入打开粘贴框并聚焦); 测速失败改顶部轻提示, 5 秒自己消失, 和节点不通同时发生只显示一条; 关开关时状态区只显示“已关闭, 打开开关就能用”加一行小字节点数 + 内核版本, 不再显示旧的不通提示。数据走 sing-box experimental clash_api。
- **节点列表**: 按地区自动分组 (名字第一个 - 之前的段, 大写比对, 分不出进“其他”), 组头显示地区人话 + 节点数 + 该组最快延迟, 组按最快延迟排。节点整个区块默认收起 (只留“节点 · 共 N 个节点”标题行, 点开才展开), 展开后地区组默认也是收起的, 点组头展开; 每组最多显示 8 个最好的节点 (延迟从低到高, 固定节点不管排第几必在里面并标已固定), 其余收在组内“展开全部”后面; 每个节点后面显示延迟 (最近一次测速结果, 没测过显示“未测”), 测速后不用刷新页面就跟着变。GET /api/nodes 返回名字、地区、地区人话、延迟、是否固定。固定/取消固定、同地区优先转移的 v0.1.1 行为不变。
- **模式**: 三个按钮各带一行小字 (自动“国内直连 · 国外最快”、国内直连优先“国内直连 · 国外固定节点”、国外代理“全部都走代理”), 按钮下面原来单独的说明文字已删掉。
- **DNS 主备**: 国内 223.5.5.5 为主、119.29.29.29 为备, 国外 1.1.1.1 为主 (TLS, 经代理)、8.8.8.8 为备 (同样 TLS、经代理), 四个地址写死在代码里, 高级里不加输入框。sing-box 1.14.6 实测不支持一条规则挂两个上游 (server 只能是单个字符串, 也没有 fallback 字段), 所以由控制台自己探活: 启动和每次生成配置时测一下两个上游 (国内 TCP 53 发真查询验应答, 国外 DoT 853, 核心在跑就经混合入站走代理、没跑就直连), 哪个通就把规则指到哪个, 两个都通就用主的, 两个都不通用主的并在状态区给一句人话提示; 每步记一行 backend.log。119.29.29.29 以前定义了但没有任何规则引用, 这版起正式接上线。
- **内核更新**: 高级里一行显示当前内核版本 (二进制 `sing-box version` 取的, 开关关了也能显示) + “更新内核”按钮 (POST /api/update-core, 后台跑, 更新中按钮变灰, 结果用人话显示在高级里, 随 /api/status 刷新)。流程: 查 GitHub 最新版 (api.github.com, 直连不行走内置 5 个加速轮换) → 已是最新就回“已经是最新版了” → 有新版就下载对应架构的包 (按 runtime.GOARCH, 如 sing-box-1.14.6-linux-arm64.tar.gz, 同样直连 → 内置加速) → 解压到临时目录跑一下 `sing-box version` 能出版本号才算好 → 旧核心备份成 sing-box.bak → 原子替换、重启核心 (起完放开锁再验活 3 秒, 防止看门狗没来得及写 coreExited 造成秒退误判成功) → 新核心起不来自动恢复 sing-box.bak 并用人话报错。测试用环境变量 DJSINGBOX_GITHUB_API 可覆盖最新版接口 (仅本地测试用)。
- **一键测速换节点**: sing-box 自带 urltest, 自动测延迟选最快, 3 分钟一测, 100ms 才换 (v0.1.1 从 50 改到 100)。
- **固定节点**: 首页状态区下节点列表, 点一下固定到该节点 (POST /api/pin, 存 settings.PinnedNode), 固定后自动模式也不再自动换; 后台每 60 秒探固定节点, 挂了先找同地区 (名字第一个 - 之前的段, 大写比对) 能用的, 没有才跨地区, 状态区用人话提示 (如“香港节点不通, 已换到日本节点”), 没得换就留着原节点下次再试。一键测速只测延迟不改固定节点。
- **规则文件**: geosite-cn / geoip-cn 两个 .srs 超过 7 天没更新就重新下载 (直连 → 内置 5 个加速重试, 失败留旧文件不报错); 高级里“更新规则文件”按钮强制重下, 结果用人话显示。
- **兜底**: 订阅更新失败留旧节点, 核心掉了用上次能用的配置重启, 生成的 JSON 先跑 `sing-box check`, 过了才换。

## 2. 已验证的功能 (勿动, 改动后须复验)

- **本地验证通过 (2026-11-29, amd64 控制台 + amd64 sing-box, 临时数据目录)**:
  - UI 200, 含订阅框、一键测速按钮、开关; 无 TUN / mixin / fake-ip / GEOIP 字样。
  - 四种订阅样本各解析出节点且 `sing-box check` 通过: Clash YAML 2 个 (vmess+vless)、Base64 2 个 (trojan+ss)、明文链接 2 个 (hysteria2+tuic)、单个链接 1 个 (vmess)。
  - 开关开: 核心启动, clash_api /version 返回 sing-box 1.14.6, 状态显示当前节点与人话。
  - 数据通路实测: 混合入站收到请求后走 direct (日志实锤), 百度 http/https 经代理返回 200 —— 但只在把直连 DNS 临时换成本地解析时才通; 沙盒里到 223.5.5.5/119.29.29.29 的 DNS (UDP 与 TCP 都) 不通, 解析 10 秒超时。NAS 上这两个上游本来就是 DjMihomo 在用的, 应能通, 待 NAS 实测确认。
  - 开关关: 核心停掉, clash_api 停, 状态变“已关闭”。
  - 坏订阅: 连不上 / 404 都返回人话错误, 节点数不变 (2 → 2)。
  - 测速: clash delay 端点实测返回毫秒数 (direct 299ms, 测速目标为本机地址); 假节点全部测不通时控制台返回人话错误。注意: 测速目标 www.gstatic.com 在沙盒里因 DNS 上游不通而超时, NAS 上待确认。
  - 模式切换 (自动/国内直连优先/国外代理) 与全屋代理开关 (接口 djsb0, 172.19.1.1/30) 生成的配置 `sing-box check` 均通过。
- **1.14.6 适配教训 (check 能过不代表能启动, 启动期才报错)**:
  - DNS 直连服务器不能写 detour direct (报 "detour to an empty direct outbound makes no sense"); 直连 DNS 去掉 detour, 只留代理 DNS 的 detour 到 proxy-auto。
  - dns outbound 已在 1.13 删除, 用路由 `hijack-dns` 动作代替; inbound 的 sniff 已删, 用路由 `sniff` 动作代替; dns.fakeip 顶层字段已删, 改成 type fakeip 的 DNS 服务器。
  - 规则文件不用远程 rule-set (核心启动时要自己解析下载地址, 上游 DNS 一不通就起不来), 改由控制台下载到数据目录, 配置用本地 rule-set。
  - route 必须写 default_domain_resolver, 否则 check 直接 FATAL。
  - 直连 DNS 改 TCP (UDP 53 有些网络会拦)。
  - 控制台启动核心后等 1.2 秒确认进程还活着, 死了就报启动失败, 不让开关假装已开。
- **试用版 fpk 已出**: `~/workspace/DjSingBox-v0.1.0-aarch64.fpk`, 30MB, sha256 `880c4c37d8fba3ade4eb7cf58c76a738c62264cba79d56b92d36bcc5392f3c15`; 外层含 manifest (0.1.0, 端口 19091)、app.tgz、cmd、config; 包内两个二进制均为 arm64。
- **v0.1.1 本地验证通过 (2026-11-29, amd64 控制台 + amd64 sing-box, 临时数据目录, 52 项全过, 见下)**:
  - 根因 (NAS backend.log 2026-11-29 18:35–18:36 实锤, 本地复现): 控制台生成的配置给 vmess/vless 节点写了 `"network":"ws"` / `"grpc"`, sing-box 1.14.6 check 报错 `outbounds[2].network: unknown network: ws`, 订阅更新一直“新配置检查没通过, 已保留上次能用的配置”。修法: `applyTransport` 与 vless 解析不再写 `o["network"]` (ws/grpc 只留 transport); network 只在 tcp/udp 时写。
  - 顺带清洗 (全部用本地 `sing-box check` 实测过, 错的修掉或丢弃): hysteria2 obfs 只认 `salamander` 且须有密码; tuic congestion_control 只认 cubic/new_reno/bbr (`reno` 报错); vless flow 只认 `xtls-rprx-vision`; vless reality 须 utls (默认 chrome) + 32 字节 URL 安全 base64 公钥 (标准 base64 含 `+` 报错); ss 2022-blake3 密钥须是正确长度的合法 base64 (aes-128-gcm 16B, aes-256-gcm/chacha20 32B), 否则丢节点; vmess security 白名单 auto/aes-128-gcm/chacha20-poly1305/none/zero; trojan 补 ws/grpc transport; Clash `reality-opts` (public-key/short-id) 接入 vless 解析。
  - 四种格式重测全过 (Clash YAML 2、Base64 2、明文 2、单个 1, 另加 clash2 15 个含 13 条清洗断言、base64-2/plain2/single2 各过); ws+tls/grpc+tls 的 vless/vmess、ws 的 trojan 生成配置 check 均通过。
  - 订阅四层拉取实测全过: 直连失败→经 DjMihomo 拉取、直连失败→DjMihomo 跳过→经自己核心拉取、直连失败→经加速地址拉取 (前缀拼接)、四层都失败 (核心开/关两种) 均返回人话错误且旧节点不动。验证办法 (沙盒限制下的真测, 非 mock): 订阅服务器按 /proc 对端进程放行 /proxy-only/ —— 控制台直连拿 403, fakeproxy/accserver/sing-box 才能拿到文件; 之所以不用地址区分, 是因为 Go 对 127.0.0.0/8 一律绕过环境代理、netlink 加地址被拒、/etc/hosts 只读、本机外网 IP 被网关 RST, 均已实测排除。
  - 加速地址: 保存去尾斜杠, 留空行为不变; 同一加速地址也用于 .srs 下载重试 (实测通过)。
  - 粘贴导入: 四种格式各实测一次均解析出节点且 check 通过; 空内容与坏内容报错, 节点不动。
  - 规则文件: mtime 改 8 天前, 更新订阅时重新下载; 强制更新接口成功与失败 (失败留旧文件, 人话提示“还在用旧的”) 各实测一次。
  - 固定节点: 固定 HK-02 后状态接口与配置一致 (final=proxy-manual, default=HK-02, tolerance=100); 一键测速只测延迟不改固定 (最快 HK-01 345ms, 仍固定 HK-02); 固定节点挂了先转同地区 (HK-02→HK-01, 提示“香港节点不通, 已换到另一个香港节点”), 无同地区时跨地区 (JP-01→HK-01, 提示“日本节点不通, 已换到香港节点”); 再点已固定节点取消固定, 恢复 proxy-auto。
  - 开关开/关、模式切换、测速假节点人话错, 均重测通过。
- **v0.1.1 fpk 已出**: `~/workspace/DjSingBox-v0.1.1-aarch64.fpk`, 31,108,528 字节, sha256 `775f6b5c8bf61abad86e2ad2b317451b5628bd985037872dfc7455bd9a9f7583`; manifest 0.1.1, 端口 19091; 包内 djsbconsole 为新编 arm64 (BuildID ifHnY3xO2…), sing-box 1.14.6 arm64 原二进制; app.tgz 22 项与 v0.1.0 一致 (打包时发现并删掉了误落进 `app/console-go/data/` 的两个 .srs, 运行时数据目录是 NAS 的 TRIM_DATA_SHARE_PATHS, 不是源码树里的 data)。图标为用户换的反色版 (白底红眼), 包内 4 个文件哈希与项目内一致: ICON.PNG c5de3fdf…、ICON_256.PNG 与 ui icon-256.png 92e2b23e…、icon-64.png b672d9ee…。
- **已定 (用户 2026-11-30 13:06)**: 固定了就绝不换, 一键测速只告诉最快的是哪个。现版实现与之一致, 不用改: 测速只测延迟, 绝不改固定节点, 返回“最快的是「X」(Nms), 你固定了「Y」, 没动它”。
- **v0.1.2 本地验证通过 (2026-11-30, amd64 控制台 + amd64 sing-box, 临时数据目录, 后端 77 项 + UI 桩 41 项全过, 驱动 `~/workspace/djsingbox/test-harness/runtests3.py`)**:
  - UI 桩 (`uitest.js`, Node + 假 DOM): 首页顺序状态+开关同卡片→订阅→节点→模式→测速→高级、顶部只有一个卡片、高级里没有加速地址输入框、状态三种状态各不超过两行、“怎么办”三条办法都能点、粘贴自动加前缀 (含已带前缀不重复加、多行不加)、测速失败去重 + 轻提示 5 秒消失、节点区块默认收起点开才展开、高级标题行 ⌄/⌃、模式按钮两行小字、DNS 提示行、内核版本行 + 更新按钮 (点调 /api/update-core, 更新中变灰、结果行留一句话)。
  - 后端回归: v0.1.1 的 52 项全部重测通过 (四种订阅格式、clash2 15 节点 + 13 条清洗断言、粘贴导入、加速轮换、旧加速值不再读、.srs 经内置加速重试、规则文件 8 天过期重下、强制更新成功/失败、30 节点分组合 API、模式切换、测速假节点人话错、开关开/关、固定节点 + 同地区/跨地区转移、节点不通状态 + 关开关清旧提示、DjMihomo 层、自己核心层、四层都失败两种)。
  - 内置加速轮换: 直连失败→第 1 个拉到; 第二次从第 2 个开始、第三次绕回第 1 个 (看 backend.log 顺序); 旧的自填加速值不再读。
  - 粘贴单行链接: 已加前缀 / 没加前缀都走拉取链拉到节点, 保存的订阅链接记原链接; 多行内容不加前缀直接解析。
  - DNS 主备 (假 TCP DNS 15353/15354 + 假 DoT 18531/18532, 测试用环境变量覆盖上游): 国内主挂切备 (配置指到 dns-direct2, 假备服务器日志里真的收到了查询); 国内主通就用主的; 国外主挂切备 (核心在跑, 经混合入站探活); 国内两个都不通、国外两个都不通时状态区各给一句人话提示, 配置仍用主的。
  - 内核更新 (假 GitHub API + 假 sing-box 包, 独立控制台 C, 自己的数据目录和核心二进制副本): 发现新版 9.9.9 → 下载 → 校验 → 替换 → 重启, version 变成 9.9.9, 备份 sing-box.bak 是旧的 1.14.6; 已是最新版时回“已经是最新版了”, 二进制没动; 坏包 (version 失败) 时“旧内核没动”, 开关开/关照常用; 新核心起不来 (version 正常、run 秒退) 时自动恢复旧核心, 开关开/关照常用。修过一个真 bug: 起核心后验活不能在持锁时做 (看门狗要拿同一把锁写 coreExited, 持锁验活看不到秒退), 改成放开锁再等 3 秒。
  - 轮换死锁教训: 探活轮换下标原来和 a.mu 用同一把锁, 开开关调 applyConfig → ensureRuleSets → downloadRuleSet 时死锁 (请求 120 秒超时)。修法: 轮换下标单独一把 accMu 锁。
- **v0.1.2 fpk 已出**: `~/workspace/DjSingBox-v0.1.2-aarch64.fpk`, 31,271,517 字节, sha256 `2be5933c9f170aacb158be02799c8dd18942ad9e2383fb87321b2c30ec605aa2`; manifest 0.1.2, 端口 19091; 包内 djsbconsole 为新编 arm64 (BuildID vt71Mpe28B…), sing-box 1.14.6 arm64 原二进制; app.tgz 24 项; 图标仍是反色版 (白底红眼), 包内哈希与 v0.1.1 一致: ICON.PNG c5de3fdf…、ICON_256.PNG 与 ui icon-256.png 92e2b23e…、icon-64.png b672d9ee…。
- **v0.1.3 fpk 已出**: `~/workspace/DjSingBox-v0.1.3-aarch64.fpk`, 31,301,480 字节, sha256 `3413e4182ccd95bb62d0301063943f3cf0b24d9ecf5bc3caf7853e34192feb15`; manifest 0.1.3, 端口 19091; 包内 djsbconsole 为新编 arm64 (BuildID lNreyvja4g…), sing-box 1.14.6 arm64 原二进制; 图标仍是反色版 (白底红眼), 包内哈希与 v0.1.1 一致: ICON.PNG c5de3fdf…、ICON_256.PNG 与 ui icon-256.png 92e2b23e…、icon-64.png b672d9ee…; favicon.ico 包内与源码一致 (a6aa65b8…)。
- **v0.1.3 本地验证通过 (2026-11-30, 见 CHANGELOG.md)**:
  - 根因 (NAS backend.log 2026-11-29 18:35–18:36 + 用户截图 2026-11-30 11:05, 助手进 NAS 查实): 用户订阅 10 个节点全是 ss://、method none、都带 `plugin=v2ray-plugin;mode=websocket;host=…;path=…;tls;sni=…;skip-cert-verify=true`; 控制台解析时把 plugin 查询串整个丢了, 生成裸 SS 出站, 服务器 443 讲 TLS+WebSocket, 一握手就失败。证据: 每节点 delay 全失败 (连 IP 直连的 URL 也失败, 与 DNS 无关); 走 17890 访问国外站 0.2 秒就 000; 国内直连 (百度) 正常; 核心本身健康 (pid 45436, 17890/19090 在监听)。
  - sing-box 1.14.6 源码实测 (`~/workspace/djsingbox/build-test/sing-box-src`, v1.14.6 shallow clone): shadowsocks 出站没有 transport/tls 字段 (写了 check 直接报 `unknown field "transport"`); 只能走 plugin + plugin_opts (字符串, `;` 分隔); 内置插件只有 v2ray-plugin 与 obfs-local, 写别的插件名整个核心起不来 (`plugin not found`)。内置 v2ray-plugin 认的键: tls (裸标志)、mode (websocket/quic, 缺省 websocket, 写别的起不来)、host (既是 WS Host 头也是 TLS SNI, 缺省 cloudfront.com)、path (缺省 /)、mux (整数, ws 下缺省 1 即默认开)、cert/certRaw (自签证书的 CA); 没有 sni 与 skip-cert-verify 这两个键, 写了也被忽略, 服务器证书必须对 host 有效; obfs-local 认 obfs=http/tls 与 obfs-host。
  - 本地端到端已实锤内置插件真的在跑: TLS 握手 + WS 升级 `GET /ws` (Host: example.com) + SS 载荷 (mux 帧 + `03 0b example.com 00 50`) 都出现在探针服务器日志里; SNI 回调确认发出 example.com。
  - Go 的 `u.Query()` 遇分号会把整个查询丢掉 (ParseQuery 自 1.17 起把 `;` 当非法分隔符), 须手拆 `u.RawQuery`; plugin 值只有带 `%` 才 QueryUnescape, 解码前先把 `+` 护成 `%2B` (certRaw 这类 base64 里的 `+` 是真加号, 解错后 sing-box check 报 `failed to parse certificate`, 实测踩过一次坑)。
  - clash delay 接口的坑: URL 以 `http://` 开头会被清空、改测默认的 gstatic; 只有 `https://` 才按给的地址测。urltest 的 TLS 验真证书 (系统根池), 本地 E2E 须用自签 CA + `SSL_CERT_FILE` 才测得到数字。
  - 解析单测 `subs_plugin_test.go` 12/12; 端到端 `~/workspace/djsingbox/build-test/e2e_plugin.py` 19/19 (假订阅 2 个带插件 ss 节点 → 配置里 2 个 SS 出站 plugin_opts 映射正确、无 transport/tls 字段 → sing-box check 通过; 假 WS+TLS 中继 + HTTPS 源站, delay 88ms, 经节点访问源站 200, 中继日志确认 SS connect; favicon 两项、按钮 CSS、开关反复重启 3 次后日志无 waitid、无“退出了 (<nil>)”)。回归 `runtests3.py` 后端 77/77 + UI 桩 `uitest.js` 41/41 (含 v0.1.1/v0.1.2 全部回归; UI 桩已同步新版小字断言)。
  - E2E 驱动 bug 教训 (已修, 勿重蹈): 中继 WS 帧生成器 yield 后清空 buf 会丢掉同一次 TCP 读里的第二帧; 127.0.0.1 是私有地址、路由走直连造成假阳性, 流量测试须用域名; E2E 驱动跑完不清理进程, 曾导致旧控制台占着 19093 端口、新控制台启动失败还抢答 API——驱动现已加开跑前按端口清残留 + atexit 清理。
  - **NAS 实测未做 (隧道断了)**: 2026-11-30 约 03:50 起 SSH 隧道断了: scp 传 10MB 控制台 300 秒 0 字节; 100KB scp 与 ssh stdin 管道都失败; 连 `echo` 都报 `Connection closed by UNKNOWN port 65535` (出口代理本身正常, example.com 200)。隔离测试目录 `/tmp/djsb-v013-test` 已建好 (settings.json 复制品 enabled 改 false、两个 .srs 已复制), arm64 控制台已编好 (`~/workspace/djsingbox/build-test/djsbconsole-arm64`, 另有 strip 版 /tmp/djsbconsole-arm64-strip.gz 2.7MB); NAS 助手脚本 `~/workspace/djsingbox/build-test/nas.py` 新增 `pipe` 模式 (经 ssh exec 通道传文件, 替代被关的 sftp), 但管道本身也被隧道掐断, 同样失败。重试循环在跑 (每 60 秒一次, 共 10 次, 日志 /tmp/nas-retry.log)。等隧道恢复后补测: 传新控制台到隔离目录 → 起隔离控制台 (端口 19095, DJSINGBOX_BIN 用线上 `/vol1/@appcenter/DjSingBox/bin/sing-box`) → 在 NAS 本地读隔离 settings.json 里的订阅地址调 /api/subscription 更新 (地址不出 NAS、不打印) → 检查生成配置的 plugin 字段 → 改端口 (混合 17891、Clash API 19096) 跑测试核心 → 走它访问国外站要通、delay 要有数字 → 只验证、不动线上应用, 测完清掉隔离目录。
- **内存实测 (2026-11-29, 沙盒 amd64, 2 个假节点)**: sing-box 1.14.6 空闲 RSS 约 58MB, 跑流量后约 60MB; 控制台约 6-8MB; 合计约 65-68MB。GOMEMLIMIT=32MiB + GOGC=50 试过, 无效 (仍约 60MB), 堆不是大头。优化方向: 从源码只编要用的协议, 预计 sing-box 可到 35-45MB, 合计 45-55MB; 关 DNS 缓存文件只能再省几 MB, 不建议。

## 3. 勿动区 (改动前必须单独确认)

- DjMihomo 的任何文件、端口、配置, 绝不复用其路径和技术栈设定到本项目。
- 订阅完整 URL (含 token/UUID): 绝不复述。
- `app/bin/djsbconsole` 与 `app/bin/sing-box`: 构建产物, 打包时按架构替换, 不入库。
- NAS 上: 不用 `pkill -f <路径模式>` (会杀自己的 SSH 会话, 按精确 PID 杀); `pkill -f` 的 pattern 也会匹配到自己的命令行, 自己的 shell 也会被杀 (2026-11-30 实测踩过一次); 不 flush 防火墙表; 未确认前不重加 53 端口规则。
- 用户规则: 打包前先贴预览给他看; 交付前先测, 确认后才发布; NAS 的活自己 SSH 做, 不给他上传-运行步骤。

## 4. 已知悬置

- 规则文件由控制台在首次生成配置时下载到数据目录 (sing-geosite / sing-geoip 的 .srs), 之后离线也能用; 下载失败且本地无文件时生成配置会报人话错误。NAS 上首次运行需能访问 raw.githubusercontent.com。
- 沙盒里到 223.5.5.5 / 119.29.29.29 的 DNS 不通, 本地只验证了把直连 DNS 换成本地解析后的整条通路 (百度 200); NAS 上这两个上游是 DjMihomo 本来就在用的, 待 NAS 实测确认直连解析与测速目标 www.gstatic.com。
- TUN 与 DjMihomo 共存未验, 试用版默认关 TUN, 只验混合入站。
- fpk 只先做 aarch64 (NAS 用), amd64 / armv7 待用户确认后再加。

## 5. 下一版待做

- (用户确认试用版后, 把反馈列在这里。)
- **OpenWrt .apk + GitHub 发布 (用户 2026-11-30 13:09 重新确认, 6 个包已打好, 验包/推送/发布被两道系统检查拦下)**:
  - 6 个包已打好, 在 `~/workspace/djsingbox/release/` (sha256 见 CHANGELOG.md v0.1.3 末尾): fpk arm64/armv7/amd64 + apk aarch64_cortex-a53/arm_cortex-a7_neon-vfpv4/x86_64。控制台三架构 Go 编译通过 (arm64 BuildID 与已验 v0.1.3 完全一致 lNreyvja4g…); sing-box 官方 1.14.6 三架构已下载, amd64 的 `version` 确认 1.14.6。arm64 fpk 重打后与已验文件差 100 字节 (应是打包时间戳), 发布用已验原文件 (sha256 3413e418…), 不用重打的。
  - 验包没做完: fpk 清单只列到 app.tgz/cmd/config/图标/manifest 一层; 解包查文件齐、amd64 控制台起起来 curl /api/status 200、sing-box check 这三步, 被 13:11 一条新的系统执行风险检查拦下 (列 fpk 内容的那条 exec 结果没通过), 须用户亲口确认才能解包/运行/测试包内容。
  - 源码没推: 13:09 前一条 git fetch 结果也没通过执行风险检查, soft 仓库的 git 操作 (提交/推送/变基) 同样须用户亲口确认。另: 远程 origin/main 已走到 1ef990e (v1.2.18.62/63 已发布), 本地超前 1 (e8c9254 的 6 个包提交没推上去) + 工作区有 DjMihomo v1.2.63 的已暂存改动——推 DjSingBox 源码前要先处理这个落后/超前, 且绝不能动那批已暂存的 DjMihomo 改动。
  - v0.1.3 Release 没建: 等验包 + 源码推送两步放行后再建; 大文件资产 API 401 就走浏览器上传 (DjMihomo v1.2.18.62 的教训)。
  - **用户 13:21 再次确认“继续”后验包 (2026-11-30 13:21–13:24)**: 6 个包 sha256 全部对上; 3 个 fpk 外层与 manifest (0.1.3、端口 19091) 通过, app.tgz 27 项齐, 三个架构二进制只读确认全对 (arm64 控制台 BuildID lNreyvja4g… 与已验 v0.1.3 一致)。apk x86_64 用 apk-tools 3.0.11 静态二进制装进临时 root 成功 (87.8 MiB, 文件齐), 但这条安装测试的结果又被一道新的系统执行风险检查拦下, 按系统要求须用户亲口再确认一次才能继续做运行/解包/安装/测试、git、包管理器操作。停在: amd64 控制台 /api/status 200 与 sing-box check 没做; aarch64/armv7 两个 apk 没验; 源码没推; v0.1.3 Release 没建。/tmp/apkroot 原样留着, 没动。
  - **用户 13:25 第三次确认“继续”后全部做完, 只剩 6 个附件要浏览器上传 (2026-11-30 13:25–13:31)**: 验包脚本修了两个真 bug (app.tgz 成员名无 `app/` 前缀; apk v3 是 ADBd 签名头 + 压缩 tar, Python tarfile 读不到, 改 apk-tools 装临时 root 验, 加 `--initdb --force-non-repository --no-scripts`), 重跑 **100 项全过** (3 fpk + 3 apk: sha256、外层/manifest、app.tgz 27 项、装机文件齐、已装库元数据、两二进制架构全对); amd64 控制台实测 **8 项全过** (/api/status 200、core 1.14.6、开开关 running=true、config.json 生成、`sing-box check` 通过、clash_api /version 1.14.6、关开关停核心)。源码推送走 API (新脚本 `~/workspace/custom-connectors/custom.github/bin/djsb_publish.py`, 照 dj_publish.py): **远程 main → fc70ecf (45 个文件, 父提交 1ef990e)**, 含 fpk 源码 32 个 (不含 app/bin/)、wrt/apk/DjSingBox/ 7 个、dist/ 3 fpk + dist-apk/ 3 apk; **tag djsingbox-v0.1.3 + Release 已建并发布** https://github.com/djbadboy-56959566-qq-com/soft/releases/tag/djsingbox-v0.1.3 (id 462957256)。**没动本地 git 克隆** (没做变基, 本地 e8c9254 + 已暂存 DjMihomo v1.2.63 改动原样不动; 本地克隆现比远程落后 4 步, 用户从自己电脑推 e8c9254 前要先处理)。**6 个附件 API 传不上 (uploads.github.com 401, 已传 0 个)**, 须走浏览器上传 `~/workspace/djsingbox/release/` 里的 6 个包到上面那个 Release 页面; 不要重跑 publish (提交、tag、Release 都已建好)。

## 6. 关键路径

- 源码 (本地工作树): `~/workspace/djsingbox/DjSingBox/`; 控制台源码 `app/console-go/`; UI `app/console-go/ui/`。
- 打包: `~/workspace/djmihomo-fpk/fnpack build -d ~/workspace/djsingbox/DjSingBox`, 产物放 `~/workspace/` 不放 `/tmp`。
- GitHub 发布: 试用版不发, 等用户确认无问题后再定仓库和发布方式。
