package main

// 内核更新: 高级里显示当前版本 + “更新内核”按钮。
// 流程: 查 GitHub 最新版 (直连不行走内置 5 个加速轮换) → 有新版就
// 下载对应架构的包 (同样直连 → 内置加速) → 解压到临时目录跑一下
// sing-box version 能出版本号才算好 → 旧核心备份成 sing-box.bak →
// 替换、重启核心 → 新核心起不来自动恢复 sing-box.bak 并用人话报错。
// 更新在后台跑, 高级里的结果行随 /api/status 刷新; 更新中按钮变灰。
// 测试用环境变量 DJSINGBOX_GITHUB_API 可覆盖最新版接口 (仅本地测试用)。

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strconv"
	"strings"
	"time"
)

const (
	coreUpdateMaxBytes = 200 << 20 // 下载的包超过 200MB 直接拒掉
	githubLatestAPI    = "https://api.github.com/repos/SagerNet/sing-box/releases/latest"
)

func githubAPIURL() string {
	if v := strings.TrimSpace(os.Getenv("DJSINGBOX_GITHUB_API")); v != "" {
		return v
	}
	return githubLatestAPI
}

// binaryVersion 跑一下 <bin> version, 取里面的 x.y.z。
func binaryVersion(bin string) (string, error) {
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, bin, "version")
	out, err := cmd.CombinedOutput()
	if err != nil {
		return "", fmt.Errorf("跑 sing-box version 失败: %v", err)
	}
	m := regexp.MustCompile(`sing-box version (\d+\.\d+\.\d+)`).FindSubmatch(out)
	if m == nil {
		return "", fmt.Errorf("看不懂版本号: %s", strings.TrimSpace(string(out)))
	}
	return string(m[1]), nil
}

func parseSemver(s string) []int {
	s = strings.TrimPrefix(strings.TrimSpace(s), "v")
	if i := strings.IndexAny(s, "-+"); i >= 0 {
		s = s[:i]
	}
	parts := strings.Split(s, ".")
	out := make([]int, 0, len(parts))
	for _, p := range parts {
		n, _ := strconv.Atoi(p)
		out = append(out, n)
	}
	return out
}

// compareSemver a 比 b 新返回 1, 一样返回 0, 旧返回 -1。
func compareSemver(a, b string) int {
	pa, pb := parseSemver(a), parseSemver(b)
	for i := 0; i < len(pa) || i < len(pb); i++ {
		var x, y int
		if i < len(pa) {
			x = pa[i]
		}
		if i < len(pb) {
			y = pb[i]
		}
		if x != y {
			if x > y {
				return 1
			}
			return -1
		}
	}
	return 0
}

// fetchURLTimeout 拉一个 URL, 非 200 也算失败 (subs.go 里的 fetchURL
// 是订阅专用的多路 transport 版, 这里另起一个)。
func fetchURLTimeout(url string, timeout time.Duration) ([]byte, error) {
	client := &http.Client{Timeout: timeout}
	resp, err := client.Get(url)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("HTTP %d", resp.StatusCode)
	}
	return io.ReadAll(io.LimitReader(resp.Body, coreUpdateMaxBytes+1))
}

// fetchViaAccelerators 直连 → 内置 5 个加速轮换着拉, 每步记一行日志。
// 只走这两层 (不走 DjMihomo / 自己核心, 内核更新不依赖代理)。
func (a *App) fetchViaAccelerators(url string, timeout time.Duration) ([]byte, error) {
	if body, err := fetchURLTimeout(url, timeout); err == nil {
		a.logf("拉取成功: 直连 %s", shortURL(url))
		return body, nil
	} else {
		a.logf("拉取失败: 直连 %s (%v)", shortURL(url), err)
	}
	list := builtinAcceleratorList()
	for _, i := range a.accelTryOrder() {
		prefixed := list[i] + url
		body, err := fetchURLTimeout(prefixed, timeout)
		a.accelMarkUsed(i)
		if err == nil {
			a.logf("拉取成功: 经内置加速 %d %s", i+1, shortURL(url))
			return body, nil
		}
		a.logf("拉取失败: 经内置加速 %d %s (%v)", i+1, shortURL(url), err)
	}
	return nil, fmt.Errorf("直连和内置加速都拉不到")
}

func shortURL(url string) string {
	if len(url) > 80 {
		return url[:80] + "…"
	}
	return url
}

type githubRelease struct {
	TagName string `json:"tag_name"`
	Assets  []struct {
		Name               string `json:"name"`
		BrowserDownloadURL string `json:"browser_download_url"`
	} `json:"assets"`
}

// extractAndVerifySingBox 从 tar.gz 里取出 sing-box 二进制, 跑一下 version
// 能出版本号才算好。只解出那一个文件, 不按包里路径建目录。
func extractAndVerifySingBox(data []byte) (string, string, error) {
	if len(data) == 0 || len(data) > coreUpdateMaxBytes {
		return "", "", fmt.Errorf("包不对 (大小 %d)", len(data))
	}
	dir, err := os.MkdirTemp("", "djsb-core-*")
	if err != nil {
		return "", "", err
	}
	gz, err := gzip.NewReader(bytes.NewReader(data))
	if err != nil {
		os.RemoveAll(dir)
		return "", "", fmt.Errorf("包解不开, 不是有效的压缩包")
	}
	defer gz.Close()
	tr := tar.NewReader(gz)
	var binPath string
	for {
		hdr, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			os.RemoveAll(dir)
			return "", "", fmt.Errorf("包解不开: %v", err)
		}
		if hdr.Typeflag != tar.TypeReg || filepath.Base(hdr.Name) != "sing-box" {
			continue
		}
		if hdr.Size > coreUpdateMaxBytes {
			os.RemoveAll(dir)
			return "", "", fmt.Errorf("包里的内核文件太大")
		}
		binPath = filepath.Join(dir, "sing-box")
		f, err := os.OpenFile(binPath, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0755)
		if err != nil {
			os.RemoveAll(dir)
			return "", "", err
		}
		if _, err := io.Copy(f, io.LimitReader(tr, coreUpdateMaxBytes+1)); err != nil {
			f.Close()
			os.RemoveAll(dir)
			return "", "", fmt.Errorf("包解不开: %v", err)
		}
		f.Close()
		break
	}
	if binPath == "" {
		os.RemoveAll(dir)
		return "", "", fmt.Errorf("包里没有 sing-box")
	}
	ver, err := binaryVersion(binPath)
	if err != nil {
		os.RemoveAll(dir)
		return "", "", fmt.Errorf("新内核跑不起来 (%v), 已放弃更新", err)
	}
	return binPath, ver, nil
}

func copyFile(src, dst string) error {
	in, err := os.Open(src)
	if err != nil {
		return err
	}
	defer in.Close()
	out, err := os.OpenFile(dst, os.O_CREATE|os.O_WRONLY|os.O_TRUNC, 0755)
	if err != nil {
		return err
	}
	defer out.Close()
	if _, err := io.Copy(out, in); err != nil {
		return err
	}
	return out.Close()
}

func (a *App) setUpdateState(running bool, msg string) {
	a.mu.Lock()
	defer a.mu.Unlock()
	a.updateRunning = running
	a.updateMsg = msg
}

// setUpdateStateLocked 调用方已持 a.mu 锁的版本 (a.mu 不可重入)。
func (a *App) setUpdateStateLocked(running bool, msg string) {
	a.updateRunning = running
	a.updateMsg = msg
}

// startCoreChecked 起核心并确认它真的活着: startCore 内部 1.2 秒的检查
// 在持 a.mu 锁时可能看不到看门狗写的 coreExited (看门狗要拿同一把锁),
// 所以起完先放开锁, 再等一等确认进程还活着才算成功。
func (a *App) startCoreChecked() error {
	a.mu.Lock()
	err := a.startCore()
	a.mu.Unlock()
	if err != nil {
		return err
	}
	return a.waitCoreAlive(3 * time.Second)
}

// waitCoreAlive 等核心稳定活着: 3 秒内退了就报错。
func (a *App) waitCoreAlive(timeout time.Duration) error {
	deadline := time.Now().Add(timeout)
	for {
		a.mu.Lock()
		alive := a.coreRunning()
		a.mu.Unlock()
		if !alive {
			return fmt.Errorf("核心启动后马上退出了, 请看 singbox.log")
		}
		if time.Now().After(deadline) {
			return nil
		}
		time.Sleep(200 * time.Millisecond)
	}
}

// restartOldCoreBestEffort 替换失败后尽量把旧核心拉起来, 返回它是否活着。
func (a *App) restartOldCoreBestEffort() bool {
	if !a.settings.Enabled {
		return true
	}
	return a.startCoreChecked() == nil
}

// handleCoreUpdate POST /api/update-core: 后台开始更新, 立刻返回,
// 进度与结果走 /api/status 里的 core_update。
func (a *App) handleCoreUpdate(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		writeJSON(w, 405, map[string]any{"ok": false, "error": "只支持 POST"})
		return
	}
	a.mu.Lock()
	if a.updateRunning {
		a.mu.Unlock()
		writeJSON(w, 200, map[string]any{"ok": false, "error": "正在更新内核, 请稍等"})
		return
	}
	a.updateRunning = true
	a.updateMsg = "正在检查新版…"
	a.mu.Unlock()
	go a.runCoreUpdate()
	writeJSON(w, 200, map[string]any{"ok": true, "message": "正在检查新版…"})
}

func (a *App) runCoreUpdate() {
	fail := func(msg string) {
		a.logf("内核更新失败: %s", msg)
		a.setUpdateState(false, msg)
	}
	cur, err := binaryVersion(a.singboxBin)
	if err != nil {
		fail("取不到当前内核版本, 请稍后再试")
		return
	}
	body, err := a.fetchViaAccelerators(githubAPIURL(), 15*time.Second)
	if err != nil {
		fail("查不到新版, 请检查网络再试")
		return
	}
	var rel githubRelease
	if err := json.Unmarshal(body, &rel); err != nil {
		fail("查到的新版信息看不懂, 请稍后再试")
		return
	}
	latest := strings.TrimPrefix(strings.TrimSpace(rel.TagName), "v")
	if latest == "" || compareSemver(latest, cur) <= 0 {
		a.logf("内核已是最新版 (%s)", cur)
		a.setUpdateState(false, fmt.Sprintf("已经是最新版了 (%s)", cur))
		return
	}
	assetName := fmt.Sprintf("sing-box-%s-linux-%s.tar.gz", latest, runtime.GOARCH)
	var dlURL string
	for _, as := range rel.Assets {
		if as.Name == assetName {
			dlURL = as.BrowserDownloadURL
			break
		}
	}
	if dlURL == "" {
		fail(fmt.Sprintf("新版 %s 里没有这个架构 (%s) 的包", latest, runtime.GOARCH))
		return
	}
	a.logf("发现新内核 %s (当前 %s), 开始下载 %s", latest, cur, assetName)
	a.setUpdateState(true, fmt.Sprintf("正在下载新内核 %s…", latest))
	data, err := a.fetchViaAccelerators(dlURL, 180*time.Second)
	if err != nil {
		fail("新内核下载失败, 请检查网络再试")
		return
	}
	a.setUpdateState(true, "正在校验新内核…")
	newBin, newVer, err := extractAndVerifySingBox(data)
	if err != nil {
		fail(fmt.Sprintf("%v, 旧内核没动", err))
		return
	}
	a.logf("新内核校验通过: %s", newVer)
	tmpDir := filepath.Dir(newBin)
	defer os.RemoveAll(tmpDir)

	// 替换: 先停核心 → 备份旧的 → 原子替换 → 起新核心并验活。
	// 文件操作持 a.mu 锁 (和核心看门狗串行), 起核心放开锁验活
	// (看门狗要拿同一把锁写 coreExited, 持锁验活看不到秒退)。
	a.mu.Lock()
	wasRunning := a.coreRunning()
	if wasRunning {
		a.stopCore()
	}
	a.failCount = 0
	bakPath := a.singboxBin + ".bak"
	newPath := a.singboxBin + ".new"
	// 替换前三步失败: 旧文件没动过, 尽量把旧核心拉起来再报。
	failBeforeSwap := func(msg string) {
		a.mu.Unlock()
		alive := true
		if wasRunning {
			alive = a.restartOldCoreBestEffort()
		}
		if alive {
			fail(msg + ", 旧内核没动")
		} else {
			fail(msg + ", 旧内核没动, 但旧核心也没起来, 请手动检查")
		}
	}
	if err := copyFile(a.singboxBin, bakPath); err != nil {
		a.logf("备份旧内核失败: %v", err)
		failBeforeSwap("备份旧内核失败, 没敢动它")
		return
	}
	if err := copyFile(newBin, newPath); err != nil {
		a.logf("写新内核失败: %v", err)
		failBeforeSwap("写新内核失败")
		return
	}
	if err := os.Rename(newPath, a.singboxBin); err != nil {
		os.Remove(newPath)
		a.logf("替换内核失败: %v", err)
		failBeforeSwap("替换内核失败")
		return
	}
	a.mu.Unlock()
	var startErr error
	if a.settings.Enabled {
		startErr = a.startCoreChecked()
	} else {
		// 开关关着: 不启动, 只确认换上去的文件能出版本号。
		_, startErr = binaryVersion(a.singboxBin)
	}
	if startErr == nil {
		v, _ := binaryVersion(a.singboxBin)
		a.mu.Lock()
		a.coreVersion = v
		a.setUpdateStateLocked(false, fmt.Sprintf("内核已更新到 %s", v))
		a.mu.Unlock()
		a.logf("内核已更新: %s -> %s", cur, v)
		return
	}
	// 新核心起不来: 从备份恢复, 再起旧核心。
	a.logf("新内核起不来 (%v), 恢复旧内核", startErr)
	a.mu.Lock()
	restored := false
	if err := copyFile(bakPath, newPath); err == nil {
		if err := os.Rename(newPath, a.singboxBin); err == nil {
			restored = true
		}
	}
	a.mu.Unlock()
	if !restored {
		fail("新内核起不来, 恢复旧内核也失败了, 请手动检查")
		return
	}
	var rerr error
	if a.settings.Enabled {
		rerr = a.startCoreChecked()
	}
	if rerr != nil {
		fail("新内核起不来, 恢复旧内核后也起不来, 请手动检查")
		return
	}
	a.mu.Lock()
	a.coreVersion, _ = binaryVersion(a.singboxBin)
	a.setUpdateStateLocked(false, fmt.Sprintf("新内核起不来, 已恢复旧内核 (%s)", cur))
	a.mu.Unlock()
}
