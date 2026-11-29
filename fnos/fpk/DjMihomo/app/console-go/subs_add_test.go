package main

import (
	"bytes"
	"encoding/base64"
	"encoding/json"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// 添加订阅表单的订阅原文：handler 级测试，用临时数据目录，不碰真数据。
func testSetupDataDir(t *testing.T) {
	t.Helper()
	oldData, oldProfiles, oldSubs := dataDir, profilesDir, subsPath
	dir := t.TempDir()
	dataDir = dir
	profilesDir = filepath.Join(dir, "profiles")
	subsPath = filepath.Join(dir, "subscriptions.json")
	t.Cleanup(func() {
		dataDir, profilesDir, subsPath = oldData, oldProfiles, oldSubs
	})
}

func testPostSubsAdd(t *testing.T, body map[string]interface{}) map[string]interface{} {
	t.Helper()
	b, _ := json.Marshal(body)
	req := httptest.NewRequest("POST", "/api/subscriptions", bytes.NewReader(b))
	req.Header.Set("Content-Type", "application/json")
	rec := httptest.NewRecorder()
	handleSubsAdd(rec, req)
	var out map[string]interface{}
	if err := json.Unmarshal(rec.Body.Bytes(), &out); err != nil {
		t.Fatalf("bad json response %q: %v", rec.Body.String(), err)
	}
	return out
}

func testB64TwoNodes() string {
	nodes := "vless://11111111-2222-3333-4444-555555555555@sg.example.com:443?encryption=none#SG-vless\n" +
		"vless://22222222-3333-4444-5555-666666666666@jp.example.com:443?encryption=none#JP-vless"
	return base64.StdEncoding.EncodeToString([]byte(nodes))
}

func testSubEntry(t *testing.T, name string) (Sub, bool) {
	t.Helper()
	for _, s := range loadSubscriptions() {
		if s.Name == name {
			return s, true
		}
	}
	return Sub{}, false
}

func TestHandleSubsAddWithText(t *testing.T) {
	testSetupDataDir(t)

	// 贴原文 + 填链接：直接生成 profile，不走网络；链接照常保存。
	r := testPostSubsAdd(t, map[string]interface{}{
		"name": "testraw", "url": "https://example.com/sub", "text": testB64TwoNodes(),
	})
	if r["ok"] != true {
		t.Fatalf("want ok, got %v", r)
	}
	if r["count"] != float64(2) {
		t.Fatalf("count = %v, want 2", r["count"])
	}
	b, err := os.ReadFile(profileFilePath("testraw"))
	if err != nil {
		t.Fatalf("profile not written: %v", err)
	}
	if !strings.Contains(string(b), "SG-vless") || !strings.Contains(string(b), "JP-vless") {
		t.Fatalf("profile missing nodes: %s", string(b))
	}
	entry, ok := testSubEntry(t, "testraw")
	if !ok {
		t.Fatalf("subscription entry not saved")
	}
	if entry.URL != "https://example.com/sub" {
		t.Fatalf("entry URL = %q, want the submitted link", entry.URL)
	}
	if entry.Updated == "" {
		t.Fatalf("entry Updated not set")
	}

	// 只贴原文、不填链接：同样生成，URL 存空。
	r = testPostSubsAdd(t, map[string]interface{}{
		"name": "testraw2", "text": testB64TwoNodes(),
	})
	if r["ok"] != true || r["count"] != float64(2) {
		t.Fatalf("text-only: got %v", r)
	}
	entry, ok = testSubEntry(t, "testraw2")
	if !ok || entry.URL != "" {
		t.Fatalf("text-only entry = %+v, ok=%v", entry, ok)
	}

	// YAML 原文：放行，count 0，文件就是原文。
	yamlText := "mixed-port: 7890\nproxies:\n  - name: Y1\n    type: vless\n    server: example.com\n    port: 443\n    uuid: 11111111-2222-3333-4444-555555555555\n"
	r = testPostSubsAdd(t, map[string]interface{}{"name": "testyaml", "text": yamlText})
	if r["ok"] != true {
		t.Fatalf("yaml: got %v", r)
	}
	b, err = os.ReadFile(profileFilePath("testyaml"))
	if err != nil || !strings.Contains(string(b), "Y1") {
		t.Fatalf("yaml profile = %q, err=%v", string(b), err)
	}
}

func TestHandleSubsAddWithTextRejected(t *testing.T) {
	testSetupDataDir(t)

	// 裸链接：报错，不写 profile、不建订阅。
	r := testPostSubsAdd(t, map[string]interface{}{
		"name": "badlink", "url": "https://example.com/sub",
		"text": "https://example.com/sub?token=abc123",
	})
	if r["ok"] != false {
		t.Fatalf("bare link: got %v", r)
	}
	if !strings.Contains(r["error"].(string), "更新") {
		t.Fatalf("bare link error = %q, want it to mention 更新", r["error"])
	}
	if _, err := os.Stat(profileFilePath("badlink")); !os.IsNotExist(err) {
		t.Fatalf("bare link wrote a profile")
	}
	if _, ok := testSubEntry(t, "badlink"); ok {
		t.Fatalf("bare link created a subscription entry")
	}

	// 乱码：同样报错，什么都不写。
	r = testPostSubsAdd(t, map[string]interface{}{
		"name": "badgarbage", "text": "hello world this is not a subscription",
	})
	if r["ok"] != false {
		t.Fatalf("garbage: got %v", r)
	}
	if _, err := os.Stat(profileFilePath("badgarbage")); !os.IsNotExist(err) {
		t.Fatalf("garbage wrote a profile")
	}
	if _, ok := testSubEntry(t, "badgarbage"); ok {
		t.Fatalf("garbage created a subscription entry")
	}

	// 既没链接又没原文：还是原来的必填报错。
	r = testPostSubsAdd(t, map[string]interface{}{"name": "noname"})
	if r["ok"] != false {
		t.Fatalf("empty: got %v", r)
	}
}

// 只填链接仍走原来的拉取流程：file://  URL 在本地可拉，
// 证明没贴原文时还是 fetch + 转换 + 写 profile。
func TestHandleSubsAddURLOnly(t *testing.T) {
	testSetupDataDir(t)
	f := filepath.Join(t.TempDir(), "sub.txt")
	if err := os.WriteFile(f, []byte(testB64TwoNodes()), 0644); err != nil {
		t.Fatal(err)
	}
	r := testPostSubsAdd(t, map[string]interface{}{
		"name": "testurl", "url": "file://" + f,
	})
	if r["ok"] != true || r["count"] != float64(2) {
		t.Fatalf("url-only: got %v", r)
	}
	if _, err := os.Stat(profileFilePath("testurl")); err != nil {
		t.Fatalf("url-only profile not written: %v", err)
	}
}
