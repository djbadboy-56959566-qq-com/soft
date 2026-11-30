DjSingBox v0.1.3 for OpenWrt
================================
sing-box 内核 v1.14.6, 简单上手: 一个订阅框就能用, 国内直连、国外代理。
与飞牛 .fpk 版同一套控制台源码 (djsbconsole, Go 编写, 界面内嵌在二进制里)。
不要和 DjMihomo / luci-app-mihomo / OpenClash 同时跑, 端口会打架
(DjSingBox 用 19091/19090/17890, DjMihomo 用 9091/9090/7890, 互相错开但
TUN 全屋代理只能开一个, 开之前先停掉另一个)。

安装 (推荐, apk 包)
-----------------
OpenWrt 25.12 / SNAPSHOT (apk-tools 3) 直接装 .apk, 不用解压:
  apk add --allow-untrusted ./djsingbox-0.1.3-r0.<架构>.apk
装完自动建数据目录、开自启并启动服务。控制台: http://路由器IP:19091
sing-box Clash API: 19090, 混合端口: 17890

LuCI 界面 (装包后自动出现)
----------------------------
装完刷新 LuCI, 在 服务 菜单里会出现 DjSingBox。
LuCI 页有三样: 服务状态 (运行/停止、当前节点、延迟、内核版本、端口)、
启动/停止/重启核心、在新标签页打开控制台的按钮, 下面还嵌着控制台本身
(iframe 到 19091, 不用跳新标签页也能用)。订阅、节点、规则都在控制台里管,
不在 LuCI 里改。
LuCI 用经典 Lua controller + 模板, 兼容所有 OpenWrt LuCI 版本
(15.05~24.10/SNAPSHOT, 含 ImmortalWrt), 不依赖 menu.d JSON / JS view。
包目前无签名, 用 apk add --allow-untrusted 安装 (没有借用 DjMihomo 的密钥)。

架构对照 (apk 的 arch 必须和路由器 /etc/apk/arch 里的一致)
------------------------------------------------------------
- aarch64_cortex-a53 -> arm64, 如诺基亚 XG-040G-MF (airoha/an7583)
- arm_cortex-a7_neon-vfpv4 -> armv7 32 位 ARM 路由器
- x86_64 -> x86_64 软路由 (如 J4125/N100 小主机)
不知道架构: 路由器上执行 cat /etc/apk/arch, 或 uname -m
(aarch64 选 aarch64_cortex-a53, armv7l 选 arm_cortex-a7_neon-vfpv4, x86_64 选 x86_64)。

手动安装 (不用 apk 时)
----------------------
解压 tar.gz 后在解压目录里执行 ./install.sh (脚本在仓库里, 随源码提供)。
装完同样是 /usr/share/djsingbox + /etc/djsingbox + /etc/init.d/djsingbox。

文件位置
--------
- 程序: /usr/share/djsingbox (bin/djsbconsole, bin/sing-box)
- 数据: /etc/djsingbox (订阅、配置文件、日志; 覆盖安装会保留)
- 开机自启: /etc/init.d/djsingbox (START=99, procd 托管, 崩溃自动重启)

常用命令
--------
- 启动/停止/重启: /etc/init.d/djsingbox start|stop|restart
- 开机自启开/关: /etc/init.d/djsingbox enable|disable
- 看日志: logread -e djsingbox
- 卸载 (保留数据): apk del djsingbox, 或 /usr/share/djsingbox/uninstall.sh
- 卸载 (连数据一起删): /usr/share/djsingbox/uninstall.sh --purge

注意
----
- 首次使用要在控制台里添加订阅, 打开代理开关, 核心才会跑起来。
- 覆盖安装新版本直接 apk add 新包, 数据和订阅都在, 不会丢。
- 解析器改了之后, 升级后要再按一次“更新订阅”才生效 (新解析才跑一遍),
  否则节点列表还是旧版解析出来的 (v0.1.3 在 NAS 上实锤过一次)。
- LuCI 里嵌控制台是 iframe, 如果 LuCI 走了 https 而控制台是 http,
  浏览器会拦住不显示, 请点“在新标签页打开控制台”。

打包 (给维护者)
----------------
staging 准备:
  staging/$tag/djsingbox/bin/djsbconsole
    Go 编译控制台源码 (~/workspace/djsingbox/DjSingBox/app/console-go):
    GOOS=linux GOARCH=arm64 go build -o staging/arm64/djsingbox/bin/djsbconsole .
    armv7: GOARCH=arm GOARM=7; amd64: GOARCH=amd64
  staging/$tag/djsingbox/bin/sing-box
    sing-box 官方 1.14.6 发布包里的二进制 (github.com/SagerNet/sing-box/releases):
    sing-box-1.14.6-linux-arm64.tar.gz / -linux-armv7.tar.gz / -linux-amd64.tar.gz,
    解压后取里面的 sing-box, 跑一下 ./sing-box version 确认能出版本号。
  staging/$tag/djsingbox.init 与 staging/$tag/uninstall.sh
    从本目录复制 (djsingbox.init / uninstall.sh)。
打三个架构: ./mkapk.sh (默认 arm64 armv7 amd64)
只打一个: ./mkapk.sh arm64
产物: dist/djsingbox-0.1.3-r0.<openwrt-arch>.apk
验证: 解包看文件齐 (bin 两个、init、LuCI 两个文件); amd64 的控制台
在沙盒起一个临时数据目录跑起来, curl /api/status 要 200; 拿生成的
配置跑 sing-box check 要通过。路由器真机装包后, LuCI 服务菜单里要
出现 DjSingBox, 点进去状态行和 iframe 都要正常。
打包: mkapk.sh (apk-tools v3 打 v3 包; 旧的拼接 tar.gz 是 v2 格式,
在 apk-tools 3 上装不了)。
