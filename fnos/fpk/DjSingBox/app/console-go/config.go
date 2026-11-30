// 生成 sing-box 1.14.6 配置并校验后才替换。
// 注意 1.14 已删的写法: dns outbound、inbound 的 sniff、
// dns.fakeip 顶层字段 —— 全部按新版迁移文档写。
package main

import (
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"
)

// 规则文件超过这个时间没更新过, 就重新下载一次。
const ruleSetMaxAge = 7 * 24 * time.Hour

var ruleSetFiles = map[string]string{
	"geosite-cn.srs": "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-cn.srs",
	"geoip-cn.srs":   "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-cn.srs",
}

// ensureRuleSets 保证数据目录里有国内规则文件: 缺了就下载,
// 已有但超过 7 天没更新过就重新下载, 没过期直接用, 不重复下载。
// 更新失败不报错也不影响配置生成, 留旧文件顶着, 只记一行日志。
func (a *App) ensureRuleSets() error {
	for name, u := range ruleSetFiles {
		path := filepath.Join(a.dataDir, name)
		if st, err := os.Stat(path); err == nil && st.Size() > 1000 {
			if time.Since(st.ModTime()) <= ruleSetMaxAge {
				continue
			}
			a.logf("规则文件 %s 已超过 7 天, 重新下载", name)
		}
		if err := a.downloadRuleSet(name, u, path); err != nil {
			if _, err2 := os.Stat(path); err2 == nil {
				a.logf("规则文件 %s 更新失败, 用旧文件顶着: %v", name, err)
				continue
			}
			return fmt.Errorf("国内规则文件下载失败, 请检查网络再试")
		}
	}
	return nil
}

// acceleratorURL 把加速地址前缀和原地址拼成加速后的地址。
// 保存时尾斜杠会被去掉, 这里统一补一个, 否则拼出来是
// "http://127.0.0.1:18081http://..." 这种坏地址。
func acceleratorURL(acc, u string) string {
	return strings.TrimRight(acc, "/") + "/" + u
}

// downloadRuleSet 下一个规则文件: 直连失败时按顺序轮换试内置 5 个加速
// (raw.githubusercontent.com 在家宽下有时会被重置)。
// 先写临时文件, 超过 1000 字节才替换旧文件 (见 downloadFile)。
func (a *App) downloadRuleSet(name, u, path string) error {
	err := downloadFile(u, path)
	if err == nil {
		a.logf("规则文件 %s 已下载", name)
		return nil
	}
	list := builtinAcceleratorList()
	for _, i := range a.accelTryOrder() {
		acc := list[i]
		a.logf("规则文件 %s 直连下载失败, 经内置加速 %d 重试", name, i+1)
		err2 := downloadFile(acceleratorURL(acc, u), path)
		a.accelMarkUsed(i)
		if err2 == nil {
			a.logf("规则文件 %s 经内置加速 %d 下载成功", name, i+1)
			return nil
		}
		err = err2
	}
	return err
}

func downloadFile(u, path string) error {
	client := &http.Client{Timeout: 30 * time.Second}
	req, err := http.NewRequest("GET", u, nil)
	if err != nil {
		return err
	}
	req.Header.Set("User-Agent", browserUA)
	resp, err := client.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode != 200 {
		return fmt.Errorf("下载返回 %d", resp.StatusCode)
	}
	tmp := path + ".tmp"
	f, err := os.Create(tmp)
	if err != nil {
		return err
	}
	if _, err := io.Copy(f, io.LimitReader(resp.Body, 20<<20)); err != nil {
		f.Close()
		os.Remove(tmp)
		return err
	}
	f.Close()
	if st, err := os.Stat(tmp); err != nil || st.Size() < 1000 {
		os.Remove(tmp)
		return fmt.Errorf("下载的文件太小, 可能没下全")
	}
	return os.Rename(tmp, path)
}

const (
	mixedPort  = 17890
	clashAPI   = "127.0.0.1:19090"
	tunIface   = "djsb0"
	tunAddress = "172.19.1.1/30"
	// TUN 的 IPv6 地址: 用跟局域网 ULA (fd00:1:2:3::/64) 不同的 /64,
	// 避免两个接口同前缀冲突。手机开 IPv6 后走网关, IPv6 流量要进 TUN
	// 才走代理, 没这个地址 TUN 只有 IPv4, 手机的 IPv6 直接走路由器
	// 被墙拦 (2026-11-30 实测: 开 IPv6 后油管谷歌打不开)。
	tunAddress6 = "fd00:1:2:4::1/64"
	// fake-ip 的 IPv6 段: 用文档段 2001:db8::/32, 不是私有地址,
	// 这样 ip_is_private 规则不会把它误判直连 (ULA fd00::/8 是私有,
	// 用了会被直连)。跟 TUN 地址、局域网 ULA 都不冲突。
	fakeIP6Range = "2001:db8::/32"
)

// 常见 DoH (DNS over HTTPS) 服务域名: 浏览器会绕过系统 DNS
// 直接用它们解析, 拿到真 IP 后直连行为时好时坏。DNS 规则和路由
// 规则都拒掉, 逼浏览器走系统 DNS (sing-box fake-ip)。
// 注意: 必须是 var 不能是 const, Go 里 []string 字面量不是常量表达式。
var dohDomains = []string{
	"dns.google", "cloudflare-dns.com", "dns.cloudflare.com",
	"one.one.one.one", "doh.opendns.com", "doh.dns.sb",
	"dns.quad9.net", "doh.ffmuc.net", "dns.adguard-dns.com",
	"dns.adguard.com", "doh.libredns.gr", "dns.nextdns.io",
}

// buildConfig 按双线路模板生成配置。
// mode: auto=国内直连+国外自动选最快; direct-first=国内直连+国外手动选;
// proxy=全部走国外代理。
func buildConfig(s *Settings, nodes []map[string]any, dataDir string, dns dnsChoice) map[string]any {
	var nodeTags []string
	var outbounds []map[string]any
	outbounds = append(outbounds,
		map[string]any{"type": "direct", "tag": "direct"},
		map[string]any{"type": "block", "tag": "block"},
	)
	for _, n := range nodes {
		tag, _ := n["tag"].(string)
		if tag == "" {
			continue
		}
		nodeTags = append(nodeTags, tag)
		outbounds = append(outbounds, n)
	}
	autoMembers := append([]string{}, nodeTags...)
	manualMembers := append([]string{}, nodeTags...)
	if len(autoMembers) == 0 {
		autoMembers = []string{"direct"}
	}
	manualMembers = append(manualMembers, "direct")
	def := "direct"
	if len(nodeTags) > 0 {
		def = nodeTags[0]
	}
	// 固定了节点: 手动组默认就是它, 流量出口也直接走手动组,
	// 自动模式也不再让 urltest 自己换节点 (防跳地区); urltest 组
	// 还在, 只用来给固定节点做健康检查和测速。固定节点不在列表
	// 里 (比如订阅更新后没了) 就当没固定。
	pinned := ""
	for _, t := range nodeTags {
		if t == s.PinnedNode {
			pinned = t
			break
		}
	}
	if pinned != "" {
		def = pinned
	}
	outbounds = append(outbounds,
		map[string]any{"type": "urltest", "tag": "proxy-auto", "outbounds": autoMembers,
			"url": "https://www.gstatic.com/generate_204", "interval": "3m", "tolerance": 100},
		map[string]any{"type": "selector", "tag": "proxy-manual", "outbounds": manualMembers, "default": def},
	)

	final := "proxy-auto"
	switch s.Mode {
	case "direct-first":
		final = "proxy-manual"
	case "proxy":
		final = "proxy-manual"
	}
	if pinned != "" {
		final = "proxy-manual"
	}

	inbounds := []map[string]any{
		{"type": "mixed", "tag": "mixed-in", "listen": "0.0.0.0", "listen_port": mixedPort},
	}
	if s.TUN {
		inbounds = append(inbounds, map[string]any{
			"type": "tun", "tag": "tun-in", "interface_name": tunIface,
			// 双栈: IPv4 + IPv6 都进 TUN。只给 IPv4 时手机开 IPv6
			// 后 IPv6 流量不进 TUN, 直接走路由器被墙拦。
			"address": []string{tunAddress, tunAddress6}, "auto_route": true, "strict_route": true,
			// auto_redirect: Linux 上官方推荐, 专治旁路由转发流量
			// (2026-11-30 NAS 实测: 没开时网关下浏览器拿的是污染 IP)。
			"auto_redirect": true,
		})
	}

	rules := []map[string]any{
		{"action": "sniff"},
		{"protocol": "dns", "action": "hijack-dns"},
		// QUIC (UDP 443) 直接拒掉, 逼浏览器回落 TCP: 网关下浏览器
		// 用 QUIC 连油管谷歌会失败, TCP 才通 (2026-11-30 NAS 实测)。
		{"port": []int{443}, "network": "udp", "action": "reject"},
		// 封 DoH: 浏览器 (Via/WebView) 会用 dns.google / cloudflare-dns.com
		// 做 DoH 解析, 绕过 sing-box 的 DNS, 拿到真 IP 后直连行为时好时坏
		// (2026-11-30 17:18 实测: 油管谷歌一次没进 sing-box DNS, 全是 DoH
		// 查询, 用户重开就又不通)。拒掉 DoH 域名, 浏览器只能走系统 DNS
		// (NAS 的 RDNSS = sing-box fake-ip), 解析和分流才受控。
		{"domain_suffix": dohDomains, "action": "reject"},
		// 封硬编码 DoH IP: 浏览器不用域名、直接连 [2001::1]:443 做 DoH
		// (2026-11-30 17:20-17:23 实测: 手机 35 次连 [2001::1]:443, 经代
		// 理无 TLS 证书返回, 且油管谷歌一次没进 sing-box DNS)。域名规则拦
		// 不住按 IP 直连的 DoH, 只能按 IP 拒掉, 逼它回落到系统 DNS。
		{"ip_cidr": []string{"2001::1/128"}, "action": "reject"},
	}
	if s.Mode != "proxy" {
		rules = append(rules,
			map[string]any{"rule_set": "geosite-cn", "outbound": "direct"},
			// 注意: 不要加 geoip-cn! 污染 IP 是中国 IP, 会把油管谷歌
			// (SNI 是外国域名) 误判直连, 直连到假地址 TLS 握手被干扰
			// 就报 ERR_SSL_VERSION_OR_CIPHER_MISMATCH (2026-11-30 实测)。
			// 只按域名 (geosite-cn) + 私有地址判直连。
			map[string]any{"ip_is_private": true, "outbound": "direct"},
		)
	}

	cfg := map[string]any{
		"log": map[string]any{"level": "info", "timestamp": true},
		"dns": map[string]any{
			// 四个上游都在这里定义, 规则只指到探活选中的那两个 tag
			// (dns.cnTag / dns.globalTag): 主挂了自动切备的。
			// 注意: 直连 DNS 不能写 detour direct, 1.14 会报
			// "detour to an empty direct outbound makes no sense" 而拒绝启动。
			// 用 TCP 不用 UDP: 有些网络会拦 UDP 53, TCP 更稳, 阿里/腾讯都支持。
			"servers": []map[string]any{
				dnsServer("tcp", "dns-direct", dnsCNPrimary()),
				dnsServer("tcp", "dns-direct2", dnsCNBackup()),
				dnsServer("tls", "dns-proxy", dnsGlobalPrimary(), "proxy-auto"),
				dnsServer("tls", "dns-proxy2", dnsGlobalBackup(), "proxy-auto"),
				{"type": "fakeip", "tag": "fakeip", "inet4_range": "198.18.0.0/15", "inet6_range": fakeIP6Range},
			},
			"rules": []map[string]any{
				// 先拒 DoH 域名解析, 再走正常规则 (见路由里的同名规则)。
				{"domain_suffix": dohDomains, "action": "reject"},
				{"rule_set": "geosite-cn", "action": "route", "server": dns.cnTag},
				{"query_type": []string{"A", "AAAA"}, "action": "route", "server": "fakeip"},
				{"action": "route", "server": dns.globalTag},
			},
			// prefer_ipv4: A 和 AAAA 都回, 优先 IPv4。之前 ipv4_only
			// 时手机开 IPv6 后浏览器的 IPv6 流量不进 TUN 直接走路由器
			// 被墙拦; 现在 TUN 有 IPv6 了, AAAA 也能走代理。
			"strategy": "prefer_ipv4",
		},
		"inbounds":  inbounds,
		"outbounds": outbounds,
		"route": map[string]any{
			"rules": rules,
			// 规则文件由控制台自己下载到数据目录 (本地 rule-set), 不用
			// sing-box 远程拉: 远程拉要用核心自己的 DNS 解析, 一旦上游
			// DNS 不通核心就起不来; 本地文件还能离线用。
			"rule_set": []map[string]any{
				{"type": "local", "tag": "geosite-cn", "format": "binary",
					"path": filepath.Join(dataDir, "geosite-cn.srs")},
				{"type": "local", "tag": "geoip-cn", "format": "binary",
					"path": filepath.Join(dataDir, "geoip-cn.srs")},
			},
			"final":                 final,
			"auto_detect_interface": true,
			// 1.14 强制要求: 不写会直接 FATAL。规则文件已改成本地,
			// 启动时不再需要它去解析下载地址, 只做节点域名的解析。
			// 也跟探活走: 国内主挂了, 节点域名也用备的解析。
			"default_domain_resolver": dns.cnTag,
		},
		"experimental": map[string]any{
			"clash_api":  map[string]any{"external_controller": clashAPI, "default_mode": "rule"},
			"cache_file": map[string]any{"enabled": true, "path": "cache.db", "store_fakeip": true, "store_dns": true},
		},
	}
	return cfg
}

// dnsServer 一个 DNS 上游定义: 地址里带了端口就写 server_port
// (测试用 127.0.0.1:15353 这类), 没带就用默认端口。
func dnsServer(typ, tag, addr string, detour ...string) map[string]any {
	defPort := 53
	if typ == "tls" {
		defPort = 853
	}
	host, port := splitHostPort(addr, defPort)
	m := map[string]any{"type": typ, "tag": tag, "server": host}
	if port != defPort {
		m["server_port"] = port
	}
	if len(detour) > 0 {
		m["detour"] = detour[0]
	}
	return m
}

// applyConfig 生成新配置, 先跑 sing-box check, 过了才替换并重启, 失败保留旧配置。
// 生成前先探活 DNS 上游, 主备按通的选。
func (a *App) applyConfig() error {
	if err := a.ensureRuleSets(); err != nil {
		return err
	}
	a.selectDNS()
	cfg := buildConfig(a.settings, a.nodes, a.dataDir, a.dnsChoice)
	data, err := json.MarshalIndent(cfg, "", "  ")
	if err != nil {
		return fmt.Errorf("生成配置失败")
	}
	tmp := filepath.Join(a.dataDir, "config.json.tmp")
	cfgPath := filepath.Join(a.dataDir, "config.json")
	if err := os.WriteFile(tmp, data, 0644); err != nil {
		return fmt.Errorf("写配置失败")
	}
	cmd := exec.Command(a.singboxBin, "check", "-c", tmp)
	if out, err := cmd.CombinedOutput(); err != nil {
		os.Remove(tmp)
		a.logf("sing-box check 失败: %s", string(out))
		return fmt.Errorf("新配置检查没通过, 已保留上次能用的配置")
	}
	if err := os.Rename(tmp, cfgPath); err != nil {
		return fmt.Errorf("替换配置失败")
	}
	if a.settings.Enabled {
		if err := a.restartCore(); err != nil {
			return fmt.Errorf("配置已保存, 但核心启动失败: %v", err)
		}
	}
	return nil
}
