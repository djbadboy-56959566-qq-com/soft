// 订阅拉取与解析: Clash YAML / Base64 订阅 / 明文节点链接 / 单个节点链接 / sing-box JSON。
// 支持的协议: vmess / vless / trojan / ss / hysteria2 / tuic。
package main

import (
	"bytes"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"os"
	"strconv"
	"strings"
	"time"

	"gopkg.in/yaml.v3"
)

var supportedTypes = map[string]bool{
	"vmess": true, "vless": true, "trojan": true,
	"shadowsocks": true, "hysteria2": true, "tuic": true,
}

const browserUA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"

// builtinAccelerators 内置的 5 个拉取加速地址, 写死在代码里,
// 不存进 settings.json (用户填的才存)。用户自填的先试, 再按顺序试这 5 个。
var builtinAccelerators = []string{
	"https://ghproxy.net/",
	"https://ghfast.top/",
	"https://gh-proxy.com/",
	"https://gh-proxy.org/",
	"https://ghproxy.xyz/",
}

// builtinAcceleratorList 返回内置加速列表。环境变量
// DJSINGBOX_BUILTIN_ACCELERATORS (逗号分隔) 只在本地测试时覆盖它,
// 正常使用永远是上面写死的 5 个。
func builtinAcceleratorList() []string {
	if v := os.Getenv("DJSINGBOX_BUILTIN_ACCELERATORS"); v != "" {
		var out []string
		for _, s := range strings.Split(v, ",") {
			if s = strings.TrimSpace(s); s != "" {
				out = append(out, s)
			}
		}
		if len(out) > 0 {
			return out
		}
	}
	return builtinAccelerators
}

// accelTryOrder 本轮要试的内置加速下标顺序: 从上次用过的下一个开始
// 轮换, 试完一圈回到开头。只放内存 (a.accIdx), 不存文件。
// 用 accMu 不用 a.mu, 见 accIdx 字段上的注释。
func (a *App) accelTryOrder() []int {
	a.accMu.Lock()
	defer a.accMu.Unlock()
	list := builtinAcceleratorList()
	n := len(list)
	if n == 0 {
		return nil
	}
	order := make([]int, 0, n)
	for k := 0; k < n; k++ {
		order = append(order, (a.accIdx+k)%n)
	}
	return order
}

// accelMarkUsed 记下这次试过的内置加速下标, 下次从它的下一个开始。
// 成功失败都记: 成功了下次换一个用, 5 个都失败下次从头再试。
func (a *App) accelMarkUsed(idx int) {
	a.accMu.Lock()
	defer a.accMu.Unlock()
	if n := len(builtinAcceleratorList()); n > 0 {
		a.accIdx = (idx + 1) % n
	}
}

// fetchSubscription 拉订阅, 每层超时 30 秒, 浏览器 UA, 最多 10MB:
// 订阅加速开 (默认): 1. 直连; 2. 内置 5 个加速地址轮换着试 (每次从上次
// 用过的下一个开始按顺序); 3. 经 DjMihomo 的 127.0.0.1:7890 (只把它当
// 一个本地代理端口用, 不读、不改 DjMihomo 的任何配置和文件); 4. 经自己
// 的核心 127.0.0.1:17890。
// 订阅加速关: 只直连 (国内三网直接能到的订阅不用加速), 直连失败就
// 直接报错, 不试加速和代理。
// 用户自填的加速地址已去掉 (2026-11-30), 只用内置 5 个。
// 层与层之间是死局关系: 新装时核心里还没有节点, 第 4 层帮不上忙,
// 所以第 2、3 层是关键; 都拉不到时, 还有粘贴内容导入兜底。
// 每一步的成功失败都记一行到日志, 都失败才返回错误, 旧节点不动。
func (a *App) fetchSubscription(subURL string) ([]byte, error) {
	body, err := fetchURL(subURL, nil)
	if err == nil {
		a.logf("订阅拉取成功: 直连")
		return body, nil
	}
	a.logf("订阅拉取失败: 直连 (%v)", err)

	// 订阅加速关了: 只直连, 不试加速和代理。
	if !a.subAccelOn() {
		return nil, fmt.Errorf("直连拉不到订阅 (订阅加速已关, 没试加速和代理)")
	}

	list := builtinAcceleratorList()
	for _, i := range a.accelTryOrder() {
		acc := list[i]
		accURL := acceleratorURL(acc, subURL)
		body, err = fetchURL(accURL, nil)
		a.accelMarkUsed(i)
		if err == nil {
			a.logf("订阅拉取成功: 经内置加速 %d", i+1)
			return body, nil
		}
		a.logf("订阅拉取失败: 经内置加速 %d (%v)", i+1, err)
	}

	if proxyAlive("127.0.0.1:7890") {
		body, err = fetchURL(subURL, proxyTransport("127.0.0.1:7890"))
		if err == nil {
			a.logf("订阅拉取成功: 经 DjMihomo")
			return body, nil
		}
		a.logf("订阅拉取失败: 经 DjMihomo (%v)", err)
	} else {
		a.logf("订阅拉取跳过: DjMihomo 没在跑")
	}

	a.mu.Lock()
	running := a.coreRunning()
	hasNodes := len(a.nodes) > 0
	a.mu.Unlock()
	if running && hasNodes {
		body, err = fetchURL(subURL, proxyTransport("127.0.0.1:17890"))
		if err == nil {
			a.logf("订阅拉取成功: 经自己的核心")
			return body, nil
		}
		a.logf("订阅拉取失败: 经自己的核心 (%v)", err)
	} else {
		a.logf("订阅拉取跳过: 自己的核心没在跑或还没有节点")
	}

	return nil, fmt.Errorf("直连、内置加速、DjMihomo、自己的核心都拉不到订阅")
}

// proxyAlive 只看端口通不通, 不读对方任何配置和文件。
func proxyAlive(addr string) bool {
	conn, err := net.DialTimeout("tcp", addr, 2*time.Second)
	if err != nil {
		return false
	}
	conn.Close()
	return true
}

func proxyTransport(addr string) *http.Transport {
	return &http.Transport{Proxy: http.ProxyURL(
		&url.URL{Scheme: "http", Host: addr})}
}

func fetchURL(subURL string, transport *http.Transport) ([]byte, error) {
	client := &http.Client{Timeout: 30 * time.Second}
	if transport != nil {
		client.Transport = transport
	}
	req, err := http.NewRequest("GET", subURL, nil)
	if err != nil {
		return nil, err
	}
	req.Header.Set("User-Agent", browserUA)
	resp, err := client.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		return nil, fmt.Errorf("订阅地址返回 %d", resp.StatusCode)
	}
	return io.ReadAll(io.LimitReader(resp.Body, 10<<20))
}

// ---- 字段白名单: 订阅里一个坏取值会让 sing-box 整个配置检查失败,
// 所以只保留合法的, 其余的丢掉或用缺省值, 不能让一个坏节点拖死全部节点。
// (以下取值全部用本地 sing-box 1.14.6 check 实测过。)

func validVmessSecurity(s string) string {
	switch s {
	case "auto", "aes-128-gcm", "chacha20-poly1305", "none", "zero":
		return s
	}
	return "auto"
}

func validTuicCC(cc string) string {
	switch cc {
	case "cubic", "new_reno", "bbr":
		return cc
	}
	return ""
}

func validVlessFlow(f string) string {
	if f == "xtls-rprx-vision" {
		return f
	}
	return ""
}

// validRealityKey 校验 reality 公钥: 须是 32 字节的 URL 安全 base64。
func validRealityKey(pbk string) bool {
	b, err := base64.RawURLEncoding.DecodeString(strings.TrimRight(pbk, "="))
	return err == nil && len(b) == 32
}

// realityTLS 给 vless 的 reality 补齐必填的 utls, 指纹缺省 chrome;
// 公钥非法时不写 reality, 只留普通 tls, 免得整个配置检查失败。
func realityTLS(sni string, insecure bool, fp, pbk, sid string) map[string]any {
	if fp == "" {
		fp = "chrome"
	}
	t := map[string]any{"enabled": true, "server_name": sni,
		"utls": map[string]any{"enabled": true, "fingerprint": fp}}
	if insecure {
		t["insecure"] = true
	}
	if validRealityKey(pbk) {
		t["reality"] = map[string]any{"enabled": true, "public_key": pbk, "short_id": sid}
	}
	return t
}

// validSSKey 校验 2022-blake3 系列方法的密码须是合法 base64 密钥且长度对,
// 否则 sing-box 初始化整个出站会失败。
func validSSKey(method, password string) bool {
	want := 0
	switch method {
	case "2022-blake3-aes-128-gcm":
		want = 16
	case "2022-blake3-aes-256-gcm", "2022-blake3-chacha20-poly1305":
		want = 32
	default:
		return true
	}
	s := strings.TrimRight(password, "=")
	if m := len(s) % 4; m != 0 {
		s += strings.Repeat("=", 4-m)
	}
	for _, dec := range []func(string) ([]byte, error){
		base64.StdEncoding.DecodeString, base64.URLEncoding.DecodeString,
	} {
		if b, err := dec(s); err == nil && len(b) == want {
			return true
		}
	}
	return false
}

// hysteria2Obfs 只有 salamander + 有密码才合法, 否则不写 obfs。
func hysteria2Obfs(obfs, obfsPassword string) map[string]any {
	if obfs == "salamander" && obfsPassword != "" {
		return map[string]any{"type": obfs, "password": obfsPassword}
	}
	return nil
}

// sanitizeNode 兜底清洗一个节点, 返回 false 表示这个节点不能要
// (例如 ss 2022 方法的密钥非法, 留着会拖死整个配置)。
// 所有解析路径最后都经过 dedupeNodes, 在那里统一调它。
func sanitizeNode(n map[string]any) bool {
	// network 只认 tcp/udp, ws/grpc 写在这里 check 直接报错。
	if net, ok := n["network"].(string); ok && net != "tcp" && net != "udp" {
		delete(n, "network")
	}
	if f, ok := n["flow"].(string); ok && validVlessFlow(f) == "" {
		delete(n, "flow")
	}
	if cc, ok := n["congestion_control"].(string); ok && validTuicCC(cc) == "" {
		delete(n, "congestion_control")
	}
	if obfs, ok := n["obfs"].(map[string]any); ok {
		t, _ := obfs["type"].(string)
		pw, _ := obfs["password"].(string)
		if t != "salamander" || pw == "" {
			delete(n, "obfs")
		}
	}
	if tls, ok := n["tls"].(map[string]any); ok {
		if reality, ok := tls["reality"].(map[string]any); ok {
			pbk, _ := reality["public_key"].(string)
			if !validRealityKey(pbk) {
				delete(tls, "reality")
			} else if _, ok := tls["utls"]; !ok {
				tls["utls"] = map[string]any{"enabled": true, "fingerprint": "chrome"}
			}
		}
	}
	if n["type"] == "vmess" {
		if s, ok := n["security"].(string); ok {
			n["security"] = validVmessSecurity(s)
		}
	}
	if n["type"] == "shadowsocks" {
		method, _ := n["method"].(string)
		password, _ := n["password"].(string)
		if !validSSKey(method, password) {
			return false
		}
		// plugin 兜底: 只认 sing-box 内置的两个, 别的 ("plugin not
		// found") 会让整个核心起不来, 直接去掉; 认的也重拼一遍
		// plugin_opts, 把非法 mode/mux/obfs 滤掉。
		if plug, ok := n["plugin"].(string); ok && plug != "" {
			optsStr, _ := n["plugin_opts"].(string)
			switch plug {
			case "v2ray-plugin":
				if fixed := buildV2RayPluginOpts(parsePluginOptString(optsStr)); fixed != "" {
					n["plugin_opts"] = fixed
				} else {
					delete(n, "plugin_opts")
				}
			case "obfs-local":
				if fixed := buildObfsPluginOpts(parsePluginOptString(optsStr)); fixed != "" {
					n["plugin_opts"] = fixed
				} else {
					delete(n, "plugin_opts")
				}
			default:
				delete(n, "plugin")
				delete(n, "plugin_opts")
			}
		}
	}
	return true
}

// parseSubscription 自动识别格式, 返回 sing-box outbound 列表。
func parseSubscription(body []byte) ([]map[string]any, error) {
	text := strings.TrimSpace(string(body))
	if text == "" {
		return nil, fmt.Errorf("订阅内容是空的")
	}
	// sing-box JSON
	if strings.HasPrefix(text, "{") {
		nodes, err := parseSingBoxJSON([]byte(text))
		if err == nil && len(nodes) > 0 {
			return dedupeNodes(nodes), nil
		}
		return nil, fmt.Errorf("这个订阅不是能识别的 JSON 格式")
	}
	// Clash YAML
	if looksLikeClashYAML(text) {
		nodes, err := parseClashYAML([]byte(text))
		if err != nil {
			return nil, err
		}
		if len(nodes) == 0 {
			return nil, fmt.Errorf("订阅里没有找到能用的节点")
		}
		return dedupeNodes(nodes), nil
	}
	// 整个内容是 Base64
	if decoded, ok := tryB64Decode(text); ok {
		dec := strings.TrimSpace(string(decoded))
		if strings.Contains(dec, "://") {
			return parseLinkLines(dec)
		}
	}
	// 明文节点链接 / 单个链接
	return parseLinkLines(text)
}

func looksLikeClashYAML(text string) bool {
	for _, line := range strings.Split(text, "\n") {
		line = strings.TrimSpace(line)
		if strings.HasPrefix(line, "proxies:") || strings.HasPrefix(line, "mixed-port:") ||
			strings.HasPrefix(line, "proxy-groups:") || strings.HasPrefix(line, "port:") {
			return true
		}
	}
	return false
}

func parseLinkLines(text string) ([]map[string]any, error) {
	var nodes []map[string]any
	for _, line := range strings.Split(text, "\n") {
		line = strings.TrimSpace(line)
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		// Base64 单行也可能是整个 vmess 链接, 直接解析; 整行是纯 base64 且无 :// 时跳过
		if !strings.Contains(line, "://") {
			if decoded, ok := tryB64Decode(line); ok && strings.Contains(string(decoded), "://") {
				line = strings.TrimSpace(string(decoded))
			} else {
				continue
			}
		}
		n, err := parseNodeLink(line)
		if err != nil {
			continue // 单个坏节点跳过, 不影响其他节点
		}
		if n != nil {
			nodes = append(nodes, n)
		}
	}
	if len(nodes) == 0 {
		return nil, fmt.Errorf("订阅里没有找到能用的节点")
	}
	return dedupeNodes(nodes), nil
}

func parseSingBoxJSON(body []byte) ([]map[string]any, error) {
	var doc map[string]any
	if err := json.Unmarshal(body, &doc); err != nil {
		return nil, err
	}
	raw, ok := doc["outbounds"].([]any)
	if !ok {
		return nil, fmt.Errorf("JSON 里没有 outbounds")
	}
	var nodes []map[string]any
	for _, item := range raw {
		m, ok := item.(map[string]any)
		if !ok {
			continue
		}
		t, _ := m["type"].(string)
		tag, _ := m["tag"].(string)
		if !supportedTypes[t] || tag == "" {
			continue
		}
		if _, ok := m["server"]; !ok {
			continue
		}
		nodes = append(nodes, m)
	}
	if len(nodes) == 0 {
		return nil, fmt.Errorf("JSON 里没有找到能用的节点")
	}
	return nodes, nil
}

type clashDoc struct {
	Proxies []map[string]any `yaml:"proxies"`
}

func parseClashYAML(body []byte) ([]map[string]any, error) {
	var doc clashDoc
	if err := yaml.Unmarshal(body, &doc); err != nil {
		return nil, fmt.Errorf("订阅不是能识别的格式")
	}
	var nodes []map[string]any
	for _, p := range doc.Proxies {
		n := clashProxyToOutbound(p)
		if n != nil {
			nodes = append(nodes, n)
		}
	}
	return nodes, nil
}

func clashProxyToOutbound(p map[string]any) map[string]any {
	typ, _ := p["type"].(string)
	name, _ := p["name"].(string)
	server, _ := p["server"].(string)
	port := toInt(p["port"])
	if name == "" || server == "" || port <= 0 || port > 65535 {
		return nil
	}
	tlsEnabled := toBool(p["tls"])
	sni := strVal(p, "servername", "sni")
	if sni == "" {
		sni = server
	}
	insecure := toBool(p["skip-cert-verify"])
	network := strVal(p, "network")
	if network == "" {
		network = "tcp"
	}
	switch typ {
	case "vmess":
		uuid, _ := p["uuid"].(string)
		if uuid == "" {
			return nil
		}
		o := map[string]any{"type": "vmess", "tag": name, "server": server, "server_port": port,
			"uuid": uuid, "alter_id": toInt(p["alterId"], p["alter-id"]),
			"security": validVmessSecurity(strVal(p, "cipher", "scy"))}
		applyTransport(o, p, network, tlsEnabled, sni, insecure, "")
		return o
	case "vless":
		uuid, _ := p["uuid"].(string)
		if uuid == "" {
			return nil
		}
		o := map[string]any{"type": "vless", "tag": name, "server": server, "server_port": port, "uuid": uuid}
		if f := validVlessFlow(strVal(p, "flow")); f != "" {
			o["flow"] = f
		}
		applyTransport(o, p, network, tlsEnabled, sni, insecure, strVal(p, "fingerprint"))
		if ropts, ok := p["reality-opts"].(map[string]any); ok {
			pbk, _ := ropts["public-key"].(string)
			sid, _ := ropts["short-id"].(string)
			o["tls"] = realityTLS(sni, insecure, strVal(p, "fingerprint"), pbk, sid)
		}
		return o
	case "trojan":
		pw, _ := p["password"].(string)
		if pw == "" {
			return nil
		}
		o := map[string]any{"type": "trojan", "tag": name, "server": server, "server_port": port, "password": pw}
		applyTransport(o, p, network, tlsEnabled, sni, insecure, strVal(p, "fingerprint"))
		return o
	case "ss":
		pw, _ := p["password"].(string)
		cipher, _ := p["cipher"].(string)
		if pw == "" || cipher == "" || !validSSKey(cipher, pw) {
			return nil
		}
		o := map[string]any{"type": "shadowsocks", "tag": name, "server": server, "server_port": port,
			"method": cipher, "password": pw}
		if plug, opts := clashSSPlugin(p); plug != "" {
			o["plugin"] = plug
			if opts != "" {
				o["plugin_opts"] = opts
			}
		}
		return o
	case "hysteria2":
		pw, _ := p["password"].(string)
		if pw == "" {
			return nil
		}
		o := map[string]any{"type": "hysteria2", "tag": name, "server": server, "server_port": port, "password": pw}
		o["tls"] = tlsMap(sni, insecure, strVal(p, "fingerprint"))
		if obfs := hysteria2Obfs(strVal(p, "obfs"), strVal(p, "obfs-password")); obfs != nil {
			o["obfs"] = obfs
		}
		return o
	case "tuic":
		uuid, _ := p["uuid"].(string)
		pw, _ := p["password"].(string)
		if uuid == "" || pw == "" {
			return nil
		}
		o := map[string]any{"type": "tuic", "tag": name, "server": server, "server_port": port,
			"uuid": uuid, "password": pw}
		o["tls"] = tlsMap(sni, insecure, "")
		if cc := validTuicCC(strVal(p, "congestion-controller", "congestion_control")); cc != "" {
			o["congestion_control"] = cc
		}
		return o
	}
	return nil
}

// applyTransport 给 vmess/vless/trojan 加 tls / ws / grpc。
// 注意: 千万别写 o["network"]="ws"/"grpc", sing-box 1.14 的 network
// 只认 tcp/udp, 写 ws/grpc 整个配置检查直接失败 (2026-11-29 NAS 实锤)。
// transport 字段本身就带了 ws/grpc, 够用了。
func applyTransport(o map[string]any, p map[string]any, network string, tlsEnabled bool, sni string, insecure bool, fp string) {
	switch network {
	case "ws":
		path := "/"
		host := ""
		if opts, ok := p["ws-opts"].(map[string]any); ok {
			if v, _ := opts["path"].(string); v != "" {
				path = v
			}
			if h, ok := opts["headers"].(map[string]any); ok {
				host, _ = h["Host"].(string)
			}
		}
		tr := map[string]any{"type": "ws", "path": path}
		if host != "" {
			tr["headers"] = map[string]any{"Host": host}
		}
		o["transport"] = tr
	case "grpc":
		svc := ""
		if opts, ok := p["grpc-opts"].(map[string]any); ok {
			svc, _ = opts["grpc-service-name"].(string)
		}
		o["transport"] = map[string]any{"type": "grpc", "service_name": svc}
	}
	if tlsEnabled {
		o["tls"] = tlsMap(sni, insecure, fp)
	}
}

// ---- ss 的 v2ray-plugin ----
// sing-box 1.14.6 的 shadowsocks 出站没有 transport/tls 字段 (写了 check
// 直接报 unknown field), v2ray-plugin 只能走 plugin + plugin_opts
// (字符串, ; 分隔)。内置插件只有 v2ray-plugin 和 obfs-local 两个,
// 写别的插件名整个核心起不来 ("plugin not found"), 所以只认这两个,
// 别的直接丢掉 (节点退回裸 SS, 至少不拖死其他节点)。
// 以下映射按 sing-box 1.14.6 源码 transport/sip003/v2ray.go 实测:
//   mode=websocket/quic (缺省 websocket, 写别的起不来);
//   host 既是 WS 的 Host 头也是 TLS 的 SNI (缺省 cloudfront.com);
//   path 是 WS 路径 (缺省 /); tls 是裸标志, 有就开 TLS;
//   mux 是整数, 缺省 1 (ws 下默认开 mux); cert/certRaw 是自签证书的 CA。
// 源码里没有 skip-cert-verify 和 sni 这两个键, 写了也被忽略,
// 所以证书必须对 host 有效; host 没写时拿 sni 顶上。

// parsePluginOptString 把 "k=v;k2=v2;flag" 拆成 map, 裸标志值记 "1"
// (和 sing-box 的 ParsePluginOptions 同一套语义)。
func parsePluginOptString(s string) map[string]string {
	out := map[string]string{}
	for _, tok := range strings.Split(s, ";") {
		tok = strings.TrimSpace(tok)
		if tok == "" {
			continue
		}
		// \; \= \\ 转义还原 (sing-box 同款写法)。
		tok = strings.ReplaceAll(tok, `\;`, ";")
		tok = strings.ReplaceAll(tok, `\=`, "=")
		tok = strings.ReplaceAll(tok, `\\`, "\\")
		if k, v, ok := strings.Cut(tok, "="); ok {
			if k != "" {
				out[k] = v
			}
		} else {
			out[tok] = "1"
		}
	}
	return out
}

// buildV2RayPluginOpts 按 sing-box 内置 v2ray-plugin 认的键重拼
// plugin_opts: 只留合法的, 非法值直接丢 (不让一个坏节点拖死核心)。
// 顺序固定, 方便测试比对。
func buildV2RayPluginOpts(opts map[string]string) string {
	var parts []string
	if _, ok := opts["tls"]; ok {
		parts = append(parts, "tls")
	}
	if m, ok := opts["mode"]; ok && (m == "websocket" || m == "quic") {
		parts = append(parts, "mode="+m)
	}
	host := opts["host"]
	if host == "" {
		host = opts["sni"]
	}
	if host != "" {
		parts = append(parts, "host="+host)
	}
	if p, ok := opts["path"]; ok && p != "" {
		parts = append(parts, "path="+p)
	}
	if m, ok := opts["mux"]; ok {
		switch m {
		case "true", "1":
			// 缺省就是 1, 不用写。
		case "false", "0":
			parts = append(parts, "mux=0")
		default:
			if n, err := strconv.Atoi(m); err == nil && n >= 0 {
				parts = append(parts, "mux="+strconv.Itoa(n))
			}
		}
	}
	if c, ok := opts["cert"]; ok && c != "" {
		parts = append(parts, "cert="+c)
	}
	if c, ok := opts["certRaw"]; ok && c != "" {
		parts = append(parts, "certRaw="+c)
	}
	return strings.Join(parts, ";")
}

// buildObfsPluginOpts obfs-local 只认 obfs=http/tls 和 obfs-host。
func buildObfsPluginOpts(opts map[string]string) string {
	var parts []string
	if m, ok := opts["obfs"]; ok && (m == "http" || m == "tls") {
		parts = append(parts, "obfs="+m)
	}
	if h, ok := opts["obfs-host"]; ok && h != "" {
		parts = append(parts, "obfs-host="+h)
	}
	return strings.Join(parts, ";")
}

// pluginOptsFor 把插件名 + 原始选项拼成 sing-box 的 plugin/plugin_opts,
// 不认的插件名返回 "","" (调用方不写 plugin 字段)。
func pluginOptsFor(name string, opts map[string]string) (string, string) {
	switch name {
	case "v2ray-plugin":
		return name, buildV2RayPluginOpts(opts)
	case "obfs-local":
		return name, buildObfsPluginOpts(opts)
	}
	return "", ""
}

// ssPluginFromURL 从 ss 链接的查询串里取 plugin。
// 注意: Go 的 u.Query() 遇到分号会直接把整个查询丢掉 (ParseQuery
// 自 1.17 起把 ; 当非法分隔符), 订阅里的 plugin 值偏偏全是分号,
// 所以必须手拆 u.RawQuery。plugin 值可能是 URL 编码过的 (%3B),
// 先 QueryUnescape 再按分号拆。
func ssPluginFromURL(u *url.URL) (string, string) {
	raw := u.RawQuery
	if raw == "" {
		return "", ""
	}
	var plugVal string
	for _, part := range strings.Split(raw, "&") {
		k, v, ok := strings.Cut(part, "=")
		if !ok || k != "plugin" {
			continue
		}
		// 只有带 % 的值才解码; 解码前先把 + 护成 %2B: QueryUnescape
		// 会把 + 当空格, 而 certRaw 这类 base64 值里的 + 是真加号,
		// 解错了证书就解析失败 (实测: check 报 failed to parse
		// certificate)。插件选项值里不会有真空格, 护住没坏处。
		if strings.Contains(v, "%") {
			v = strings.ReplaceAll(v, "+", "%2B")
			if dec, err := url.QueryUnescape(v); err == nil {
				plugVal = dec
			} else {
				plugVal = v
			}
		} else {
			plugVal = v
		}
		break
	}
	if plugVal == "" {
		return "", ""
	}
	return ssPluginFromValue(plugVal)
}

// ssPluginFromValue 解析 "v2ray-plugin;mode=websocket;host=...;..."。
func ssPluginFromValue(plugVal string) (string, string) {
	name := plugVal
	optsStr := ""
	if i := strings.Index(plugVal, ";"); i >= 0 {
		name = strings.TrimSpace(plugVal[:i])
		optsStr = plugVal[i+1:]
	}
	return pluginOptsFor(name, parsePluginOptString(optsStr))
}

// clashPluginOptsToMap 把 Clash plugin-opts (map 或字符串) 转成 map。
func clashPluginOptsToMap(v any) map[string]string {
	out := map[string]string{}
	switch t := v.(type) {
	case map[string]any:
		for k, val := range t {
			switch x := val.(type) {
			case string:
				out[k] = x
			case bool:
				if x {
					out[k] = "true"
				} else {
					out[k] = "false"
				}
			case int:
				out[k] = strconv.Itoa(x)
			case int64:
				out[k] = strconv.FormatInt(x, 10)
			case float64:
				out[k] = strconv.Itoa(int(x))
			}
		}
	case string:
		out = parsePluginOptString(t)
	}
	return out
}

// clashSSPlugin 从 Clash ss 节点的 plugin / plugin-opts 取插件映射。
func clashSSPlugin(p map[string]any) (string, string) {
	name, _ := p["plugin"].(string)
	if name == "" {
		return "", ""
	}
	return pluginOptsFor(name, clashPluginOptsToMap(p["plugin-opts"]))
}

func tlsMap(sni string, insecure bool, fp string) map[string]any {
	t := map[string]any{"enabled": true, "server_name": sni}
	if insecure {
		t["insecure"] = true
	}
	switch fp {
	case "chrome", "firefox", "safari", "ios", "android", "edge", "360", "qq", "random":
		t["utls"] = map[string]any{"enabled": true, "fingerprint": fp}
	}
	return t
}

// parseNodeLink 解析单个节点链接。
func parseNodeLink(link string) (map[string]any, error) {
	parts := strings.SplitN(link, "://", 2)
	if len(parts) != 2 {
		return nil, fmt.Errorf("不是节点链接")
	}
	scheme := strings.ToLower(parts[0])
	rest := parts[1]
	name := ""
	fragPlugin := ""
	if i := strings.LastIndex(rest, "#"); i >= 0 {
		frag := rest[i+1:]
		// 有些生成器把 ?plugin= 写在 #名字 后面, 那里已经是 fragment,
		// url.Parse 拿不到查询串, 在这里先拆出来 (名字里不留它)。
		if j := strings.Index(frag, "?plugin="); j >= 0 {
			fragPlugin = frag[j+len("?plugin="):]
			frag = frag[:j]
		}
		if decoded, err := url.PathUnescape(frag); err == nil {
			name = decoded
		} else {
			name = frag
		}
		rest = rest[:i]
	}
	// fragment 里的 plugin 拼回查询串, 让 parseURLNode 按同一条路取。
	if fragPlugin != "" && !strings.Contains(rest, "?") {
		rest += "?plugin=" + url.QueryEscape(fragPlugin)
	}
	switch scheme {
	case "vmess":
		raw, err := decodeB64Loose(rest)
		if err != nil {
			return nil, err
		}
		var v map[string]any
		if err := json.Unmarshal(raw, &v); err != nil {
			return nil, err
		}
		server, _ := v["add"].(string)
		if server == "" {
			server, _ = v["address"].(string)
		}
		port := toInt(v["port"])
		uuid, _ := v["id"].(string)
		if server == "" || port <= 0 || uuid == "" {
			return nil, fmt.Errorf("vmess 节点信息不全")
		}
		if name == "" {
			name, _ = v["ps"].(string)
		}
		if name == "" {
			name = server
		}
		o := map[string]any{"type": "vmess", "tag": name, "server": server, "server_port": port,
			"uuid": uuid, "alter_id": toInt(v["aid"]),
			"security": validVmessSecurity(strVal(v, "scy"))}
		net, _ := v["net"].(string)
		if net == "" {
			net = "tcp"
		}
		tlsOn := strVal(v, "tls") == "tls"
		sni, _ := v["sni"].(string)
		if sni == "" {
			sni, _ = v["host"].(string)
		}
		if sni == "" {
			sni = server
		}
		// vmess 的 ws path/host 沿用 Clash 字段名拼一个临时 map 复用 applyTransport
		tmp := map[string]any{}
		if net == "ws" {
			wsOpts := map[string]any{}
			if p, _ := v["path"].(string); p != "" {
				wsOpts["path"] = p
			}
			if h, _ := v["host"].(string); h != "" {
				wsOpts["headers"] = map[string]any{"Host": h}
			}
			tmp["ws-opts"] = wsOpts
		}
		applyTransport(o, tmp, net, tlsOn, sni, false, strVal(v, "fp"))
		return o, nil
	case "vless", "trojan", "hysteria2", "tuic", "ss":
		return parseURLNode(scheme, rest, name)
	}
	return nil, fmt.Errorf("不支持的节点类型")
}

// urlTransport 从节点链接的查询参数拼 transport, ws/grpc 不写 network。
func urlTransport(q url.Values) map[string]any {
	switch q.Get("type") {
	case "ws":
		tr := map[string]any{"type": "ws", "path": q.Get("path")}
		if tr["path"] == "" {
			tr["path"] = "/"
		}
		if h := q.Get("host"); h != "" {
			tr["headers"] = map[string]any{"Host": h}
		}
		return tr
	case "grpc":
		return map[string]any{"type": "grpc", "service_name": q.Get("serviceName")}
	}
	return nil
}

func parseURLNode(scheme, rest, name string) (map[string]any, error) {
	u, err := url.Parse(scheme + "://" + rest)
	if err != nil {
		return nil, err
	}
	host := u.Hostname()
	port, _ := strconv.Atoi(u.Port())
	if host == "" || port <= 0 || port > 65535 {
		return nil, fmt.Errorf("节点地址不对")
	}
	if name == "" {
		name = host
	}
	q := u.Query()
	sni := q.Get("sni")
	if sni == "" {
		sni = host
	}
	insecure := q.Get("allowInsecure") == "1" || q.Get("insecure") == "1"
	switch scheme {
	case "vless":
		uuid := u.User.Username()
		if uuid == "" {
			return nil, fmt.Errorf("vless 缺少 id")
		}
		o := map[string]any{"type": "vless", "tag": name, "server": host, "server_port": port, "uuid": uuid}
		if f := validVlessFlow(q.Get("flow")); f != "" {
			o["flow"] = f
		}
		sec := q.Get("security")
		if sec == "reality" {
			o["tls"] = realityTLS(sni, insecure, q.Get("fp"), q.Get("pbk"), q.Get("sid"))
		} else if sec == "tls" {
			o["tls"] = tlsMap(sni, insecure, q.Get("fp"))
		}
		if tr := urlTransport(q); tr != nil {
			o["transport"] = tr
		}
		return o, nil
	case "trojan":
		pw, _ := u.User.Password()
		if u.User != nil && pw == "" {
			pw = u.User.Username()
		}
		if pw == "" {
			return nil, fmt.Errorf("trojan 缺少密码")
		}
		o := map[string]any{"type": "trojan", "tag": name, "server": host, "server_port": port,
			"password": pw, "tls": tlsMap(sni, insecure, q.Get("fp"))}
		if tr := urlTransport(q); tr != nil {
			o["transport"] = tr
		}
		return o, nil
	case "ss":
		method, password, err := parseSSUserinfo(u)
		if err != nil {
			return nil, err
		}
		if !validSSKey(method, password) {
			return nil, fmt.Errorf("ss 密钥不对")
		}
		o := map[string]any{"type": "shadowsocks", "tag": name, "server": host, "server_port": port,
			"method": method, "password": password}
		if plug, opts := ssPluginFromURL(u); plug != "" {
			o["plugin"] = plug
			if opts != "" {
				o["plugin_opts"] = opts
			}
		}
		return o, nil
	case "hysteria2":
		pw, _ := u.User.Password()
		if u.User != nil && pw == "" {
			pw = u.User.Username()
		}
		if pw == "" {
			return nil, fmt.Errorf("hysteria2 缺少密码")
		}
		o := map[string]any{"type": "hysteria2", "tag": name, "server": host, "server_port": port,
			"password": pw, "tls": tlsMap(sni, insecure, "")}
		if obfs := hysteria2Obfs(q.Get("obfs"), q.Get("obfs-password")); obfs != nil {
			o["obfs"] = obfs
		}
		return o, nil
	case "tuic":
		uuid := u.User.Username()
		pw, _ := u.User.Password()
		if uuid == "" || pw == "" {
			return nil, fmt.Errorf("tuic 缺少账号信息")
		}
		o := map[string]any{"type": "tuic", "tag": name, "server": host, "server_port": port,
			"uuid": uuid, "password": pw, "tls": tlsMap(sni, insecure, "")}
		if cc := validTuicCC(q.Get("congestion_control")); cc != "" {
			o["congestion_control"] = cc
		}
		if m := q.Get("udp_relay_mode"); m != "" {
			o["udp_relay_mode"] = m
		}
		return o, nil
	}
	return nil, fmt.Errorf("不支持的节点类型")
}

// parseSSUserinfo 处理 ss:// 的三种写法:
// ss://method:password@host:port
// ss://base64(method:password)@host:port
// ss://base64(method:password@host:port)
func parseSSUserinfo(u *url.URL) (string, string, error) {
	// 先看 userinfo 本身是不是 base64(method:password)
	if u.User != nil {
		raw := u.User.String()
		if decoded, ok := tryB64Decode(raw); ok {
			if s := string(decoded); strings.Contains(s, ":") {
				parts := strings.SplitN(s, ":", 2)
				return parts[0], parts[1], nil
			}
		}
		// 明文 method:password@...
		if pw, ok := u.User.Password(); ok {
			return u.User.Username(), pw, nil
		}
		// 整个 userinfo 是 base64(method:password@host:port) 时, url.Parse 会把
		// 它当成 username, 此时 host 解析会错; 这种情况在调用方已处理不了,
		// 这里兜底: 试着把 raw 当 base64 解, 再按 userinfo@host 切分
		if decoded, ok := tryB64Decode(raw); ok {
			if s := string(decoded); strings.Contains(s, "@") {
				ui := strings.SplitN(s, "@", 2)[0]
				if parts := strings.SplitN(ui, ":", 2); len(parts) == 2 {
					return parts[0], parts[1], nil
				}
			}
		}
	}
	return "", "", fmt.Errorf("ss 节点信息不全")
}

func dedupeNodes(nodes []map[string]any) []map[string]any {
	seen := map[string]int{}
	var out []map[string]any
	for _, n := range nodes {
		if !sanitizeNode(n) {
			continue
		}
		tag, _ := n["tag"].(string)
		if tag == "" {
			continue
		}
		if c, ok := seen[tag]; ok {
			seen[tag] = c + 1
			tag = fmt.Sprintf("%s-%d", tag, c+1)
			n["tag"] = tag
		} else {
			seen[tag] = 1
		}
		out = append(out, n)
	}
	return out
}

// ---- 小工具 ----

func tryB64Decode(s string) ([]byte, bool) {
	s = strings.TrimSpace(s)
	if s == "" {
		return nil, false
	}
	b, err := decodeB64Loose(s)
	if err != nil || len(b) == 0 {
		return nil, false
	}
	// 必须是可打印文本才算解码成功
	for _, r := range string(b) {
		if r < 9 || (r > 13 && r < 32) {
			return nil, false
		}
	}
	return b, true
}

func decodeB64Loose(s string) ([]byte, error) {
	s = strings.TrimSpace(s)
	s = strings.ReplaceAll(s, "\n", "")
	s = strings.ReplaceAll(s, "\r", "")
	s = strings.ReplaceAll(s, " ", "")
	// 补齐 padding
	if m := len(s) % 4; m != 0 {
		s += strings.Repeat("=", 4-m)
	}
	if b, err := base64.URLEncoding.DecodeString(s); err == nil {
		return b, nil
	}
	if b, err := base64.StdEncoding.DecodeString(s); err == nil {
		return b, nil
	}
	if b, err := base64.RawURLEncoding.DecodeString(strings.TrimRight(s, "=")); err == nil {
		return b, nil
	}
	return base64.RawStdEncoding.DecodeString(strings.TrimRight(s, "="))
}

func toInt(vs ...any) int {
	for _, v := range vs {
		switch n := v.(type) {
		case int:
			if n != 0 {
				return n
			}
		case int64:
			if n != 0 {
				return int(n)
			}
		case float64:
			if n != 0 {
				return int(n)
			}
		case string:
			if n != "" {
				if i, err := strconv.Atoi(n); err == nil {
					return i
				}
			}
		}
	}
	return 0
}

func toBool(v any) bool {
	switch b := v.(type) {
	case bool:
		return b
	case string:
		return b == "true" || b == "1"
	case int:
		return b != 0
	}
	return false
}

func strVal(m map[string]any, keys ...string) string {
	for _, k := range keys {
		if v, ok := m[k].(string); ok && v != "" {
			return v
		}
	}
	return ""
}

var _ = bytes.MinRead
