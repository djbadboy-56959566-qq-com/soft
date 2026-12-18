#!/bin/bash
set -u
cd "$(dirname "$0")/.."
PORT=18099
LOG=/tmp/mock_ont.log
OUTDIR=$(mktemp -d)
rm -f "$LOG"
python3 tests/mock_ont.py $PORT "$LOG" &
MOCK_PID=$!
sleep 1
cp target/release/8120C-Extract "$OUTDIR/"
ONT_USER=telecomadmin ONT_PASS=mockpass ONT_NO_PAUSE=1 "$OUTDIR/8120C-Extract" 127.0.0.1:$PORT > "$OUTDIR/console.txt" 2>&1
CODE=$?
kill $MOCK_PID 2>/dev/null
echo "exit=$CODE outdir=$OUTDIR"
echo "--- console ---"; cat "$OUTDIR/console.txt"
echo "--- mock log ---"; cat "$LOG"
echo "--- output file ---"; cat "$OUTDIR/8120C-11items-local-only.txt"
fail=0
check() { if eval "$2"; then echo "PASS: $1"; else echo "FAIL: $1"; fail=1; fi; }
OUT="$OUTDIR/8120C-11items-local-only.txt"
check "exit 0" "[ $CODE -eq 0 ]"
check "single login" "[ \$(grep -c LOGIN_OK $LOG) -eq 1 ] && ! grep -q LOGIN_FAIL $LOG"
check "blacklist not fetched" "! grep -qiE 'reboot|reset' $LOG"
check "no full crawl" "! grep -qE 'frame.asp|index.asp' $LOG"
check "LOID saved" "grep -q '1. LOID: FAKELOID1234567890YN' '$OUT'"
check "LOID password saved" "grep -q '2. LOID 密码: fakeloidpass' '$OUT'"
check "SN saved both forms" "grep -q '48575443DEADBEEF.*HWTCDEADBEEF' '$OUT'"
check "MAC saved" "grep -q '4. MAC: 00:11:22:33:44:55' '$OUT'"
check "vendor saved" "grep -q '5. Vendor ID: HWTC' '$OUT'"
check "equipment saved" "grep -q '6. Equipment ID: HG8120C' '$OUT'"
check "HW version saved" "grep -q '7. 硬件版本: 393.A' '$OUT'"
check "SW version saved" "grep -q '8. 软件版本: V3R017C10S102' '$OUT'"
check "internet VLAN saved" "grep -q '9. 上网 VLAN: 41' '$OUT'"
check "IPTV VLAN saved" "grep -q '10. IPTV VLAN: 43' '$OUT'"
check "super account saved" "grep -q '11. 超密账号: telecomadmin' '$OUT'"
check "super password saved locally" "grep -q '超级密码: mockpass' '$OUT'"
check "console masks secrets" "! grep -qE 'FAKELOID1234567890YN|fakeloidpass|mockpass|48575443DEADBEEF|00:11:22:33:44:55' $OUTDIR/console.txt"
check "original model saved" "grep -q '原机型号: HG8120C' '$OUT'"
check "management IP saved" "grep -q '管理 IP: 127.0.0.1:18099' '$OUT'"
check "PON mode saved" "grep -q 'PON 模式: GPON' '$OUT'"
check "PON state saved" "grep -q 'PON 状态: O5' '$OUT'"
check "ONT ID saved" "grep -q 'ONT ID: 6' '$OUT'"
check "Rx saved" "grep -q '接收光功率: -21.35 dBm' '$OUT'"
check "Tx saved" "grep -q '发送光功率: 2.10 dBm' '$OUT'"
check "all VLANs saved" "grep -q '1_TR069_R_VID_46 -> VLAN 46' '$OUT' && grep -q '4_VOICE_R_VID_47 -> VLAN 47' '$OUT'"
check "ordinary account noted" "grep -q '普通账号: useradmin' '$OUT' && grep -q '普通密码: （未保存：本次用超密登录）' '$OUT'"
check "no old report files" "[ ! -e $OUTDIR/8120C-full-report-local-only.txt ] && [ ! -e $OUTDIR/8120C-masked-summary.txt ]"
# unreachable path
ONT_NO_PAUSE=1 "$OUTDIR/8120C-Extract" 127.0.0.1:18098 > "$OUTDIR/unreach.txt" 2>&1
UCODE=$?
echo "--- unreachable (exit=$UCODE) ---"; cat "$OUTDIR/unreach.txt"
check "unreachable nonzero + instructions" "[ $UCODE -ne 0 ] && grep -q '192.168.1.2' $OUTDIR/unreach.txt"
exit $fail
