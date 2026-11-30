// v2ray-plugin 解析单测 (v0.1.3): 全用假数据, 不碰真实订阅。
// 跑: go test -run TestSSPlugin -v
package main

import (
	"encoding/base64"
	"strings"
	"testing"
)

// fakeSSLink 拼一条 SIP002 形式的假 ss 链接:
// ss://base64(method:password)@host:port/?plugin=...#name
func fakeSSLink(method, password, host string, port int, plugin, name string) string {
	ui := base64.URLEncoding.EncodeToString([]byte(method + ":" + password))
	ui = strings.TrimRight(ui, "=")
	link := "ss://" + ui + "@" + host + ":" + itoa(port) + "/"
	if plugin != "" {
		link += "?plugin=" + plugin
	}
	if name != "" {
		link += "#" + name
	}
	return link
}

func itoa(n int) string {
	if n == 0 {
		return "0"
	}
	digits := []byte{}
	for n > 0 {
		digits = append([]byte{byte('0' + n%10)}, digits...)
		n /= 10
	}
	return string(digits)
}

func TestSSPluginWSTLS(t *testing.T) {
	link := fakeSSLink("none", "FAKEPASS", "203.0.113.10", 443,
		"v2ray-plugin;mode=websocket;host=example.com;path=/ws;tls;sni=example.com;skip-cert-verify=true",
		"TEST-SS-WS")
	n, err := parseNodeLink(link)
	if err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	if n["type"] != "shadowsocks" || n["method"] != "none" || n["password"] != "FAKEPASS" {
		t.Fatalf("基本字段不对: %v", n)
	}
	if n["plugin"] != "v2ray-plugin" {
		t.Fatalf("plugin 不对: %v", n["plugin"])
	}
	got, _ := n["plugin_opts"].(string)
	want := "tls;mode=websocket;host=example.com;path=/ws"
	if got != want {
		t.Fatalf("plugin_opts = %q, want %q", got, want)
	}
	if _, ok := n["transport"]; ok {
		t.Fatalf("shadowsocks 不能写 transport (check 会报 unknown field): %v", n)
	}
	if _, ok := n["tls"]; ok {
		t.Fatalf("shadowsocks 不能写 tls (check 会报 unknown field): %v", n)
	}
}

func TestSSPluginURLEncoded(t *testing.T) {
	// plugin 值整体 URL 编码过 (%3B), 也要认出来。
	plug := "v2ray-plugin%3Bmode%3Dwebsocket%3Bhost%3Dexample.com%3Bpath%3D%2Fws%3Btls"
	link := fakeSSLink("none", "FAKEPASS", "203.0.113.10", 443, plug, "TEST-SS-ENC")
	n, err := parseNodeLink(link)
	if err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	if n["plugin"] != "v2ray-plugin" {
		t.Fatalf("plugin 不对: %v", n["plugin"])
	}
	if got, _ := n["plugin_opts"].(string); got != "tls;mode=websocket;host=example.com;path=/ws" {
		t.Fatalf("plugin_opts = %q", got)
	}
}

func TestSSPluginInFragment(t *testing.T) {
	// ?plugin= 写在 #名字 后面, 也要认出来, 名字里不留它。
	link := fakeSSLink("none", "FAKEPASS", "203.0.113.10", 443, "", "TEST-SS-FRAG") +
		"?plugin=v2ray-plugin;mode=websocket;host=example.com;path=/ws;tls"
	n, err := parseNodeLink(link)
	if err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	if n["tag"] != "TEST-SS-FRAG" {
		t.Fatalf("tag = %q", n["tag"])
	}
	if n["plugin"] != "v2ray-plugin" {
		t.Fatalf("plugin 不对: %v", n["plugin"])
	}
}

func TestSSPluginTLSOnly(t *testing.T) {
	link := fakeSSLink("none", "FAKEPASS", "203.0.113.10", 443,
		"v2ray-plugin;tls;host=example.com", "TEST-SS-TLS")
	n, err := parseNodeLink(link)
	if err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	if got, _ := n["plugin_opts"].(string); got != "tls;host=example.com" {
		t.Fatalf("plugin_opts = %q", got)
	}
}

func TestSSPluginSNIHostFallback(t *testing.T) {
	// 没写 host 只有 sni: 拿 sni 当 host (WS Host 头和 TLS SNI 都用它)。
	link := fakeSSLink("none", "FAKEPASS", "203.0.113.10", 443,
		"v2ray-plugin;mode=websocket;path=/ws;tls;sni=example.com", "TEST-SS-SNI")
	n, err := parseNodeLink(link)
	if err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	if got, _ := n["plugin_opts"].(string); got != "tls;mode=websocket;host=example.com;path=/ws" {
		t.Fatalf("plugin_opts = %q", got)
	}
}

func TestSSPluginMux(t *testing.T) {
	for _, tc := range []struct{ in, want string }{
		{"v2ray-plugin;mux=0", "mux=0"},
		{"v2ray-plugin;mux=4", "mux=4"},
		{"v2ray-plugin;mux=true", ""},
		{"v2ray-plugin;mux=false", "mux=0"},
		{"v2ray-plugin;mux=abc", ""},
	} {
		link := fakeSSLink("none", "FAKEPASS", "203.0.113.10", 443, tc.in, "TEST-SS-MUX")
		n, err := parseNodeLink(link)
		if err != nil {
			t.Fatalf("%s 解析失败: %v", tc.in, err)
		}
		got, _ := n["plugin_opts"].(string)
		if got != tc.want {
			t.Fatalf("%s: plugin_opts = %q, want %q", tc.in, got, tc.want)
		}
	}
}

func TestSSPluginUnknownDropped(t *testing.T) {
	// 不认的插件名直接丢掉, 不能让它进配置 ("plugin not found" 会拖死核心)。
	link := fakeSSLink("none", "FAKEPASS", "203.0.113.10", 443,
		"simple-obfs;obfs=http;obfs-host=example.com", "TEST-SS-OBFS")
	n, err := parseNodeLink(link)
	if err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	if _, ok := n["plugin"]; ok {
		t.Fatalf("未知插件应该丢掉: %v", n)
	}
}

func TestSSPluginBadModeDropped(t *testing.T) {
	link := fakeSSLink("none", "FAKEPASS", "203.0.113.10", 443,
		"v2ray-plugin;mode=grpc;host=example.com", "TEST-SS-BADMODE")
	n, err := parseNodeLink(link)
	if err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	if got, _ := n["plugin_opts"].(string); got != "host=example.com" {
		t.Fatalf("坏 mode 应该丢掉, plugin_opts = %q", got)
	}
}

func TestSSPluginCertRawPlus(t *testing.T) {
	// certRaw 是 base64, 里面的 + 是真加号, 不能被 QueryUnescape 当成空格
	// (实测: 解错后 sing-box check 报 failed to parse certificate)。
	// 故意用一段含 + 的 base64 当 certRaw, 只验它原样进了 plugin_opts。
	link := fakeSSLink("none", "FAKEPASS", "203.0.113.10", 443,
		"v2ray-plugin;mode=websocket;host=example.com;path=/ws;tls;certRaw=AB+CD/EF+GH==",
		"TEST-SS-CERTRAW")
	n, err := parseNodeLink(link)
	if err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	got, _ := n["plugin_opts"].(string)
	want := "tls;mode=websocket;host=example.com;path=/ws;certRaw=AB+CD/EF+GH=="
	if got != want {
		t.Fatalf("plugin_opts = %q, want %q", got, want)
	}
	if strings.Contains(got, " ") {
		t.Fatalf("plugin_opts 里混进了空格: %q", got)
	}
}

func TestSSPlainUnchanged(t *testing.T) {
	// 没 plugin 的普通 SS 一点都不能变。
	link := fakeSSLink("aes-256-gcm", "FAKEPASS", "203.0.113.10", 8388, "", "TEST-SS-PLAIN")
	n, err := parseNodeLink(link)
	if err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	if _, ok := n["plugin"]; ok {
		t.Fatalf("普通 SS 不该有 plugin: %v", n)
	}
	if n["method"] != "aes-256-gcm" || n["password"] != "FAKEPASS" {
		t.Fatalf("字段不对: %v", n)
	}
}

func TestSSPluginClashYAML(t *testing.T) {
	yml := `proxies:
  - name: TEST-CLASH-WS
    type: ss
    server: 203.0.113.10
    port: 443
    cipher: none
    password: FAKEPASS
    plugin: v2ray-plugin
    plugin-opts:
      mode: websocket
      host: example.com
      path: /ws
      tls: true
      skip-cert-verify: true
      mux: true
  - name: TEST-CLASH-PLAIN
    type: ss
    server: 203.0.113.11
    port: 8388
    cipher: aes-256-gcm
    password: FAKEPASS2
`
	nodes, err := parseSubscription([]byte(yml))
	if err != nil {
		t.Fatalf("解析失败: %v", err)
	}
	if len(nodes) != 2 {
		t.Fatalf("节点数 = %d, want 2", len(nodes))
	}
	var ws map[string]any
	for _, n := range nodes {
		if n["tag"] == "TEST-CLASH-WS" {
			ws = n
		}
	}
	if ws == nil {
		t.Fatalf("没找到 TEST-CLASH-WS")
	}
	if ws["plugin"] != "v2ray-plugin" {
		t.Fatalf("plugin 不对: %v", ws["plugin"])
	}
	if got, _ := ws["plugin_opts"].(string); got != "tls;mode=websocket;host=example.com;path=/ws" {
		t.Fatalf("plugin_opts = %q", got)
	}
}

func TestSanitizeUnknownPlugin(t *testing.T) {
	// sing-box JSON 直通的节点带未知插件: 清洗要去掉, 保住核心。
	n := map[string]any{"type": "shadowsocks", "tag": "X", "server": "203.0.113.10",
		"server_port": 443, "method": "none", "password": "FAKEPASS",
		"plugin": "weird-plugin", "plugin_opts": "x=1"}
	if !sanitizeNode(n) {
		t.Fatalf("节点不该被丢")
	}
	if _, ok := n["plugin"]; ok {
		t.Fatalf("未知插件应该被清洗掉: %v", n)
	}
	n2 := map[string]any{"type": "shadowsocks", "tag": "Y", "server": "203.0.113.10",
		"server_port": 443, "method": "none", "password": "FAKEPASS",
		"plugin": "v2ray-plugin", "plugin_opts": "mode=bad;host=example.com"}
	if !sanitizeNode(n2) {
		t.Fatalf("节点不该被丢")
	}
	if got, _ := n2["plugin_opts"].(string); got != "host=example.com" {
		t.Fatalf("清洗后 plugin_opts = %q", got)
	}
}
