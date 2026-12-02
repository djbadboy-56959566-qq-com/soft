#!/usr/bin/env bash
# mihomo 管理脚本 v1.1.9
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
VERSION="1.1.9"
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
has_systemd() { command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; }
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
write_default_config() {
    mkdir -p "$CONFIG_DIR"
    [ -f "$CONFIG" ] && return 0
    cat > "$CONFIG" <<'EOF'
mixed-port: 7890
allow-lan: true
mode: rule
log-level: info
external-controller: 127.0.0.1:9090
dns:
  enable: true
  ipv6: false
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
    echo "已生成默认配置 $CONFIG (无节点, 请用菜单 2 填订阅)"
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
        echo "---- 配置管理 ----"
        echo "当前订阅: $([ -f "$SUB_FILE" ] && cat "$SUB_FILE" || echo 未设置)"
        echo "1. 从订阅更新配置"
        echo "2. 更换订阅地址"
        echo "3. 手动编辑配置"
        echo "4. 备份当前配置"
        echo "0. 返回"
        read -rp "请选择: " c
        case "$c" in
            1)
                [ -f "$SUB_FILE" ] || { echo "先选 2 设置订阅地址"; continue; }
                cp -f "$CONFIG" "$CONFIG.bak.$(date +%Y%m%d%H%M%S)" 2>/dev/null || true
                echo "正在拉取订阅..."
                if curl -fsSL --retry 2 -o "$CONFIG.new" "$(cat "$SUB_FILE")"; then
                    mv -f "$CONFIG.new" "$CONFIG"
                    if check_config; then echo "配置有效"; has_systemd && systemctl restart mihomo && echo "已重启生效"
                    else echo "配置校验失败, 已保留原备份, 请检查订阅"; fi
                else echo "订阅拉取失败"; rm -f "$CONFIG.new"; fi
                ;;
            2) read -rp "输入订阅地址: " u; [ -n "$u" ] && { mkdir -p "$CONFIG_DIR"; echo "$u" > "$SUB_FILE"; echo "已保存"; } ;;
            3) ${EDITOR:-vi} "$CONFIG"; check_config ;;
            4) cp -f "$CONFIG" "$CONFIG.bak.$(date +%Y%m%d%H%M%S)" && echo "备份完成" ;;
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
    has_systemd || { echo "无 systemd, 无法用服务管理"; pause; return; }
    if is_running; then systemctl stop mihomo && echo "已停止"; else systemctl start mihomo && echo "已启动"; fi
    sleep 1; systemctl is-active mihomo
    pause
}
do_restart() {
    need_root || { pause; return; }
    has_systemd || { echo "无 systemd"; pause; return; }
    check_config || { echo "配置校验失败, 未重启"; pause; return; }
    systemctl restart mihomo && echo "已重启"; sleep 1; systemctl is-active mihomo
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
    has_systemd && systemctl restart mihomo && echo "已重启: $(installed_ver)"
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
        sed -i "s/^\(\s*$user:\s*\).*/\1$pass/" "$CONFIG"
        echo "hysteria2-in 已存在, 只更新了密码 (端口/证书请手动核对)"
    fi
    grep -q "192.168.2.0/24" "$CONFIG" 2>/dev/null || sed -i "/^rules:/a\  - IP-CIDR,192.168.2.0/24,DIRECT,no-resolve\n  - GEOIP,private,DIRECT,no-resolve" "$CONFIG"
    if ! check_config; then echo "配置校验失败, 备份在 $CONFIG.bak.*, 请检查"; pause; return; fi
    has_systemd && systemctl restart mihomo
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
    install_version "$latest" && has_systemd && systemctl restart mihomo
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
    if has_systemd; then systemctl restart mihomo; else echo "飞牛无 systemd, 手动重启一次生效: pkill -f \"mihomo -d /etc/mihomo\"; nohup $BIN -d $CONFIG_DIR >/var/log/mihomo.log 2>&1 &"; fi
    echo -e "\033[1;36m后台: $(backend_url)\033[0m"
    pause
}
show_menu() {
    clear 2>/dev/null || true
    local st_color st_text
    if is_running; then st_color="\033[1;32m"; st_text="运行中"; else st_color="\033[1;31m"; st_text="未运行"; fi
    echo "=================================="
    echo " Mihomo 裸核+web后台管理脚本--sudo mh"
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
