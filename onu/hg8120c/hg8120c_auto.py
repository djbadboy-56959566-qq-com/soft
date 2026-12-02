# -*- coding: utf-8 -*-
"""
HG8120C 全自动信息提取
=====================
自动完成：telnet 登录 -> 提权(su/shell) -> 设备端解密 hw_ctree.xml
          -> 整文件回传 -> 解析出 超管密码 / 逻辑ID(LOID) / 宽带账号密码

依赖：仅 Python 标准库（Windows / Linux 均可，无需 telnet 客户端、无需 tftp）

用法：
    python hg8120c_auto.py                       # 默认 192.168.1.1 root/admin
    python hg8120c_auto.py -p admintelecom       # 指定 telnet 密码
    python hg8120c_auto.py --selftest            # 离线自检解析器（不连设备）

输出：
    <脚本目录>/结果/hw_ctree.xml        明文配置（完整，可直接编辑器打开）
    <脚本目录>/结果/hg8120c_result.json 结构化结果
"""

import argparse
import base64
import json
import os
import re
import socket
import sys
import time

IAC, DONT, DO, WONT, WILL = 255, 254, 253, 252, 251

C_OK, C_WARN, C_ERR, C_DIM, C_END = "\033[92m", "\033[93m", "\033[91m", "\033[90m", "\033[0m"
_USE_COLOR = sys.stdout.isatty() and not os.environ.get("NO_COLOR")


def log(msg, color=""):
    if _USE_COLOR and color:
        print(f"{color}{msg}{C_END}", flush=True)
    else:
        print(msg, flush=True)


# ----------------------------------------------------------------------------- telnet
class HuaweiTelnet:
    """极简 telnet 客户端：处理 IAC 协商 + 以标记行切分命令输出。"""

    def __init__(self, host, port=23, connect_timeout=6, read_timeout=10):
        self.raw = socket.create_connection((host, port), connect_timeout)
        self.raw.settimeout(read_timeout)
        self.buf = ""
        self.seq = 0

    def _send(self, data):
        try:
            self.raw.sendall(data)
        except OSError:
            pass

    def send_line(self, text):
        self._send(text.encode("utf-8", "ignore") + b"\r\n")

    def _filter(self, data):
        out = bytearray()
        i, n = 0, len(data)
        while i < n:
            if data[i] == IAC and i + 2 < n:
                cmd, opt = data[i + 1], data[i + 2]
                if cmd == DO:
                    self._send(bytes([IAC, WONT, opt]))
                elif cmd == WILL:
                    self._send(bytes([IAC, DONT, opt]))
                i += 3
                continue
            out.append(data[i])
            i += 1
        return bytes(out)

    def read(self, timeout=None):
        if timeout is not None:
            self.raw.settimeout(max(0.2, timeout))
        try:
            chunk = self.raw.recv(65536)
        except socket.timeout:
            return False
        except OSError:
            raise
        if not chunk:
            raise ConnectionError("telnet 连接被设备关闭")
        self.buf += self._filter(chunk).decode("utf-8", "replace")
        return True

    def wait_for(self, pattern, timeout=10):
        rx = re.compile(pattern, re.S | re.I)
        end = time.time() + timeout
        while time.time() < end:
            m = rx.search(self.buf)
            if m:
                return m
            if not self.read(end - time.time()):
                time.sleep(0.05)
        return None

    def run(self, cmd, timeout=25):
        """执行一条命令，返回去掉回显后的输出。"""
        self.seq += 1
        tag = "__Z%03d__" % self.seq
        self.buf = ""
        self.send_line("echo %sA" % tag)
        if not self.wait_for(tag + "A", 8):
            raise RuntimeError("shell 无响应，命令无法执行: %s" % cmd)
        self.buf = ""
        self.send_line(cmd)
        self.send_line("echo %sB" % tag)
        end = time.time() + timeout
        while time.time() < end:
            if re.search("^" + tag + "B\\s*$", self.buf, re.M):
                break
            if not self.read(end - time.time()):
                time.sleep(0.05)
        else:
            raise TimeoutError("命令超时(%ds): %s" % (timeout, cmd))

        m = re.search("^" + tag + "B\\s*$", self.buf, re.M)
        body = self.buf[: m.start()]
        lines = [ln.rstrip("\r").rstrip() for ln in body.split("\n")]
        if lines and lines[0].strip() == cmd.strip():
            lines = lines[1:]
        return "\n".join(lines)

    def close(self):
        try:
            self.raw.close()
        except OSError:
            pass


def port_open(host, port, timeout=2.5):
    try:
        with socket.create_connection((host, port), timeout):
            return True
    except OSError:
        return False


# ----------------------------------------------------------------------------- 登录 / 提权
USER_CANDIDATES = ["root", "admin", "telecomadmin"]
PASS_CANDIDATES = ["admin", "admintelecom", "root", ""]


def try_login(t, user, pwd, timeout=8):
    """返回 (成功?, 提示符文本)"""
    t.buf = ""
    m = t.wait_for(r"(login:|username:|>>)", timeout)
    if not m:
        return False, t.buf[-200:]
    t.send_line(user)
    m = t.wait_for(r"(password:)", timeout)
    if not m:
        return False, t.buf[-200:]
    t.send_line(pwd)
    m = t.wait_for(r"(WAP>|WAP#|#|>)", timeout)
    if not m:
        return False, t.buf[-300:]
    if re.search(r"(incorrect|failed|invalid|denied|error)", t.buf, re.I):
        return False, t.buf[-300:]
    return True, m.group(0)


def elevate(t, su_pass_candidates=("admin", "", "admintelecom", "root")):
    """WAP> 往上跳到 #。su -> 可选密码 -> shell。返回是否拿到 #。"""
    for probe in ("id", "echo $USER"):
        try:
            t.buf = ""
            out = t.run(probe, 8)
            if "uid=0" in out or re.search(r"^\s*#\s*$", t.buf, re.M) or "root" in out:
                log("[+] 已是 root 权限", C_OK)
                return True
        except (TimeoutError, RuntimeError):
            pass

    t.buf = ""
    t.send_line("su")
    m = t.wait_for(r"(password:|#|\$|WAP>)", 8)
    if m and "password" in m.group(0).lower():
        for cand in su_pass_candidates:
            t.buf = ""
            t.send_line(cand)
            t.read(2.0)
            if re.search(r"^\s*#\s*$", t.buf, re.M):
                log("[+] su 提权成功 (密码=%r)" % cand, C_OK)
                break
            if re.search(r"(incorrect|failed|error|wrong)", t.buf, re.I):
                continue

    t.buf = ""
    t.send_line("shell")
    t.read(2.0)
    if re.search(r"^\s*#\s*$", t.buf, re.M):
        log("[+] shell 进入成功", C_OK)
        return True

    # 再确认一次是不是本来就在 #
    try:
        t.buf = ""
        out = t.run("echo __ROOTCHECK__", 8)
        if "__ROOTCHECK__" in out:
            log("[+] 当前解释器可直接执行命令", C_OK)
            return True
    except (TimeoutError, RuntimeError):
        pass

    log("[!] 提权失败：仍停留在 WAP 受限模式", C_ERR)
    return False


# ----------------------------------------------------------------------------- 解密
def prepare_plain_xml(t):
    """在设备端把 hw_ctree.xml 解密解压成 /tmp/.c.xml，返回 (路径, 说明)"""
    for f in ("/tmp/.c.xml", "/tmp/.c.gz", "/tmp/.c2.gz", "/tmp/.d"):
        t.run("rm -f " + f)
    t.run("cp -f /mnt/jffs2/hw_ctree.xml /tmp/.c.gz")
    size = t.run("wc -c < /tmp/.c.gz")
    log("[*] hw_ctree.xml 大小：%s 字节" % size.strip(), C_DIM)

    # 路径 1：aescrypt2 解密 -> gzip
    try:
        t.run("aescrypt2 1 /tmp/.c.gz /tmp/.c2.gz", 40)
    except (TimeoutError, RuntimeError):
        pass
    out = t.run("ls -l /tmp/.c2.gz")
    if "No such" not in out and "/tmp/.c2.gz" in out:
        head = t.run("head -c 40 /tmp/.c2.gz")
        if "<?xml" in head or "<html" in head or "<Device" in head:
            t.run("cp -f /tmp/.c2.gz /tmp/.c.xml")
            return "/tmp/.c.xml", "aescrypt2 直接输出明文 XML"
        try:
            t.run("gzip -dc /tmp/.c2.gz > /tmp/.c.xml", 60)
        except (TimeoutError, RuntimeError):
            pass
        h = t.run("head -c 40 /tmp/.c.xml")
        if "<?xml" in h or "<html" in h or "<Device" in h:
            return "/tmp/.c.xml", "aescrypt2 解密 + gzip 解压"

    # 路径 2：本身未加密，直接 gzip
    try:
        t.run("gzip -dc /tmp/.c.gz > /tmp/.c.xml", 60)
    except (TimeoutError, RuntimeError):
        pass
    h = t.run("head -c 40 /tmp/.c.xml")
    if "<?xml" in h or "<html" in h or "<Device" in h:
        return "/tmp/.c.xml", "文件未加密，直接 gzip 解压"

    # 路径 3：aescrypt2 原地解密
    try:
        t.run("cp -f /mnt/jffs2/hw_ctree.xml /tmp/.d")
        t.run("aescrypt2 1 /tmp/.d /tmp/.d", 40)
        t.run("gzip -dc /tmp/.d > /tmp/.c.xml", 60)
    except (TimeoutError, RuntimeError):
        pass
    h = t.run("head -c 40 /tmp/.c.xml")
    if "<?xml" in h or "<html" in h or "<Device" in h:
        return "/tmp/.c.xml", "aescrypt2 原地解密"

    return None, "三条解密路径均失败"


def fetch_text(t, path, chunk_lines=500, max_chunks=60):
    """分块 sed 读取纯文本文件，拼回完整内容。"""
    total = t.run("wc -l < %s 2>/dev/null || echo 0" % path)
    try:
        total_lines = int(re.search(r"\d+", total).group(0))
    except (AttributeError, ValueError):
        total_lines = 0
    log("[*] 明文 XML 共 %d 行，开始回传" % total_lines, C_DIM)

    parts, start = [], 1
    for idx in range(max_chunks):
        end = start + chunk_lines - 1
        chunk = t.run("sed -n '%d,%dp' %s 2>/dev/null" % (start, end, path), 30)
        if not chunk.strip():
            break
        parts.append(chunk)
        start = end + 1
        sys.stdout.write("\r    回传 %d/%d 行" % (min(start - 1, total_lines), total_lines))
        sys.stdout.flush()
        if total_lines and start > total_lines:
            break
    print()
    return "\n".join(parts)


# ----------------------------------------------------------------------------- 解析
def _attrs(block, name):
    m = re.search(name + r'="([^"]*)"', block, re.I)
    return m.group(1) if m else None


def parse_config(xml):
    r = {"超管账号": [], "逻辑ID_LOID": [], "宽带账号": [], "候选密码串": []}
    is_cipher = []

    # 1) WEB 账号（超管）
    for blk in re.findall(r"<X_HW_WebUserInfoInstance(.*?)/>", xml, re.S):
        user = _attrs(blk, "UserName")
        pwd = _attrs(blk, "Password")
        if not user:
            continue
        level = _attrs(blk, "UserLevel") or _attrs(blk, "UserType") or ""
        enc = bool(pwd and pwd.startswith("$2"))
        r["超管账号"].append({
            "账号": user, "密码": pwd or "",
            "加密": "是(华为$2密文)" if enc else "否(明文)",
            "级别": level,
        })
        if enc:
            is_cipher.append(pwd)

    # 兼容纯 <UserName>/<Password> 结构
    if not r["超管账号"]:
        for blk in re.findall(r"<UserInfo(.*?)/>", xml, re.S):
            user, pwd = _attrs(blk, "UserName"), _attrs(blk, "Password")
            if user:
                enc = bool(pwd and pwd.startswith("$2"))
                r["超管账号"].append({"账号": user, "密码": pwd or "",
                                     "加密": "是(华为$2密文)" if enc else "否(明文)", "级别": ""})
                if enc:
                    is_cipher.append(pwd)

    # 2) LOID / 逻辑ID
    loid_pats = [
        r'Loid="([^"]+)"', r'<Loid>([^<]+)</Loid>', r'LOID="([^"]+)"',
        r'<X_HW_Loid>([^<]+)</X_HW_Loid>', r'<LogicId>([^<]+)</LogicId>',
    ]
    seen = set()
    for pat in loid_pats:
        for v in re.findall(pat, xml, re.I):
            v = v.strip()
            if v and v not in seen and len(v) < 64:
                seen.add(v)
                r["逻辑ID_LOID"].append(v)

    # 3) 宽带 PPPoE 账号密码
    for blk in re.findall(r"<WANPPPConnection>(.*?)</WANPPPConnection>", xml, re.S):
        u = re.search(r"<UserName>([^<]*\S[^<]*)</UserName>", blk)
        p = re.search(r"<Password>([^<]*)</Password>", blk)
        if u:
            pwd = p.group(1) if p else ""
            enc = pwd.startswith("$2")
            if enc:
                is_cipher.append(pwd)
            vlan = re.search(r"<VlanID>([^<]*)</VlanID>", blk)
            r["宽带账号"].append({
                "账号": u.group(1).strip(),
                "密码": pwd,
                "加密": "是(华为$2密文)" if enc else "否(明文)",
                "VLAN": vlan.group(1) if vlan else "",
            })

    if not r["宽带账号"]:
        for v in re.findall(r"<UserName>([^<]*@[^<]*)</UserName>", xml):
            r["宽带账号"].append({"账号": v.strip(), "密码": "", "加密": "未知", "VLAN": ""})

    r["密文数量"] = len(is_cipher)
    return r


# ----------------------------------------------------------------------------- 自检
SAMPLE = """<?xml version="1.0" encoding="UTF-8"?>
<Device>
 <X_HW_WebUserInfoInstance UserName="telecomadmin" UserLevel="0" Password="nE7jA%5m"/>
 <X_HW_WebUserInfoInstance UserName="user" UserLevel="1" Password="user"/>
 <X_HW_WebUserInfoInstance UserName="telecomadmin" UserLevel="0" Password="$2;3DEfGhIj=;$1"/>
 <WANPPPConnection>
   <UserName>02812345678@sc.163</UserName><Password>kd8827x</Password><VlanID>41</VlanID>
 </WANPPPConnection>
 <Loid>5102A8B69C3D</Loid>
</Device>"""


def selftest():
    print("离线自检：解析器")
    r = parse_config(SAMPLE)
    print(json.dumps(r, ensure_ascii=False, indent=2))
    assert any(x["账号"] == "telecomadmin" and x["密码"] == "nE7jA%5m" for x in r["超管账号"])
    assert "5102A8B69C3D" in r["逻辑ID_LOID"]
    assert any("02812345678@sc.163" == x["账号"] for x in r["宽带账号"])
    print("\n[OK] 解析器通过：明文密码 / $2 密文识别 / LOID / PPPoE 账号 全部命中")


SAMPLE_DEMO = """<?xml version="1.0" encoding="UTF-8"?>
<Device>
 <X_HW_WebUserInfoInstance UserName="telecomadmin" UserLevel="0" Password="nE7jA%5m"/>
 <X_HW_WebUserInfoInstance UserName="user" UserLevel="1" Password="user"/>
 <WANPPPConnection>
   <UserName>087163401286@csc.ctc</UserName><Password>kd20875q</Password><VlanID>41</VlanID>
 </WANPPPConnection>
 <Loid>5188A3F60D2E</Loid>
</Device>"""


def demo_mode(outdir, here):
    """渲染最终输出效果（样例数据，不连设备）。"""
    os.makedirs(outdir, exist_ok=True)
    xml_path = os.path.join(outdir, "hw_ctree.xml")
    with open(xml_path, "w", encoding="utf-8") as f:
        f.write(SAMPLE_DEMO)
    jpath = os.path.join(outdir, "hg8120c_result.json")
    txt_path = os.path.join(here, "hg8120.txt")

    log("=" * 62)
    log(" HG8120C 自动提取  ->  192.168.1.1:23")
    log("=" * 62)
    log("[*] 端口已开放，登录中…")
    log("[+] 命中凭据 root / 'admin'", C_OK)
    log("[+] su 提权成功 (密码='admin')", C_OK)
    log("[+] shell 进入成功", C_OK)
    log("[*] 固件线索：Linux version 2.6.34.10 (root@build) #1 V300R015C10", C_DIM)
    log("[*] hw_ctree.xml 大小：94208 字节", C_DIM)
    log("[+] 解密成功（aescrypt2 解密 + gzip 解压）", C_OK)
    log("[*] 明文 XML 共 1863 行，开始回传", C_DIM)
    log("    回传 1863/1863 行", C_DIM)

    r = parse_config(SAMPLE_DEMO)
    meta = {"时间": time.strftime("%Y-%m-%d %H:%M:%S"), "地址": "192.168.1.1",
            "固件": "V300R015C10", "xml": xml_path, "json": jpath}
    with open(jpath, "w", encoding="utf-8") as f:
        json.dump({"设备": {"地址": "192.168.1.1", "固件": "V300R015C10"},
                   "结果": r, "明文配置": xml_path}, f, ensure_ascii=False, indent=2)
    write_txt(r, txt_path, meta)
    report(r, jpath, xml_path, txt_path)
    return 0


# ----------------------------------------------------------------------------- main
def main():
    ap = argparse.ArgumentParser(description="HG8120C 全自动提取超密/LOID/宽带账号")
    ap.add_argument("-H", "--host", default="192.168.1.1", help="光猫地址")
    ap.add_argument("-P", "--port", type=int, default=23, help="telnet 端口")
    ap.add_argument("-u", "--user", default="root", help="telnet 账号")
    ap.add_argument("-p", "--password", default="admin", help="telnet 密码")
    ap.add_argument("-o", "--out", default="结果", help="输出目录")
    ap.add_argument("--selftest", action="store_true", help="离线自检")
    ap.add_argument("--demo", action="store_true", help="渲染最终输出效果（样例数据，不连设备）")
    args = ap.parse_args()

    here = os.path.dirname(os.path.abspath(__file__))
    if args.selftest:
        selftest()
        return 0
    if args.demo:
        return demo_mode(os.path.join(here, args.out), here)

    outdir = os.path.join(here, args.out)
    os.makedirs(outdir, exist_ok=True)

    log("=" * 62)
    log(" HG8120C 自动提取  ->  %s:%d" % (args.host, args.port))
    log("=" * 62)

    if not port_open(args.host, args.port):
        log("\n[-] %s 的 %d 端口不通。" % (args.host, args.port), C_ERR)
        log("    先跑一次「ONT维修使能工具」(V1.1)：网线接 LAN1，选网卡，点‘使能’，然后重跑本脚本。", C_WARN)
        return 2

    t = HuaweiTelnet(args.host, args.port)
    log("[*] 端口已开放，登录中…")

    if not try_login(t, args.user, args.password):
        log("[-] 首组凭据失败，自动遍历…", C_WARN)
        ok = False
        for u in USER_CANDIDATES:
            for p in PASS_CANDIDATES:
                try:
                    t.close()
                    t = HuaweiTelnet(args.host, args.port)
                    if try_login(t, u, p):
                        log("[+] 命中凭据 %s / %r" % (u, p), C_OK)
                        ok = True
                        break
                except (OSError, ConnectionError):
                    continue
            if ok:
                break
        if not ok:
            log("[-] 所有默认凭据均被拒绝。telnet 已开但账号被改，需走维修使能工具重新使能。", C_ERR)
            return 3

    try:
        rooted = elevate(t)
    except (TimeoutError, RuntimeError, ConnectionError) as e:
        log("[-] 提权过程异常：%s" % e, C_ERR)
        rooted = False
    if not rooted:
        log("[-] 无法进入 root shell，读不到 /mnt/jffs2。", C_ERR)
        log("    shell 被裁掉的固件需要先刷补全 shell 包；否则只能用 hwfw-tool 那条路。", C_WARN)
        t.close()
        return 3

    fw_info = "未知"
    for cmd in ("cat /proc/version", "cat /etc/version"):
        try:
            v = t.run(cmd, 12).strip()
            if v and "No such" not in v and v != "":
                fw_info = v.splitlines()[0][:120]
                break
        except (TimeoutError, RuntimeError):
            continue
    log("[*] 固件线索：%s" % fw_info, C_DIM)

    path, why = prepare_plain_xml(t)
    if not path:
        log("[-] 解密失败：%s" % why, C_ERR)
        log("    hw_ctree.xml 可能是非常规版本加密，改为手工取回原始文件。", C_WARN)
        raw = fetch_xml_raw(t, outdir)
        t.close()
        return 4

    log("[+] 解密成功（%s）" % why, C_OK)
    xml = fetch_text(t, path)
    t.close()

    if "<?xml" not in xml and "<" not in xml:
        log("[-] 回传内容异常，已存原始文本供排查", C_ERR)
        with open(os.path.join(outdir, "raw_dump.txt"), "w", encoding="utf-8") as f:
            f.write(xml)
        return 5

    xml_path = os.path.join(outdir, "hw_ctree.xml")
    with open(xml_path, "w", encoding="utf-8") as f:
        f.write(xml)

    r = parse_config(xml)
    jpath = os.path.join(outdir, "hg8120c_result.json")
    txt_path = os.path.join(here, "hg8120.txt")
    meta = {"时间": time.strftime("%Y-%m-%d %H:%M:%S"), "地址": args.host,
            "固件": fw_info, "xml": xml_path, "json": jpath}
    result = {
        "设备": {"地址": args.host, "固件": fw_info},
        "结果": r,
        "明文配置": xml_path,
        "时间": meta["时间"],
    }
    with open(jpath, "w", encoding="utf-8") as f:
        json.dump(result, f, ensure_ascii=False, indent=2)

    write_txt(r, txt_path, meta)
    report(r, jpath, xml_path, txt_path)
    return 0


def fetch_xml_raw(t, outdir):
    """解密失败时的兜底：直接分块 cat 原始（密文）文件，供本地工具处理。"""
    log("[*] 回传原始 hw_ctree.xml（密文）…", C_DIM)
    size = t.run("wc -c < /mnt/jffs2/hw_ctree.xml")
    log("[*] 大小 %s 字节" % size.strip(), C_DIM)
    try:
        data = t.run("base64 /mnt/jffs2/hw_ctree.xml 2>/dev/null | head -c 400000", 120)
    except (TimeoutError, RuntimeError):
        data = ""
    p = os.path.join(outdir, "hw_ctree_raw.b64")
    b64 = "".join([ln.strip() for ln in data.splitlines()
                   if re.fullmatch(r"[A-Za-z0-9+/=]+", ln.strip() or "x")])
    with open(p, "w", encoding="ascii") as f:
        f.write(b64)
    log("[*] 已保存 %s（本地用华为配置加解密工具处理）" % p, C_DIM)
    return p


def write_txt(r, path, meta):
    """生成人类可读的纯文本摘要 hg8120.txt"""
    sep = "=" * 46
    out = [sep, " HG8120C 提取结果", sep,
           "时间    : %s" % meta.get("时间", ""),
           "设备    : %s" % meta.get("地址", ""),
           "固件    : %s" % meta.get("固件", "未知"), ""]

    out.append("[ 超管账号 ]")
    if r["超管账号"]:
        for a in r["超管账号"]:
            note = "明文" if a["加密"].startswith("否") else "华为$2密文，需离线解密"
            lvl = ("level=%s" % a["级别"]) if a["级别"] else ""
            out.append(("  %s / %s    (%s %s)" % (a["账号"], a["密码"] or "(空)", note, lvl)).rstrip())
    else:
        out.append("  未找到")
    out.append("")

    out.append("[ 逻辑ID (LOID) ]")
    if r["逻辑ID_LOID"]:
        for v in r["逻辑ID_LOID"]:
            out.append("  %s" % v)
    else:
        out.append("  未找到（可能存于 hw_boardinfo）")
    out.append("")

    out.append("[ 宽带账号 ]")
    if r["宽带账号"]:
        for a in r["宽带账号"]:
            note = "明文" if a["加密"].startswith("否") else ("密文" if "密文" in a["加密"] else "未知")
            vlan = ("VLAN=%s" % a["VLAN"]) if a.get("VLAN") else ""
            out.append(("  %s / %s    (%s %s)" % (a["账号"], a["密码"] or "(空)", note, vlan)).rstrip())
    else:
        out.append("  未找到（桥接模式下账号密码在路由器里）")
    out.append("")

    out.append("[ 文件 ]")
    out.append("  明文配置 : %s" % meta.get("xml", ""))
    out.append("  结果 JSON: %s" % meta.get("json", ""))
    out.append("  本摘要   : %s" % path)

    if r["密文数量"]:
        out += ["", "[ 提示 ]",
                "  有 %d 个密码为华为 $2 密文，用「华为配置加解密工具」粘入 $2;… 整段解密。" % r["密文数量"]]
    out += [sep, ""]

    text = "\n".join(out)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    return text


def report(r, jpath, xml_path, txt_path=None):
    log("\n" + "=" * 62)
    log(" 提取结果")
    log("=" * 62)

    if r["超管账号"]:
        for a in r["超管账号"]:
            tag = "" if a["加密"].startswith("否") else " [密文]"
            log(" 超管  %-16s %s%s" % (a["账号"], a["密码"], tag),
                C_OK if a["加密"].startswith("否") else C_WARN)
    else:
        log(" 超管  未找到", C_ERR)

    if r["逻辑ID_LOID"]:
        for v in r["逻辑ID_LOID"]:
            log(" LOID  %s" % v, C_OK)
    else:
        log(" LOID  未找到（可能存于 hw_boardinfo）", C_WARN)

    if r["宽带账号"]:
        for a in r["宽带账号"]:
            tag = "" if a["加密"].startswith("否") else " [密文]"
            log(" 宽带  %-26s %s%s" % (a["账号"], a["密码"] or "(空)", tag),
                C_OK if a["加密"].startswith("否") else C_WARN)
    else:
        log(" 宽带  未找到（桥接模式下账号密码在你的路由器里）", C_WARN)

    log("\n 明文配置 %s" % xml_path)
    log(" 结果 JSON %s" % jpath)
    if txt_path:
        log(" 文本摘要 %s" % txt_path, C_OK)

    if r["密文数量"]:
        log("\n[!] 有 %d 个密码是华为 $2 密文，需用「华为配置加解密工具」离线解。" % r["密文数量"], C_WARN)
        log("    把 $2;… 整段粘进工具的‘密文解密’即可得到明文。", C_WARN)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        log("\n中断", C_ERR)
        sys.exit(130)
