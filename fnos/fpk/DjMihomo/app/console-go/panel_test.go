package main

import (
	"strings"
	"testing"
)

// 面板后端预置：只在 AnGe 首页注入种子脚本，且只写控制端口。
func TestInjectPanelBackendSeed(t *testing.T) {
	html := []byte("<html><head><title>AnGe-ClashBoard</title></head><body></body></html>")
	out := injectPanelBackendSeed(html, 9090)
	if !strings.Contains(string(out), "setup/api-list") {
		t.Fatalf("seed not injected")
	}
	if !strings.Contains(string(out), `port:"9090"`) {
		t.Fatalf("seed port wrong: %s", string(out))
	}
	if !strings.Contains(string(out), "window.location.hostname") {
		t.Fatalf("seed host not dynamic")
	}
	// 非 AnGe 页面不注入由 handlePanel 里的 <title> 判断负责（见 main.go），
	// 这里只测注入函数本身。
	// 没有 </head> 时原样返回。
	noHead := []byte("<html><body>hi</body></html>")
	if out3 := injectPanelBackendSeed(noHead, 9090); string(out3) != string(noHead) {
		t.Fatalf("no-head page changed")
	}
	// 自定义控制端口写进种子。
	out4 := injectPanelBackendSeed(html, 19090)
	if !strings.Contains(string(out4), `port:"19090"`) {
		t.Fatalf("custom port not in seed: %s", string(out4))
	}
}
