#!/usr/bin/env bash
# mihomo 裸核+web 管理脚本 v1.2.8
# 快捷键: sudo mh
# 目标: Linux 服务器 (Debian/Ubuntu/CentOS 等, systemd)
# 用法: sudo bash mihomo.sh
#       sudo bash mihomo.sh --auto-update   # 供 cron 定时调用, 不进菜单
# 快捷命令 (装一次, 以后直接打 mh):
#       sudo install -m 755 mihomo.sh /usr/local/bin/mihomo-manage
#       sudo ln -sf /usr/local/bin/mihomo-manage /usr/local/bin/mh
#       sudo mh
# 注意: 不能起名叫 mihomo, 那是内核二进制 /usr/local/bin/mihomo, 会冲突
# 路径: 内核 /usr/local/bin/mihomo, 配置 /etc/mihomo/config.yaml
#       服务 mihomo.service, 订阅地址 /etc/mihomo/subscription.url
#       加速前缀 /etc/mihomo/.mirror, 自签证书 /etc/mihomo/cert.pem
set -u
VERSION="1.2.8"
BIN="/usr/local/bin/mihomo"
CONFIG_DIR="/etc/mihomo"
CONFIG="$CONFIG_DIR/config.yaml"
SERVICE_FILE="/etc/systemd/system/mihomo.service"
SUB_FILE="$CONFIG_DIR/subscription.url"
MIRROR_FILE="$CONFIG_DIR/.mirror"
CERT="$CONFIG_DIR/cert.pem"
KEY="$CONFIG_DIR/cert.key"
SHARE_CERT="$CONFIG_DIR/server.crt"
SHARE_KEY="$CONFIG_DIR/server.key"
CF_TOKEN_FILE="$CONFIG_DIR/.cf-token"
DDNS_SCRIPT="/usr/local/bin/mihomo-cf-ddns.sh"
REPO="MetaCubeX/mihomo"

pause() { read -rp "按回车返回菜单..." _; }
need_root() {
    if [ "$(id -u)" -ne 0 ]; then
        echo "需要 root 运行: sudo bash $0"
        return 1
    fi
    return 0
}
has_systemd() { command -v systemctl >/dev/null 2>&1 && [ "$(cat /proc/1/comm 2>/dev/null)" = "systemd" ]; }
get_arch() {
    case "$(uname -m)" in
        x86_64|amd64) echo "amd64" ;;
        aarch64|arm64) echo "arm64" ;;
        armv7l|armv7) echo "armv7" ;;
        *) echo "" ;;
    esac
}
get_mirror() { [ -f "$MIRROR_FILE" ] && cat "$MIRROR_FILE" || echo ""; }
# 下载地址: 直连为 https://github.com/..., 加速为 <前缀>https://github.com/...
dl_url() { local mirror; mirror="$(get_mirror)"; echo "${mirror}https://github.com/$REPO/releases/download/$1/mihomo-linux-$2-$1.gz"; }
latest_tag() {
    curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" 2>/dev/null \
        | grep -o '"tag_name": *"[^"]*"' | head -1 | cut -d'"' -f4
}
# 重启 mihomo: 有 systemd 用 systemctl, 没有就 kill + nohup 自动重启
# 注意: 飞牛 oec-t 的 PID 1 就是 systemd, mihomo.service 在跑, 所以这里走 systemctl。
# 但必须先杀掉残留的 nohup 进程, 否则它一直占着 7890/9090, 新起的服务绑不上端口 (2026-12-02 双开事故)。
# 杀掉 systemd 服务之外的残留 mihomo (通常是以前 nohup 手动起的, 占着 7890/9090)
kill_stray_mihomo() {
    local svc_pid pid
    svc_pid="$(systemctl show -p MainPID --value mihomo 2>/dev/null || echo 0)"
    for pid in $(pgrep -f "mihomo -d" 2>/dev/null); do
        [ "$pid" = "$svc_pid" ] && continue
        [ "$pid" = "$$" ] && continue
        kill "$pid" 2>/dev/null || true
    done
    sleep 2
}
restart_mihomo() {
    kill_stray_mihomo
    if has_systemd; then systemctl restart mihomo; else
        pkill -f "mihomo -d" 2>/dev/null; sleep 2
        nohup "$BIN" -d "$CONFIG_DIR" >/var/log/mihomo.log 2>&1 &
        sleep 3
    fi
    is_running && echo "已自动重启, 状态: 运行中" || echo "重启失败, 看日志: tail /var/log/mihomo.log"
}
installed_ver() { [ -x "$BIN" ] && "$BIN" -v 2>/dev/null | head -1 || echo "未安装"; }
# 飞牛没有 systemd, systemctl 查不到, 用 pgrep 查 nohup 起的进程
is_running() {
    if has_systemd; then systemctl is-active --quiet mihomo; else pgrep -f "mihomo -d" >/dev/null 2>&1 || pgrep -x mihomo >/dev/null 2>&1; fi
}
# 后台面板地址: 从配置读 external-controller, 0.0.0.0 换成本机局域网 IP
backend_url() {
    local ctl lan
    ctl="$(grep -m1 "^external-controller:" "$CONFIG" 2>/dev/null | awk '{print $2}')"
    [ -n "$ctl" ] || { echo "未配置 (external-controller)"; return; }
    lan="$(ip -4 addr show scope global 2>/dev/null | grep -o '192\.168\.[0-9.]*' | head -1)"
    [ -n "$lan" ] || lan="$(hostname -I 2>/dev/null | awk '{print $1}')"
    ctl="${ctl/0.0.0.0/${lan:-127.0.0.1}}"
    echo "http://$ctl/ui"
}

install_version() {
    local tag="$1" arch="${2:-}" url tmp
    need_root || return 1
    arch="$(get_arch)"
    [ -n "$arch" ] || { echo "不支持的架构: $(uname -m)"; return 1; }
    [ -n "$tag" ] || { echo "获取版本失败, 检查网络 / GitHub API"; return 1; }
    echo "正在下载 mihomo $tag ($arch) ..."
    tmp="$(mktemp -d)" || return 1
    url="$(dl_url "$tag" "$arch")"
    if ! curl -fsSL --http1.1 --retry 2 -o "$tmp/mihomo.gz" "$url"; then
        echo "下载失败: $url"; echo "试试菜单 9 换个下载加速"; rm -rf "$tmp"; return 1
    fi
    gzip -dc "$tmp/mihomo.gz" > "$tmp/mihomo" || { echo "解压失败"; rm -rf "$tmp"; return 1; }
    chmod +x "$tmp/mihomo"
    has_systemd && systemctl stop mihomo 2>/dev/null
    kill_stray_mihomo
    install -m 755 "$tmp/mihomo" "$BIN"
    command -v setcap >/dev/null 2>&1 && setcap 'cap_net_admin,cap_net_raw,cap_net_bind_service=+ep' "$BIN" 2>/dev/null || true
    rm -rf "$tmp"
    echo "已安装: $($BIN -v 2>/dev/null | head -1)"
}

write_service() {
    cat > "$SERVICE_FILE" <<'EOF'
[Unit]
Description=mihomo
After=network.target
Wants=network.target

[Service]
Type=simple
ExecStart=/usr/local/bin/mihomo -d /etc/mihomo
Restart=on-failure
RestartSec=5
LimitNOFILE=1048576

[Install]
WantedBy=multi-user.target
EOF
    systemctl daemon-reload
    systemctl enable mihomo >/dev/null 2>&1
}
# 拉 qichiyuhub 最新模板, 仓库文件不在了返回 1, 调用方用内嵌模板/官方默认
fetch_qichiyuhub_template() {
    local out="$1" mirror url
    mirror="$(get_mirror)"
    for url in "${mirror}https://raw.githubusercontent.com/qichiyuhub/rule/main/config/mihomo/config/mihomo.yaml" "https://raw.githubusercontent.com/qichiyuhub/rule/main/config/mihomo/config/mihomo.yaml"; do
        [ -n "${url}" ] || continue
        curl -fsSL --http1.1 --retry 1 -m 20 -o "$out" "$url" 2>/dev/null || continue
        grep -q "^proxy-groups:" "$out" && grep -q "rule-anchor:" "$out" && return 0
    done
    return 1
}
# 把模板改成家里能用的: 订阅 / IPv6 / geoip.metadb / HY2 监听
apply_template_merges() {
    local f="$1" sub="$2" hy2pass="$3" sub_esc
    sub_esc="${sub//&/\\&}"
    sed -i "/^  HH:/s|url: \"[^\"]*\"|url: \"$sub_esc\"|" "$f"
    sed -i "s/ipv6: false/ipv6: true/g" "$f"
    sed -i "s|country.mmdb|geoip.metadb|" "$f"
    grep -q "^  geosite:" "$f" || sed -i "/geoip.metadb/a\  geosite: \"https://testingcf.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@release/geosite.dat\"" "$f"
    if ! grep -q "hysteria2-in" "$f"; then
        # 仓库文件末尾可能没换行, 先补一个, 否则 listeners 会粘到上一行
        [ -n "$(tail -c 1 "$f")" ] && printf '\n' >> "$f"
        cat >> "$f" <<EOF
listeners:
  - name: hysteria2-in
    type: hysteria2
    listen: "::"
    port: 19888
    users:
      user1: $hy2pass
    certificate: /etc/mihomo/server.crt
    private-key: /etc/mihomo/server.key
    rules:
      - IP-CIDR,192.168.2.0/24,DIRECT,no-resolve
      - GEOIP,private,DIRECT,no-resolve
      - MATCH,默认代理
EOF
    fi
}
write_default_config() {
    # 默认模板 = qichiyuhub 模板 (已合并家里 HY2 监听 + zashboard + 0.0.0.0:9090)
    mkdir -p "$CONFIG_DIR"
    [ -f "$CONFIG" ] && return 0
    local sub_url hy2pass tmp
    sub_url="$([ -f "$SUB_FILE" ] && cat "$SUB_FILE" || echo "订阅URL")"
    hy2pass="$(openssl rand -hex 12 2>/dev/null || echo "change-me")"
    tmp="$(mktemp)"
    if fetch_qichiyuhub_template "$tmp"; then
        apply_template_merges "$tmp" "$sub_url" "$hy2pass"
        mv -f "$tmp" "$CONFIG"
        echo "已生成默认配置 $CONFIG (qichiyuhub 最新模板, HY2 用户 user1, 密码见菜单 12)"
        return 0
    fi
    rm -f "$tmp"
    echo "qichiyuhub 仓库模板拉不到, 用脚本内嵌的模板 (仓库恢复后菜单 2 -> 5 可重新拉取)"
    cat > "$CONFIG" <<'TEMPLATE_EOF'
# 必读！！！
# mihomo当前版本理论上较完美的分流准确同时防泄露专业版本（nikki，openclash等官方内核的都可以跑），如果用不明白，建议使用config.yaml
# 因为DNS流程较多，尽可能用本地搭建DNS开启乐观缓存。
# 因为配置里开启了绕过大陆，google商店会无法更新，可以尝试把 "+.googleapis.cn"  "+.xn--ngstr-lra8j.com" 两个域名后缀指定走国外DNS，同时rules里添加走代理，理论上可以解决，或者关闭绕过大陆。
rule-anchor:
  P: &P {type: http, interval: 0, health-check: {enable: true, url: 'https://www.gstatic.com/generate_204', interval: 300}, exclude-filter: "官网|剩余|流量|套餐|订阅|直连|到期时间|Expire Date|Traffic|ExpireDate", proxy: 直连}
  # 节点选择
  G1: &G1 {type: select, proxies: [默认代理, 香港故转, 日本故转, 台湾故转, 狮城故转, 美国故转, 香港手动, 日本手动, 台湾手动, 狮城手动, 美国手动, 香港自动, 日本自动, 台湾自动, 狮城自动, 美国自动, 全部自动, 全部手动, 直连]}
  S1: &S1 {type: select, proxies: [香港故转, 日本故转, 台湾故转, 狮城故转, 美国故转, 香港手动, 日本手动, 台湾手动, 狮城手动, 美国手动, 香港自动, 日本自动, 台湾自动, 狮城自动, 美国自动, 全部自动, 全部手动, 直连]}
  S2: &S2 {type: select, proxies: [日本故转, 香港故转, 台湾故转, 狮城故转, 美国故转, 香港手动, 日本手动, 台湾手动, 狮城手动, 美国手动, 香港自动, 日本自动, 台湾自动, 狮城自动, 美国自动, 全部自动, 全部手动, 直连]}
  S3: &S3 {type: select, proxies: [美国故转, 香港故转, 日本故转, 台湾故转, 狮城故转, 香港手动, 日本手动, 台湾手动, 狮城手动, 美国手动, 香港自动, 日本自动, 台湾自动, 狮城自动, 美国自动, 全部自动, 全部手动, 直连]}
  S5: &S5 {type: url-test, proxies: [直连, DIRECT], interval: 3600, lazy: true, url: "http://connect.rom.miui.com/generate_204"}
  # 节点筛选
  HK: &HK "(?=.*(港|HK|(?i)Hong))^((?!(台|日|韩|新|深|美)).)*$"
  JP: &JP "(?=.*(日|JP|(?i)Japan))^((?!(港|台|韩|新|美)).)*$"
  TW: &TW "(?=.*(台|TW|(?i)Taiwan))^((?!(港|韩|新|美)).)*$"
  SG: &SG "(?=.*(新加坡|坡|狮城|SG|Singapore))^((?!(港|台|日|韩|ZJ)).)*$"
  US: &US "(?=.*(美|US|(?i)States|America))^((?!(港|台|日|韩|新)).)*$"
  Exclude: &Exclude "^((?!(官网|剩余|流量|套餐|订阅|到期时间|直连|GB|Expire Date|Traffic|ExpireDate)).)*$"
  # 策略组
  SD: &SD {type: select, include-all: true}
  FB: &FB {type: fallback, include-all: true, interval: 300, lazy: true, url: 'https://www.gstatic.com/generate_204'}
  URL: &URL {type: url-test, include-all: true, tolerance: 50, interval: 300, lazy: true, url: 'https://www.gstatic.com/generate_204'}
  # ICON
  Failover: &Failover "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/failover.png"
  Auto: &Auto "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/auto.png"
  All: &All "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/all.png"
  # 规则集
  ip: &ip {type: http, interval: 86400, behavior: ipcidr, format: mrs}
  domain: &domain {type: http, interval: 86400, behavior: domain, format: mrs}
  domain_text: &domain_text {type: http, interval: 86400, behavior: domain, format: text}

proxy-providers:
  HH: {<<: *P, url: "__SUB_URL__"}

proxies:
  - {name: 直连, type: direct, udp: true}

mixed-port: 7890

listeners:
  - name: hysteria2-in
    type: hysteria2
    listen: "::"
    port: 19888
    users:
      user1: __HY2_PASS__
    certificate: /etc/mihomo/server.crt
    private-key: /etc/mihomo/server.key
    # 外面连进来默认走订阅节点 (默认代理组, Google 能开); 想纯家里宽带直出把 MATCH 改成 DIRECT
    rules:
      - IP-CIDR,192.168.2.0/24,DIRECT,no-resolve
      - GEOIP,private,DIRECT,no-resolve
      - MATCH,默认代理
authentication:
- "user:passwd"
skip-auth-prefixes:
- 127.0.0.0/8
- 192.168.0.0/16
allow-lan: true
bind-address: "*"
ipv6: true
unified-delay: true
tcp-concurrent: true
log-level: info
keep-alive-idle: 600
keep-alive-interval: 15
profile:
  store-selected: true
  store-fake-ip: true

external-controller: 0.0.0.0:9090
secret: ""
external-ui: ui
external-ui-name: zashboard
external-ui-url: "https://github.com/Zephyruso/zashboard/archive/refs/heads/gh-pages.zip"

geox-url:
  mmdb: "https://testingcf.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@release/geoip.metadb"
  geosite: "https://testingcf.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@release/geosite.dat"

ntp:
  enable: true
  write-to-system: true

tun:
  enable: true
  stack: mixed   ##如果内核版本大于v1.19.31，此处可以改为自研协议栈 mips ，理论上性能更好。
  dns-hijack: ["any:53", "tcp://any:53"]
  auto-route: true
  auto-redirect: true
  auto-detect-interface: true
  route-exclude-address-set:
    - cn_ip

sniffer:
  enable: true
  override-destination: false
  force-dns-mapping: false
  parse-pure-ip: true
  sniff:
    HTTP:
      ports: [80, 8080-8880]
    TLS:
      ports: [443, 8443]
    QUIC:
      ports: [443, 8443]
  skip-domain:
    - "Mijia Cloud"
    - "+.push.apple.com"

dns:
  enable: true
  cache-algorithm: arc
  ipv6: true
  enhanced-mode: fake-ip
  fake-ip-ttl: 1
  fake-ip-range: 198.18.0.0/16
  fake-ip-filter-mode: blacklist
  default-nameserver:
    - https://223.5.5.5/dns-query
  proxy-server-nameserver:
    - https://dns.alidns.com/dns-query
    - https://doh.pub/dns-query
  direct-nameserver:
    - https://dns.alidns.com/dns-query
    - https://doh.pub/dns-query
  nameserver-policy:
    "rule-set:cn_domain,private_domain,fakeipfilter_cn,steamcn_domain,microsoftcn_domain,applecn_domain":
    - https://dns.alidns.com/dns-query#disable-qtype-65=true
    - https://doh.pub/dns-query#disable-qtype-65=true
    "rule-set:fakeipfilter_!cn":
    - https://8.8.8.8/dns-query#默认代理&disable-qtype-65=true
  nameserver:
    - https://8.8.8.8/dns-query#默认代理&ecs=223.5.5.0/24
  fallback:
    - https://8.8.8.8/dns-query#默认代理
  fallback-filter:
    geoip: true
    geoip-code: CN
  fake-ip-filter:
    - rule-set:fakeipfilter_cn
    - rule-set:fakeipfilter_!cn
    - rule-set:private_domain
    - rule-set:cn_domain
    - rule-set:microsoftcn_domain
    - rule-set:applecn_domain
    - rule-set:steamcn_domain


proxy-groups:
  - {name: 默认代理, <<: *S1, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/select.png"}
  - {name: AI, <<: *S3, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/ai.png"}
  - {name: YouTube, <<: *S1, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/youtube.png"}
  - {name: Google, <<: *S1, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/google.png"}
  - {name: GitHub, <<: *S2, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/github.png"}
  - {name: Telegram, <<: *S1, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/telegram.png"}
  - {name: TikTok, <<: *S3, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/douyin.png"}
  - {name: NETFLIX, <<: *S3, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/netflix.png"}
  - {name: Wallet, <<: *S3, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/wallet.png"}
  - {name: Steam, <<: *S1, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/steam.png"}
  - {name: Microsoft, <<: *S2, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/microsoft.png"}
  - {name: OneDrive, <<: *S2, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/onedrive.png"}
  - {name: Apple, <<: *S1, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/apple.png"}
  - {name: 漏网之鱼, <<: *G1, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/final.png"}
  - {name: 香港手动, <<: *SD, filter: *HK, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/flag/corner/hongkong.png"}
  - {name: 日本手动, <<: *SD, filter: *JP, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/flag/corner/japan.png"}
  - {name: 台湾手动, <<: *SD, filter: *TW, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/flag/corner/taiwan.png"}
  - {name: 狮城手动, <<: *SD, filter: *SG, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/flag/corner/singapore.png"}
  - {name: 美国手动, <<: *SD, filter: *US, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/flag/corner/usa.png"}
  - {name: 香港故转, <<: *FB, filter: *HK, icon: *Failover}
  - {name: 日本故转, <<: *FB, filter: *JP, icon: *Failover}
  - {name: 台湾故转, <<: *FB, filter: *TW, icon: *Failover}
  - {name: 狮城故转, <<: *FB, filter: *SG, icon: *Failover}
  - {name: 美国故转, <<: *FB, filter: *US, icon: *Failover}
  - {name: 香港自动, <<: *URL, filter: *HK, icon: *Auto}
  - {name: 日本自动, <<: *URL, filter: *JP, icon: *Auto}
  - {name: 台湾自动, <<: *URL, filter: *TW, icon: *Auto}
  - {name: 狮城自动, <<: *URL, filter: *SG, icon: *Auto}
  - {name: 美国自动, <<: *URL, filter: *US, icon: *Auto}
  - {name: 全部手动, <<: *SD, filter: *Exclude, icon: *All}
  - {name: 全部自动, <<: *URL, filter: *Exclude, icon: *Auto}
  - {name: 延迟辅助, <<: *S5, icon: *Auto}
  - {name: GLOBAL, <<: *G1, icon: "https://raw.githubusercontent.com/s0lnce/mofish-icon/refs/heads/main/mihomo/pure/corner/all.png"}

rules:
  - AND,((RULE-SET,cn!_domain),(DST-PORT,443),(NETWORK,UDP)),REJECT
  - RULE-SET,private_ip,直连,no-resolve
  - RULE-SET,private_domain,直连
  - RULE-SET,ai_domain,AI
  - RULE-SET,youtube_domain,YouTube
  - RULE-SET,google_domain,Google
  - RULE-SET,github_domain,GitHub
  - RULE-SET,onedrive_domain,OneDrive
  - RULE-SET,microsoftcn_domain,直连
  - RULE-SET,microsoft_domain,Microsoft
  - RULE-SET,applecn_domain,直连
  - RULE-SET,apple_domain,Apple
  - RULE-SET,telegram_domain,Telegram
  - RULE-SET,tiktok_domain,TikTok
  - RULE-SET,netflix_domain,NETFLIX
  - RULE-SET,paypal_domain,Wallet
  - RULE-SET,binance_domain,Wallet
  - RULE-SET,okx_domain,Wallet
  - RULE-SET,usd_domain,Wallet
  - RULE-SET,steamcn_domain,直连
  - RULE-SET,steam_domain,Steam
  - RULE-SET,cn!_domain,默认代理
  - RULE-SET,google_ip,Google
  - RULE-SET,apple_ip,Apple
  - RULE-SET,telegram_ip,Telegram
  - RULE-SET,netflix_ip,NETFLIX
  - RULE-SET,cn_ip,直连
  - MATCH,漏网之鱼

rule-providers:
  fakeipfilter_cn: {<<: *domain_text, url: "https://raw.githubusercontent.com/qichiyuhub/rule/refs/heads/main/rules/fakeipfilter-cn.list"}
  fakeipfilter_!cn: {<<: *domain_text, url: "https://raw.githubusercontent.com/qichiyuhub/rule/refs/heads/main/rules/fakeipfilter-!cn.list"}
  private_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/private.mrs"}
  ai_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/category-ai-!cn.mrs"}
  youtube_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/youtube.mrs"}
  google_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/google.mrs"}
  github_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/github.mrs"}
  onedrive_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/onedrive.mrs"}
  microsoftcn_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/microsoft@cn.mrs"}
  microsoft_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/microsoft.mrs"}
  applecn_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/apple@cn.mrs"}
  apple_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/apple.mrs"}
  telegram_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/telegram.mrs"}
  tiktok_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/tiktok.mrs"}
  netflix_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/netflix.mrs"}
  paypal_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/paypal.mrs"}
  binance_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/binance.mrs"}
  okx_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/okx.mrs"}
  usd_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/category-cryptocurrency.mrs"}
  steamcn_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/steam@cn.mrs"}
  steam_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/steam.mrs"}
  cn!_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/geolocation-!cn.mrs"}
  cn_domain: {<<: *domain, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geosite/cn.mrs"}

  google_ip: {<<: *ip, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geoip/google.mrs"}
  apple_ip: {<<: *ip, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo-lite/geoip/apple.mrs"}
  telegram_ip: {<<: *ip, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geoip/telegram.mrs"}
  netflix_ip: {<<: *ip, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geoip/netflix.mrs"}
  cn_ip: {<<: *ip, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geoip/cn.mrs"}
  private_ip: {<<: *ip, url: "https://github.com/MetaCubeX/meta-rules-dat/raw/refs/heads/meta/geo/geoip/private.mrs"}
TEMPLATE_EOF
    sed -i "s|__SUB_URL__|$sub_url|; s|__HY2_PASS__|$hy2pass|" "$CONFIG"
    if [ -x "$BIN" ] && ! check_config >/dev/null 2>&1; then
        echo "内嵌模板校验不过, 改用官方默认简单配置"
        cat > "$CONFIG" <<'EOF'
mixed-port: 7890
allow-lan: true
mode: rule
log-level: info
external-controller: 0.0.0.0:9090
external-ui: ui
external-ui-name: zashboard
external-ui-url: "https://github.com/Zephyruso/zashboard/archive/refs/heads/gh-pages.zip"
dns:
  enable: true
  ipv6: true
  default-nameserver: [223.5.5.5, 119.29.29.29]
  nameserver: [https://dns.alidns.com/dns-query, https://doh.pub/dns-query]
proxies: []
proxy-groups:
  - name: PROXY
    type: select
    proxies: [DIRECT]
rules:
  - MATCH,PROXY
EOF
    fi
    echo "已生成默认配置 $CONFIG (qichiyuhub 模板, HY2 用户 user1, 密码见菜单 12)"
    echo "订阅地址还没填的话, 用菜单 2 -> 2 填, 它会写进模板的 proxy-providers HH"
}
check_config() {
    [ -x "$BIN" ] || { echo "mihomo 未安装, 先用菜单 1 安装"; return 1; }
    [ -f "$CONFIG" ] || { echo "配置文件不存在: $CONFIG"; return 1; }
    "$BIN" -t -d "$CONFIG_DIR" -f "$CONFIG"
}

do_install() {
    need_root || { pause; return; }
    local tag; tag="$(latest_tag)"
    echo "最新版: ${tag:-获取失败}, 已安装: $(installed_ver)"
    install_version "$tag" || { pause; return; }
    write_default_config
    if has_systemd; then
        [ -f "$SERVICE_FILE" ] || write_service
        systemctl daemon-reload; systemctl enable mihomo >/dev/null 2>&1
        systemctl restart mihomo
        sleep 2; systemctl status mihomo --no-pager -l | head -20
    else
        echo "无 systemd, 请手动运行: $BIN -d $CONFIG_DIR"
    fi
    echo "安装完成, 状态: $(is_running && echo 运行中 || echo 未运行)"
    echo -e "\033[1;36m后台面板: $(backend_url)  (在里面选策略组, 如 AI 走哪个节点)\033[0m"
    echo "共享查看: 菜单 12 可看 HY2 分享链接"
    pause
}
do_config() {
    need_root || { pause; return; }
    while true; do
        echo "---- 配置管理 (qichiyuhub 模板) ----"
        echo "当前订阅: $(grep -m1 '^  HH:' "$CONFIG" 2>/dev/null | grep -o 'url: "[^"]*"' | cut -d'"' -f2 || echo 未设置)"
        echo "1. 刷新订阅节点 (重启拉取, 不覆盖模板)"
        echo "2. 更换订阅地址 (写进模板 proxy-providers HH)"
        echo "3. 手动编辑配置"
        echo "4. 备份当前配置"
        echo "5. 恢复为 qichiyuhub 默认模板 (备份旧配置)"
        echo "6. 加直连订阅 (不走代理更新, 每小时一次)"
        echo "0. 返回"
        read -rp "请选择: " c
        case "$c" in
            1)
                [ -f "$CONFIG" ] || { echo "配置不存在"; continue; }
                echo "正在重启拉取订阅节点..."
                check_config && restart_mihomo && echo "节点已重新拉取"
                ;;
            2)
                read -rp "输入订阅地址: " u
                [ -n "$u" ] || continue
                mkdir -p "$CONFIG_DIR"; echo "$u" > "$SUB_FILE"
                cp -f "$CONFIG" "$CONFIG.bak.$(date +%Y%m%d%H%M%S)" 2>/dev/null || true
                sed -i "/^  HH:/s|url: \"[^\"]*\"|url: \"$u\"|" "$CONFIG"
                grep -m1 "^  HH:" "$CONFIG"
                echo "已写进模板, 正在自动重启..."
                check_config && restart_mihomo
                ;;
            3) ${EDITOR:-vi} "$CONFIG"; check_config ;;
            4) cp -f "$CONFIG" "$CONFIG.bak.$(date +%Y%m%d%H%M%S)" && echo "备份完成" ;;
            5)
                read -rp "会备份旧配置并换成默认模板, 确认? [y/N]: " a; [ "$a" = "y" ] || continue
                cp -f "$CONFIG" "$CONFIG.bak.$(date +%Y%m%d%H%M%S)"
                rm -f "$CONFIG"; write_default_config; check_config && echo "已恢复为默认模板"
                ;;
            6) do_direct_provider ;;
            0) return ;;
            *) echo "无效选择" ;;
        esac
    done
}
do_cert() {
    need_root || { pause; return; }
    while true; do
        echo "---- 证书管理 ----"
        echo "1. 生成自签证书 (external-controller TLS 用)"
        echo "2. 检测配置"
        echo "3. 检测运行状态 / 端口"
        echo "0. 返回"
        read -rp "请选择: " c
        case "$c" in
            1)
                command -v openssl >/dev/null 2>&1 || { echo "未安装 openssl"; continue; }
                mkdir -p "$CONFIG_DIR"
                openssl req -x509 -newkey rsa:2048 -keyout "$KEY" -out "$CERT" -days 3650 -nodes \
                    -subj "/CN=mihomo" 2>/dev/null && chmod 600 "$KEY" && echo "已生成: $CERT / $KEY"
                echo "配置里加上: external-controller-tls: 127.0.0.1:9090 (并确认 external-controller 已注释)"
                ;;
            2) check_config ;;
            3)
                echo "内核: $(installed_ver)"
                if has_systemd; then systemctl is-active mihomo; systemctl status mihomo --no-pager -l | head -12
                else echo "无 systemd"; fi
                if command -v ss >/dev/null 2>&1; then ss -tlnp 2>/dev/null | grep -E '7890|9090' || echo "7890/9090 未监听"
                elif command -v netstat >/dev/null 2>&1; then netstat -tlnp 2>/dev/null | grep -E '7890|9090' || echo "7890/9090 未监听"
                fi
                curl -fsS -m 3 "http://127.0.0.1:9090/version" 2>/dev/null && echo " <- external-controller 正常" || echo "external-controller 未响应 (可能未启动或配置了 secret)"
                ;;
            0) return ;;
            *) echo "无效选择" ;;
        esac
    done
}
do_start_stop() {
    need_root || { pause; return; }
    if is_running; then
        kill_stray_mihomo
        if has_systemd; then systemctl stop mihomo && echo "已停止"; else pkill -f "mihomo -d" && echo "已停止"; fi
    else
        kill_stray_mihomo
        if has_systemd; then systemctl start mihomo && echo "已启动"; else nohup "$BIN" -d "$CONFIG_DIR" >/var/log/mihomo.log 2>&1 & echo "已启动"; fi
    fi
    sleep 1; is_running && echo "状态: 运行中" || echo "状态: 未运行"
    pause
}
do_restart() {
    need_root || { pause; return; }
    check_config || { echo "配置校验失败, 未重启"; pause; return; }
    restart_mihomo
    pause
}
do_logs() {
    if has_systemd; then
        journalctl -u mihomo -n 100 --no-pager
        read -rp "实时跟随日志? [y/N]: " f
        [ "$f" = "y" ] && journalctl -u mihomo -f
    else
        echo "无 systemd/journal, 请直接看 mihomo 前台输出"
    fi
    pause
}
do_auto_update() {
    need_root || { pause; return; }
    local self cron_line
    self="$(readlink -f "$0" 2>/dev/null || echo "$0")"
    cron_line="0 3 * * * $self --auto-update >/var/log/mihomo-auto-update.log 2>&1"
    echo "1. 开启自动更新 (每天 03:00 检查最新版并重启)"
    echo "2. 关闭自动更新"
    echo "0. 返回"
    read -rp "请选择: " c
    case "$c" in
        1) (crontab -l 2>/dev/null | grep -v "mihomo.sh --auto-update"; echo "$cron_line") | crontab - && echo "已开启: $cron_line" ;;
        2) crontab -l 2>/dev/null | grep -v "mihomo.sh --auto-update" | crontab - && echo "已关闭" ;;
        0) return ;;
        *) echo "无效选择" ;;
    esac
    pause
}
do_change_version() {
    need_root || { pause; return; }
    echo "最近 10 个版本:"
    curl -fsSL "https://api.github.com/repos/$REPO/releases?per_page=10" 2>/dev/null \
        | grep -o '"tag_name": *"[^"]*"' | cut -d'"' -f4 | nl
    read -rp "输入要安装的版本号 (如 v1.19.34, 留空取消): " tag
    [ -n "$tag" ] || { pause; return; }
    install_version "$tag" || { pause; return; }
    restart_mihomo && echo "已重启: $(installed_ver)"
    pause
}
do_mirror() {
    echo "---- 下载加速设置 ----"
    echo "当前: $(get_mirror | sed 's/^$/直连 GitHub/')"
    echo "0. 直连 GitHub"
    echo "1. https://ghproxy.com/"
    echo "2. https://mirror.ghproxy.com/"
    echo "3. https://ghfast.top/"
    echo "4. https://gh-proxy.com/"
    read -rp "请选择: " c
    need_root || { pause; return; }
    mkdir -p "$CONFIG_DIR"
    case "$c" in
        0) rm -f "$MIRROR_FILE"; echo "已设为直连" ;;
        1) echo "https://ghproxy.com/" > "$MIRROR_FILE" ;;
        2) echo "https://mirror.ghproxy.com/" > "$MIRROR_FILE" ;;
        3) echo "https://ghfast.top/" > "$MIRROR_FILE" ;;
        4) echo "https://gh-proxy.com/" > "$MIRROR_FILE" ;;
        *) echo "无效选择" ;;
    esac
    pause
}
# 菜单 11: 一键共享家里网络 (傻瓜向导)
# 做的事 = 原来要在 Lucky 里配的 3 件: 证书 + 域名 DDNS + 入站监听
#   1 自签证书: 直接生成, 客户端加 skip-cert-verify: true 就行
#   2 真证书: 用 acme.sh + Cloudflare DNS-01 申请, 需 CF API Token (DNS:Edit)
# 域名: 必须用 CF 上 DNS-only (灰云) 的子域名, 橙云代理只走 HTTP, HY2 的 UDP
#   过不去, 也拿不到真实 IP. 没域名就留空, 直接用公网 IPv6 地址连.
# DDNS: 填了 CF Token 就由本脚本每 5 分钟更新 AAAA, 前缀漂了也不怕;
#   不填就不用 DDNS, 但 240e 前缀一变客户端就得改地址. Lucky 已在跑 DDNS
#   的话别两边同时更新同一个域名, 二选一.
do_home_share() {
    need_root || { pause; return; }
    [ -x "$BIN" ] || { echo "mihomo 未安装, 先用菜单 1 安装"; pause; return; }
    command -v openssl >/dev/null 2>&1 || { echo "未安装 openssl"; pause; return; }
    local v6 domain port user pass cert_mode cf_token root_domain zone_id
    v6="$(ip -6 addr show scope global 2>/dev/null | grep -o '240e:[0-9a-f:]*' | head -1)"
    echo "---- 一键共享家里网络 ----"
    echo "当前公网 IPv6: ${v6:-没拿到 (检查路由器 IPv6 是否开了)}"
    [ -n "$v6" ] || echo "注意: 没公网 IPv6 的话, 外面连不进来, 先去路由器开 IPv6"
    read -rp "域名 (如 hy2.example.com, 没域名直接回车用 IPv6): " domain
    read -rp "端口 [19888]: " port; port="${port:-19888}"
    read -rp "用户名 [user1]: " user; user="${user:-user1}"
    read -rp "密码 (留空自动生成): " pass
    [ -n "$pass" ] || pass="$(openssl rand -hex 12)"
    echo "证书: 1 自签 (默认, 客户端 skip-cert-verify) / 2 Let's Encrypt (需 CF Token)"
    read -rp "请选择 [1]: " cert_mode; cert_mode="${cert_mode:-1}"
    cf_token=""
    if [ "$cert_mode" = "2" ] || [ -n "$domain" ]; then
        read -rp "Cloudflare API Token (留空=不做 DDNS/真证书): " cf_token
    fi
    mkdir -p "$CONFIG_DIR"
    # --- 证书 ---
    if [ "$cert_mode" = "2" ] && [ -n "$cf_token" ] && [ -n "$domain" ]; then
        echo "$cf_token" > "$CF_TOKEN_FILE"; chmod 600 "$CF_TOKEN_FILE"
        if ! command -v acme.sh >/dev/null 2>&1 && [ ! -x "$HOME/.acme.sh/acme.sh" ]; then
            echo "正在安装 acme.sh..."
            curl -fsSL --http1.1 https://get.acme.sh | sh -s "email=admin@${domain#*.}"
            [ -x "$HOME/.acme.sh/acme.sh" ] || { echo "acme.sh 安装失败, 改用自签"; cert_mode=1; }
        fi
        if [ "$cert_mode" = "2" ] && [ -x "$HOME/.acme.sh/acme.sh" ]; then
            export CF_Token="$cf_token"
            "$HOME/.acme.sh/acme.sh" --issue --dns dns_cf -d "$domain" --keylength ec-256 \
                && "$HOME/.acme.sh/acme.sh" --install-cert -d "$domain" \
                    --key-file "$SHARE_KEY" --fullchain-file "$SHARE_CERT" \
                    --reloadcmd "systemctl restart mihomo 2>/dev/null || true" \
                && echo "真证书已装好: $SHARE_CERT" || { echo "真证书申请失败, 改用自签"; cert_mode=1; }
        fi
    fi
    if [ "$cert_mode" != "2" ]; then
        openssl req -x509 -newkey rsa:2048 -keyout "$SHARE_KEY" -out "$SHARE_CERT" -days 3650 -nodes \
            -subj "/CN=${domain:-home}" 2>/dev/null && chmod 600 "$SHARE_KEY" && echo "自签证书已生成: $SHARE_CERT"
    fi
    # --- DDNS (CF AAAA, 每 5 分钟) ---
    # Zone 不一定是最后两段 (如 p4.netlib.re / eee.xx.kg), 逐级往上试
    if [ -n "$cf_token" ] && [ -n "$domain" ]; then
        zone_id=""; root_domain=""; cand="$domain"
        while [ -n "$cand" ]; do
            zone_id="$(curl -fsSL --http1.1 -H "Authorization: Bearer $cf_token" "https://api.cloudflare.com/client/v4/zones?name=$cand" 2>/dev/null | grep -o '"id":"[0-9a-f]*"' | head -1 | cut -d'"' -f4)"
            if [ -n "$zone_id" ]; then root_domain="$cand"; break; fi
            case "$cand" in *.*.*) cand="${cand#*.}" ;; *) break ;; esac
        done
        if [ -n "$zone_id" ]; then
            echo "CF Zone: $root_domain ($zone_id)"
            cat > "$DDNS_SCRIPT" <<EOF
#!/usr/bin/env bash
# mihomo 共享 DDNS: 更新 $domain 的 AAAA 到当前公网 IPv6
DOMAIN="$domain"
TOKEN="\$(cat $CF_TOKEN_FILE 2>/dev/null)"
ZONE="$zone_id"
IP=\$(ip -6 addr show scope global 2>/dev/null | grep -o '240e:[0-9a-f:]*' | head -1)
[ -n "\$IP" ] || exit 0
RID=\$(curl -fsSL -H "Authorization: Bearer \$TOKEN" "https://api.cloudflare.com/client/v4/zones/\$ZONE/dns_records?type=AAAA&name=\$DOMAIN" | grep -o '"id":"[0-9a-f]*"' | head -1 | cut -d'"' -f4)
if [ -z "\$RID" ]; then
  curl -fsSL -X POST -H "Authorization: Bearer \$TOKEN" -H "Content-Type: application/json" \\
    -d "{\\"type\\":\\"AAAA\\",\\"name\\":\\"\$DOMAIN\\",\\"content\\":\\"\$IP\\",\\"ttl\\":60,\\"proxied\\":false}" \\
    "https://api.cloudflare.com/client/v4/zones/\$ZONE/dns_records" >/dev/null
else
  curl -fsSL -X PUT -H "Authorization: Bearer \$TOKEN" -H "Content-Type: application/json" \\
    -d "{\\"type\\":\\"AAAA\\",\\"name\\":\\"\$DOMAIN\\",\\"content\\":\\"\$IP\\",\\"ttl\\":60,\\"proxied\\":false}" \\
    "https://api.cloudflare.com/client/v4/zones/\$ZONE/dns_records/\$RID" >/dev/null
fi
EOF
            chmod +x "$DDNS_SCRIPT"
            (crontab -l 2>/dev/null | grep -v "mihomo-cf-ddns.sh"; echo "*/5 * * * * $DDNS_SCRIPT >/dev/null 2>&1") | crontab -
            "$DDNS_SCRIPT"; echo "DDNS 已开启 (每 5 分钟, DNS-only, 不走 CF 代理)"
        else echo "CF Zone 查不到 ($root_domain), DDNS 没开, 请检查 Token 权限 (Zone:DNS:Edit)"; fi
    fi
    # --- 监听 + 规则 ---
    cp -f "$CONFIG" "$CONFIG.bak.$(date +%Y%m%d%H%M%S)" 2>/dev/null || true
    grep -q "^ipv6:" "$CONFIG" 2>/dev/null || echo "ipv6: true" >> "$CONFIG"
    if ! grep -q "hysteria2-in" "$CONFIG" 2>/dev/null; then
        cat >> "$CONFIG" <<EOF
listeners:
  - name: hysteria2-in
    type: hysteria2
    port: $port
    listen: "::"
    users:
      $user: $pass
    certificate: $SHARE_CERT
    private-key: $SHARE_KEY
EOF
        echo "已写入 listeners/hysteria2-in"
    else
        sed -i "/users:/{n;s|.*|      $user: $pass|}" "$CONFIG"
        echo "hysteria2-in 已存在, 已更新用户/密码为 $user (端口/证书请手动核对)"
    fi
    grep -q "192.168.2.0/24" "$CONFIG" 2>/dev/null || sed -i "/^rules:/a\  - IP-CIDR,192.168.2.0/24,DIRECT,no-resolve\n  - GEOIP,private,DIRECT,no-resolve" "$CONFIG"
    if ! check_config; then echo "配置校验失败, 备份在 $CONFIG.bak.*, 请检查"; pause; return; fi
    restart_mihomo
    # --- 输出客户端配置 ---
    local server skip
    server="${domain:-$v6}"; skip="true"
    [ "$cert_mode" = "2" ] && skip="false"
    cat > "$CONFIG_DIR/home-share-client.yaml" <<EOF
# 客户端节点 (粘贴到手机/电脑的 Clash / FlClash 配置里)
- name: 家里-HY2
  type: hysteria2
  server: $server
  port: $port
  user: $user
  password: $pass
  sni: ${domain:-$server}
  alpn: [h3]
  skip-cert-verify: $skip
EOF
    echo "================ 客户端配置 ($CONFIG_DIR/home-share-client.yaml) ================"
    cat "$CONFIG_DIR/home-share-client.yaml"
    echo "==== 请记下来, 手机上要用 ===="
    echo "服务器: $server  端口: $port  用户名: $user  密码: $pass"
    echo "分享链接: "
    echo -e "\033[1;36mhysteria2://$user:$pass@$server:$port/?sni=${domain:-$server}&alpn=h3#家里-HY2\033[0m"
    echo "密码已同时写进 $CONFIG 和 $CONFIG_DIR/home-share-client.yaml, 忘了就跑菜单 12 查看, 不用输命令查"
    echo "注意: 域名解析必须是 DNS-only (灰云); 外面设备也得有 IPv6, 纯 IPv4 的 WiFi 连不上, 那种情况走 Tailscale 备用"
    pause
}
do_uninstall() {
    need_root || { pause; return; }
    read -rp "确认卸载 mihomo? [y/N]: " a; [ "$a" = "y" ] || { echo "已取消"; pause; return; }
    read -rp "同时删除配置 /etc/mihomo? [y/N]: " b
    has_systemd && { systemctl stop mihomo 2>/dev/null; systemctl disable mihomo 2>/dev/null; rm -f "$SERVICE_FILE"; systemctl daemon-reload; }
    kill_stray_mihomo
    (crontab -l 2>/dev/null | grep -v "mihomo.sh --auto-update") | crontab - 2>/dev/null || true
    rm -f "$BIN"
    [ "$b" = "y" ] && rm -rf "$CONFIG_DIR" || echo "配置保留在 $CONFIG_DIR"
    echo "已卸载"
    pause
}
auto_update() {
    # cron 调用: 有新版才升级并重启, 无新版不做任何事
    need_root || exit 1
    local latest cur
    latest="$(latest_tag)"; cur="$(installed_ver)"
    [ -n "$latest" ] || { echo "$(date): 获取最新版失败"; exit 1; }
    case "$cur" in *"$latest"*) echo "$(date): 已是最新 $latest"; exit 0;; esac
    echo "$(date): $cur -> $latest, 开始升级"
    install_version "$latest" && restart_mihomo
}
do_show_share() {
    # 菜单 12: 不用输命令, 直接显示 HY2 分享链接 + 客户端节点 + 监听状态
    if ! grep -q "hysteria2-in" "$CONFIG" 2>/dev/null; then
        echo "还没开共享, 先跑菜单 11 一键共享家里网络"; pause; return
    fi
    local port user pass server link
    port="$(awk '/hysteria2-in/{f=1} f&&/port:/{print $2; exit}' "$CONFIG")"
    user="$(awk '/users:/{f=1; next} f&&NF{gsub(/:/,"",$1); print $1; exit}' "$CONFIG")"
    pass="$(awk '/users:/{f=1; next} f&&NF{print $2; exit}' "$CONFIG")"
    server="$(grep -m1 "^  server:" "$CONFIG_DIR/home-share-client.yaml" 2>/dev/null | awk '{print $2}')"
    [ -n "$server" ] || server="$(grep -m1 '^DOMAIN=' "$DDNS_SCRIPT" 2>/dev/null | cut -d'"' -f2)"
    [ -n "$server" ] || server="$(ip -6 addr show scope global 2>/dev/null | grep -o '240e:[0-9a-f:]*' | head -1)"
    link="hysteria2://$user:$pass@$server:$port/?sni=$server&alpn=h3#家里-HY2"
    echo "================ 家里共享 (HY2) ================"
    echo "服务器: $server  端口: ${port:-19888}  用户名: $user  密码: $pass"
    echo ""
    echo "分享链接 (复制到手机客户端导入):"
    echo -e "\033[1;36m$link\033[0m"
    echo ""
    echo "客户端节点:"
    echo "- name: 家里-HY2"
    echo "  type: hysteria2"
    echo "  server: $server"
    echo "  port: ${port:-19888}"
    echo "  user: $user"
    echo "  password: $pass"
    echo "  sni: $server"
    echo "  alpn: [h3]"
    echo ""
    echo "监听状态:"
    ss -ulnp 2>/dev/null | grep -w "${port:-19888}" || echo "19888 没在监听, 先重启 mihomo (菜单 5, 飞牛上用 kill + nohup)"
    echo "DDNS: $(crontab -l 2>/dev/null | grep -q mihomo-cf-ddns && echo "已开, 每 5 分钟" || echo "没开")"
    echo "证书: $SHARE_CERT"
    pause
}
do_ui() {
    # 菜单 13: 下载 zashboard 面板, 不用等 mihomo 自己去 GitHub 下
    need_root || { pause; return; }
    [ -x "$BIN" ] || { echo "mihomo 未安装, 先用菜单 1 安装"; pause; return; }
    command -v unzip >/dev/null 2>&1 || command -v python3 >/dev/null 2>&1 || { echo "需要 unzip 或 python3 来解压"; pause; return; }
    local url mirror tmp
    mirror="$(get_mirror)"
    [ -n "$mirror" ] || mirror="https://gh-proxy.com/"
    url="${mirror}https://github.com/Zephyruso/zashboard/archive/refs/heads/gh-pages.zip"
    echo "正在下载 zashboard: $url"
    tmp="$(mktemp -d)" || return 1
    if ! curl -fsSL --http1.1 --retry 2 -o "$tmp/ui.zip" "$url"; then
        echo "下载失败, 试试菜单 9 换个加速再跑菜单 13"; rm -rf "$tmp"; pause; return
    fi
    # 写配置: external-ui + zashboard, 去掉旧的 metacubexd
    sed -i '/^external-ui:/d; /^external-ui-url:/d; /^external-ui-name:/d' "$CONFIG" 2>/dev/null || true
    cat >> "$CONFIG" <<'EOF'
external-ui: ui
external-ui-name: zashboard
external-ui-url: "https://github.com/Zephyruso/zashboard/archive/refs/heads/gh-pages.zip"
EOF
    mkdir -p "$CONFIG_DIR/ui"
    if command -v unzip >/dev/null 2>&1; then
        unzip -qo "$tmp/ui.zip" -d "$tmp" && cp -rf "$tmp"/zashboard-gh-pages/* "$CONFIG_DIR/ui/"
    else
        python3 -c "import zipfile,sys; z=zipfile.ZipFile(sys.argv[1]); [z.extract(n, sys.argv[2]) for n in z.namelist()]" "$tmp/ui.zip" "$tmp"
        cp -rf "$tmp"/zashboard-gh-pages/* "$CONFIG_DIR/ui/"
    fi
    rm -rf "$tmp"
    [ -f "$CONFIG_DIR/ui/index.html" ] || { echo "解压后没找到 index.html, 面板可能没下全"; pause; return; }
    echo "面板已装好: $CONFIG_DIR/ui/index.html"
    if ! check_config; then echo "配置校验失败, 请检查"; pause; return; fi
    restart_mihomo
    echo -e "\033[1;36m后台: $(backend_url)\033[0m"
    pause
}
do_direct_provider() {
    # 菜单 14: 加一个不走代理更新的订阅 (如 MIA): 直连拉取, 每 1 小时更新一次
    need_root || { pause; return; }
    grep -q "^proxy-providers:" "$CONFIG" 2>/dev/null || { echo "当前不是 qichiyuhub 模板, 先用菜单 2 -> 5 恢复模板"; pause; return; }
    grep -q "proxy: 直连" "$CONFIG" 2>/dev/null || echo "注意: 模板里没有 proxy: 直连, 拉订阅可能走代理"
    local name url
    read -rp "提供商名字 [MIA]: " name; name="${name:-MIA}"
    read -rp "订阅地址: " url; [ -n "$url" ] || { echo "地址为空, 已取消"; pause; return; }
    cp -f "$CONFIG" "$CONFIG.bak.$(date +%Y%m%d%H%M%S)" 2>/dev/null || true
    if grep -q "^  $name:" "$CONFIG"; then
        sed -i "/^  $name:/s|url: \"[^\"]*\"|url: \"$url\"|" "$CONFIG"
        sed -i "/^  $name:/s|interval: [0-9]*|interval: 3600|" "$CONFIG"
        grep -q "^  $name:.*interval:" "$CONFIG" || sed -i "/^  $name:/s|}|, interval: 3600}|" "$CONFIG"
        echo "已更新 $name 的订阅地址, 每小时直连更新一次"
    else
        sed -i "/^  HH:/a\\  $name: {<<: *P, url: \"$url\", interval: 3600}" "$CONFIG"
        echo "已加上 $name, 直连拉取, 每 1 小时更新一次"
    fi
    grep -m1 "^  $name:" "$CONFIG"
    check_config && restart_mihomo
    echo "面板 -> 代理提供商里能看到 $name, 说明拉到了"
    pause
}
show_menu() {
    clear 2>/dev/null || true
    local st_color st_text
    if is_running; then st_color="\033[1;32m"; st_text="运行中"; else st_color="\033[1;31m"; st_text="未运行"; fi
    echo "=================================="
    echo "     mihomo 裸核+web 管理脚本"
    echo "          快捷键: sudo mh"
    echo "=================================="
    echo -e "内核: $(installed_ver) | 状态: ${st_color}${st_text}\033[0m"
    echo -e "\033[1;36m后台: $(backend_url)\033[0m"
    echo ""
    echo "1. 安装/升级 mihomo"
    echo "2. 配置管理 (更新配置 / 更换订阅)"
    echo "3. 证书管理 (生成自签证书 / 检测)"
    echo "4. 启动 / 停止 mihomo"
    echo "5. 重启 mihomo"
    echo "6. 查看日志"
    echo "7. 自动更新设置"
    echo "8. 更换内核版本"
    echo "9. 下载加速设置"
    echo "10. 卸载 mihomo"
    echo "11. 一键共享家里网络 (IPv6 + 域名 + 证书, 傻瓜向导)"
    echo "12. 查看家里共享 (HY2 分享链接 / 用户密码)"
    echo "13. 下载/更新面板 (zashboard)"
    echo "0. 退出"
    echo ""
}
main() {
    [ "${1:-}" = "--auto-update" ] && { auto_update; exit $?; }
    [ "${1:-}" = "--help" ] && { echo "用法: sudo bash $0 [--auto-update]"; exit 0; }
    while true; do
        show_menu
        read -rp "请选择: " choice
        case "$choice" in
            1) do_install ;;
            2) do_config ;;
            3) do_cert ;;
            4) do_start_stop ;;
            5) do_restart ;;
            6) do_logs ;;
            7) do_auto_update ;;
            8) do_change_version ;;
            9) do_mirror ;;
            10) do_uninstall ;;
            11) do_home_share ;;
            12) do_show_share ;;
            13) do_ui ;;
            0) echo "退出"; exit 0 ;;
            *) echo "无效选择"; pause ;;
        esac
    done
}
main "$@"
