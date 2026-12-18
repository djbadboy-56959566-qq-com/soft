#!/usr/bin/env python3
"""Mock Huawei HG8120C ONT for testing 8120C-Extract. Fake data only."""
import base64
import socket
import sys
import threading

FAKE_LOID = "FAKELOID1234567890YN"
FAKE_SN_HEX = "48575443DEADBEEF"   # HWTC + DEADBEEF
FAKE_MAC = "00:11:22:33:44:55"
PASSWORD = "mockpass"
TOKEN = "0123456789abcdef0123456789abcdef"

LOG_PATH = sys.argv[2] if len(sys.argv) > 2 else "/tmp/mock_ont.log"
log_lock = threading.Lock()


def log(line):
    with log_lock:
        with open(LOG_PATH, "a") as f:
            f.write(line + "\n")


PAGES = {
    "/": """<html><title>Huawei EchoLife HG8120C</title>
<body>useradmin login telecomadmin
<form action="/login.cgi"></form></body></html>""",
    "/loidreg.asp": f"""<html><script>
stDevInfo("LOID", "{FAKE_LOID}");
var loid = "{FAKE_LOID}";
</script></html>""",
    "/asp/GetRegStatusInfo.asp": """<html>PON register status O5 Operation state ONT ID: 6</html>""",
    "/index.asp": """<html><frameset>
<frame src="/frame.asp">
<a href="/html/ssmp/deviceinfo/deviceinfo.asp">device</a>
<a href="/html/bbsp/waninfo/waninfo.asp">wan</a>
<a href="/html/amp/opticinfo/opticinfo.asp">optic</a>
<a href="/html/ssmp/reboot.asp">MUST NOT FETCH</a>
<a href="/html/ssmp/reset.asp">MUST NOT FETCH</a>
</frameset></html>""",
    "/frame.asp": """<html><a href="/html/bbsp/loid/loid.asp">loid</a> logout</html>""",
    "/html/ssmp/deviceinfo/deviceinfo.asp": f"""<html>
Device model HG8120C
SN: {FAKE_SN_HEX} (HWTCDEADBEEF)
MAC address {FAKE_MAC}
Hardware version 393.A
Software version V3R017C10S102
ONT registration state O5
<script>var ontPonMode = "gpon";</script>
</html>""",
    "/html/bbsp/waninfo/waninfo.asp": """<html>
1_TR069_R_VID_46
2_INTERNET_B_VID_41
3_OTHER_B_VID_43
4_VOICE_R_VID_47
VLAN 41
</html>""",
    "/html/bbsp/wan/wan.asp": """<html>INTERNET_B_VID_41 bridge LAN1</html>""",
    "/html/amp/opticinfo/opticinfo.asp": """<html>
Rx optical power -21.35 dBm
Tx optical power 2.10 dBm
PON state O5
</html>""",
    "/html/amp/ontauth/password.asp": f"""<html>LOID <input value="{FAKE_LOID}"> Password <input value=""></html>""",
    "/html/bbsp/loid/loid.asp": f"""<html><script>new stAuthGetLoidPwd("{FAKE_LOID}", "fakeloidpass", "");</script></html>""",
    "/html/ssmp/accoutcfg/e8caccount.asp": "<html>account settings</html>",
}
AUTH_REQUIRED = {p for p in PAGES if p not in ("/", "/loidreg.asp", "/asp/GetRegStatusInfo.asp")}


def handle(conn):
    conn_token = None
    buf = b""
    try:
        while True:
            while b"\r\n\r\n" not in buf:
                chunk = conn.recv(8192)
                if not chunk:
                    return
                buf += chunk
            head, buf = buf.split(b"\r\n\r\n", 1)
            lines = head.decode("iso-8859-1").split("\r\n")
            method, path = lines[0].split(" ")[:2]
            headers = {}
            for line in lines[1:]:
                if ":" in line:
                    k, v = line.split(":", 1)
                    headers[k.strip().lower()] = v.strip()
            length = int(headers.get("content-length", "0") or 0)
            while len(buf) < length:
                chunk = conn.recv(8192)
                if not chunk:
                    return
                buf += chunk
            body, buf = buf[:length], buf[length:]
            log(f"{method} {path}")
            keep_alive = headers.get("connection", "").lower() == "keep-alive"

            status, resp_body, extra = 200, "", ""
            if method == "POST" and path == "/asp/GetRandCount.asp":
                conn_token = TOKEN
                resp_body = "\ufeff" + TOKEN  # BOM like real firmware
            elif method == "POST" and path == "/login.cgi":
                form = dict(
                    kv.split("=", 1) for kv in body.decode().split("&") if "=" in kv
                )
                ok = (
                    conn_token == TOKEN
                    and form.get("x.X_HW_Token") == TOKEN
                    and form.get("UserName") in ("useradmin", "telecomadmin")
                    and base64.b64decode(form.get("PassWord", "")).decode() == PASSWORD
                )
                log("LOGIN_OK" if ok else "LOGIN_FAIL")
                if ok:
                    extra = "Set-Cookie: sessionid=mocksession; path=/\r\n"
                    resp_body = "<html>frame.asp index.asp logout</html>"
                else:
                    status = 403
                    resp_body = "<html>login error</html>"
            elif method == "GET" and path in PAGES:
                if path in AUTH_REQUIRED and "sessionid=mocksession" not in headers.get("cookie", ""):
                    status = 403
                    resp_body = "<html>login required</html>"
                else:
                    resp_body = PAGES[path]
            else:
                status = 404
                resp_body = "<html>not found</html>"

            data = resp_body.encode("utf-8")
            resp = (
                f"HTTP/1.1 {status} OK\r\nContent-Type: text/html\r\n"
                f"Content-Length: {len(data)}\r\n{extra}"
                f"Connection: {'keep-alive' if keep_alive else 'close'}\r\n\r\n"
            ).encode() + data
            conn.sendall(resp)
            if not keep_alive:
                return
    except Exception as e:  # noqa
        log(f"ERROR {e}")
    finally:
        conn.close()


def main():
    port = int(sys.argv[1])
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(("127.0.0.1", port))
    srv.listen(16)
    print("ready", flush=True)
    while True:
        conn, _ = srv.accept()
        threading.Thread(target=handle, args=(conn,), daemon=True).start()


if __name__ == "__main__":
    main()
