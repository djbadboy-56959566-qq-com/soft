package main

import (
	"strings"
	"testing"
)

func TestMatchTarget(t *testing.T) {
	lines := splitLines(`mixed-port: 7890
rules:
  - RULE-SET,geoip-private,DIRECT,no-resolve
  - DOMAIN-SUFFIX,example.com,DIRECT
  - MATCH,漏网之鱼
proxy-groups:
  - name: 漏网之鱼
`)
	if got := matchTarget(lines); got != "漏网之鱼" {
		t.Fatalf("matchTarget = %q, want 漏网之鱼", got)
	}
	// No MATCH rule -> "".
	lines2 := splitLines("rules:\n  - DOMAIN-SUFFIX,example.com,DIRECT\n")
	if got := matchTarget(lines2); got != "" {
		t.Fatalf("matchTarget (no MATCH) = %q, want empty", got)
	}
	// MATCH,DIRECT -> DIRECT (unsafe, caller skips injection).
	lines3 := splitLines("rules:\n  - MATCH,DIRECT\n")
	if got := matchTarget(lines3); got != "DIRECT" {
		t.Fatalf("matchTarget (DIRECT) = %q, want DIRECT", got)
	}
}

func TestEnsureLeakPreventionRules(t *testing.T) {
	lines := splitLines(`mixed-port: 7890
rules:
  - RULE-SET,geoip-private,DIRECT,no-resolve
  - MATCH,漏网之鱼
`)
	out := ensureLeakPreventionRules(lines)
	text := strings.Join(out, "\n")
	// Injected at the top of the rules block, before the profile rules.
	for _, want := range []string{
		"  - DOMAIN-KEYWORD,stun,漏网之鱼",
		"  - DST-PORT,3478,漏网之鱼",
		"  - DST-PORT,19302,漏网之鱼",
		"  - DOMAIN-SUFFIX,dns.qq.com,漏网之鱼",
		"  - DOMAIN-SUFFIX,doh.pub,漏网之鱼",
		"  - IP-CIDR,119.29.29.29/32,漏网之鱼",
		"  - IP-CIDR,119.29.29.229/32,漏网之鱼",
		"  - IP-CIDR,223.5.5.5/32,漏网之鱼",
		"  - IP-CIDR,223.6.6.6/32,漏网之鱼",
		"  - IP-CIDR,8.8.8.8/32,漏网之鱼",
		"  - IP-CIDR,8.8.4.4/32,漏网之鱼",
	} {
		if !strings.Contains(text, want) {
			t.Fatalf("missing injected rule %q\n---\n%s", want, text)
		}
	}
	// Injected rules come before the profile's first rule.
	if strings.Index(text, "DOMAIN-KEYWORD,stun") > strings.Index(text, "geoip-private") {
		t.Fatalf("leak rules must precede profile rules")
	}
	// Original rules preserved.
	if !strings.Contains(text, "- MATCH,漏网之鱼") {
		t.Fatalf("original MATCH rule lost")
	}
	// Unsafe MATCH target -> no injection.
	lines2 := splitLines("rules:\n  - MATCH,DIRECT\n")
	out2 := ensureLeakPreventionRules(lines2)
	if strings.Contains(strings.Join(out2, "\n"), "DOMAIN-KEYWORD,stun") {
		t.Fatalf("should not inject when MATCH target is DIRECT")
	}
}

func TestFilterSubFallbackCandidates(t *testing.T) {
	groups := map[string]bool{
		"GLOBAL": true, "节点选择": true, "故障转移": true, "漏网之鱼": true,
		"节点A": true, // a leaf node name that is itself a group
	}
	all := []string{
		"DIRECT", "REJECT", "节点选择", "故障转移", "漏网之鱼",
		"节点A", // excluded: itself a group
		"节点B", "节点C", "节点D", "节点E",
	}
	// current = 节点B (just failed) -> skipped; first 3 of the rest.
	got := filterSubFallbackCandidates(all, groups, "节点B")
	want := []string{"节点C", "节点D", "节点E"}
	if len(got) != len(want) {
		t.Fatalf("filterSubFallbackCandidates = %v, want %v", got, want)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Fatalf("filterSubFallbackCandidates = %v, want %v", got, want)
		}
	}
	// Cap at 3 even when more leaf nodes exist.
	all2 := []string{"节点1", "节点2", "节点3", "节点4", "节点5"}
	got2 := filterSubFallbackCandidates(all2, groups, "")
	if len(got2) != 3 || got2[0] != "节点1" || got2[1] != "节点2" || got2[2] != "节点3" {
		t.Fatalf("cap = %v, want first 3", got2)
	}
	// Nothing usable -> empty (caller skips to direct, not an error).
	if got3 := filterSubFallbackCandidates([]string{"DIRECT", "REJECT", "故障转移"}, groups, ""); len(got3) != 0 {
		t.Fatalf("all excluded = %v, want empty", got3)
	}
	if got4 := filterSubFallbackCandidates(nil, groups, ""); len(got4) != 0 {
		t.Fatalf("nil input = %v, want empty", got4)
	}
}
