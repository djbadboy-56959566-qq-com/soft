package main

// DNS 主备: sing-box 1.14.6 实测不支持一条规则挂两个上游
// (server 只能是单个字符串, 也没有 fallback 字段), 所以主备切换由
// 控制台自己探活: 启动和每次生成配置时测一下两个上游, 哪个通就把
// 规则指到哪个, 两个都通就用主的, 两个都不通用主的并在状态区提示。
// 四个地址写死在代码里, 不用用户填, 也不存 settings.json。
// 测试用环境变量可覆盖 (仅本地测试用):
// DJSINGBOX_DNS_CN_PRIMARY / DJSINGBOX_DNS_CN_BACKUP /
// DJSINGBOX_DNS_GLOBAL_PRIMARY / DJSINGBOX_DNS_GLOBAL_BACKUP,
// 格式 IP 或 IP:端口。

import (
	"crypto/tls"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"os"
	"strings"
	"time"
)

const (
	dnsCNPrimaryDefault      = "223.5.5.5"
	dnsCNBackupDefault       = "119.29.29.29"
	dnsGlobalPrimaryDefault  = "1.1.1.1"
	dnsGlobalBackupDefault   = "8.8.8.8"
	dnsProbeDomain           = "example.com"
	dnsProbeTimeoutDirect    = 2 * time.Second
	dnsProbeTimeoutForeign   = 5 * time.Second
	mixedInboundAddr         = "127.0.0.1:17890"
)

// dnsChoice 本轮探活后选中的 DNS 上游 (规则就指到这两个 tag)。
type dnsChoice struct {
	cnTag, cnAddr         string
	globalTag, globalAddr string
}

func dnsUpstream(envKey, def string) string {
	if v := strings.TrimSpace(os.Getenv(envKey)); v != "" {
		return v
	}
	return def
}

func dnsCNPrimary() string   { return dnsUpstream("DJSINGBOX_DNS_CN_PRIMARY", dnsCNPrimaryDefault) }
func dnsCNBackup() string    { return dnsUpstream("DJSINGBOX_DNS_CN_BACKUP", dnsCNBackupDefault) }
func dnsGlobalPrimary() string {
	return dnsUpstream("DJSINGBOX_DNS_GLOBAL_PRIMARY", dnsGlobalPrimaryDefault)
}
func dnsGlobalBackup() string {
	return dnsUpstream("DJSINGBOX_DNS_GLOBAL_BACKUP", dnsGlobalBackupDefault)
}

// splitHostPort 把 IP 或 IP:端口拆开, 没写端口就用默认端口。
func splitHostPort(addr string, defPort int) (string, int) {
	if h, p, err := net.SplitHostPort(addr); err == nil {
		var port int
		if _, err := fmt.Sscanf(p, "%d", &port); err == nil && port > 0 {
			return h, port
		}
		return h, defPort
	}
	return addr, defPort
}

// buildDNSQuery 一条最小的 A 记录查询 (example.com)。
func buildDNSQuery(id uint16, domain string) []byte {
	buf := []byte{byte(id >> 8), byte(id), 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00}
	for _, part := range strings.Split(domain, ".") {
		buf = append(buf, byte(len(part)))
		buf = append(buf, part...)
	}
	buf = append(buf, 0x00, 0x00, 0x01, 0x00, 0x01)
	return buf
}

// validDNSResponse 对方回的包是不是一条能用的 DNS 应答 (ID 对得上, QR 位, 无错误)。
func validDNSResponse(b []byte, id uint16) bool {
	if len(b) < 12 {
		return false
	}
	if binary.BigEndian.Uint16(b[0:2]) != id {
		return false
	}
	flags := binary.BigEndian.Uint16(b[2:4])
	if flags&0x8000 == 0 { // QR
		return false
	}
	if flags&0x000f != 0 { // RCODE
		return false
	}
	return true
}

// dnsExchangeTCP 经一条已建立的 TCP 连接做一次 DNS 问答 (2 字节长度前缀)。
func dnsExchangeTCP(conn net.Conn, id uint16) bool {
	query := buildDNSQuery(id, dnsProbeDomain)
	msg := make([]byte, 2+len(query))
	binary.BigEndian.PutUint16(msg, uint16(len(query)))
	copy(msg[2:], query)
	if _, err := conn.Write(msg); err != nil {
		return false
	}
	head := make([]byte, 2)
	if _, err := io.ReadFull(conn, head); err != nil {
		return false
	}
	n := int(binary.BigEndian.Uint16(head))
	if n <= 0 || n > 4096 {
		return false
	}
	resp := make([]byte, n)
	if _, err := io.ReadFull(conn, resp); err != nil {
		return false
	}
	return validDNSResponse(resp, id)
}

// probeDNSTCP 直连测一个 TCP DNS 上游 (国内 223.5.5.5 / 119.29.29.29 那路)。
func probeDNSTCP(addr string) bool {
	host, port := splitHostPort(addr, 53)
	conn, err := net.DialTimeout("tcp", fmt.Sprintf("%s:%d", host, port), dnsProbeTimeoutDirect)
	if err != nil {
		return false
	}
	defer conn.Close()
	conn.SetDeadline(time.Now().Add(dnsProbeTimeoutDirect))
	return dnsExchangeTCP(conn, 0x1234)
}

// socks5Dial 经 SOCKS5 代理 (核心的混合入站) 连到目标 IP:端口。
// 只用标准库手写: 没引入 x/net, 离线也能编。
func socks5Dial(proxyAddr, targetHost string, targetPort int, timeout time.Duration) (net.Conn, error) {
	conn, err := net.DialTimeout("tcp", proxyAddr, timeout)
	if err != nil {
		return nil, err
	}
	conn.SetDeadline(time.Now().Add(timeout))
	// 问候: 只支持无认证。
	if _, err := conn.Write([]byte{0x05, 0x01, 0x00}); err != nil {
		conn.Close()
		return nil, err
	}
	rep := make([]byte, 2)
	if _, err := io.ReadFull(conn, rep); err != nil {
		conn.Close()
		return nil, err
	}
	if rep[0] != 0x05 || rep[1] != 0x00 {
		conn.Close()
		return nil, fmt.Errorf("SOCKS5 代理不接受无认证")
	}
	ip := net.ParseIP(targetHost).To4()
	if ip == nil {
		conn.Close()
		return nil, fmt.Errorf("目标不是 IP: %s", targetHost)
	}
	req := []byte{0x05, 0x01, 0x00, 0x01, ip[0], ip[1], ip[2], ip[3], byte(targetPort >> 8), byte(targetPort)}
	if _, err := conn.Write(req); err != nil {
		conn.Close()
		return nil, err
	}
	head := make([]byte, 4)
	if _, err := io.ReadFull(conn, head); err != nil {
		conn.Close()
		return nil, err
	}
	if head[0] != 0x05 || head[1] != 0x00 {
		conn.Close()
		return nil, fmt.Errorf("SOCKS5 连接被拒")
	}
	// 剩余地址部分: IPv4 4 字节 + 端口 2 字节。
	rest := make([]byte, 6)
	if _, err := io.ReadFull(conn, rest); err != nil {
		conn.Close()
		return nil, err
	}
	return conn, nil
}

// probeDNSDoT 测一个 DoT 上游 (国外 1.1.1.1 / 8.8.8.8 那路)。
// 核心在跑就经混合入站走代理, 核心没跑就直连; 探活只验通不通,
// 证书不校验 (InsecureSkipVerify), 真正解析时 sing-box 自己会校验。
func (a *App) probeDNSDoT(addr string) bool {
	host, port := splitHostPort(addr, 853)
	var raw net.Conn
	var err error
	if a.coreRunning() {
		raw, err = socks5Dial(mixedInboundAddr, host, port, dnsProbeTimeoutForeign)
	} else {
		raw, err = net.DialTimeout("tcp", fmt.Sprintf("%s:%d", host, port), dnsProbeTimeoutForeign)
	}
	if err != nil {
		return false
	}
	defer raw.Close()
	raw.SetDeadline(time.Now().Add(dnsProbeTimeoutForeign))
	tlsConn := tls.Client(raw, &tls.Config{ServerName: host, InsecureSkipVerify: true})
	if err := tlsConn.Handshake(); err != nil {
		return false
	}
	defer tlsConn.Close()
	return dnsExchangeTCP(tlsConn, 0x1235)
}

// selectDNS 探活四个上游, 选出本轮要用的两个, 记到 a.dnsChoice / a.dnsNotice,
// 每步记一行 backend.log。调用方须持 a.mu 锁 (applyConfig 链路里本来就持着)。
func (a *App) selectDNS() {
	cnP, cnB := dnsCNPrimary(), dnsCNBackup()
	glP, glB := dnsGlobalPrimary(), dnsGlobalBackup()
	type res struct {
		key string
		ok  bool
	}
	ch := make(chan res, 4)
	go func() { ch <- res{"cnP", probeDNSTCP(cnP)} }()
	go func() { ch <- res{"cnB", probeDNSTCP(cnB)} }()
	go func() { ch <- res{"glP", a.probeDNSDoT(glP)} }()
	go func() { ch <- res{"glB", a.probeDNSDoT(glB)} }()
	ok := map[string]bool{}
	for i := 0; i < 4; i++ {
		r := <-ch
		ok[r.key] = r.ok
	}
	var notices []string
	choice := dnsChoice{}
	if ok["cnP"] {
		choice.cnTag, choice.cnAddr = "dns-direct", cnP
		a.logf("国内 DNS: 主 %s 通, 用主的", cnP)
	} else if ok["cnB"] {
		choice.cnTag, choice.cnAddr = "dns-direct2", cnB
		a.logf("国内 DNS: 主 %s 不通, 备 %s 通, 用备的", cnP, cnB)
	} else {
		choice.cnTag, choice.cnAddr = "dns-direct", cnP
		notices = append(notices, "国内两个解析地址都不通, 解析可能失败, 请检查网络")
		a.logf("国内 DNS: 主 %s、备 %s 都不通, 仍用主的", cnP, cnB)
	}
	if ok["glP"] {
		choice.globalTag, choice.globalAddr = "dns-proxy", glP
		a.logf("国外 DNS: 主 %s 通, 用主的", glP)
	} else if ok["glB"] {
		choice.globalTag, choice.globalAddr = "dns-proxy2", glB
		a.logf("国外 DNS: 主 %s 不通, 备 %s 通, 用备的", glP, glB)
	} else {
		choice.globalTag, choice.globalAddr = "dns-proxy", glP
		notices = append(notices, "国外两个解析地址都不通, 解析可能失败, 请检查网络")
		a.logf("国外 DNS: 主 %s、备 %s 都不通, 仍用主的", glP, glB)
	}
	a.dnsChoice = choice
	a.dnsNotice = strings.Join(notices, "；")
}

// readDNSChoiceFromConfig 从已有的 config.json 读出上次选中的两个 tag,
// 读不出来返回空字符串 (启动时用来判断要不要为 DNS 重新生成配置)。
func readDNSChoiceFromConfig(path string) (cnTag, globalTag string) {
	data, err := os.ReadFile(path)
	if err != nil {
		return "", ""
	}
	var cfg struct {
		DNS struct {
			Rules []struct {
				RuleSet string `json:"rule_set"`
				Server  string `json:"server"`
			} `json:"rules"`
		} `json:"dns"`
	}
	if err := json.Unmarshal(data, &cfg); err != nil {
		return "", ""
	}
	for _, r := range cfg.DNS.Rules {
		if r.RuleSet == "geosite-cn" {
			cnTag = r.Server
		} else if r.Server != "" && r.Server != "fakeip" {
			// 最后一条无条件的规则就是国外那条 (A/AAAA 那条是 fakeip, 跳过)。
			globalTag = r.Server
		}
	}
	return cnTag, globalTag
}
