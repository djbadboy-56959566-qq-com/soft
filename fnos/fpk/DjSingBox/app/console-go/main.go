// DjSingBox 控制台: 生成 sing-box 配置、管理核心进程、提供单页 UI 与 API。
// 端口: UI 19091, sing-box Clash API 127.0.0.1:19090, 混合入站 17890。
package main

import (
	"bytes"
	"embed"
	"encoding/json"
	"fmt"
	"io"
	"io/fs"
	"log"
	"net/http"
	"net/url"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"sort"
	"strings"
	"sync"
	"syscall"
	"time"
)

//go:embed ui
var uiFS embed.FS

type Settings struct {
	SubscriptionURL string `json:"subscription_url"`
	Enabled         bool   `json:"enabled"`
	Mode            string `json:"mode"` // auto | direct-first | proxy
	TUN             bool   `json:"tun"`
	Theme           string `json:"theme"` // lake | dark
	LastNode        string `json:"last_node,omitempty"`
	LastDelay       int    `json:"last_delay,omitempty"`
	NodeCount       int    `json:"node_count,omitempty"`
	UpdatedAt       string `json:"updated_at,omitempty"`
	// Accelerator 旧版用户自填的拉取加速地址, 2026-11-30 起不再读,
	// 拉取固定走内置 5 个; 字段留着, 只为不丢旧 settings.json 里的值。
	Accelerator string `json:"accelerator,omitempty"`
	// PinnedNode 固定到的节点名, 空就是没固定。固定后自动模式也不
	// 再自动换节点, 只有用户点别的节点 (或一键测速……不, 测速也不动它)
	// 才会换; 固定节点挂了由后台巡检按同地区优先转移。
	PinnedNode string `json:"pinned_node,omitempty"`
	// SubAccel 订阅加速开关: 开 (默认) 拉订阅走直连→内置加速→
	// DjMihomo→自己核心四层; 关只直连拉取 (国内三网直接能到的订阅
	// 不用加速)。用 *bool: 旧 settings.json 里没这个键时 nil, 读成
	// 默认开, 不会把老用户默认成关。
	SubAccel *bool `json:"sub_accel,omitempty"`
}

func defaultSettings() *Settings {
	accel := true
	return &Settings{Enabled: false, Mode: "auto", TUN: false, Theme: "lake", SubAccel: &accel}
}

// subAccelOn 订阅加速开没开: 没设置 (nil, 旧配置文件) 默认开。
func (a *App) subAccelOn() bool {
	if a.settings.SubAccel == nil {
		return true
	}
	return *a.settings.SubAccel
}

func modeLabel(mode string) string {
	switch mode {
	case "direct-first":
		return "国内直连优先"
	case "proxy":
		return "国外代理"
	default:
		return "自动"
	}
}

type App struct {
	mu          sync.Mutex
	dataDir     string
	singboxBin  string
	port        string
	settings    *Settings
	nodes       []map[string]any
	coreCmd     *exec.Cmd
	// coreDone 看门狗关上的通道: 进程被收完 (Wait 返回) 就关。
	// Wait 只能有一个主人 (看门狗), stopCore 不再自己调 Wait,
	// 只等这个通道 (见 stopCore 的注释)。
	coreDone    chan struct{}
	coreExited  bool
	stopping    bool
	failCount   int
	lastStart   time.Time
	lastResults []testResult
	// lastDelays 最近一次测速的各节点延迟 (毫秒), 没测过的不在里面。
	lastDelays map[string]int
	// notice 固定节点转移时给用户看的一句人话, 显示在状态区,
	// 用户手动固定/取消固定后清除。
	notice string
	// lastPinDown 上次已处理过的挂掉的固定节点, 避免每分钟重复记日志。
	lastPinDown string
	// accIdx 下次拉取从内置加速列表里这个下标开始试 (轮换用),
	// 只放内存, 不存文件。accMu 只保护 accIdx, 不能用 a.mu:
	// downloadRuleSet 是在持 a.mu 锁的调用链里跑的
	// (handleToggle → applyConfig → ensureRuleSets), 用同一把锁会死锁。
	accMu  sync.Mutex
	accIdx int
	// dnsChoice 本轮探活选中的 DNS 上游, dnsNotice 两个都挂时的人话提示。
	dnsChoice dnsChoice
	dnsNotice string
	// coreVersion 二进制的内核版本 (sing-box version 取的, 开关关了也能显示)。
	coreVersion string
	// updateRunning 内核正在更新, updateMsg 更新过程/结果的一句人话。
	updateRunning bool
	updateMsg     string
}

type testResult struct {
	Name  string `json:"name"`
	Delay int    `json:"delay"`
}

func (a *App) logf(format string, args ...any) {
	log.Printf(format, args...)
}

func (a *App) settingsPath() string { return filepath.Join(a.dataDir, "settings.json") }
func (a *App) nodesPath() string    { return filepath.Join(a.dataDir, "nodes.json") }
func (a *App) configPath() string   { return filepath.Join(a.dataDir, "config.json") }
func (a *App) pidPath() string      { return filepath.Join(a.dataDir, "singbox.pid") }

func (a *App) loadSettings() {
	a.settings = defaultSettings()
	data, err := os.ReadFile(a.settingsPath())
	if err != nil {
		return
	}
	var s Settings
	if json.Unmarshal(data, &s) == nil {
		if s.Mode != "auto" && s.Mode != "direct-first" && s.Mode != "proxy" {
			s.Mode = "auto"
		}
		if s.Theme != "dark" && s.Theme != "lake" {
			s.Theme = "lake"
		}
		if s.SubAccel == nil {
			accel := true
			s.SubAccel = &accel
		}
		a.settings = &s
	}
}

func (a *App) saveSettings() {
	data, _ := json.MarshalIndent(a.settings, "", "  ")
	os.WriteFile(a.settingsPath(), data, 0644)
	// 与 cmd/main 的 disabled 标记保持一致
	marker := filepath.Join(a.dataDir, "disabled")
	if a.settings.Enabled {
		os.Remove(marker)
	} else {
		os.WriteFile(marker, []byte("disabled by console\n"), 0644)
	}
}

func (a *App) loadNodes() {
	data, err := os.ReadFile(a.nodesPath())
	if err != nil {
		return
	}
	var nodes []map[string]any
	if json.Unmarshal(data, &nodes) == nil {
		a.nodes = nodes
	}
}

func (a *App) saveNodes() {
	data, _ := json.MarshalIndent(a.nodes, "", "  ")
	os.WriteFile(a.nodesPath(), data, 0644)
}

// ---- 核心进程管理 ----

func (a *App) coreRunning() bool {
	return a.coreCmd != nil && a.coreCmd.Process != nil && !a.coreExited
}

func (a *App) startCore() error {
	if a.coreRunning() {
		return nil
	}
	if _, err := os.Stat(a.configPath()); err != nil {
		return fmt.Errorf("还没有可用的配置")
	}
	logFile, err := os.OpenFile(filepath.Join(a.dataDir, "singbox.log"), os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0644)
	if err != nil {
		return err
	}
	cmd := exec.Command(a.singboxBin, "run", "-c", a.configPath(), "-D", a.dataDir)
	cmd.Stdout = logFile
	cmd.Stderr = logFile
	a.stopping = false
	if err := cmd.Start(); err != nil {
		logFile.Close()
		return err
	}
	a.coreCmd = cmd
	a.coreExited = false
	a.coreDone = make(chan struct{})
	a.lastStart = time.Now()
	os.WriteFile(a.pidPath(), []byte(fmt.Sprintf("%d", cmd.Process.Pid)), 0644)
	a.logf("sing-box 已启动 pid=%d", cmd.Process.Pid)
	go a.watchCore(cmd, logFile, a.coreDone)
	// 启动后等一下, 确认进程还活着才算成功: 否则开关会显示已开,
	// 实际核心已经退了 (比如配置在 check 时没发现的启动期问题)。
	time.Sleep(1200 * time.Millisecond)
	if a.coreExited {
		return fmt.Errorf("核心启动后马上退出了, 请看 singbox.log")
	}
	return nil
}

func (a *App) watchCore(cmd *exec.Cmd, logFile *os.File, done chan struct{}) {
	// Wait 唯一的调用方。以前 stopCore 另起一个 goroutine 也调 Wait,
	// 两个 Wait 抢同一个进程: 一个拿到结果, 另一个报
	// "waitid: no child processes"; 更糟的是旧看门狗醒来时 stopping
	// 已被新 startCore 复位成 false, 会把一次正常的停机误报成
	// "退出了 (<nil>), 5 秒后自动重试"。现在 stopCore 只等 done,
	// 旧看门狗认得出自己已经不是当前核心 (下面 a.coreCmd != cmd
	// 就直接退), 这两行误导日志不再出现。
	err := cmd.Wait()
	logFile.Close()
	close(done)
	a.mu.Lock()
	if a.coreCmd != cmd {
		// 已经被新的核心替换了 (重启时旧看门狗还没来得及退,
		// 新 startCore 已把 stopping 复位成 false): 这条旧看门狗
		// 直接退, 不记日志、不重试, 否则会把一次正常停机误报成
		// "退出了 (<nil>), 5 秒后自动重试"。
		a.mu.Unlock()
		return
	}
	a.coreExited = true
	stopping := a.stopping
	enabled := a.settings.Enabled
	// 10 秒内连续掉 3 次就不再重试, 等用户手动开关
	if time.Since(a.lastStart) < 10*time.Second {
		a.failCount++
	} else {
		a.failCount = 1
	}
	failCount := a.failCount
	a.mu.Unlock()
	if stopping || !enabled {
		return
	}
	a.logf("sing-box 退出了 (%v), 5 秒后自动重试", err)
	if failCount >= 3 {
		a.logf("sing-box 短时间内掉了 3 次, 停止自动重试")
		return
	}
	time.Sleep(5 * time.Second)
	a.mu.Lock()
	defer a.mu.Unlock()
	if a.stopping || !a.settings.Enabled || a.coreRunning() {
		return
	}
	if err := a.startCore(); err != nil {
		a.logf("sing-box 重试启动失败: %v", err)
	}
}

func (a *App) stopCore() {
	// 只发 SIGTERM, 不调 Wait: 进程由看门狗的 Wait 收, 收完关 coreDone,
	// 这里等通道就行。等之前不碰 a.mu 以外的锁: 看门狗先关 done 再拿
	// a.mu, 所以持 a.mu 锁等 done 不会死锁 (调用方都已持 a.mu)。
	a.stopping = true
	cmd := a.coreCmd
	done := a.coreDone
	if cmd == nil || cmd.Process == nil || done == nil {
		os.Remove(a.pidPath())
		return
	}
	if !a.coreRunning() {
		// 已经退了 (看门狗正在收或已收完), 等一下让它收完, 别留僵尸。
		select {
		case <-done:
		case <-time.After(2 * time.Second):
		}
		a.coreExited = true
		os.Remove(a.pidPath())
		a.logf("sing-box 已停止")
		return
	}
	cmd.Process.Signal(syscall.SIGTERM)
	select {
	case <-done:
	case <-time.After(5 * time.Second):
		cmd.Process.Kill()
		<-done
	}
	a.coreExited = true
	os.Remove(a.pidPath())
	a.logf("sing-box 已停止")
}

func (a *App) restartCore() error {
	a.stopCore()
	a.failCount = 0
	return a.startCore()
}

// ---- Clash API ----

func (a *App) clashGet(path string) ([]byte, error) {
	client := &http.Client{Timeout: 3 * time.Second}
	resp, err := client.Get("http://127.0.0.1:19090" + path)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	return io.ReadAll(resp.Body)
}

func (a *App) clashPut(path string, body any) error {
	data, _ := json.Marshal(body)
	client := &http.Client{Timeout: 5 * time.Second}
	req, err := http.NewRequest("PUT", "http://127.0.0.1:19090"+path, bytes.NewReader(data))
	if err != nil {
		return err
	}
	req.Header.Set("Content-Type", "application/json")
	resp, err := client.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	if resp.StatusCode >= 300 {
		return fmt.Errorf("clash api 返回 %d", resp.StatusCode)
	}
	return nil
}

func (a *App) currentNodeFromAPI() string {
	body, err := a.clashGet("/proxies")
	if err != nil {
		return ""
	}
	var doc struct {
		Proxies map[string]struct {
			Now string `json:"now"`
		} `json:"proxies"`
	}
	if json.Unmarshal(body, &doc) != nil {
		return ""
	}
	if g, ok := doc.Proxies["proxy-auto"]; ok && g.Now != "" {
		return g.Now
	}
	if g, ok := doc.Proxies["proxy-manual"]; ok && g.Now != "" {
		return g.Now
	}
	return ""
}

func (a *App) clashVersion() string {
	body, err := a.clashGet("/version")
	if err != nil {
		return ""
	}
	var v struct {
		Version string `json:"version"`
	}
	if json.Unmarshal(body, &v) != nil {
		return ""
	}
	return v.Version
}

// ---- 固定节点 ----

// nodeRegion 取节点名字里第一个 - 之前的段当地区, 大写比对
// (HK、SG、JP、KR、TW、US 这类); 没有 - 就拿整个名字当地区。
func nodeRegion(name string) string {
	if i := strings.Index(name, "-"); i > 0 {
		return strings.ToUpper(name[:i])
	}
	return strings.ToUpper(name)
}

var regionCN = map[string]string{
	"HK": "香港", "SG": "新加坡", "JP": "日本", "KR": "韩国", "TW": "台湾",
	"US": "美国", "UK": "英国", "DE": "德国", "FR": "法国",
	"CA": "加拿大", "AU": "澳大利亚",
}

func regionName(prefix string) string {
	if cn, ok := regionCN[prefix]; ok {
		return cn
	}
	return prefix
}

// pinNotice 固定节点转移时的一句人话: 同地区只说换了另一个,
// 跨地区才点名新地区, 让用户知道地区变了。
func pinNotice(oldName, newName string) string {
	oldR, newR := nodeRegion(oldName), nodeRegion(newName)
	if strings.Contains(oldName, "-") && strings.Contains(newName, "-") {
		if oldR == newR {
			return fmt.Sprintf("%s节点不通, 已换到另一个%s节点", regionName(oldR), regionName(oldR))
		}
		return fmt.Sprintf("%s节点不通, 已换到%s节点", regionName(oldR), regionName(newR))
	}
	return fmt.Sprintf("「%s」不通, 已换到「%s」", oldName, newName)
}

// probeDelay 测单个节点到 www.gstatic.com 的延迟 (毫秒), 不通返回 0。
func (a *App) probeDelay(name string) int {
	client := &http.Client{Timeout: 6 * time.Second}
	resp, err := client.Get("http://127.0.0.1:19090/proxies/" + url.PathEscape(name) + "/delay?url=https://www.gstatic.com/generate_204&timeout=5000")
	if err != nil {
		return 0
	}
	body, _ := io.ReadAll(resp.Body)
	resp.Body.Close()
	var d struct {
		Delay int `json:"delay"`
	}
	if json.Unmarshal(body, &d) != nil || d.Delay <= 0 {
		return 0
	}
	return d.Delay
}

// effectiveNode 当前实际在用的节点: 固定了就以固定为准,
// 否则问核心 (自动组先, 手动组后), 再没有就用上次的。
// 固定节点不在列表里 (比如订阅更新后没了) 就当没固定。
func (a *App) effectiveNode() string {
	if a.settings.PinnedNode != "" {
		for _, n := range a.nodes {
			if tag, _ := n["tag"].(string); tag == a.settings.PinnedNode {
				return tag
			}
		}
	}
	if node := a.currentNodeFromAPI(); node != "" {
		return node
	}
	return a.settings.LastNode
}

// ---- API ----

func writeJSON(w http.ResponseWriter, code int, v any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(code)
	json.NewEncoder(w).Encode(v)
}

func (a *App) statusMessage(running bool) string {
	if !a.settings.Enabled {
		return "已关闭, 打开开关就能用"
	}
	if !running {
		return "核心没起来, 正在自动重试, 请稍等"
	}
	if len(a.nodes) == 0 {
		return "已开启, 现在是直连, 还没加订阅"
	}
	node := a.effectiveNode()
	if node == "" {
		return "已连接, 正在自动选最快的节点"
	}
	pinned := a.settings.PinnedNode != "" && node == a.settings.PinnedNode
	if a.settings.LastDelay > 0 {
		if pinned {
			return fmt.Sprintf("已连接, 正在用「%s」(%dms, 已固定)", node, a.settings.LastDelay)
		}
		return fmt.Sprintf("已连接, 正在用「%s」(%dms)", node, a.settings.LastDelay)
	}
	if pinned {
		return fmt.Sprintf("已连接, 正在用「%s」(已固定)", node)
	}
	return fmt.Sprintf("已连接, 正在用「%s」", node)
}

// effectiveAcceleratorLocked 当前生效的加速地址: 固定用内置第 1 个
// (用户自填的加速地址已去掉, settings 里的旧值不再读)。
// 调用方须持 a.mu 锁。
func (a *App) effectiveAcceleratorLocked() string {
	if list := builtinAcceleratorList(); len(list) > 0 {
		return list[0]
	}
	return ""
}

func (a *App) handleStatus(w http.ResponseWriter, r *http.Request) {
	a.mu.Lock()
	defer a.mu.Unlock()
	running := a.coreRunning()
	node := a.effectiveNode()
	// 开关关了: 状态区只留“已关闭”那句, 旧的不通提示不再报。
	notice := a.notice
	nodeDown := a.lastPinDown != ""
	if !a.settings.Enabled {
		notice = ""
		nodeDown = false
	}
	writeJSON(w, 200, map[string]any{
		"ok": true, "running": running, "enabled": a.settings.Enabled,
		"mode": a.settings.Mode, "mode_label": modeLabel(a.settings.Mode),
		"current_node": node, "node_count": len(a.nodes),
		"delay_ms": a.settings.LastDelay, "version": a.clashVersion(),
		"subscription_url": a.settings.SubscriptionURL, "updated_at": a.settings.UpdatedAt,
		"accelerator": a.settings.Accelerator,
		"accelerator_effective": a.effectiveAcceleratorLocked(),
		"sub_accel": a.subAccelOn(),
		"pinned_node": a.settings.PinnedNode, "notice": notice,
		// node_down 固定节点不通且暂时没有能用的替补, 状态区要给“怎么办”。
		"node_down": nodeDown,
		// dns_notice 某一路两个 DNS 都不通时的人话提示, 状态区显示。
		"dns_notice": a.dnsNotice,
		// core_version 二进制的内核版本, core_update 内核更新的状态。
		"core_version": a.coreVersion,
		"core_update":  map[string]any{"running": a.updateRunning, "message": a.updateMsg},
		"theme": a.settings.Theme, "whole": a.settings.TUN,
		"message": a.statusMessage(running),
	})
}

// nodeGroup 节点列表分组用的地区: 名字第一个 - 之前的段 (大写),
// 没有 - 的进“其他”。只用于列表分组, 不影响固定转移的地区判断。
func nodeGroup(name string) string {
	if i := strings.Index(name, "-"); i > 0 {
		return strings.ToUpper(name[:i])
	}
	return "其他"
}

// handleNodes 返回节点列表 (名字 + 地区 + 最近一次延迟 + 是否已固定),
// UI 按地区分组渲染, 供首页点选固定。
func (a *App) handleNodes(w http.ResponseWriter, r *http.Request) {
	a.mu.Lock()
	defer a.mu.Unlock()
	var list []map[string]any
	for _, n := range a.nodes {
		tag, _ := n["tag"].(string)
		if tag == "" {
			continue
		}
		delay := -1
		if d, ok := a.lastDelays[tag]; ok {
			delay = d
		}
		region := nodeGroup(tag)
		list = append(list, map[string]any{
			"name": tag, "region": region, "region_name": regionName(region),
			"delay": delay, "pinned": tag == a.settings.PinnedNode,
		})
	}
	writeJSON(w, 200, map[string]any{"ok": true, "nodes": list, "pinned": a.settings.PinnedNode})
}

// handlePin 固定到一个节点 (再点已固定的就取消固定)。
// 固定后自动模式也不再自动换节点, 测速也不动它; 只有用户点别的
// 节点、或固定节点挂了由后台巡检转移, 才会换。
func (a *App) handlePin(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Name string `json:"name"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "请求不对, 请重试"})
		return
	}
	a.mu.Lock()
	defer a.mu.Unlock()
	name := strings.TrimSpace(req.Name)
	if name == a.settings.PinnedNode && name != "" {
		a.settings.PinnedNode = ""
		a.notice = ""
		a.lastPinDown = ""
		a.saveSettings()
		if err := a.applyConfig(); err != nil {
			writeJSON(w, 400, map[string]any{"ok": false, "error": err.Error()})
			return
		}
		writeJSON(w, 200, map[string]any{"ok": true, "pinned": "", "message": "已取消固定, 自动模式恢复自己选最快的节点"})
		return
	}
	if name == "" {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "请先选一个节点"})
		return
	}
	found := false
	for _, n := range a.nodes {
		if tag, _ := n["tag"].(string); tag == name {
			found = true
			break
		}
	}
	if !found {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "这个节点不在列表里, 请先更新订阅"})
		return
	}
	a.settings.PinnedNode = name
	a.notice = ""
	a.lastPinDown = ""
	a.saveSettings()
	if err := a.applyConfig(); err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": err.Error()})
		return
	}
	writeJSON(w, 200, map[string]any{"ok": true, "pinned": name,
		"message": fmt.Sprintf("已固定到「%s」, 不会自动换节点了", name)})
}

func humanSubError(err error) string {
	msg := err.Error()
	switch {
	// 先匹配三层都失败的那句, 不能掉进下面通用分支。
	case strings.Contains(msg, "都拉不到订阅"):
		return "直连、内置加速、DjMihomo、自己的核心都试过了, 还是拉不到订阅, 可以用下面的粘贴内容导入, 正在用上次的节点"
	case strings.Contains(msg, "timeout"), strings.Contains(msg, "connection refused"),
		strings.Contains(msg, "no such host"), strings.Contains(msg, "network is unreachable"):
		return "订阅拉取失败, 请检查网络, 正在用上次的节点"
	case strings.Contains(msg, "返回 4"), strings.Contains(msg, "返回 5"):
		return "订阅地址打不开, 请检查链接是否正确, 正在用上次的节点"
	case strings.Contains(msg, "没有找到能用的节点"):
		return "这个订阅里没有找到能用的节点, 请检查链接是否正确"
	case strings.Contains(msg, "不是能识别的格式"), strings.Contains(msg, "内容是空的"):
		return "这个订阅格式认不出来, 请检查链接是否正确"
	default:
		return "订阅更新失败, 正在用上次的节点"
	}
}

func (a *App) handleSubscription(w http.ResponseWriter, r *http.Request) {
	var req struct {
		URL string `json:"url"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "请先粘贴订阅链接"})
		return
	}
	subURL := strings.TrimSpace(req.URL)
	if subURL == "" || (!strings.HasPrefix(subURL, "http://") && !strings.HasPrefix(subURL, "https://")) {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "请粘贴一个以 http 开头的订阅链接"})
		return
	}
	body, err := a.fetchSubscription(subURL)
	if err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": humanSubError(err)})
		return
	}
	nodes, err := parseSubscription(body)
	if err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": humanSubError(err)})
		return
	}
	if err := a.applyNewNodes(nodes, subURL); err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": err.Error()})
		return
	}
	writeJSON(w, 200, map[string]any{"ok": true, "count": len(nodes),
		"message": fmt.Sprintf("订阅更新好了, 找到 %d 个节点", len(nodes))})
}

// handleUpdateRulesets 强制重新下载两个规则文件, 失败留旧文件, 只报人话结果。
func (a *App) handleUpdateRulesets(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, 405, map[string]any{"ok": false, "error": "请求不对, 请重试"})
		return
	}
	var failed []string
	for name, u := range ruleSetFiles {
		path := filepath.Join(a.dataDir, name)
		if err := a.downloadRuleSet(name, u, path); err != nil {
			failed = append(failed, name)
		}
	}
	if len(failed) > 0 {
		_, statErr := os.Stat(filepath.Join(a.dataDir, "geosite-cn.srs"))
		_, statErr2 := os.Stat(filepath.Join(a.dataDir, "geoip-cn.srs"))
		if statErr == nil && statErr2 == nil {
			writeJSON(w, 400, map[string]any{"ok": false,
				"error": "规则文件更新失败, 还在用旧的, 请检查网络再试"})
		} else {
			writeJSON(w, 400, map[string]any{"ok": false,
				"error": "规则文件下载失败, 请检查网络再试"})
		}
		return
	}
	writeJSON(w, 200, map[string]any{"ok": true, "message": "规则文件已更新到最新"})
}

// applyNewNodes 换上新节点并生成配置, 失败时恢复旧节点。
// subURL 为空表示粘贴内容导入, 不动原来保存的订阅链接。
func (a *App) applyNewNodes(nodes []map[string]any, subURL string) error {
	a.mu.Lock()
	defer a.mu.Unlock()
	oldNodes := a.nodes
	oldPin := a.settings.PinnedNode
	a.nodes = nodes
	// 固定节点不在新订阅里就取消固定, 别让状态区挂着一个不存在的节点。
	if a.settings.PinnedNode != "" {
		found := false
		for _, n := range nodes {
			if tag, _ := n["tag"].(string); tag == a.settings.PinnedNode {
				found = true
				break
			}
		}
		if !found {
			a.logf("固定节点 %s 不在新订阅里, 已取消固定", a.settings.PinnedNode)
			a.settings.PinnedNode = ""
			a.notice = ""
			a.lastPinDown = ""
		}
	}
	if err := a.applyConfig(); err != nil {
		a.nodes = oldNodes
		a.settings.PinnedNode = oldPin
		return err
	}
	if subURL != "" {
		a.settings.SubscriptionURL = subURL
	}
	a.settings.NodeCount = len(nodes)
	a.settings.UpdatedAt = time.Now().Format("2006-01-02 15:04")
	a.saveNodes()
	a.saveSettings()
	return nil
}

// handleSubscriptionContent 粘贴订阅内容导入, 两种情况:
// 1. 粘的是单行订阅链接: 前端粘贴时已自动在前面加上加速地址,
// 这里先把已知的加速前缀去掉 (免得拉取链里再拼一次), 再走正常的
// 订阅拉取链去拉, 保存的订阅链接记原链接 (不带加速前缀)。
// 2. 粘的是多行内容或不是链接: 不联网, 直接按内容解析 (老行为)。
func (a *App) handleSubscriptionContent(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Content string `json:"content"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil ||
		strings.TrimSpace(req.Content) == "" {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "请先粘贴订阅内容"})
		return
	}
	content := strings.TrimSpace(req.Content)
	if !strings.Contains(content, "\n") &&
		(strings.HasPrefix(content, "http://") || strings.HasPrefix(content, "https://")) {
		orig := content
		a.mu.Lock()
		eff := a.effectiveAcceleratorLocked()
		a.mu.Unlock()
		if eff != "" {
			if p := strings.TrimRight(eff, "/") + "/"; strings.HasPrefix(content, p) {
				orig = content[len(p):]
			}
		}
		body, err := a.fetchSubscription(orig)
		if err != nil {
			writeJSON(w, 400, map[string]any{"ok": false, "error": humanSubError(err)})
			return
		}
		nodes, err := parseSubscription(body)
		if err != nil {
			writeJSON(w, 400, map[string]any{"ok": false, "error": humanSubError(err)})
			return
		}
		if err := a.applyNewNodes(nodes, orig); err != nil {
			writeJSON(w, 400, map[string]any{"ok": false, "error": err.Error()})
			return
		}
		writeJSON(w, 200, map[string]any{"ok": true, "count": len(nodes),
			"message": fmt.Sprintf("订阅更新好了, 找到 %d 个节点", len(nodes))})
		return
	}
	nodes, err := parseSubscription([]byte(content))
	if err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": humanSubError(err)})
		return
	}
	if err := a.applyNewNodes(nodes, ""); err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": err.Error()})
		return
	}
	writeJSON(w, 200, map[string]any{"ok": true, "count": len(nodes),
		"message": fmt.Sprintf("订阅内容导入好了, 找到 %d 个节点", len(nodes))})
}

func (a *App) handleToggle(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Enabled bool `json:"enabled"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "请求不对, 请重试"})
		return
	}
	a.mu.Lock()
	defer a.mu.Unlock()
	a.settings.Enabled = req.Enabled
	// 关开关时把旧的不通提示清掉, 别留在状态区; 再打开后巡检会重新探,
	// 还不通会给一句新的。
	if !req.Enabled {
		a.notice = ""
		a.lastPinDown = ""
	}
	a.saveSettings()
	if req.Enabled {
		if err := a.applyConfig(); err != nil {
			writeJSON(w, 400, map[string]any{"ok": false, "error": err.Error()})
			return
		}
	} else {
		a.stopCore()
	}
	writeJSON(w, 200, map[string]any{"ok": true, "enabled": req.Enabled})
}

func (a *App) handleMode(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Mode string `json:"mode"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "请求不对, 请重试"})
		return
	}
	if req.Mode != "auto" && req.Mode != "direct-first" && req.Mode != "proxy" {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "这个模式不存在"})
		return
	}
	a.mu.Lock()
	defer a.mu.Unlock()
	a.settings.Mode = req.Mode
	a.saveSettings()
	if err := a.applyConfig(); err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": err.Error()})
		return
	}
	writeJSON(w, 200, map[string]any{"ok": true, "mode": req.Mode, "mode_label": modeLabel(req.Mode)})
}

func (a *App) handleSpeedtest(w http.ResponseWriter, r *http.Request) {
	a.mu.Lock()
	running := a.coreRunning()
	nodes := append([]map[string]any{}, a.nodes...)
	a.mu.Unlock()
	if !running {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "核心还没起来, 请先打开开关"})
		return
	}
	if len(nodes) == 0 {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "还没有节点, 请先贴订阅链接"})
		return
	}
	var names []string
	for _, n := range nodes {
		if tag, _ := n["tag"].(string); tag != "" {
			names = append(names, tag)
		}
	}
	if len(names) > 30 {
		names = names[:30]
	}
	type res struct {
		name  string
		delay int
	}
	jobs := make(chan string)
	results := make(chan res, len(names))
	var wg sync.WaitGroup
	for i := 0; i < 6; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for name := range jobs {
				results <- res{name, a.probeDelay(name)}
			}
		}()
	}
	for _, n := range names {
		jobs <- n
	}
	close(jobs)
	wg.Wait()
	close(results)
	var list []testResult
	best := ""
	bestDelay := 0
	for r := range results {
		if r.delay <= 0 {
			continue
		}
		list = append(list, testResult{r.name, r.delay})
		if bestDelay == 0 || r.delay < bestDelay {
			best, bestDelay = r.name, r.delay
		}
	}
	if best == "" {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "测速没成功, 节点可能都连不上, 请稍后再试"})
		return
	}
	sort.Slice(list, func(i, j int) bool { return list[i].Delay < list[j].Delay })
	a.mu.Lock()
	if a.lastDelays == nil {
		a.lastDelays = map[string]int{}
	}
	for _, r := range list {
		a.lastDelays[r.Name] = r.Delay
	}
	a.lastResults = list
	// 固定了节点时只测速、不换节点 (防跳地区): 测速按钮不动固定。
	// 固定节点的延迟照常记下来, 状态区显示它。
	if pinned := a.settings.PinnedNode; pinned != "" {
		if d, ok := a.lastDelays[pinned]; ok {
			a.settings.LastDelay = d
		}
		a.saveSettings()
		a.mu.Unlock()
		writeJSON(w, 200, map[string]any{"ok": true, "best": best, "delay": bestDelay,
			"results": list, "pinned": pinned,
			"message": fmt.Sprintf("最快的是「%s」(%dms), 你固定了「%s」, 没动它", best, bestDelay, pinned)})
		return
	}
	// 手动选的组切到最快节点; 自动模式下最快组本来就会自己选最快的
	_ = a.clashPut("/proxies/proxy-manual", map[string]any{"name": best})
	a.settings.LastNode = best
	a.settings.LastDelay = bestDelay
	a.saveSettings()
	a.mu.Unlock()
	writeJSON(w, 200, map[string]any{"ok": true, "best": best, "delay": bestDelay,
		"results": list, "message": fmt.Sprintf("最快的是「%s」(%dms), 已帮你切过去", best, bestDelay)})
}

// watchPinnedNode 后台巡检: 每分钟测一次固定节点, 挂了就转移。
// 先找同地区能用的 (延迟最低), 没有同地区才跨地区; 都没有就留着
// 原节点等下次, 并在状态区留一句人话。没固定、没开开关、核心没在
// 跑时什么都不做。
func (a *App) watchPinnedNode() {
	const interval = 60 * time.Second
	for {
		time.Sleep(interval)
		a.mu.Lock()
		pinned := a.settings.PinnedNode
		enabled := a.settings.Enabled
		running := a.coreRunning()
		a.mu.Unlock()
		if pinned == "" || !enabled || !running {
			continue
		}
		if d := a.probeDelay(pinned); d > 0 {
			a.mu.Lock()
			if a.settings.PinnedNode == pinned {
				if a.lastDelays == nil {
					a.lastDelays = map[string]int{}
				}
				a.lastDelays[pinned] = d
				a.settings.LastDelay = d
				// 之前报过“暂时没有能用的节点”, 现在通了, 那句提示作废。
				if a.lastPinDown == pinned {
					a.lastPinDown = ""
					a.notice = ""
				}
			}
			a.mu.Unlock()
			continue
		}
		// 固定节点不通了: 测其他节点找替补。
		a.mu.Lock()
		var names []string
		for _, n := range a.nodes {
			if tag, _ := n["tag"].(string); tag != "" && tag != pinned {
				names = append(names, tag)
			}
		}
		a.mu.Unlock()
		if len(names) == 0 {
			continue
		}
		type res struct {
			name  string
			delay int
		}
		jobs := make(chan string)
		results := make(chan res, len(names))
		var wg sync.WaitGroup
		for i := 0; i < 6; i++ {
			wg.Add(1)
			go func() {
				defer wg.Done()
				for name := range jobs {
					results <- res{name, a.probeDelay(name)}
				}
			}()
		}
		for _, n := range names {
			jobs <- n
		}
		close(jobs)
		wg.Wait()
		close(results)
		region := nodeRegion(pinned)
		bestSame, bestAny := "", ""
		var sameDelay, anyDelay int
		for r := range results {
			if r.delay <= 0 {
				continue
			}
			if nodeRegion(r.name) == region && (sameDelay == 0 || r.delay < sameDelay) {
				bestSame, sameDelay = r.name, r.delay
			}
			if anyDelay == 0 || r.delay < anyDelay {
				bestAny, anyDelay = r.name, r.delay
			}
		}
		replacement := bestSame
		if replacement == "" {
			replacement = bestAny
		}
		// 注意: 这里不能用 defer 解锁, 也不能 return——这个函数是死循环,
		// defer 到函数返回才执行 (等于永远不上锁), return 会直接杀掉巡检。
		a.mu.Lock()
		// 测替补期间用户可能已手动换了固定, 以用户为准, 不再动。
		if a.settings.PinnedNode != pinned || !a.coreRunning() {
			a.mu.Unlock()
			continue
		}
		if replacement == "" {
			if a.lastPinDown != pinned {
				a.lastPinDown = pinned
				a.notice = fmt.Sprintf("「%s」不通, 暂时没有能用的节点, 先留着它", pinned)
				a.logf("固定节点 %s 不通, 没有能用的替补, 先留着", pinned)
			}
			a.mu.Unlock()
			continue
		}
		a.settings.PinnedNode = replacement
		a.settings.LastNode = replacement
		if replacement == bestSame {
			a.settings.LastDelay = sameDelay
		} else {
			a.settings.LastDelay = anyDelay
		}
		a.notice = pinNotice(pinned, replacement)
		a.lastPinDown = ""
		a.logf("固定节点转移: %s -> %s (%s)", pinned, replacement, a.notice)
		a.saveSettings()
		err := a.applyConfig()
		a.mu.Unlock()
		if err != nil {
			a.logf("固定节点转移后生成配置失败: %v", err)
		}
	}
}

func (a *App) handleSettings(w http.ResponseWriter, r *http.Request) {
	if r.Method == http.MethodGet {
		a.mu.Lock()
		defer a.mu.Unlock()
		writeJSON(w, 200, map[string]any{"ok": true, "settings": a.settings})
		return
	}
	var req map[string]any
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		writeJSON(w, 400, map[string]any{"ok": false, "error": "请求不对, 请重试"})
		return
	}
	a.mu.Lock()
	defer a.mu.Unlock()
	changed := false
	if v, ok := req["whole"].(bool); ok && v != a.settings.TUN {
		a.settings.TUN = v
		changed = true
	}
	if v, ok := req["theme"].(string); ok && (v == "lake" || v == "dark") {
		a.settings.Theme = v
	}
	if v, ok := req["mode"].(string); ok && (v == "auto" || v == "direct-first" || v == "proxy") && v != a.settings.Mode {
		a.settings.Mode = v
		changed = true
	}
	// 订阅加速开关: 只存设置, 不改核心配置, 不触发 applyConfig。
	if v, ok := req["sub_accel"].(bool); ok {
		a.settings.SubAccel = &v
	}
	// 注意: settings 里的 accelerator 旧值不再读, 这里也不再接受新值。
	a.saveSettings()
	if changed {
		if err := a.applyConfig(); err != nil {
			writeJSON(w, 400, map[string]any{"ok": false, "error": err.Error()})
			return
		}
	}
	writeJSON(w, 200, map[string]any{"ok": true, "settings": a.settings})
}

func main() {
	dataDir := os.Getenv("DJSINGBOX_DATA")
	if dataDir == "" {
		dataDir = "data"
	}
	bin := os.Getenv("DJSINGBOX_BIN")
	if bin == "" {
		exe, _ := os.Executable()
		bin = filepath.Join(filepath.Dir(exe), "sing-box")
	}
	port := os.Getenv("DJSINGBOX_PORT")
	if port == "" {
		port = "19091"
	}
	if err := os.MkdirAll(dataDir, 0755); err != nil {
		log.Fatalf("建数据目录失败: %v", err)
	}
	app := &App{dataDir: dataDir, singboxBin: bin, port: port}
	app.loadSettings()
	app.loadNodes()
	// 启动时: 没有配置就生成一份 (applyConfig 里会探活 DNS);
	// 已开启就先探活一次, 主备变了重新生成配置再拉核心, 没变直接起。
	if _, err := os.Stat(app.configPath()); os.IsNotExist(err) {
		if err := app.applyConfig(); err != nil {
			log.Printf("生成初始配置失败: %v", err)
		}
	} else if app.settings.Enabled {
		oldCN, oldGlobal := readDNSChoiceFromConfig(app.configPath())
		app.selectDNS()
		if oldCN != "" && oldGlobal != "" &&
			(app.dnsChoice.cnTag != oldCN || app.dnsChoice.globalTag != oldGlobal) {
			log.Printf("启动时 DNS 主备变了 (%s->%s, %s->%s), 重新生成配置",
				oldCN, app.dnsChoice.cnTag, oldGlobal, app.dnsChoice.globalTag)
			if err := app.applyConfig(); err != nil {
				log.Printf("启动时重新生成配置失败: %v", err)
			}
		}
		if err := app.startCore(); err != nil {
			log.Printf("启动核心失败: %v", err)
		}
	}
	app.coreVersion, _ = binaryVersion(app.singboxBin)

	mux := http.NewServeMux()
	go app.watchPinnedNode()

	mux.HandleFunc("/api/status", app.handleStatus)
	mux.HandleFunc("/api/nodes", app.handleNodes)
	mux.HandleFunc("/api/pin", app.handlePin)
	mux.HandleFunc("/api/subscription", app.handleSubscription)
	mux.HandleFunc("/api/subscription-content", app.handleSubscriptionContent)
	mux.HandleFunc("/api/update-rulesets", app.handleUpdateRulesets)
	mux.HandleFunc("/api/toggle", app.handleToggle)
	mux.HandleFunc("/api/update-core", app.handleCoreUpdate)
	mux.HandleFunc("/api/mode", app.handleMode)
	mux.HandleFunc("/api/speedtest", app.handleSpeedtest)
	mux.HandleFunc("/api/settings", app.handleSettings)
	sub, _ := fs.Sub(uiFS, "ui")
	mux.Handle("/", http.FileServer(http.FS(sub)))

	// 收到停止信号时先停核心再退出
	sigCh := make(chan os.Signal, 1)
	signal.Notify(sigCh, syscall.SIGTERM, syscall.SIGINT)
	go func() {
		<-sigCh
		app.mu.Lock()
		app.stopCore()
		app.mu.Unlock()
		os.Exit(0)
	}()

	log.Printf("DjSingBox 控制台启动: http://127.0.0.1:%s 数据目录 %s", port, dataDir)
	if err := http.ListenAndServe("0.0.0.0:"+port, mux); err != nil {
		log.Fatalf("控制台启动失败: %v", err)
	}
}
