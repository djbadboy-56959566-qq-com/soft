package main

import (
	"encoding/base64"
	"strings"
	"testing"
)

// 跨订阅回落：从 profile 文件里读节点名。三种写法都要认，
// proxy-groups 里的组名不算，servername 不能误认成 name。
func TestExtractProfileProxyNames(t *testing.T) {
	// block 式（links.yaml）：- name: 在 - 行上。
	block := `mixed-port: 7890
proxies:
  - name: "🍃 Senflare | SAAS"
    type: vless
    server: example.com
  - name: 秋名山 | 3CC
    type: vless
    server: example.com
proxy-groups:
  - name: GLOBAL
    type: select
    proxies:
      - DIRECT
`
	got := extractProfileProxyNames(block)
	want := []string{"🍃 Senflare | SAAS", "秋名山 | 3CC"}
	if len(got) != len(want) {
		t.Fatalf("block = %v, want %v", got, want)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Fatalf("block = %v, want %v", got, want)
		}
	}

	// flow 式（公益mia.yaml）：- {name: ..., server: ...}。
	flow := `proxies:
  - {name: HK TG:@MiaChatChannel, server: 1.2.3.4, port: 443, type: vless, servername: mia3.pages.dev}
  - {name: HK TG:@MiaChatChannel 2, server: 5.6.7.8, port: 443, type: vless}
proxy-groups:
  - name: PROXY
`
	got = extractProfileProxyNames(flow)
	want = []string{"HK TG:@MiaChatChannel", "HK TG:@MiaChatChannel 2"}
	if len(got) != len(want) {
		t.Fatalf("flow = %v, want %v", got, want)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Fatalf("flow = %v, want %v", got, want)
		}
	}

	// 转换后（eooce.yaml）：- type: 行下面跟 name:，servername 在下面。
	converted := `proxies:
- type: vless
  name: SG-vless
  server: mfa.gov.ua
  port: 443
  servername: e.p40.cc.cd
- type: vless
  name: HK-vless
  server: saas.sin.fan
  servername: e.p40.cc.cd
proxy-groups:
  - name: PROXY
`
	got = extractProfileProxyNames(converted)
	want = []string{"SG-vless", "HK-vless"}
	if len(got) != len(want) {
		t.Fatalf("converted = %v, want %v", got, want)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Fatalf("converted = %v, want %v", got, want)
		}
	}

	// 没有 proxies 块 -> 空。
	if got := extractProfileProxyNames("mixed-port: 7890\nrules:\n  - MATCH,DIRECT\n"); len(got) != 0 {
		t.Fatalf("no proxies = %v, want empty", got)
	}
}

// 跨订阅回落：候选池顺序——目标订阅自己的节点优先，再是其他 profile
// （按名排序），最后是 GLOBAL 列表；去重保序。
func TestMergeFallbackPool(t *testing.T) {
	byProfile := map[string][]string{
		"links": {"🍃 Senflare | SAAS", "秋名山 | 3CC"},
		"eooce": {"SG-vless", "HK-vless"},
		"公益mia": {"HK TG:@MiaChatChannel"},
	}
	globalAll := []string{"DIRECT", "REJECT", "秋名山 | 3CC", "节点选择"}
	got := mergeFallbackPool("eooce", byProfile, globalAll)
	// eooce 自己的节点在最前；其他 profile 按名排序（links < 公益mia，
	// 按字节序）；GLOBAL 的补在最后，已出现过的去重。
	want := []string{"SG-vless", "HK-vless", "🍃 Senflare | SAAS", "秋名山 | 3CC", "HK TG:@MiaChatChannel", "DIRECT", "REJECT", "节点选择"}
	if len(got) != len(want) {
		t.Fatalf("merge = %v, want %v", got, want)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Fatalf("merge = %v, want %v", got, want)
		}
	}
	// subName 为空时不优先任何 profile，全部按名排序。
	got2 := mergeFallbackPool("", byProfile, globalAll)
	if len(got2) == 0 || got2[0] != "SG-vless" {
		t.Fatalf("empty subName merge = %v, want eooce first (sorted)", got2)
	}
	// 目标订阅没有 profile 时不报错，只用其他 profile + GLOBAL。
	got3 := mergeFallbackPool("nothere", byProfile, globalAll)
	if len(got3) == 0 || got3[0] != "SG-vless" {
		t.Fatalf("missing profile merge = %v, want eooce first", got3)
	}
}

// 导入接口用的转换：base64 的节点链接串能转出节点。
func TestSubscriptionToProfileBase64(t *testing.T) {
	links := "vless://11111111-2222-3333-4444-555555555555@sg.example.com:443?encryption=none&security=tls&sni=example.com&type=ws&host=example.com#SG-vless\n" +
		"vless://11111111-2222-3333-4444-555555555555@hk.example.com:443?encryption=none&security=tls&sni=example.com&type=ws&host=example.com#HK-vless\n"
	blob := base64.StdEncoding.EncodeToString([]byte(links))
	profile, count := subscriptionToProfile(blob)
	if count != 2 {
		t.Fatalf("base64 count = %d, want 2", count)
	}
	if !strings.Contains(profile, "SG-vless") || !strings.Contains(profile, "HK-vless") {
		t.Fatalf("profile missing nodes:\n%s", profile)
	}
	if !strings.Contains(profile, "proxy-groups:") {
		t.Fatalf("profile missing proxy-groups:\n%s", profile)
	}
}

// 连通性优先：通过 GitHub 测试的节点排在前面（各自保持原顺序），
// 没通过的排在后面；测试全部失败或没测时顺序不变，等于没测过。
func TestReorderFallbackByConnectivity(t *testing.T) {
	pool := []string{"节点A", "节点B", "节点C", "节点D"}
	passed := map[string]bool{"节点B": true, "节点D": true}
	got := reorderFallbackByConnectivity(pool, passed)
	want := []string{"节点B", "节点D", "节点A", "节点C"}
	if len(got) != len(want) {
		t.Fatalf("reorder = %v, want %v", got, want)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Fatalf("reorder = %v, want %v", got, want)
		}
	}
	// 全部失败 -> 原顺序（回退）。
	got2 := reorderFallbackByConnectivity(pool, map[string]bool{})
	for i := range pool {
		if got2[i] != pool[i] {
			t.Fatalf("all failed reorder = %v, want %v", got2, pool)
		}
	}
	// 没测过（nil）-> 原顺序。
	got3 := reorderFallbackByConnectivity(pool, nil)
	for i := range pool {
		if got3[i] != pool[i] {
			t.Fatalf("nil reorder = %v, want %v", got3, pool)
		}
	}
	// 全部通过 -> 原顺序。
	got4 := reorderFallbackByConnectivity(pool, map[string]bool{"节点A": true, "节点B": true, "节点C": true, "节点D": true})
	for i := range pool {
		if got4[i] != pool[i] {
			t.Fatalf("all passed reorder = %v, want %v", got4, pool)
		}
	}
}

// filterSubFallbackCandidatesLimit：上限由调用方指定（回落前测连通用 6，
// 最终轮换用 3）。
func TestFilterSubFallbackCandidatesLimit(t *testing.T) {
	groups := map[string]bool{"故障转移": true}
	all := []string{"节点1", "节点2", "节点3", "节点4", "节点5", "节点6", "节点7"}
	got := filterSubFallbackCandidatesLimit(all, groups, "", 6)
	if len(got) != 6 || got[0] != "节点1" || got[5] != "节点6" {
		t.Fatalf("limit 6 = %v, want first 6", got)
	}
	// 3 上限仍是原行为。
	got3 := filterSubFallbackCandidates(all, groups, "")
	if len(got3) != 3 || got3[0] != "节点1" || got3[2] != "节点3" {
		t.Fatalf("limit 3 = %v, want first 3", got3)
	}
	// 当前节点被排除，不占名额。
	got4 := filterSubFallbackCandidatesLimit(all, groups, "节点1", 3)
	if len(got4) != 3 || got4[0] != "节点2" {
		t.Fatalf("skip current = %v, want 节点2起", got4)
	}
}

// probeFallbackNodes：用桩替换 delay 检测，不碰真实核心。
// 超时/失败（返回 0）时节点不进通过集合，全部失败返回空集合，
// 调用方回退到原顺序继续试。
func TestProbeFallbackNodes(t *testing.T) {
	old := probeNodeDelay
	defer func() { probeNodeDelay = old }()
	probeNodeDelay = func(name string) int {
		switch name {
		case "节点A":
			return 200
		case "节点C":
			return 500
		default:
			return 0
		}
	}
	passed := probeFallbackNodes([]string{"节点A", "节点B", "节点C"})
	if !passed["节点A"] || !passed["节点C"] || passed["节点B"] {
		t.Fatalf("probe = %v, want A and C passed", passed)
	}
	// 全部超时/失败 -> 空集合。
	probeNodeDelay = func(name string) int { return 0 }
	if got := probeFallbackNodes([]string{"节点A", "节点B"}); len(got) != 0 {
		t.Fatalf("all failed probe = %v, want empty", got)
	}
	// 空输入 -> 空集合，不调接口。
	if got := probeFallbackNodes(nil); len(got) != 0 {
		t.Fatalf("nil probe = %v, want empty", got)
	}
}

// 导入保护（2026-11-28 事故：裸订阅链接被写进 profile，坏 YAML 杀死
// 核心）：裸链接、乱码一律报错不写文件；节点串和 YAML 配置放行。
func TestValidateImportText(t *testing.T) {
	vless := "vless://11111111-2222-3333-4444-555555555555@sg.example.com:443?encryption=none#SG-vless"
	blob := base64.StdEncoding.EncodeToString([]byte(vless + "\n" + vless))
	yamlCfg := "mixed-port: 7890\nproxies:\n  - name: SG-vless\n    type: vless\n    server: sg.example.com\n    port: 443\nproxy-groups:\n  - name: PROXY\n    type: select\n    proxies:\n      - DIRECT\nrules:\n  - MATCH,PROXY\n"
	cases := []struct {
		name    string
		text    string
		wantErr bool
		wantCnt int
	}{
		{"bare-url-https", "https://example.com/sub?token=abc123", true, 0},
		{"bare-url-http", "http://example.com/sub", true, 0},
		{"bare-url-spaces", "  https://example.com/sub  \n", true, 0},
		{"garbage", "hello world this is not a subscription", true, 0},
		{"empty", "   \n  ", true, 0},
		{"single-vless", vless, false, 1},
		{"base64-blob", blob, false, 2},
		{"yaml-config", yamlCfg, false, 0},
		{"yaml-doc-marker", "---\n# comment\nproxy-groups:\n  - name: PROXY\n", false, 0},
	}
	for _, c := range cases {
		_, count, err := validateImportText(c.text)
		if c.wantErr && err == nil {
			t.Fatalf("%s: want error, got nil (count=%d)", c.name, count)
		}
		if !c.wantErr {
			if err != nil {
				t.Fatalf("%s: want ok, got error %v", c.name, err)
			}
			if count != c.wantCnt {
				t.Fatalf("%s: count = %d, want %d", c.name, count, c.wantCnt)
			}
		}
	}
	// 裸链接的报错要提示用户去用“更新”拉取。
	if _, _, err := validateImportText("https://example.com/sub"); err == nil || !strings.Contains(err.Error(), "更新") {
		t.Fatalf("bare url error = %v, want hint about 更新", err)
	}
}

func TestLooksLikeYAMLProfile(t *testing.T) {
	if looksLikeYAMLProfile("https://example.com/sub?token=abc") {
		t.Fatalf("bare URL looks like YAML")
	}
	if looksLikeYAMLProfile("hello world this is not a subscription") {
		t.Fatalf("garbage looks like YAML")
	}
	if looksLikeYAMLProfile("  - name: SG-vless\n    type: vless\n") {
		t.Fatalf("indented-only lines look like YAML")
	}
	if !looksLikeYAMLProfile("mixed-port: 7890\nproxies:\n  - name: SG-vless\n") {
		t.Fatalf("yaml config not recognized")
	}
	if !looksLikeYAMLProfile("---\n# comment\nproxy-groups:\n  - name: PROXY\n") {
		t.Fatalf("yaml with doc marker not recognized")
	}
	if !looksLikeYAMLProfile("dns:\n  enable: true\n") {
		t.Fatalf("yaml dns block not recognized")
	}
}
