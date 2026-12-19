// Dj记事本 V1.5.18 - native Win32, single exe
// Features: tabs, categories, encoding switch, cross-tab search,
// tab & global password protection, code highlighting, line numbers.
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#define NTDDI_VERSION 0x0A000000
#define NOMINMAX
#ifdef DJ_VARIANT_B
#define APP_SUFFIX L" B版"
#else
#define APP_SUFFIX L" A版"
#endif
#include <windows.h>
#include <windowsx.h>
#include <commctrl.h>
#include <richedit.h>
#include <richole.h>
#include <textserv.h>
#include <tom.h>
#include <commdlg.h>
#include <shellapi.h>
#include <shlobj.h>
#include <bcrypt.h>
#include <compressapi.h>
#include <wininet.h>
#include <gdiplus.h>
#include <string>
#include <vector>
#include <algorithm>
#include <cstring>
#include <cstdint>
#include <functional>

#pragma comment(lib, "comctl32.lib")

// ---------- string helpers ----------
static std::wstring U8ToW(const std::string& s) {
    if (s.empty()) return L"";
    int n = MultiByteToWideChar(CP_UTF8, 0, s.data(), (int)s.size(), nullptr, 0);
    std::wstring w(n, 0);
    MultiByteToWideChar(CP_UTF8, 0, s.data(), (int)s.size(), w.data(), n);
    return w;
}
static std::string WToU8(const std::wstring& w) {
    if (w.empty()) return "";
    int n = WideCharToMultiByte(CP_UTF8, 0, w.data(), (int)w.size(), nullptr, 0, nullptr, nullptr);
    std::string s(n, 0);
    WideCharToMultiByte(CP_UTF8, 0, w.data(), (int)w.size(), s.data(), n, nullptr, nullptr);
    return s;
}
static std::wstring Trim(const std::wstring& s) {
    size_t a = 0, b = s.size();
    while (a < b && (s[a] == L' ' || s[a] == L'\t' || s[a] == L'\r' || s[a] == L'\n')) a++;
    while (b > a && (s[b-1] == L' ' || s[b-1] == L'\t' || s[b-1] == L'\r' || s[b-1] == L'\n')) b--;
    return s.substr(a, b - a);
}
static std::wstring ToLowerW(std::wstring s) {
    for (auto& c : s) if (c >= L'A' && c <= L'Z') c += 32;
    return s;
}

// ---------- SHA-256 ----------
struct Sha256 {
    uint32_t h[8] = {0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19};
    uint64_t len = 0; uint8_t buf[64]; size_t buflen = 0;
    static uint32_t rotr(uint32_t x, int n) { return (x >> n) | (x << (32 - n)); }
    void block(const uint8_t* p) {
        static const uint32_t K[64] = {
            0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
            0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
            0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
            0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
            0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
            0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
            0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
            0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2};
        uint32_t w[64];
        for (int i = 0; i < 16; i++) w[i] = (p[i*4] << 24) | (p[i*4+1] << 16) | (p[i*4+2] << 8) | p[i*4+3];
        for (int i = 16; i < 64; i++) {
            uint32_t s0 = rotr(w[i-15],7) ^ rotr(w[i-15],18) ^ (w[i-15] >> 3);
            uint32_t s1 = rotr(w[i-2],17) ^ rotr(w[i-2],19) ^ (w[i-2] >> 10);
            w[i] = w[i-16] + s0 + w[i-7] + s1;
        }
        uint32_t a=h[0],b=h[1],c=h[2],d=h[3],e=h[4],f=h[5],g=h[6],hh=h[7];
        for (int i = 0; i < 64; i++) {
            uint32_t S1 = rotr(e,6) ^ rotr(e,11) ^ rotr(e,25);
            uint32_t ch = (e & f) ^ (~e & g);
            uint32_t t1 = hh + S1 + ch + K[i] + w[i];
            uint32_t S0 = rotr(a,2) ^ rotr(a,13) ^ rotr(a,22);
            uint32_t mj = (a & b) ^ (a & c) ^ (b & c);
            uint32_t t2 = S0 + mj;
            hh=g; g=f; f=e; e=d+t1; d=c; c=b; b=a; a=t1+t2;
        }
        h[0]+=a;h[1]+=b;h[2]+=c;h[3]+=d;h[4]+=e;h[5]+=f;h[6]+=g;h[7]+=hh;
    }
    void update(const uint8_t* p, size_t n) {
        len += n;
        while (n) {
            size_t take = std::min(n, 64 - buflen);
            memcpy(buf + buflen, p, take); buflen += take; p += take; n -= take;
            if (buflen == 64) { block(buf); buflen = 0; }
        }
    }
    void finish(uint8_t out[32]) {
        uint64_t bits = len * 8;
        uint8_t pad = 0x80; update(&pad, 1); len -= 1;
        uint8_t zero = 0;
        while (buflen != 56) { size_t save = buflen; update(&zero, 1); len -= 1; if (buflen == save) break; }
        uint8_t lb[8];
        for (int i = 0; i < 8; i++) lb[i] = (uint8_t)(bits >> (56 - i * 8));
        // append length without touching len accounting further
        for (int i = 0; i < 8; i++) { buf[buflen++] = lb[i]; if (buflen == 64) { block(buf); buflen = 0; } }
        for (int i = 0; i < 8; i++) {
            out[i*4] = h[i] >> 24; out[i*4+1] = h[i] >> 16; out[i*4+2] = h[i] >> 8; out[i*4+3] = h[i];
        }
    }
};
static std::string Sha256Of(const std::string& s) {
    Sha256 h; h.update((const uint8_t*)s.data(), s.size());
    uint8_t out[32]; h.finish(out);
    return std::string((const char*)out, 32);
}
static std::string HmacSha256(const std::string& key, const std::string& msg) {
    std::string k = key.size() > 64 ? Sha256Of(key) : key;
    k.resize(64, 0);
    std::string ipad(64, 0), opad(64, 0);
    for (int i = 0; i < 64; i++) { ipad[i] = k[i] ^ 0x36; opad[i] = k[i] ^ 0x5c; }
    return Sha256Of(opad + Sha256Of(ipad + msg));
}
// PBKDF2-HMAC-SHA256, 60000 iterations
static std::string DeriveKey(const std::wstring& password, const std::string& salt) {
    std::string pw = WToU8(password);
    std::string u = HmacSha256(pw, salt + std::string("\x00\x00\x00\x01", 4));
    std::string t = u;
    for (int i = 1; i < 60000; i++) {
        u = HmacSha256(pw, u);
        for (int j = 0; j < 32; j++) t[j] ^= u[j];
    }
    return t;
}
// ChaCha20
static void ChaCha20(const std::string& key, const std::string& nonce, std::string& data) {
    auto load32 = [](const uint8_t* p) { return (uint32_t)p[0] | (p[1] << 8) | (p[2] << 16) | ((uint32_t)p[3] << 24); };
    uint32_t st[16] = {0x61707865, 0x3320646e, 0x79622d32, 0x6b206574};
    for (int i = 0; i < 8; i++) st[4 + i] = load32((const uint8_t*)key.data() + i * 4);
    st[12] = 0;
    for (int i = 0; i < 3; i++) st[13 + i] = load32((const uint8_t*)nonce.data() + i * 4);
    auto qr = [](uint32_t& a, uint32_t& b, uint32_t& c, uint32_t& d) {
        auto rotl = [](uint32_t x, int n) { return (x << n) | (x >> (32 - n)); };
        a += b; d ^= a; d = rotl(d, 16); c += d; b ^= c; b = rotl(b, 12);
        a += b; d ^= a; d = rotl(d, 8);  c += d; b ^= c; b = rotl(b, 7);
    };
    size_t off = 0;
    while (off < data.size()) {
        uint32_t w[16]; memcpy(w, st, sizeof(w));
        for (int r = 0; r < 10; r++) {
            qr(w[0],w[4],w[8],w[12]); qr(w[1],w[5],w[9],w[13]);
            qr(w[2],w[6],w[10],w[14]); qr(w[3],w[7],w[11],w[15]);
            qr(w[0],w[5],w[10],w[15]); qr(w[1],w[6],w[11],w[12]);
            qr(w[2],w[7],w[8],w[13]); qr(w[3],w[4],w[9],w[14]);
        }
        uint8_t ks[64];
        for (int i = 0; i < 16; i++) {
            uint32_t v = w[i] + st[i];
            ks[i*4] = v; ks[i*4+1] = v >> 8; ks[i*4+2] = v >> 16; ks[i*4+3] = v >> 24;
        }
        size_t take = std::min<size_t>(64, data.size() - off);
        for (size_t i = 0; i < take; i++) data[off + i] ^= ks[i];
        off += take; st[12]++;
    }
}
static std::string RandomBytes(size_t n) {
    std::string s(n, 0);
    BCryptGenRandom(nullptr, (PUCHAR)s.data(), (ULONG)n, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    return s;
}
// blob = salt(16) + nonce(12) + hmac(32) + cipher
static std::string EncryptBlob(const std::wstring& password, const std::string& plain) {
    std::string salt = RandomBytes(16), nonce = RandomBytes(12);
    std::string key = DeriveKey(password, salt);
    std::string cipher = plain;
    ChaCha20(key, nonce, cipher);
    std::string mac = HmacSha256(key, salt + nonce + cipher);
    return salt + nonce + mac + cipher;
}
static bool DecryptBlob(const std::wstring& password, const std::string& blob, std::string& plain) {
    if (blob.size() < 60) return false;
    std::string salt = blob.substr(0, 16), nonce = blob.substr(16, 12);
    std::string mac = blob.substr(28, 32), cipher = blob.substr(60);
    std::string key = DeriveKey(password, salt);
    std::string expect = HmacSha256(key, salt + nonce + cipher);
    uint8_t diff = 0;
    for (int i = 0; i < 32; i++) diff |= (uint8_t)(expect[i] ^ mac[i]);
    if (diff) return false;
    plain = cipher;
    ChaCha20(key, nonce, plain);
    return true;
}


// ---- maximum compression (Windows LZMS) ----
// wrapper: "DJZ1" + origLen u64 + method u8 (0=raw, 1=LZMS) + payload
static std::string CompressMax(const std::string& data) {
    std::string out = "DJZ1";
    uint64_t n = data.size();
    out.append((const char*)&n, 8);
    COMPRESSOR_HANDLE h = nullptr;
    std::string payload;
    bool ok = false;
    // LZMS gives smallest size but is very slow on large data (imported
    // notebooks); above 64KB use fast XPRESS_HUFFMAN to avoid UI hangs.
    bool fast = data.size() > 65536;
    if (fast) { out += (char)0; out += data; return out; }
    DWORD algo = COMPRESS_ALGORITHM_LZMS;
    if (CreateCompressor(algo, nullptr, &h)) {
        SIZE_T need = 0;
        Compress(h, (PVOID)data.data(), data.size(), nullptr, 0, &need);
        if (need > 0) {
            payload.resize(need);
            SIZE_T got = 0;
            ok = Compress(h, (PVOID)data.data(), data.size(),
                          payload.data(), payload.size(), &got) != 0;
            if (ok) payload.resize(got);
        }
        CloseCompressor(h);
    }
    if (ok && payload.size() < data.size()) {
        out += (char)1; out += payload;
    } else {
        out += (char)0; out += data;
    }
    return out;
}
static bool DecompressMax(const std::string& in, std::string& data) {
    if (in.size() < 13 || in.compare(0, 4, "DJZ1") != 0) { data = in; return true; }
    uint64_t n; memcpy(&n, in.data() + 4, 8);
    uint8_t method = (uint8_t)in[12];
    std::string payload = in.substr(13);
    if (method == 0) { data = payload; return data.size() == n; }
    DECOMPRESSOR_HANDLE h = nullptr;
    DWORD algo = method == 2 ? COMPRESS_ALGORITHM_XPRESS_HUFF : COMPRESS_ALGORITHM_LZMS;
    if (!CreateDecompressor(algo, nullptr, &h)) return false;
    data.resize((size_t)n);
    SIZE_T got = 0;
    bool ok = Decompress(h, (PVOID)payload.data(), payload.size(),
                         data.data(), data.size(), &got) != 0 && got == n;
    CloseDecompressor(h);
    return ok;
}

// ---------- data model ----------
enum Encoding { ENC_UTF8 = 0, ENC_GBK = 1, ENC_UTF16LE = 2, ENC_UTF16BE = 3 };
static const wchar_t* EncName(int e) {
    switch (e) { case ENC_GBK: return L"GBK"; case ENC_UTF16LE: return L"UTF-16 LE";
                 case ENC_UTF16BE: return L"UTF-16 BE"; default: return L"UTF-8"; }
}
struct Tab {
    std::wstring title = L"无标题";
    std::wstring category;            // empty = 无分类
    int encoding = ENC_UTF8;
    std::wstring content;             // valid when unlocked
    std::string lockedBlob;           // encrypted content when hasPassword && !unlocked
    bool hasPassword = false;
    bool unlocked = true;
    std::wstring password;            // in memory only while unlocked
    std::wstring filePath;            // associated file from 打开/导出
    bool pinned = false;
    std::wstring remind;              // YYYY-MM-DD expiry reminder, empty = none
};
static std::vector<Tab> g_tabs;
static std::vector<std::wstring> g_categories;
static int g_current = 0;
static std::wstring g_filter;
static std::wstring g_updateUrl = L"https://raw.githubusercontent.com/djbadboy-56959566-qq-com/soft/main/dj-notepad/update/"
#ifdef DJ_VARIANT_B
        L"version-b.txt"
#else
        L"version.txt"
#endif
        ;
static std::wstring g_globalPassword; // empty = none; in memory only
static bool g_hasGlobalPassword = false;
static bool g_dirty = false;
static std::vector<Tab> g_closedTabs;  // recently closed, for restore
static bool g_dark = false;
#ifdef DJ_VARIANT_B
static int g_accent = 0;  // B版默认青色
#else
static int g_accent = 1;  // A版默认橙色
#endif
static RECT g_dotHits[6] = {};
static COLORREF AccentColor() {
    static const COLORREF c[] = {RGB(8,145,178), RGB(249,115,22), RGB(37,99,235),
                                 RGB(124,58,237), RGB(219,39,119)};
    return c[std::max(0, std::min(4, g_accent))];
}

// length-prefixed serialization
static void PutField(std::string& out, const std::string& v) {
    uint32_t n = (uint32_t)v.size();
    out.append((const char*)&n, 4); out += v;
}
static bool GetField(const std::string& in, size_t& pos, std::string& v) {
    if (pos + 4 > in.size()) return false;
    uint32_t n; memcpy(&n, in.data() + pos, 4); pos += 4;
    if (pos + n > in.size()) return false;
    v = in.substr(pos, n); pos += n; return true;
}
static std::string SerializeInner() {
    std::string out = "WKN2";
    size_t est = 256;
    for (auto& t : g_tabs) est += t.content.size() * 2 + 256;
    out.reserve(est);
    PutField(out, std::to_string(g_categories.size()));
    for (auto& c : g_categories) PutField(out, WToU8(c));
    PutField(out, std::to_string(g_tabs.size()));
    for (auto& t : g_tabs) {
        PutField(out, WToU8(t.title));
        PutField(out, WToU8(t.category));
        PutField(out, std::to_string(t.encoding));
        PutField(out, t.hasPassword ? "1" : "0");
        if (t.hasPassword) {
            std::string blob = t.unlocked ? EncryptBlob(t.password, WToU8(t.content)) : t.lockedBlob;
            PutField(out, blob);
        } else {
            PutField(out, WToU8(t.content));
        }
        PutField(out, WToU8(t.filePath));
        PutField(out, t.pinned ? "1" : "0");
        PutField(out, WToU8(t.remind));
    }
    PutField(out, std::to_string(g_current));
    PutField(out, WToU8(g_updateUrl));
    PutField(out, g_dark ? "1" : "0");
    PutField(out, std::to_string(g_accent));
    return out;
}
static bool DeserializeInner(const std::string& in) {
    if (in.size() < 4 || (in.compare(0, 4, "WKN1") != 0 && in.compare(0, 4, "WKN2") != 0)) return false;
    bool v2 = in.compare(0, 4, "WKN2") == 0;
    size_t pos = 4; std::string v;
    if (!GetField(in, pos, v)) return false;
    int nc = atoi(v.c_str());
    std::vector<std::wstring> cats;
    for (int i = 0; i < nc; i++) { if (!GetField(in, pos, v)) return false; cats.push_back(U8ToW(v)); }
    if (!GetField(in, pos, v)) return false;
    int nt = atoi(v.c_str());
    std::vector<Tab> tabs;
    for (int i = 0; i < nt; i++) {
        Tab t; std::string a, b, c, d, e, f, g, h;
        if (!GetField(in,pos,a) || !GetField(in,pos,b) || !GetField(in,pos,c) ||
            !GetField(in,pos,d) || !GetField(in,pos,e) || !GetField(in,pos,f)) return false;
        if (v2 && (!GetField(in,pos,g) || !GetField(in,pos,h))) return false;
        t.pinned = (g == "1"); t.remind = U8ToW(h);
        t.title = U8ToW(a); t.category = U8ToW(b); t.encoding = atoi(c.c_str());
        t.hasPassword = (d == "1"); t.filePath = U8ToW(f);
        if (t.hasPassword) { t.lockedBlob = e; t.unlocked = false; }
        else { t.content = U8ToW(e); t.unlocked = true; }
        tabs.push_back(std::move(t));
    }
    int cur = 0;
    if (GetField(in, pos, v)) cur = atoi(v.c_str());
    if (GetField(in, pos, v) && !v.empty()) g_updateUrl = U8ToW(v);
    if (GetField(in, pos, v)) g_dark = (v == "1");
    if (GetField(in, pos, v)) g_accent = std::max(0, std::min(4, atoi(v.c_str())));
    g_categories = std::move(cats);
    g_tabs = std::move(tabs);
    g_current = g_tabs.empty() ? 0 : std::max(0, std::min(cur, (int)g_tabs.size() - 1));
    return true;
}

// ---------- file / encoding ----------
static bool ReadFileBytes(const std::wstring& path, std::string& out) {
    HANDLE h = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
    if (h == INVALID_HANDLE_VALUE) return false;
    LARGE_INTEGER sz; GetFileSizeEx(h, &sz);
    out.resize((size_t)sz.QuadPart);
    DWORD rd = 0;
    bool ok = out.empty() || ReadFile(h, out.data(), (DWORD)out.size(), &rd, nullptr);
    CloseHandle(h);
    return ok && rd == out.size();
}
static bool WriteFileBytes(const std::wstring& path, const std::string& data) {
    std::wstring tmp = path + L".tmp";
    HANDLE h = CreateFileW(tmp.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
    if (h == INVALID_HANDLE_VALUE) return false;
    DWORD wr = 0;
    bool ok = data.empty() || WriteFile(h, data.data(), (DWORD)data.size(), &wr, nullptr);
    CloseHandle(h);
    if (!ok || wr != data.size()) { DeleteFileW(tmp.c_str()); return false; }
    return MoveFileExW(tmp.c_str(), path.c_str(), MOVEFILE_REPLACE_EXISTING) != 0;
}
static std::wstring DecodeBytes(const std::string& bytes, int& encOut) {
    const uint8_t* p = (const uint8_t*)bytes.data();
    size_t n = bytes.size();
    if (n >= 2 && p[0] == 0xFF && p[1] == 0xFE) {
        encOut = ENC_UTF16LE;
        return std::wstring((const wchar_t*)(p + 2), (n - 2) / 2);
    }
    if (n >= 2 && p[0] == 0xFE && p[1] == 0xFF) {
        encOut = ENC_UTF16BE;
        std::wstring w((n - 2) / 2, 0);
        for (size_t i = 0; i < w.size(); i++) w[i] = (p[2 + i*2] << 8) | p[3 + i*2];
        return w;
    }
    size_t off = (n >= 3 && p[0] == 0xEF && p[1] == 0xBB && p[2] == 0xBF) ? 3 : 0;
    std::string body = bytes.substr(off);
    int need = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, body.data(), (int)body.size(), nullptr, 0);
    if (need > 0 || body.empty()) { encOut = ENC_UTF8; return U8ToW(body); }
    encOut = ENC_GBK;
    int m = MultiByteToWideChar(936, 0, body.data(), (int)body.size(), nullptr, 0);
    std::wstring w(m, 0);
    MultiByteToWideChar(936, 0, body.data(), (int)body.size(), w.data(), m);
    return w;
}
static std::string EncodeText(const std::wstring& w, int enc) {
    switch (enc) {
        case ENC_GBK: {
            int n = WideCharToMultiByte(936, 0, w.data(), (int)w.size(), nullptr, 0, nullptr, nullptr);
            std::string s(n, 0);
            WideCharToMultiByte(936, 0, w.data(), (int)w.size(), s.data(), n, nullptr, nullptr);
            return s;
        }
        case ENC_UTF16LE: {
            std::string s("\xFF\xFE", 2);
            s.append((const char*)w.data(), w.size() * 2);
            return s;
        }
        case ENC_UTF16BE: {
            std::string s("\xFE\xFF", 2);
            for (wchar_t c : w) { s += (char)(c >> 8); s += (char)(c & 0xFF); }
            return s;
        }
        default: return WToU8(w);
    }
}
static std::wstring ExeDir() {
    wchar_t buf[MAX_PATH]; GetModuleFileNameW(nullptr, buf, MAX_PATH);
    std::wstring p = buf;
    size_t pos = p.find_last_of(L"\\/");
    return pos == std::wstring::npos ? L"." : p.substr(0, pos);
}
static bool DirWritable(const std::wstring& dir) {
    std::wstring probe = dir + L"\\.wkn_probe";
    HANDLE h = CreateFileW(probe.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS,
                           FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE, nullptr);
    if (h == INVALID_HANDLE_VALUE) return false;
    CloseHandle(h); return true;
}

// ---- true single-file storage: notes are appended to the exe itself ----
// layout: [PE image][data][footer: magic 8 + dataLen u64]
static std::wstring g_exePath;      // original exe path, fixed at startup
static std::string g_exeBase;       // PE image bytes without our data tail
static std::wstring g_fallbackPath; // AppData .dat, only if exe dir is not writable
static bool g_useFallback = false;
static std::wstring g_oldExePath;  // renamed running image, deleted after exit
static const char* TAIL_MAGIC = "WKNTAIL1";

static std::wstring ExePath() {
    wchar_t buf[MAX_PATH]; GetModuleFileNameW(nullptr, buf, MAX_PATH);
    return buf;
}
static bool SplitExeTail(const std::string& fileBytes, std::string& base, std::string& data) {
    if (fileBytes.size() < 16) { base = fileBytes; data.clear(); return false; }
    size_t foot = fileBytes.size() - 16;
    if (fileBytes.compare(foot, 8, TAIL_MAGIC) != 0) { base = fileBytes; data.clear(); return false; }
    uint64_t len; memcpy(&len, fileBytes.data() + foot + 8, 8);
    if (len > foot) { base = fileBytes; data.clear(); return false; }
    base = fileBytes.substr(0, foot - (size_t)len);
    data = fileBytes.substr(foot - (size_t)len, (size_t)len);
    return true;
}
static void CleanupOldExeFiles() {
    // delete leftover renamed copies from previous runs (running image can't be deleted)
    std::wstring pattern = g_exePath + L".old*";
    WIN32_FIND_DATAW fd;
    HANDLE h = FindFirstFileW(pattern.c_str(), &fd);
    if (h == INVALID_HANDLE_VALUE) return;
    std::wstring dir = ExeDir();
    do {
        if (!(fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY))
            DeleteFileW((dir + L"\\" + fd.cFileName).c_str());
    } while (FindNextFileW(h, &fd));
    FindClose(h);
}
static std::wstring FallbackDataPath() {
    wchar_t appdata[MAX_PATH];
    if (SUCCEEDED(SHGetFolderPathW(nullptr, CSIDL_APPDATA, nullptr, 0, appdata))) {
        std::wstring dir = std::wstring(appdata) + L"\\WukongNotepad";
        CreateDirectoryW(dir.c_str(), nullptr);
        return dir + L"\\Dj记事本.dat";
    }
    return ExeDir() + L"\\Dj记事本.dat";
}
// read current stored data bytes (from exe tail, or fallback file)
static bool ReadStoredData(std::string& bytes) {
    std::string raw;
    if (g_useFallback) {
        if (!ReadFileBytes(g_fallbackPath, raw)) return false;
    } else {
        std::string fileBytes, base;
        if (!ReadFileBytes(g_exePath, fileBytes)) return false;
        if (!SplitExeTail(fileBytes, base, raw) || raw.empty()) return false;
    }
    return DecompressMax(raw, bytes);
}
// returns: 0 = no data / plain loaded, 1 = encrypted (blob in out), -1 = error
static int LoadDataFile(std::string& encryptedBlob) {
    g_exePath = ExePath();
    CleanupOldExeFiles();
    std::string fileBytes;
    if (!ReadFileBytes(g_exePath, fileBytes)) return -1;
    std::string data;
    bool hasTail = SplitExeTail(fileBytes, g_exeBase, data);
    if (!hasTail || data.empty()) {
        // migrate legacy .dat next to exe / in AppData (previous version)
        std::string legacyBytes;
        bool gotLegacy = ReadFileBytes(ExeDir() + L"\\Dj记事本.dat", legacyBytes) && !legacyBytes.empty();
        if (!gotLegacy) gotLegacy = ReadFileBytes(ExeDir() + L"\\悟空记事本.dat", legacyBytes) && !legacyBytes.empty();
        if (gotLegacy) {
            data = legacyBytes;
        } else {
            g_fallbackPath = FallbackDataPath();
            if (ReadFileBytes(g_fallbackPath, legacyBytes) && !legacyBytes.empty() &&
                !DirWritable(ExeDir())) {
                data = legacyBytes;
                g_useFallback = true;
            }
        }
    }
    if (data.empty()) return 0;
    if (!DecompressMax(data, data)) return -1;
    if (data.size() > 4 && data.compare(0, 4, "WKNE") == 0) {
        encryptedBlob = data.substr(4);
        g_hasGlobalPassword = true;
        return 1;
    }
    if (!DeserializeInner(data)) return -1;
    return 0;
}
static std::string BuildStoredBytes() {
    std::string inner = SerializeInner();
    return g_hasGlobalPassword ? ("WKNE" + EncryptBlob(g_globalPassword, inner)) : inner;
}
static std::string g_lastStored;
static bool SaveDataInner() {
    std::string stored = BuildStoredBytes();
    size_t contentBytes = 0;
    for (auto& t : g_tabs) if (t.unlocked) contentBytes += t.content.size();
    if (contentBytes > 1000 && stored.size() < contentBytes / 2 &&
        !g_hasGlobalPassword) {
        // serialized form is far smaller than the content: something is
        // wrong, keep the previous file instead of overwriting it
        return false;
    }
    std::string out = CompressMax(stored);
    if (out == g_lastStored && !g_lastStored.empty()) { g_dirty = false; return true; }
    g_lastStored = out;
    if (g_useFallback) {
        if (g_fallbackPath.empty()) g_fallbackPath = FallbackDataPath();
        bool ok = WriteFileBytes(g_fallbackPath, out);
        if (ok) g_dirty = false;
        return ok;
    }
    if (g_exePath.empty()) { g_exePath = ExePath(); }
    if (g_exeBase.empty()) {
        std::string fileBytes, data;
        if (!ReadFileBytes(g_exePath, fileBytes)) return false;
        SplitExeTail(fileBytes, g_exeBase, data);
    }
    // try in-place tail write first (exe stays visible while running,
    // like the original); fall back to rename-swap if Windows refuses
    {
        HANDLE h = CreateFileW(g_exePath.c_str(), GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            nullptr, OPEN_EXISTING, 0, nullptr);
        if (h != INVALID_HANDLE_VALUE) {
            LARGE_INTEGER pos; pos.QuadPart = (LONGLONG)g_exeBase.size();
            bool ok = SetFilePointerEx(h, pos, nullptr, FILE_BEGIN) != 0;
            DWORD wr = 0;
            if (ok) ok = WriteFile(h, out.data(), (DWORD)out.size(), &wr, nullptr) && wr == out.size();
            if (ok) ok = WriteFile(h, TAIL_MAGIC, 8, &wr, nullptr) && wr == 8;
            uint64_t len2 = out.size();
            if (ok) ok = WriteFile(h, &len2, 8, &wr, nullptr) && wr == 8;
            if (ok) ok = SetEndOfFile(h) != 0;
            CloseHandle(h);
            if (ok) { g_dirty = false; return true; }
        }
    }
    // build new exe image: base + data + footer
    std::string image = g_exeBase + out;
    image.append(TAIL_MAGIC, 8);
    uint64_t len = out.size();
    image.append((const char*)&len, 8);
    // Windows locks the running exe against writing, but allows renaming it.
    // Write temp, rename current exe aside, rename temp into place.
    if (g_exePath.empty()) g_exePath = ExePath();
    wchar_t tmpSuffix[64];
    wsprintfW(tmpSuffix, L".tmp%lu_%lu", GetCurrentProcessId(), GetTickCount());
    std::wstring tmpPath = g_exePath + tmpSuffix;
    if (!WriteFileBytes(tmpPath, image)) {
        // exe dir not writable (e.g. Program Files): fall back to AppData
        g_useFallback = true;
        return SaveDataInner();
    }
    wchar_t suffix[64];
    wsprintfW(suffix, L".old%lu_%lu", GetCurrentProcessId(), GetTickCount());
    std::wstring oldPath = g_exePath + suffix;
    DeleteFileW(oldPath.c_str());
    if (!MoveFileW(g_exePath.c_str(), oldPath.c_str())) {
        DeleteFileW(tmpPath.c_str());
        g_useFallback = true;
        return SaveDataInner();
    }
    if (!MoveFileW(tmpPath.c_str(), g_exePath.c_str())) {
        MoveFileW(oldPath.c_str(), g_exePath.c_str());  // roll back
        DeleteFileW(tmpPath.c_str());
        g_useFallback = true;
        return SaveDataInner();
    }
    // the renamed running image usually can't be deleted until exit;
    // hide it and clean it up on next startup
    SetFileAttributesW(oldPath.c_str(), FILE_ATTRIBUTE_HIDDEN);
    if (DeleteFileW(oldPath.c_str())) {
        if (g_oldExePath == oldPath) g_oldExePath.clear();
    } else {
        g_oldExePath = oldPath;  // running image; a cleanup copy deletes it after we exit
    }
    g_dirty = false;
    return true;
}
static bool SaveData() { return SaveDataInner(); }
static std::wstring WelcomeText() {
    return
        L"Dj记事本 V1.5.18\r\n"
        L"========================================\r\n"
        L"支持代码编辑高亮、编码切换、跨标签搜索，以及标签与全局密码保护。\r\n"
        L"\r\n"
        L"常用操作：\r\n"
        L"  Ctrl+N        新建标签\r\n"
        L"  Ctrl+O        打开文件到新标签\r\n"
        L"  Ctrl+S        保存（自动保存也会定时进行）\r\n"
        L"  Ctrl+W        关闭当前标签\r\n"
        L"  F2            重命名标签（或双击标签）\r\n"
        L"  Ctrl+F / H    当前标签查找 / 替换\r\n"
        L"  Ctrl+Shift+F  跨标签搜索\r\n"
        L"\r\n"
        L"右键点击标签可以重命名、置顶、归入分类、设置密码、到期提醒等。链接可直接点击打开，Ctrl+Shift+T 恢复刚关闭的标签。\r\n"
        L"Ctrl+O 可导入文本与 Excel(.xlsx)；文件菜单可导出 TXT/PDF、备份与恢复数据（兼容 .wkbak）；帮助菜单可看使用说明与在线更新。\r\n"
        L"关闭窗口时自动保存，不用手动存。\r\n"
        L"这是真正的单文件：笔记数据就存在 exe 本体里，拷贝这一个 exe 就带走全部笔记。\r\n"
        L"\r\n"
        L"示例代码高亮：\r\n"
        L"function hello(name) {\r\n"
        L"    if (name == null) return false;\r\n"
        L"    const msg = \"hello \" + name;\r\n"
        L"    return true;\r\n"
        L"}\r\n";
}
static void DefaultTabs() {
    g_tabs.clear(); g_categories = {L"工作", L"代码", L"生活"};
    Tab t; t.title = L"欢迎"; t.category = L"";
    t.content = WelcomeText(); if (false) t.content =
        L"Dj记事本 V1.5.18\r\n"
        L"========================================\r\n"
        L"支持代码编辑高亮、编码切换、跨标签搜索，以及标签与全局密码保护。\r\n"
        L"\r\n"
        L"常用操作：\r\n"
        L"  Ctrl+N        新建标签\r\n"
        L"  Ctrl+O        打开文件到新标签\r\n"
        L"  Ctrl+S        保存（自动保存也会定时进行）\r\n"
        L"  Ctrl+W        关闭当前标签\r\n"
        L"  F2            重命名标签（或双击标签）\r\n"
        L"  Ctrl+F / H    当前标签查找 / 替换\r\n"
        L"  Ctrl+Shift+F  跨标签搜索\r\n"
        L"\r\n"
        L"右键点击标签可以重命名、置顶、归入分类、设置密码、到期提醒等。链接可直接点击打开，Ctrl+Shift+T 恢复刚关闭的标签。\r\n"
        L"Ctrl+O 可导入文本与 Excel(.xlsx)；文件菜单可导出 TXT/PDF、备份与恢复数据（兼容 .wkbak）；帮助菜单可看使用说明与在线更新。\r\n"
        L"关闭窗口时自动保存，不用手动存。\r\n"
        L"这是真正的单文件：笔记数据就存在 exe 本体里，拷贝这一个 exe 就带走全部笔记。\r\n"
        L"\r\n"
        L"示例代码高亮：\r\n"
        L"function hello(name) {\r\n"
        L"    if (name == null) return false;\r\n"
        L"    const msg = \"hello \" + name;\r\n"
        L"    return true;\r\n"
        L"}\r\n";
    g_tabs.push_back(t);
    g_current = 0;
}
static void MergeTabs(const std::vector<Tab>& existing,
                      const std::vector<std::wstring>& existingCats,
                      int existingCurrent) {
    std::vector<Tab> merged = existing;
    for (auto& t : g_tabs) {
        bool dup = false;
        for (auto& e : merged)
            if (e.title == t.title && e.content == t.content && !t.hasPassword) { dup = true; break; }
        if (!dup) merged.push_back(t);
    }
    for (auto& c : existingCats)
        if (std::find(g_categories.begin(), g_categories.end(), c) == g_categories.end())
            g_categories.push_back(c);
    g_tabs = merged;
    g_current = std::max(0, std::min(existingCurrent, (int)g_tabs.size() - 1));
}
static void EnsureWelcomeTab() {
    for (auto& t : g_tabs) if (t.title == L"欢迎") return;
    Tab t; t.title = L"欢迎"; t.content = WelcomeText(); t.unlocked = true;
    g_tabs.insert(g_tabs.begin(), t);
    g_current++;
}

// ---------- UI globals ----------
static HWND g_hwnd = nullptr, g_editor = nullptr, g_unlockBtn = nullptr;
static HINSTANCE g_inst = nullptr;
static int g_dpi = 96;
static int S(int x) { return MulDiv(x, g_dpi, 96); }
static HFONT g_fontUI = nullptr, g_fontTab = nullptr, g_fontEditor = nullptr,
             g_fontStatus = nullptr, g_fontGutter = nullptr;
static RECT g_tabBarRect{}, g_editorRect{}, g_gutterRect{}, g_statusRect{};
static int g_tabScroll = 0;
static bool g_tabDragging = false, g_tabDragMoved = false, g_tabDragReorder = false;
static std::wstring g_menuSig;                 // skip menu rebuild when unchanged
static std::wstring g_hlText;                  // last highlighted text
static int g_hlTab = -1; static bool g_hlDark = false;
static int g_tabDragStartX = 0, g_tabDragStartScroll = 0, g_tabPressIdx = -1;
static int g_tabDragMouseX = 0, g_tabDragOffsetX = 0, g_tabDragWidth = 0, g_tabDragTarget = 0;
struct TabHit { int idx; RECT rc; };
static std::vector<TabHit> g_tabHits;
static RECT g_btnPrev{}, g_btnNext{}, g_btnPlus{};
static bool g_applyingText = false;
static bool g_editorReady = false;  // editor holds current tab text
static WNDPROC g_editorOldProc = nullptr;
static UINT g_findMsg = 0;
static FINDREPLACEW g_fr{};
static wchar_t g_findBuf[256] = L"", g_replaceBuf[256] = L"";
static HWND g_findDlg = nullptr;

enum Cmd {
    ID_NEW_TAB = 100, ID_OPEN, ID_SAVE, ID_EXPORT, ID_EXIT,
    ID_UNDO, ID_REDO, ID_CUT, ID_COPY, ID_PASTE, ID_DELETE, ID_SELALL,
    ID_FIND, ID_REPLACE, ID_SEARCH_ALL,
    ID_RENAME_TAB, ID_CLOSE_TAB, ID_DUP_TAB, ID_TAB_LEFT, ID_TAB_RIGHT,
    ID_CAT_NEW, ID_CAT_MANAGE, ID_CAT_FILTER_ALL, ID_CAT_ASSIGN_NONE, ID_CAT_ASSIGN_NEW,
    ID_ENC_UTF8, ID_ENC_GBK, ID_ENC_UTF16LE, ID_ENC_UTF16BE,
    ID_SEC_GLOBAL_SET, ID_SEC_GLOBAL_CLEAR, ID_SEC_TAB_SET, ID_SEC_TAB_CLEAR,
    ID_SEC_TAB_LOCK, ID_SEC_TAB_UNLOCK, ID_SEC_LOCK_ALL,
    ID_ABOUT, ID_WELCOME, ID_UNLOCK_BTN, ID_BACKUP, ID_RESTORE, ID_CHECK_UPDATE, ID_SET_UPDATE_URL,
    ID_PIN_TAB, ID_RESTORE_CLOSED, ID_EXPORT_ALL, ID_SET_REMIND,
    ID_THEME_LIGHT, ID_THEME_DARK, ID_ACCENT_BASE = 1200,
    ID_CAT_FILTER_BASE = 1000,   // + category index
    ID_CAT_ASSIGN_BASE = 1100,   // + category index
};
static const UINT_PTR TIMER_AUTOSAVE = 1, TIMER_HIGHLIGHT = 2, TIMER_TABDRAG = 3;

static std::vector<int> VisibleTabs() {
    std::vector<int> v;
    for (int i = 0; i < (int)g_tabs.size(); i++)
        if (g_filter.empty() || g_tabs[i].category == g_filter) v.push_back(i);
    return v;
}
static Tab* Cur() {
    if (g_tabs.empty() || g_current < 0 || g_current >= (int)g_tabs.size()) return nullptr;
    return &g_tabs[g_current];
}
static void MakeFonts() {
    auto mk = [](const wchar_t* face, int pt, bool bold) {
        return CreateFontW(-MulDiv(pt, g_dpi, 72), 0, 0, 0, bold ? FW_BOLD : FW_NORMAL,
                           0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
                           CLEARTYPE_QUALITY, DEFAULT_PITCH, face);
    };
    HFONT old;
    old = g_fontUI;     g_fontUI = mk(L"Microsoft YaHei", 10, false); if (old) DeleteObject(old);
    old = g_fontTab;    g_fontTab = mk(L"Microsoft YaHei", 13, false); if (old) DeleteObject(old);
    old = g_fontEditor; g_fontEditor = mk(L"Cascadia Code", 11, false); if (old) DeleteObject(old);
    old = g_fontStatus; g_fontStatus = mk(L"Microsoft YaHei", 11, false); if (old) DeleteObject(old);
    old = g_fontGutter; g_fontGutter = mk(L"Consolas", 10, false); if (old) DeleteObject(old);
}

// ---------- editor sync / highlight ----------
static std::wstring EditorText() {
    int n = GetWindowTextLengthW(g_editor);
    std::wstring w(n, 0);
    GetWindowTextW(g_editor, w.data(), n + 1);
    return w;
}
static void SyncFromEditor() {
    Tab* t = Cur();
    if (!t || !t->unlocked || g_applyingText || !g_editorReady) return;
    std::wstring txt = EditorText();
    if (txt != t->content) { t->content = txt; g_dirty = true; }
}

static std::wstring NormalizeForIndex(const std::wstring& w) {
    std::wstring out; out.reserve(w.size());
    for (size_t i = 0; i < w.size(); i++) {
        if (w[i] == L'\r') { out += L'\n'; if (i + 1 < w.size() && w[i+1] == L'\n') i++; }
        else out += w[i];
    }
    return out;
}
static bool IsKeyword(const std::wstring& w) {
    static const wchar_t* kw[] = {
        L"if",L"else",L"for",L"while",L"do",L"return",L"function",L"var",L"let",L"const",
        L"class",L"new",L"this",L"true",L"false",L"null",L"undefined",L"import",L"from",
        L"export",L"def",L"print",L"in",L"of",L"switch",L"case",L"break",L"continue",
        L"try",L"catch",L"finally",L"throw",L"async",L"await",L"void",L"int",L"string",
        L"bool",L"public",L"private",L"static",L"struct",L"enum",L"sizeof",L"typeof",
        L"to",L"and",L"or",L"not",L"None",L"True",L"False",L"echo",L"then",L"fi",L"done",
        nullptr};
    for (int i = 0; kw[i]; i++) if (w == kw[i]) return true;
    return false;
}
static void ApplyHighlight() {
    Tab* t = Cur();
    if (!t || !t->unlocked || g_applyingText) return;
    g_applyingText = true;
    struct Guard { ~Guard() { g_applyingText = false; } } guard;
    std::wstring text = NormalizeForIndex(EditorText());
    if (text.size() > 50000) return;  // large tab: skip highlight, stay responsive
    if (g_hlTab == g_current && g_hlDark == g_dark && g_hlText == text) return;
    g_hlTab = g_current; g_hlDark = g_dark; g_hlText = text;
    // Format with redraw off so the whole editor repaints once at the end
    // instead of flashing through every colour change.
    SendMessageW(g_editor, WM_SETREDRAW, FALSE, 0);
    // suspend undo so formatting doesn't pollute it
    IRichEditOle* ole = nullptr;
    ITextDocument* doc = nullptr;
    if (SendMessageW(g_editor, EM_GETOLEINTERFACE, 0, (LPARAM)&ole) && ole) {
        static const GUID IID_ITD = {0x8CC497C0,0xA1DF,0x11CE,{0x80,0x98,0x00,0xAA,0x00,0x47,0xBE,0x5D}};
        ole->QueryInterface(IID_ITD, (void**)&doc);
        ole->Release();
    }
    if (doc) doc->Undo(tomSuspend, nullptr);
    CHARRANGE sel{}; SendMessageW(g_editor, EM_EXGETSEL, 0, (LPARAM)&sel);
    POINT scrollPos{}; SendMessageW(g_editor, EM_GETSCROLLPOS, 0, (LPARAM)&scrollPos);
    SendMessageW(g_editor, EM_HIDESELECTION, TRUE, 0);
    int fmtOps = 0;
    auto setFmt = [&](long a, long b, COLORREF color, bool bold) {
        if (a >= b || ++fmtOps > 1500) return;
        CHARRANGE r{a, b};
        SendMessageW(g_editor, EM_EXSETSEL, 0, (LPARAM)&r);
        CHARFORMAT2W cf{}; cf.cbSize = sizeof(cf);
        cf.dwMask = CFM_COLOR | CFM_BOLD;
        cf.crTextColor = color;
        cf.dwEffects = bold ? CFE_BOLD : 0;
        SendMessageW(g_editor, EM_SETCHARFORMAT, SCF_SELECTION, (LPARAM)&cf);
    };
    const COLORREF base = g_dark ? RGB(212,212,212) : RGB(31,35,40),
                   kwc  = g_dark ? RGB(86,156,214) : RGB(207,34,46),
                   numc = g_dark ? RGB(181,206,168) : RGB(5,80,174),
                   strc = g_dark ? RGB(206,145,120) : RGB(10,48,105),
                   comc = g_dark ? RGB(106,153,85) : RGB(110,119,129);
    setFmt(0, (long)text.size(), base, false);
    size_t i = 0, n = text.size();
    auto isWord = [](wchar_t c) { return (c >= L'a' && c <= L'z') || (c >= L'A' && c <= L'Z') || c == L'_' || c == L'$'; };
    while (i < n && fmtOps <= 1500) {
        wchar_t c = text[i];
        if ((c == L'/' && i + 1 < n && text[i+1] == L'/') || c == L'#') {
            size_t j = i; while (j < n && text[j] != L'\n') j++;
            // only treat # as comment at line start (after spaces)
            bool lineStart = true;
            if (c == L'#') {
                size_t k = i;
                while (k > 0 && text[k-1] != L'\n') { if (text[k-1] != L' ' && text[k-1] != L'\t') { lineStart = false; break; } k--; }
            }
            if (lineStart) setFmt((long)i, (long)j, comc, false);
            i = j; continue;
        }
        if (c == L'"' || c == L'\'') {
            size_t j = i + 1;
            while (j < n && text[j] != c && text[j] != L'\n') { if (text[j] == L'\\') j++; j++; }
            if (j < n && text[j] == c) j++;
            setFmt((long)i, (long)j, strc, false);
            i = j; continue;
        }
        if (c >= L'0' && c <= L'9') {
            size_t j = i;
            while (j < n && ((text[j] >= L'0' && text[j] <= L'9') || text[j] == L'.')) j++;
            setFmt((long)i, (long)j, numc, false);
            i = j; continue;
        }
        if (isWord(c)) {
            size_t j = i;
            while (j < n && (isWord(text[j]) || (text[j] >= L'0' && text[j] <= L'9'))) j++;
            if (IsKeyword(text.substr(i, j - i))) setFmt((long)i, (long)j, kwc, true);
            i = j; continue;
        }
        i++;
    }
    SendMessageW(g_editor, EM_EXSETSEL, 0, (LPARAM)&sel);
    SendMessageW(g_editor, EM_SETSCROLLPOS, 0, (LPARAM)&scrollPos);
    SendMessageW(g_editor, EM_HIDESELECTION, FALSE, 0);
    if (doc) { doc->Undo(tomResume, nullptr); doc->Release(); }
    SendMessageW(g_editor, WM_SETREDRAW, TRUE, 0);
    InvalidateRect(g_editor, nullptr, FALSE);
}
static int EditorLineCount() {
    return (int)SendMessageW(g_editor, EM_GETLINECOUNT, 0, 0);
}
static void UpdateTitleStatus() {
    Tab* t = Cur();
    std::wstring title = t ? (t->title + (t->unlocked ? L"" : L" [已锁定]") + L" - Dj记事本 V1.5.18" APP_SUFFIX)
                           : L"Dj记事本 V1.5.18" APP_SUFFIX;
    SetWindowTextW(g_hwnd, title.c_str());
    InvalidateRect(g_hwnd, &g_statusRect, FALSE);
}
static void Layout();
static void LoadCurrentIntoEditor();
static void RebuildMenu();
static bool PromptUnlockTab(int idx);
static void SelectTab(int idx, bool promptIfLocked);
static void MarkDirty() {
    g_dirty = true;
    SetTimer(g_hwnd, TIMER_AUTOSAVE, 1500, nullptr);
}

// ---------- layout & painting ----------
static void Layout() {
    RECT rc; GetClientRect(g_hwnd, &rc);
    int m = S(6);
    int tabH = S(42), statusH = S(32), gutterW = S(54);
    g_tabBarRect = {m, m, rc.right - m, m + tabH};
    g_statusRect = {0, rc.bottom - statusH, rc.right, rc.bottom};
    RECT box = {m, m + tabH + S(2), rc.right - m, rc.bottom - statusH - S(2)};
    g_gutterRect = {box.left + 1, box.top + 1, box.left + 1 + gutterW, box.bottom - 1};
    g_editorRect = {g_gutterRect.right, box.top + 1, box.right - 1, box.bottom - 1};
    if (g_editor) MoveWindow(g_editor, g_editorRect.left, g_editorRect.top,
                              g_editorRect.right - g_editorRect.left,
                              g_editorRect.bottom - g_editorRect.top, TRUE);
    if (g_unlockBtn) {
        int bw = S(180), bh = S(40);
        int cx = (g_editorRect.left + g_editorRect.right) / 2;
        int cy = (g_editorRect.top + g_editorRect.bottom) / 2 + S(30);
        MoveWindow(g_unlockBtn, cx - bw / 2, cy - bh / 2, bw, bh, TRUE);
    }
    InvalidateRect(g_hwnd, nullptr, FALSE);
}
static std::wstring TabLabel(const Tab& t) {
    std::wstring label = (t.pinned ? L"📌 " : L"") + t.title;
    if (!t.category.empty()) label += L" ·" + t.category;
    if (!t.unlocked) label += L" 🔒";
    return label;
}
static int TabWidth(HDC hdc, const std::wstring& title) {
    SIZE sz; GetTextExtentPoint32W(hdc, title.c_str(), (int)title.size(), &sz);
    return std::max(S(92), std::min(S(230), (int)sz.cx + S(36)));
}
// Right edge of the tab strip (before theme dots / scroll buttons / plus).
// Must match the layout computed in PaintTabBar.
static int TabStripRight() {
    return g_tabBarRect.right - S(34) - S(10) - S(26) - S(26) - S(150);
}
// Starts (scroll offsets) of the visible tabs, plus total width / viewport /
// max scroll. Resting scroll positions are tab starts (so no half tab peeks
// in at the left edge), plus maxScroll itself so the last tab can sit flush
// against the right edge.
static bool TabScrollMetrics(std::vector<int>& vis, std::vector<int>& starts,
                             int& total, int& avail, int& maxScroll) {
    vis = VisibleTabs();
    starts.clear(); total = 0;
    avail = TabStripRight() - g_tabBarRect.left;
    maxScroll = 0;
    if (!g_hwnd || !g_fontTab || avail <= 0) return false;
    HDC hdc = GetDC(g_hwnd);
    if (!hdc) return false;
    HFONT oldFont = (HFONT)SelectObject(hdc, g_fontTab);
    for (int idx : vis) {
        starts.push_back(total);
        total += TabWidth(hdc, TabLabel(g_tabs[idx])) + S(3);
    }
    SelectObject(hdc, oldFont);
    ReleaseDC(g_hwnd, hdc);
    maxScroll = std::max(0, total - avail);
    return true;
}
static std::vector<int> TabRestPositions(const std::vector<int>& starts, int maxScroll) {
    std::vector<int> rest;
    for (int s : starts) if (s <= maxScroll) rest.push_back(s);
    if (rest.empty() || rest.back() != maxScroll) rest.push_back(maxScroll);
    return rest;
}
static void ScrollTabsToRest(int dir) {
    std::vector<int> vis, starts; int total, avail, maxScroll;
    if (!TabScrollMetrics(vis, starts, total, avail, maxScroll)) return;
    auto rest = TabRestPositions(starts, maxScroll);
    int target = g_tabScroll;
    if (dir > 0) {
        for (int s : rest) if (s > g_tabScroll + 1) { target = s; break; }
    } else {
        for (int i = (int)rest.size() - 1; i >= 0; i--)
            if (rest[i] < g_tabScroll - 1) { target = rest[i]; break; }
    }
    if (target != g_tabScroll) {
        g_tabScroll = target;
        InvalidateRect(g_hwnd, &g_tabBarRect, FALSE);
    }
}
static void SnapTabScroll() {
    std::vector<int> vis, starts; int total, avail, maxScroll;
    if (!TabScrollMetrics(vis, starts, total, avail, maxScroll)) return;
    g_tabScroll = std::max(0, std::min(g_tabScroll, maxScroll));
    auto rest = TabRestPositions(starts, maxScroll);
    int best = rest[0];
    for (int s : rest)
        if (std::abs(s - g_tabScroll) < std::abs(best - g_tabScroll)) best = s;
    g_tabScroll = best;
}
// Insertion position (in the visible list without the dragged tab) for the
// current drag mouse position.
static void UpdateTabDragTarget() {
    std::vector<int> vis, starts; int total, avail, maxScroll;
    if (!TabScrollMetrics(vis, starts, total, avail, maxScroll)) return;
    g_tabScroll = std::max(0, std::min(g_tabScroll, maxScroll));
    int contentX = g_tabDragMouseX - g_tabBarRect.left + g_tabScroll;
    int target = 0;
    for (size_t i = 0; i < vis.size(); i++) {
        if (vis[i] == g_tabPressIdx) continue;
        int w = ((i + 1 < starts.size() ? starts[i + 1] : total) - S(3)) - starts[i];
        if (starts[i] + w / 2 < contentX) target++;
    }
    g_tabDragTarget = target;
}
// Drop the dragged tab at the target position. Order is part of the saved
// data; the current tab follows its content, then the dropped tab becomes
// current (without a password prompt).
static void ApplyTabReorder() {
    int press = g_tabPressIdx;
    if (press < 0 || press >= (int)g_tabs.size()) return;
    auto vis = VisibleTabs();
    std::vector<int> without;
    for (int idx : vis) if (idx != press) without.push_back(idx);
    int target = std::max(0, std::min(g_tabDragTarget, (int)without.size()));
    int insertActual = target < (int)without.size() ? without[target]
                       : (without.empty() ? press : without.back() + 1);
    int finalIdx = insertActual > press ? insertActual - 1 : insertActual;
    if (finalIdx == press) {
        if (press != g_current) SelectTab(press, false);
        return;
    }
    SyncFromEditor();
    Tab t = g_tabs[press];
    g_tabs.erase(g_tabs.begin() + press);
    g_tabs.insert(g_tabs.begin() + finalIdx, std::move(t));
    if (g_current == press) g_current = finalIdx;
    else if (press < g_current && finalIdx >= g_current) g_current--;
    else if (press > g_current && finalIdx <= g_current) g_current++;
    MarkDirty();
    SelectTab(finalIdx, false);
}
static void PaintTabBar(HDC hdc) {
    RECT rc = g_tabBarRect;
    HBRUSH bg = CreateSolidBrush(g_dark ? RGB(37,37,38) : RGB(243,244,246));
    FillRect(hdc, &rc, bg); DeleteObject(bg);
    int btnW = S(26), plusW = S(34), gap = S(10);
    g_btnPlus = {rc.right - plusW, rc.top, rc.right, rc.bottom - S(6)};
    g_btnNext = {g_btnPlus.left - gap - btnW, rc.top, g_btnPlus.left - gap, rc.bottom};
    g_btnPrev = {g_btnNext.left - btnW, rc.top, g_btnNext.left, rc.bottom};
    int availRight = g_btnPrev.left - S(150);
    auto vis = VisibleTabs();
    // clamp scroll
    HFONT oldFont = (HFONT)SelectObject(hdc, g_fontTab);
    int total = 0;
    for (int idx : vis) total += TabWidth(hdc, TabLabel(g_tabs[idx])) + S(3);
    int avail = availRight - rc.left;
    g_tabScroll = std::max(0, std::min(g_tabScroll, std::max(0, total - avail)));
    g_tabHits.clear();
    HPEN pen = CreatePen(PS_SOLID, 1, RGB(160, 150, 135));
    HPEN oldPen = (HPEN)SelectObject(hdc, pen);
    bool reorderPreview = g_tabDragging && g_tabDragReorder && g_tabDragMoved && g_tabPressIdx >= 0;
    std::vector<int> drawOrder;
    for (int idx : vis) if (!reorderPreview || idx != g_tabPressIdx) drawOrder.push_back(idx);
    int x = rc.left - g_tabScroll;
    for (size_t pos = 0; pos < drawOrder.size(); pos++) {
        if (reorderPreview && (int)pos == g_tabDragTarget) x += g_tabDragWidth + S(3);
        int idx = drawOrder[pos];
        int w = TabWidth(hdc, TabLabel(g_tabs[idx]));
        RECT tr = {x, rc.top, x + w, rc.bottom};
        if (tr.right > rc.left && tr.left < availRight) {
            RECT clip = tr;
            clip.left = std::max((long)clip.left, (long)rc.left);
            clip.right = std::min((long)clip.right, (long)availRight);
            bool active = (idx == g_current);
            {
                RECT pill = {clip.left + S(2), clip.top + S(4),
                             clip.right - S(2), clip.bottom - S(4)};
                {
                    using namespace Gdiplus;
                    Graphics g(hdc);
                    g.SetSmoothingMode(SmoothingModeAntiAlias);
                    auto path = [&](RectF r, float rad) {
                        GraphicsPath* gp = new GraphicsPath();
                        gp->AddArc(r.X, r.Y, rad, rad, 180, 90);
                        gp->AddArc(r.X + r.Width - rad, r.Y, rad, rad, 270, 90);
                        gp->AddArc(r.X + r.Width - rad, r.Y + r.Height - rad, rad, rad, 0, 90);
                        gp->AddArc(r.X, r.Y + r.Height - rad, rad, rad, 90, 90);
                        gp->CloseFigure();
                        return gp;
                    };
                    RectF pr((REAL)pill.left, (REAL)pill.top,
                             (REAL)(pill.right - pill.left), (REAL)(pill.bottom - pill.top));
                    // soft drop shadow (two offset layers)
                    for (int i = 2; i >= 1; i--) {
                        RectF sr = pr; sr.Y += i * 1.5f; sr.X += i * 0.5f;
                        GraphicsPath* sp = path(sr, (REAL)S(14));
                        SolidBrush sb(Color(g_dark ? 60 : 28, 0, 0, 0));
                        g.FillPath(&sb, sp); delete sp;
                    }
                    GraphicsPath* gp = path(pr, (REAL)S(14));
                    Color top = active ? (g_dark ? Color(55,55,58) : Color(255,255,255))
                                       : (g_dark ? Color(58,58,62) : Color(246,244,248));
                    Color bot = active ? (g_dark ? Color(38,38,40) : Color(243,244,246))
                                       : (g_dark ? Color(42,42,46) : Color(222,218,228));
                    LinearGradientBrush lb(pr, top, bot, LinearGradientModeVertical);
                    g.FillPath(&lb, gp);
                    Pen pen(g_dark ? Color(70,70,76) : Color(203,208,216), 1.0f);
                    g.DrawPath(&pen, gp);
                    delete gp;
                }
                if (active) {
                    HPEN ap = CreatePen(PS_SOLID, std::max(2, S(3)), AccentColor());
                    HPEN op3 = (HPEN)SelectObject(hdc, ap);
                    MoveToEx(hdc, pill.left + S(10), pill.bottom - S(3), nullptr);
                    LineTo(hdc, pill.right - S(10), pill.bottom - S(3));
                    SelectObject(hdc, op3); DeleteObject(ap);
                }
            }
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, active ? (g_dark ? RGB(255,255,255) : RGB(17,24,39))
                                     : (g_dark ? RGB(180,180,180) : RGB(75,85,99)));
            std::wstring label = TabLabel(g_tabs[idx]);
            DrawTextW(hdc, label.c_str(), -1, &clip, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
            g_tabHits.push_back({idx, clip});
        }
        x += w + S(3);
    }
    if (reorderPreview) {
        int fw = g_tabDragWidth;
        int fx = (int)std::max((long)rc.left,
                     std::min((long)(g_tabDragMouseX - g_tabDragOffsetX), (long)(availRight - fw)));
        RECT fr = {fx, rc.top + S(2), fx + fw, rc.bottom - S(2)};
        HBRUSH fb = CreateSolidBrush(g_dark ? RGB(55,55,58) : RGB(255,255,255));
        HPEN fp = CreatePen(PS_SOLID, 2, AccentColor());
        HBRUSH ob2 = (HBRUSH)SelectObject(hdc, fb);
        HPEN op4 = (HPEN)SelectObject(hdc, fp);
        RoundRect(hdc, fr.left, fr.top + S(2), fr.right, fr.bottom - S(2), S(14), S(14));
        SelectObject(hdc, ob2); SelectObject(hdc, op4);
        DeleteObject(fb); DeleteObject(fp);
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, g_dark ? RGB(255,255,255) : RGB(17,24,39));
        std::wstring label = TabLabel(g_tabs[g_tabPressIdx]);
        DrawTextW(hdc, label.c_str(), -1, &fr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    // scroll buttons + plus
    auto drawBtn = [&](RECT r, const wchar_t* glyph, bool enabled) {
        HBRUSH b = CreateSolidBrush(g_dark ? RGB(45,45,48) : RGB(229,231,235));
        HPEN bp = CreatePen(PS_SOLID, 1, g_dark ? RGB(60,60,64) : RGB(209,213,219));
        HBRUSH ob = (HBRUSH)SelectObject(hdc, b);
        HPEN op = (HPEN)SelectObject(hdc, bp);
        RoundRect(hdc, r.left, r.top + S(4), r.right, r.bottom - S(4), S(10), S(10));
        SelectObject(hdc, ob); SelectObject(hdc, op);
        DeleteObject(b); DeleteObject(bp);
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, enabled ? (g_dark ? RGB(220,220,220) : RGB(55,65,81))
                                  : (g_dark ? RGB(110,110,110) : RGB(170,170,170)));
        DrawTextW(hdc, glyph, -1, &r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    };
    // theme color dots (5 accents + dark toggle), anti-aliased via GDI+
    {
        using namespace Gdiplus;
        Graphics g(hdc);
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        static const COLORREF dots[] = {RGB(8,145,178), RGB(249,115,22), RGB(37,99,235),
                                        RGB(124,58,237), RGB(219,39,119), RGB(17,24,39)};
        int cy = (rc.top + rc.bottom) / 2;
        int x0 = g_btnPrev.left - S(142);
        // white rounded container
        {
            RectF cr((REAL)(x0 - S(16)), (REAL)(cy - S(15)),
                     (REAL)(5 * S(23) + S(32)), (REAL)S(30));
            GraphicsPath gp;
            float rad = (REAL)S(30);
            gp.AddArc(cr.X, cr.Y, rad, rad, 180, 90);
            gp.AddArc(cr.X + cr.Width - rad, cr.Y, rad, rad, 270, 90);
            gp.AddArc(cr.X + cr.Width - rad, cr.Y + cr.Height - rad, rad, rad, 0, 90);
            gp.AddArc(cr.X, cr.Y + cr.Height - rad, rad, rad, 90, 90);
            gp.CloseFigure();
            SolidBrush sb(g_dark ? Color(45,45,48) : Color(255,255,255));
            g.FillPath(&sb, &gp);
            Pen pen(g_dark ? Color(70,70,76) : Color(220,224,230), 1.0f);
            g.DrawPath(&pen, &gp);
        }
        for (int i = 0; i < 6; i++) {
            int cx = x0 + i * S(23);
            int r = S(8);
            g_dotHits[i] = {cx - r - S(3), cy - r - S(3), cx + r + S(3), cy + r + S(3)};
            Color c(GetRValue(dots[i]), GetGValue(dots[i]), GetBValue(dots[i]));
            SolidBrush db(c);
            g.FillEllipse(&db, cx - r, cy - r, r * 2, r * 2);
            // glossy highlight
            SolidBrush hb(Color(90, 255, 255, 255));
            g.FillEllipse(&hb, cx - r / 2, cy - r + 2, r, r / 2 + 2);
            bool sel = (i < 5 && g_accent == i && !g_dark) || (i == 5 && g_dark);
            if (sel) {
                Pen rp(c, 2.0f);
                g.DrawEllipse(&rp, cx - r - S(4), cy - r - S(4),
                              (r + S(4)) * 2, (r + S(4)) * 2);
            }
        }
    }
    drawBtn(g_btnPrev, L"◀", g_tabScroll > 0);
    drawBtn(g_btnNext, L"▶", g_tabScroll < total - avail);
    drawBtn(g_btnPlus, L"+", true);
    SelectObject(hdc, oldPen); DeleteObject(pen);
    SelectObject(hdc, oldFont);
}
static void PaintGutter(HDC hdc) {
    RECT rc = g_gutterRect;
    HBRUSH bg = CreateSolidBrush(g_dark ? RGB(30,30,30) : RGB(249,250,251));
    FillRect(hdc, &rc, bg); DeleteObject(bg);
    Tab* t = Cur();
    if (!t || !t->unlocked) return;
    long first = (long)SendMessageW(g_editor, EM_GETFIRSTVISIBLELINE, 0, 0);
    // line height from char positions
    auto lineY = [&](long line) -> int {
        long ch = (long)SendMessageW(g_editor, EM_LINEINDEX, line, 0);
        if (ch < 0) return -1;
        POINT pt{}; SendMessageW(g_editor, EM_POSFROMCHAR, (WPARAM)&pt, ch);
        return pt.y;
    };
    int y0 = lineY(first);
    int y1 = lineY(first + 1);
    int lh = (y1 > y0) ? (y1 - y0) : S(20);
    if (lh <= 0) lh = S(20);
    int total = EditorLineCount();
    HFONT oldFont = (HFONT)SelectObject(hdc, g_fontGutter);
    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, g_dark ? RGB(120,120,120) : RGB(156,163,175));
    int top = g_editorRect.top + y0;
    for (long line = first; line < total; line++) {
        int y = top + (int)(line - first) * lh;
        if (y > rc.bottom) break;
        wchar_t num[32]; wsprintfW(num, L"%ld", line + 1);
        RECT nr = {rc.left, y, rc.right - S(8), y + lh};
        DrawTextW(hdc, num, -1, &nr, DT_RIGHT | DT_SINGLELINE);
    }
    SelectObject(hdc, oldFont);
}
static void PaintStatus(HDC hdc) {
    RECT rc = g_statusRect;
    HBRUSH bg = CreateSolidBrush(AccentColor());
    FillRect(hdc, &rc, bg); DeleteObject(bg);
    HPEN pen = CreatePen(PS_SOLID, 1, AccentColor());
    HPEN oldPen = (HPEN)SelectObject(hdc, pen);
    MoveToEx(hdc, rc.left, rc.top, nullptr); LineTo(hdc, rc.right, rc.top);
    HFONT oldFont = (HFONT)SelectObject(hdc, g_fontStatus);
    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, RGB(255, 255, 255));
    Tab* t = Cur();
    long caret = 0;
    SendMessageW(g_editor, EM_GETSEL, (WPARAM)&caret, 0);
    long ln = (long)SendMessageW(g_editor, EM_LINEFROMCHAR, caret, 0);
    long li = (long)SendMessageW(g_editor, EM_LINEINDEX, ln, 0);
    wchar_t leftBuf[256];
#ifdef DJ_VARIANT_B
    wsprintfW(leftBuf, L"Ln %ld, Col %ld  |  %s  |  LF  |  %s  |  Spaces: 2",
              ln + 1, caret - li + 1, t ? EncName(t->encoding) : L"UTF-8",
              t && (t->content.find(L"const ") != std::wstring::npos ||
                    t->content.find(L"function") != std::wstring::npos)
                  ? L"JavaScript" : L"Text");
#else
    wsprintfW(leftBuf, L"行 %ld, 列 %ld  |  %s  |  %s%s",
              ln + 1, caret - li + 1, t ? EncName(t->encoding) : L"UTF-8",
              t && !t->category.empty() ? (L"分类 " + t->category).c_str() : L"编辑模式",
              g_filter.empty() ? L"" : (L"  |  筛选 " + g_filter).c_str());
#endif
    std::wstring left = leftBuf;
    RECT lr = {rc.left + S(8), rc.top, rc.right - S(220), rc.bottom};
    DrawTextW(hdc, left.c_str(), -1, &lr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    int lines = (t && t->unlocked) ? EditorLineCount() : 0;
    wchar_t right[96];
#ifdef DJ_VARIANT_B
    wsprintfW(right, L"Chars: %d  |  %s", t ? (int)t->content.size() : 0,
              g_dirty ? L"● Unsaved" : L"✓ Saved");
#else
    wsprintfW(right, L"%d 行  |  %s", lines, g_dirty ? L"● 未保存" : L"✓ 已保存");
#endif
    RECT rr = {rc.right - S(210), rc.top + 1, rc.right - S(4), rc.bottom - S(2)};
    RECT tr = {rr.left + S(10), rr.top, rr.right - S(6), rr.bottom};
    DrawTextW(hdc, right, -1, &tr, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    SelectObject(hdc, oldFont);
    SelectObject(hdc, oldPen); DeleteObject(pen);
}
static void PaintMain(HDC hdc) {
    RECT rc; GetClientRect(g_hwnd, &rc);
    HBRUSH bg = CreateSolidBrush(g_dark ? RGB(37,37,38) : RGB(243,244,246));
    FillRect(hdc, &rc, bg); DeleteObject(bg);
    PaintTabBar(hdc);
    // editor box border
    RECT box = {g_gutterRect.left - 1, g_gutterRect.top - 1, g_editorRect.right + 1, g_editorRect.bottom + 1};
    FrameRect(hdc, &box, (HBRUSH)GetStockObject(GRAY_BRUSH));
    PaintGutter(hdc);
    PaintStatus(hdc);
}

// ---------- dialogs ----------
struct InputDlgState {
    std::wstring title, label, initial, result;
    bool password = false, confirm = false, ok = false, done = false;
    HWND edit = nullptr, edit2 = nullptr;
};
static LRESULT CALLBACK InputDlgProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    auto* st = (InputDlgState*)GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    switch (msg) {
        case WM_COMMAND: {
            int id = LOWORD(wp);
            if (id == IDOK && st) {
                wchar_t buf[1024];
                GetWindowTextW(st->edit, buf, 1024);
                std::wstring v = buf;
                if (st->confirm) {
                    wchar_t buf2[1024]; GetWindowTextW(st->edit2, buf2, 1024);
                    if (v != buf2) {
                        MessageBoxW(hwnd, L"两次输入的密码不一致，请重新输入。", L"提示", MB_OK | MB_ICONWARNING);
                        return 0;
                    }
                    if (v.empty()) {
                        MessageBoxW(hwnd, L"密码不能为空。", L"提示", MB_OK | MB_ICONWARNING);
                        return 0;
                    }
                }
                st->result = v; st->ok = true; st->done = true;
                DestroyWindow(hwnd);
            } else if (id == IDCANCEL && st) {
                st->ok = false; st->done = true;
                DestroyWindow(hwnd);
            }
            return 0;
        }
        case WM_CLOSE:
            if (st) { st->ok = false; st->done = true; }
            DestroyWindow(hwnd);
            return 0;
        case WM_DESTROY:
            return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}
static bool ShowInputDialog(HWND parent, const std::wstring& title, const std::wstring& label,
                            const std::wstring& initial, bool password, bool confirm,
                            std::wstring& result) {
    InputDlgState st;
    st.title = title; st.label = label; st.initial = initial;
    st.password = password; st.confirm = confirm;
    int w = S(420), h = confirm ? S(240) : S(195);
    RECT pr{};
    if (parent) GetWindowRect(parent, &pr);
    else { pr.left = 0; pr.top = 0; pr.right = GetSystemMetrics(SM_CXSCREEN); pr.bottom = GetSystemMetrics(SM_CYSCREEN); }
    int x = pr.left + ((pr.right - pr.left) - w) / 2;
    int y = pr.top + ((pr.bottom - pr.top) - h) / 2;
    HWND hwnd = CreateWindowExW(WS_EX_DLGMODALFRAME, L"WknDlg", title.c_str(),
        WS_POPUP | WS_CAPTION | WS_SYSMENU, x, y, w, h, parent, nullptr, g_inst, nullptr);
    if (!hwnd) return false;
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, (LONG_PTR)&st);
    auto mkCtl = [&](const wchar_t* cls, const wchar_t* text, DWORD style,
                     int cx, int cy, int cw, int ch, int id) {
        HWND c = CreateWindowExW(0, cls, text, WS_CHILD | WS_VISIBLE | style,
                                 cx, cy, cw, ch, hwnd, (HMENU)(INT_PTR)id, g_inst, nullptr);
        SendMessageW(c, WM_SETFONT, (WPARAM)g_fontUI, TRUE);
        return c;
    };
    int m = S(18), cw = w - m * 2;
    mkCtl(L"STATIC", label.c_str(), 0, m, S(16), cw, S(24), -1);
    st.edit = mkCtl(L"EDIT", initial.c_str(),
                    WS_BORDER | ES_AUTOHSCROLL | (password ? ES_PASSWORD : 0),
                    m, S(44), cw, S(30), 10);
    int btnY = S(92);
    if (confirm) {
        mkCtl(L"STATIC", L"请再次输入确认：", 0, m, S(84), cw, S(24), -1);
        st.edit2 = mkCtl(L"EDIT", L"", WS_BORDER | ES_AUTOHSCROLL | ES_PASSWORD,
                         m, S(112), cw, S(30), 11);
        btnY = S(158);
    }
    mkCtl(L"BUTTON", L"确定", BS_DEFPUSHBUTTON, w - m - S(190), btnY, S(88), S(34), IDOK);
    mkCtl(L"BUTTON", L"取消", 0, w - m - S(88), btnY, S(88), S(34), IDCANCEL);
    if (parent) EnableWindow(parent, FALSE);
    ShowWindow(hwnd, SW_SHOW);
    SetFocus(st.edit);
    SendMessageW(st.edit, EM_SETSEL, 0, -1);
    MSG msg;
    while (!st.done && GetMessageW(&msg, nullptr, 0, 0) > 0) {
        if (!IsDialogMessageW(hwnd, &msg)) { TranslateMessage(&msg); DispatchMessageW(&msg); }
    }
    if (parent) { EnableWindow(parent, TRUE); SetForegroundWindow(parent); }
    result = st.result;
    return st.ok;
}
// category manager
static HWND g_catList = nullptr;
static bool g_catMgrDone = false;
static void RefreshCatList() {
    SendMessageW(g_catList, LB_RESETCONTENT, 0, 0);
    for (auto& c : g_categories) SendMessageW(g_catList, LB_ADDSTRING, 0, (LPARAM)c.c_str());
}
static LRESULT CALLBACK CatMgrProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_COMMAND: {
            int id = LOWORD(wp);
            int sel = (int)SendMessageW(g_catList, LB_GETCURSEL, 0, 0);
            std::wstring v;
            if (id == 20) { // new
                if (ShowInputDialog(hwnd, L"新建分类", L"分类名称：", L"", false, false, v) && !Trim(v).empty()) {
                    v = Trim(v);
                    if (std::find(g_categories.begin(), g_categories.end(), v) == g_categories.end()) {
                        g_categories.push_back(v); MarkDirty(); RefreshCatList(); RebuildMenu();
                    }
                }
            } else if (id == 21 && sel >= 0) { // rename
                std::wstring old = g_categories[sel];
                if (ShowInputDialog(hwnd, L"重命名分类", L"分类名称：", old, false, false, v) && !Trim(v).empty()) {
                    v = Trim(v);
                    g_categories[sel] = v;
                    for (auto& t : g_tabs) if (t.category == old) t.category = v;
                    if (g_filter == old) g_filter = v;
                    MarkDirty(); RefreshCatList(); RebuildMenu(); InvalidateRect(g_hwnd, nullptr, FALSE);
                }
            } else if (id == 22 && sel >= 0) { // delete
                std::wstring old = g_categories[sel];
                if (MessageBoxW(hwnd, (L"删除分类「" + old + L"」？该分类下的标签会变为无分类，标签本身不会删除。").c_str(),
                                L"确认", MB_YESNO | MB_ICONQUESTION) == IDYES) {
                    g_categories.erase(g_categories.begin() + sel);
                    for (auto& t : g_tabs) if (t.category == old) t.category = L"";
                    if (g_filter == old) g_filter.clear();
                    MarkDirty(); RefreshCatList(); RebuildMenu(); InvalidateRect(g_hwnd, nullptr, FALSE);
                }
            } else if (id == IDCANCEL || id == 23) {
                g_catMgrDone = true; DestroyWindow(hwnd);
            }
            return 0;
        }
        case WM_CLOSE: g_catMgrDone = true; DestroyWindow(hwnd); return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}
static void ShowCategoryManager() {
    int w = S(420), h = S(380);
    RECT pr; GetWindowRect(g_hwnd, &pr);
    HWND hwnd = CreateWindowExW(WS_EX_DLGMODALFRAME, L"WknCatMgr", L"管理分类",
        WS_POPUP | WS_CAPTION | WS_SYSMENU,
        pr.left + ((pr.right-pr.left)-w)/2, pr.top + ((pr.bottom-pr.top)-h)/2, w, h,
        g_hwnd, nullptr, g_inst, nullptr);
    auto mkCtl = [&](const wchar_t* cls, const wchar_t* text, DWORD style,
                     int cx, int cy, int cw, int ch, int id) {
        HWND c = CreateWindowExW(0, cls, text, WS_CHILD | WS_VISIBLE | style,
                                 cx, cy, cw, ch, hwnd, (HMENU)(INT_PTR)id, g_inst, nullptr);
        SendMessageW(c, WM_SETFONT, (WPARAM)g_fontUI, TRUE);
        return c;
    };
    g_catList = mkCtl(L"LISTBOX", L"", WS_BORDER | WS_VSCROLL | LBS_NOTIFY,
                      S(18), S(18), w - S(36), S(240), 19);
    RefreshCatList();
    mkCtl(L"BUTTON", L"新建", 0, S(18), S(272), S(88), S(34), 20);
    mkCtl(L"BUTTON", L"重命名", 0, S(114), S(272), S(88), S(34), 21);
    mkCtl(L"BUTTON", L"删除", 0, S(210), S(272), S(88), S(34), 22);
    mkCtl(L"BUTTON", L"关闭", BS_DEFPUSHBUTTON, w - S(106), S(272), S(88), S(34), 23);
    EnableWindow(g_hwnd, FALSE);
    ShowWindow(hwnd, SW_SHOW);
    g_catMgrDone = false;
    MSG msg;
    while (!g_catMgrDone && GetMessageW(&msg, nullptr, 0, 0) > 0) {
        if (!IsDialogMessageW(hwnd, &msg)) { TranslateMessage(&msg); DispatchMessageW(&msg); }
    }
    EnableWindow(g_hwnd, TRUE); SetForegroundWindow(g_hwnd);
}
// cross-tab search (modeless)
struct SearchHit { int tab; long pos; long len; };
static HWND g_searchWnd = nullptr, g_searchEdit = nullptr, g_searchList = nullptr, g_searchInfo = nullptr;
static std::vector<SearchHit> g_hits;
static void DoCrossSearch() {
    wchar_t buf[512]; GetWindowTextW(g_searchEdit, buf, 512);
    std::wstring q = buf;
    SendMessageW(g_searchList, LB_RESETCONTENT, 0, 0);
    g_hits.clear();
    if (q.empty()) { SetWindowTextW(g_searchInfo, L"输入关键词后点击搜索"); return; }
    SyncFromEditor();
    std::wstring ql = ToLowerW(q);
    int lockedSkipped = 0;
    for (int i = 0; i < (int)g_tabs.size() && g_hits.size() < 500; i++) {
        Tab& t = g_tabs[i];
        if (!t.unlocked) { lockedSkipped++; continue; }
        std::wstring norm = NormalizeForIndex(t.content);
        std::wstring hay = ToLowerW(norm);
        size_t pos = 0;
        while ((pos = hay.find(ql, pos)) != std::wstring::npos && g_hits.size() < 500) {
            int line = 1 + (int)std::count(norm.begin(), norm.begin() + pos, L'\n');
            size_t ls = norm.rfind(L'\n', pos);
            ls = (ls == std::wstring::npos) ? 0 : ls + 1;
            size_t le = norm.find(L'\n', pos);
            if (le == std::wstring::npos) le = norm.size();
            std::wstring snippet = Trim(norm.substr(ls, le - ls));
            if (snippet.size() > 90) snippet = snippet.substr(0, 90) + L"…";
            wchar_t head[256];
            wsprintfW(head, L"[%s] 第%d行：", t.title.c_str(), line);
            std::wstring item = std::wstring(head) + snippet;
            SendMessageW(g_searchList, LB_ADDSTRING, 0, (LPARAM)item.c_str());
            g_hits.push_back({i, (long)pos, (long)q.size()});
            pos += q.size();
        }
    }
    wchar_t info[256];
    wsprintfW(info, L"找到 %d 处%s，双击结果跳转", (int)g_hits.size(),
              lockedSkipped ? L"（已锁定的标签未搜索）" : L"");
    SetWindowTextW(g_searchInfo, info);
}
static LRESULT CALLBACK SearchWndProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_COMMAND: {
            int id = LOWORD(wp), code = HIWORD(wp);
            if (id == 30 || (id == 31 && code == EN_CHANGE && false)) DoCrossSearch();
            if (id == 32 && code == LBN_DBLCLK) {
                int sel = (int)SendMessageW(g_searchList, LB_GETCURSEL, 0, 0);
                if (sel >= 0 && sel < (int)g_hits.size()) {
                    auto hit = g_hits[sel];
                    SelectTab(hit.tab, false);
                    CHARRANGE r{hit.pos, hit.pos + hit.len};
                    SendMessageW(g_editor, EM_EXSETSEL, 0, (LPARAM)&r);
                    SendMessageW(g_editor, EM_SCROLLCARET, 0, 0);
                    SetFocus(g_editor);
                    InvalidateRect(g_hwnd, nullptr, FALSE);
                }
            }
            if (id == IDCANCEL) ShowWindow(hwnd, SW_HIDE);
            return 0;
        }
        case WM_CLOSE: ShowWindow(hwnd, SW_HIDE); return 0;
        case WM_DESTROY: g_searchWnd = nullptr; return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}
static void ShowCrossSearch() {
    if (g_searchWnd) { ShowWindow(g_searchWnd, SW_SHOW); SetForegroundWindow(g_searchWnd); SetFocus(g_searchEdit); return; }
    int w = S(680), h = S(440);
    RECT pr; GetWindowRect(g_hwnd, &pr);
    g_searchWnd = CreateWindowExW(0, L"WknSearch", L"跨标签搜索",
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
        pr.left + ((pr.right-pr.left)-w)/2, pr.top + S(80), w, h,
        g_hwnd, nullptr, g_inst, nullptr);
    auto mkCtl = [&](const wchar_t* cls, const wchar_t* text, DWORD style,
                     int cx, int cy, int cw, int ch, int id) {
        HWND c = CreateWindowExW(0, cls, text, WS_CHILD | WS_VISIBLE | style,
                                 cx, cy, cw, ch, g_searchWnd, (HMENU)(INT_PTR)id, g_inst, nullptr);
        SendMessageW(c, WM_SETFONT, (WPARAM)g_fontUI, TRUE);
        return c;
    };
    g_searchEdit = mkCtl(L"EDIT", L"", WS_BORDER | ES_AUTOHSCROLL, S(16), S(16), w - S(140), S(32), 31);
    mkCtl(L"BUTTON", L"搜索", BS_DEFPUSHBUTTON, w - S(112), S(16), S(88), S(32), 30);
    g_searchInfo = mkCtl(L"STATIC", L"输入关键词后点击搜索（或按回车）", 0, S(16), S(56), w - S(32), S(24), -1);
    g_searchList = mkCtl(L"LISTBOX", L"", WS_BORDER | WS_VSCROLL | WS_HSCROLL | LBS_NOTIFY,
                         S(16), S(84), w - S(32), h - S(140), 32);
    ShowWindow(g_searchWnd, SW_SHOW);
    SetFocus(g_searchEdit);
}

// ---------- tab operations ----------
static void LoadCurrentIntoEditor() {
    Tab* t = Cur();
    g_applyingText = true;
    g_hlTab = -1;  // text is reset below, highlight must re-apply
    SendMessageW(g_editor, WM_SETREDRAW, FALSE, 0);
    if (!t) { SetWindowTextW(g_editor, L""); }
    else if (t->unlocked) {
        SetWindowTextW(g_editor, t->content.c_str());
        SendMessageW(g_editor, EM_SETREADONLY, FALSE, 0);
        ShowWindow(g_unlockBtn, SW_HIDE);
    } else {
        std::wstring ph = L"\r\n\r\n    🔒 此标签已设置密码保护，内容已加密。\r\n\r\n    点击下方按钮或双击此处输入密码解锁。";
        SetWindowTextW(g_editor, ph.c_str());
        SendMessageW(g_editor, EM_SETREADONLY, TRUE, 0);
        ShowWindow(g_unlockBtn, SW_SHOW);
    }
    g_applyingText = false;
    g_editorReady = true;
    SendMessageW(g_editor, EM_EMPTYUNDOBUFFER, 0, 0);
    // Highlight now, still with redraw off, so the tab appears once in its
    // final colours instead of plain first and coloured 60ms later.
    if (t && t->unlocked) ApplyHighlight();
    SendMessageW(g_editor, WM_SETREDRAW, TRUE, 0);
    InvalidateRect(g_editor, nullptr, FALSE);
    UpdateTitleStatus();
    InvalidateRect(g_hwnd, &g_tabBarRect, FALSE);
    InvalidateRect(g_hwnd, &g_gutterRect, FALSE);
}
static bool PromptUnlockTab(int idx) {
    if (idx < 0 || idx >= (int)g_tabs.size()) return false;
    Tab& t = g_tabs[idx];
    if (t.unlocked) return true;
    for (int attempt = 0; attempt < 3; attempt++) {
        std::wstring pw;
        std::wstring label = L"标签「" + t.title + L"」已加密，请输入密码：";
        if (!ShowInputDialog(g_hwnd, L"解锁标签", label, L"", true, false, pw)) return false;
        std::string plain;
        if (DecryptBlob(pw, t.lockedBlob, plain)) {
            t.content = U8ToW(plain);
            t.password = pw;
            t.unlocked = true;
            t.lockedBlob.clear();
            if (idx == g_current) LoadCurrentIntoEditor();
            RebuildMenu();
            return true;
        }
        MessageBoxW(g_hwnd, L"密码不正确。", L"提示", MB_OK | MB_ICONWARNING);
    }
    return false;
}
static void SelectTab(int idx, bool promptIfLocked) {
    if (idx < 0 || idx >= (int)g_tabs.size()) return;
    SyncFromEditor();
    g_current = idx;
    LoadCurrentIntoEditor();
    RebuildMenu();
    if (promptIfLocked && !g_tabs[idx].unlocked) PromptUnlockTab(idx);
    SetFocus(g_editor);
}
static void NewTab(const std::wstring& title = L"", const std::wstring& content = L"",
                   const std::wstring& filePath = L"", int enc = ENC_UTF8) {
    SyncFromEditor();
    Tab t;
    if (title.empty()) {
        int n = 1;
        std::wstring base;
        do { base = L"无标题" + (n == 1 ? std::wstring(L"") : std::to_wstring(n)); n++; }
        while (std::any_of(g_tabs.begin(), g_tabs.end(), [&](const Tab& x){ return x.title == base; }));
        t.title = base;
    } else t.title = title;
    t.content = content; t.filePath = filePath; t.encoding = enc;
    if (!g_filter.empty()) t.category = g_filter;
    g_tabs.push_back(std::move(t));
    g_current = (int)g_tabs.size() - 1;
    LoadCurrentIntoEditor(); RebuildMenu(); MarkDirty();
    SetFocus(g_editor);
}
static void CloseTab(int idx) {
    if (idx < 0 || idx >= (int)g_tabs.size()) return;
    if (g_tabs.size() == 1) {
        MessageBoxW(g_hwnd, L"至少保留一个标签。", L"提示", MB_OK | MB_ICONINFORMATION);
        return;
    }
    SyncFromEditor();
    std::wstring msg = L"关闭标签「" + g_tabs[idx].title + L"」？内容将从记事本中删除。";
    if (MessageBoxW(g_hwnd, msg.c_str(), L"确认关闭", MB_YESNO | MB_ICONQUESTION) != IDYES) return;
    g_closedTabs.push_back(g_tabs[idx]);
    if (g_closedTabs.size() > 20) g_closedTabs.erase(g_closedTabs.begin());
    g_tabs.erase(g_tabs.begin() + idx);
    if (idx < g_current) g_current--;
    if (g_current >= (int)g_tabs.size()) g_current = (int)g_tabs.size() - 1;
    if (g_current < 0) g_current = 0;
    // if current not in filter, jump to first visible
    auto vis = VisibleTabs();
    if (!vis.empty() && std::find(vis.begin(), vis.end(), g_current) == vis.end()) g_current = vis[0];
    LoadCurrentIntoEditor(); RebuildMenu(); MarkDirty();
}
static void RestoreClosedTab() {
    if (g_closedTabs.empty()) {
        MessageBoxW(g_hwnd, L"没有最近关闭的标签。", L"提示", MB_OK | MB_ICONINFORMATION);
        return;
    }
    SyncFromEditor();
    Tab t = g_closedTabs.back(); g_closedTabs.pop_back();
    g_tabs.push_back(std::move(t));
    g_current = (int)g_tabs.size() - 1;
    if (!g_filter.empty() && g_tabs[g_current].category != g_filter) g_filter.clear();
    LoadCurrentIntoEditor(); RebuildMenu(); MarkDirty();
}
static void TogglePinTab(int idx) {
    if (idx < 0 || idx >= (int)g_tabs.size()) return;
    SyncFromEditor();
    Tab t = g_tabs[idx];
    t.pinned = !t.pinned;
    g_tabs.erase(g_tabs.begin() + idx);
    int pos = 0;
    while (pos < (int)g_tabs.size() && g_tabs[pos].pinned) pos++;
    g_tabs.insert(g_tabs.begin() + pos, std::move(t));
    g_current = pos;
    LoadCurrentIntoEditor(); RebuildMenu(); MarkDirty();
    InvalidateRect(g_hwnd, nullptr, FALSE);
}
static void SetRemindTab(int idx) {
    if (idx < 0 || idx >= (int)g_tabs.size()) return;
    std::wstring v;
    if (!ShowInputDialog(g_hwnd, L"到期提醒",
            L"提醒日期（YYYY-MM-DD，留空清除）：", g_tabs[idx].remind, false, false, v)) return;
    v = Trim(v);
    if (!v.empty() && (v.size() != 10 || v[4] != L'-' || v[7] != L'-')) {
        MessageBoxW(g_hwnd, L"日期格式应为 YYYY-MM-DD，例如 2027-01-31。", L"提示", MB_OK | MB_ICONWARNING);
        return;
    }
    g_tabs[idx].remind = v;
    MarkDirty();
    MessageBoxW(g_hwnd, v.empty() ? L"已清除提醒。" : L"提醒已设置，到期当天打开记事本会弹窗提醒。",
                L"到期提醒", MB_OK | MB_ICONINFORMATION);
}
static void CheckReminders() {
    SYSTEMTIME st; GetLocalTime(&st);
    wchar_t today[16];
    wsprintfW(today, L"%04d-%02d-%02d", st.wYear, st.wMonth, st.wDay);
    std::wstring msg;
    for (auto& t : g_tabs)
        if (!t.remind.empty() && t.remind <= today)
            msg += L"· " + t.title + L"（" + t.remind + L"）\r\n";
    if (!msg.empty())
        MessageBoxW(g_hwnd, (L"以下标签已到期：\r\n" + msg).c_str(),
                    L"到期提醒", MB_OK | MB_ICONWARNING);
}
static void RenameTab(int idx) {
    if (idx < 0 || idx >= (int)g_tabs.size()) return;
    std::wstring v;
    if (ShowInputDialog(g_hwnd, L"重命名标签", L"标签名称：", g_tabs[idx].title, false, false, v) && !Trim(v).empty()) {
        g_tabs[idx].title = Trim(v);
        UpdateTitleStatus(); InvalidateRect(g_hwnd, nullptr, FALSE); MarkDirty();
    }
}
static void TabContextMenu(int idx, POINT pt) {
    HMENU m = CreatePopupMenu();
    AppendMenuW(m, MF_STRING, ID_RENAME_TAB, L"重命名标签");
    AppendMenuW(m, MF_STRING, ID_DUP_TAB, L"复制标签");
    AppendMenuW(m, MF_STRING, ID_PIN_TAB, g_tabs[idx].pinned ? L"取消置顶" : L"置顶标签");
    AppendMenuW(m, MF_STRING, ID_SET_REMIND,
                g_tabs[idx].remind.empty() ? L"设置到期提醒…" : L"修改到期提醒…");
    AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
    HMENU cat = CreatePopupMenu();
    AppendMenuW(cat, MF_STRING | (g_tabs[idx].category.empty() ? MF_CHECKED : 0), ID_CAT_ASSIGN_NONE, L"无分类");
    for (int i = 0; i < (int)g_categories.size(); i++)
        AppendMenuW(cat, MF_STRING | (g_tabs[idx].category == g_categories[i] ? MF_CHECKED : 0),
                    ID_CAT_ASSIGN_BASE + i, g_categories[i].c_str());
    AppendMenuW(cat, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(cat, MF_STRING, ID_CAT_ASSIGN_NEW, L"新建分类并归入…");
    AppendMenuW(m, MF_POPUP, (UINT_PTR)cat, L"归入分类");
    AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
    if (g_tabs[idx].hasPassword && g_tabs[idx].unlocked)
        AppendMenuW(m, MF_STRING, ID_SEC_TAB_LOCK, L"锁定此标签");
    if (g_tabs[idx].hasPassword && !g_tabs[idx].unlocked)
        AppendMenuW(m, MF_STRING, ID_SEC_TAB_UNLOCK, L"解锁此标签…");
    AppendMenuW(m, MF_STRING, ID_SEC_TAB_SET,
                g_tabs[idx].hasPassword ? L"修改标签密码…" : L"给此标签设置密码…");
    if (g_tabs[idx].hasPassword)
        AppendMenuW(m, MF_STRING, ID_SEC_TAB_CLEAR, L"取消标签密码");
    AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(m, MF_STRING, ID_CLOSE_TAB, L"关闭标签");
    TrackPopupMenu(m, TPM_RIGHTBUTTON, pt.x, pt.y, 0, g_hwnd, nullptr);
    DestroyMenu(m);
}

// ---------- menu ----------
static void RebuildMenu() {
    if (!g_hwnd) return;
    {
        // Rebuilding + SetMenu repaints the menu bar; skip when nothing
        // the menu shows has changed (common on tab switches).
        Tab* c = Cur();
        std::wstring sig = std::to_wstring(g_tabs.size()) + L"|" + g_filter + L"|" +
            std::to_wstring(g_closedTabs.empty()) + std::to_wstring(g_hasGlobalPassword) +
            std::to_wstring(g_dark) + std::to_wstring(g_accent) + L"|";
        for (auto& cat : g_categories) {
            int cnt = 0;
            for (auto& t : g_tabs) if (t.category == cat) cnt++;
            sig += cat + L":" + std::to_wstring(cnt) + L",";
        }
        if (c) sig += L"|" + c->category + L"|" + std::to_wstring(c->encoding) +
                      std::to_wstring(c->hasPassword) + std::to_wstring(c->unlocked);
        if (sig == g_menuSig && GetMenu(g_hwnd)) return;
        g_menuSig = sig;
    }
    HMENU bar = CreateMenu();
    HMENU file = CreatePopupMenu();
    AppendMenuW(file, MF_STRING, ID_NEW_TAB, L"新建标签\tCtrl+N");
    AppendMenuW(file, MF_STRING, ID_OPEN, L"导入文件...\tCtrl+O");
    AppendMenuW(file, MF_STRING, ID_EXPORT, L"导出文件...\tCtrl+Shift+S");
    AppendMenuW(file, MF_STRING, ID_EXPORT_ALL, L"导出全部标签...");
    AppendMenuW(file, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(file, MF_STRING, ID_BACKUP, L"备份数据...");
    AppendMenuW(file, MF_STRING, ID_RESTORE, L"恢复数据...");
    AppendMenuW(file, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(file, MF_STRING, ID_EXIT, L"退出");
    AppendMenuW(bar, MF_POPUP, (UINT_PTR)file, L"文件(F)");

    HMENU edit = CreatePopupMenu();
    AppendMenuW(edit, MF_STRING, ID_UNDO, L"撤销\tCtrl+Z");
    AppendMenuW(edit, MF_STRING, ID_REDO, L"重做\tCtrl+Y");
    AppendMenuW(edit, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(edit, MF_STRING, ID_CUT, L"剪切\tCtrl+X");
    AppendMenuW(edit, MF_STRING, ID_COPY, L"复制\tCtrl+C");
    AppendMenuW(edit, MF_STRING, ID_PASTE, L"粘贴\tCtrl+V");
    AppendMenuW(edit, MF_STRING, ID_DELETE, L"删除\tDel");
    AppendMenuW(edit, MF_STRING, ID_SELALL, L"全选\tCtrl+A");
    AppendMenuW(edit, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(edit, MF_STRING, ID_FIND, L"查找…\tCtrl+F");
    AppendMenuW(edit, MF_STRING, ID_REPLACE, L"替换…\tCtrl+H");
    AppendMenuW(edit, MF_STRING, ID_SEARCH_ALL, L"跨标签搜索…\tCtrl+Shift+F");
    AppendMenuW(bar, MF_POPUP, (UINT_PTR)edit, L"编辑(E)");

    HMENU tab = CreatePopupMenu();
    AppendMenuW(tab, MF_STRING, ID_NEW_TAB, L"新建标签\tCtrl+N");
    AppendMenuW(tab, MF_STRING, ID_RENAME_TAB, L"重命名标签\tF2");
    AppendMenuW(tab, MF_STRING, ID_DUP_TAB, L"复制标签");
    AppendMenuW(tab, MF_STRING, ID_CLOSE_TAB, L"关闭标签\tCtrl+W");
    AppendMenuW(tab, MF_STRING | (g_closedTabs.empty() ? MF_GRAYED : 0),
                ID_RESTORE_CLOSED, L"恢复关闭的标签\tCtrl+Shift+T");
    AppendMenuW(tab, MF_STRING, ID_PIN_TAB, L"置顶 / 取消置顶当前标签");
    AppendMenuW(tab, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(tab, MF_STRING, ID_TAB_LEFT, L"标签左移");
    AppendMenuW(tab, MF_STRING, ID_TAB_RIGHT, L"标签右移");
    AppendMenuW(tab, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(tab, MF_STRING, ID_SEARCH_ALL, L"跨标签搜索…\tCtrl+Shift+F");
    AppendMenuW(bar, MF_POPUP, (UINT_PTR)tab, L"标签(T)");

    HMENU cat = CreatePopupMenu();
    {
        wchar_t allLabel[64];
        wsprintfW(allLabel, L"全部标签 (%d)", (int)g_tabs.size());
        AppendMenuW(cat, MF_STRING | (g_filter.empty() ? MF_CHECKED : 0), ID_CAT_FILTER_ALL, allLabel);
    }
    for (int i = 0; i < (int)g_categories.size(); i++) {
        int cnt = 0;
        for (auto& t : g_tabs) if (t.category == g_categories[i]) cnt++;
        std::wstring label = g_categories[i] + L" (" + std::to_wstring(cnt) + L")";
        AppendMenuW(cat, MF_STRING | (g_filter == g_categories[i] ? MF_CHECKED : 0),
                    ID_CAT_FILTER_BASE + i, label.c_str());
    }
    AppendMenuW(cat, MF_SEPARATOR, 0, nullptr);
    HMENU assign = CreatePopupMenu();
    Tab* cur = Cur();
    AppendMenuW(assign, MF_STRING | (cur && cur->category.empty() ? MF_CHECKED : 0),
                ID_CAT_ASSIGN_NONE, L"无分类");
    for (int i = 0; i < (int)g_categories.size(); i++)
        AppendMenuW(assign, MF_STRING | (cur && cur->category == g_categories[i] ? MF_CHECKED : 0),
                    ID_CAT_ASSIGN_BASE + i, g_categories[i].c_str());
    AppendMenuW(assign, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(assign, MF_STRING, ID_CAT_ASSIGN_NEW, L"新建分类并归入…");
    AppendMenuW(cat, MF_POPUP, (UINT_PTR)assign, L"当前标签归入分类");
    AppendMenuW(cat, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(cat, MF_STRING, ID_CAT_NEW, L"新建分类…");
    AppendMenuW(cat, MF_STRING, ID_CAT_MANAGE, L"管理分类…");
    AppendMenuW(bar, MF_POPUP, (UINT_PTR)cat, L"分类(G)");

    HMENU enc = CreatePopupMenu();
    int ce = cur ? cur->encoding : ENC_UTF8;
    AppendMenuW(enc, MF_STRING | (ce == ENC_UTF8 ? MF_CHECKED : 0), ID_ENC_UTF8, L"UTF-8");
    AppendMenuW(enc, MF_STRING | (ce == ENC_GBK ? MF_CHECKED : 0), ID_ENC_GBK, L"GBK（ANSI）");
    AppendMenuW(enc, MF_STRING | (ce == ENC_UTF16LE ? MF_CHECKED : 0), ID_ENC_UTF16LE, L"UTF-16 LE");
    AppendMenuW(enc, MF_STRING | (ce == ENC_UTF16BE ? MF_CHECKED : 0), ID_ENC_UTF16BE, L"UTF-16 BE");
    AppendMenuW(bar, MF_POPUP, (UINT_PTR)enc, L"编码(C)");

    HMENU sec = CreatePopupMenu();
    AppendMenuW(sec, MF_STRING, ID_SEC_GLOBAL_SET,
                g_hasGlobalPassword ? L"修改全局密码…" : L"设置全局密码…");
    if (g_hasGlobalPassword) {
        AppendMenuW(sec, MF_STRING, ID_SEC_GLOBAL_CLEAR, L"取消全局密码");
        AppendMenuW(sec, MF_STRING, ID_SEC_LOCK_ALL, L"立即锁定（全局）");
    }
    AppendMenuW(sec, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(sec, MF_STRING, ID_SEC_TAB_SET,
                (cur && cur->hasPassword) ? L"修改当前标签密码…" : L"给当前标签设置密码…");
    if (cur && cur->hasPassword) {
        AppendMenuW(sec, MF_STRING, ID_SEC_TAB_CLEAR, L"取消当前标签密码");
        if (cur->unlocked) AppendMenuW(sec, MF_STRING, ID_SEC_TAB_LOCK, L"锁定当前标签");
        else AppendMenuW(sec, MF_STRING, ID_SEC_TAB_UNLOCK, L"解锁当前标签…");
    }
    AppendMenuW(bar, MF_POPUP, (UINT_PTR)sec, L"安全(S)");

    HMENU theme = CreatePopupMenu();
    AppendMenuW(theme, MF_STRING | (!g_dark ? MF_CHECKED : 0), ID_THEME_LIGHT, L"浅色");
    AppendMenuW(theme, MF_STRING | (g_dark ? MF_CHECKED : 0), ID_THEME_DARK, L"深色");
    AppendMenuW(theme, MF_SEPARATOR, 0, nullptr);
    {
        const wchar_t* names[] = {L"主色：青", L"主色：橙红", L"主色：蓝",
                                  L"主色：紫", L"主色：粉"};
        for (int i = 0; i < 5; i++)
            AppendMenuW(theme, MF_STRING | (g_accent == i ? MF_CHECKED : 0),
                        ID_ACCENT_BASE + i, names[i]);
    }
#ifndef DJ_VARIANT_B
    AppendMenuW(bar, MF_POPUP, (UINT_PTR)theme, L"主题(V)");
#endif

    HMENU help = CreatePopupMenu();
    AppendMenuW(help, MF_STRING, ID_WELCOME, L"欢迎与使用说明");
    AppendMenuW(help, MF_STRING, ID_CHECK_UPDATE, L"检查更新");
    AppendMenuW(help, MF_STRING, ID_SET_UPDATE_URL, L"设置更新地址...");
    AppendMenuW(help, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(help, MF_STRING, ID_ABOUT, L"关于Dj记事本");
    AppendMenuW(bar, MF_POPUP, (UINT_PTR)help, L"帮助(H)");

    HMENU old = GetMenu(g_hwnd);
    SetMenu(g_hwnd, bar);
    if (old) DestroyMenu(old);
    DrawMenuBar(g_hwnd);
}


// ---- deflate (fixed Huffman + LZ77) for PDF FlateDecode, zlib wrapper ----
struct BitWriter {
    std::string out; uint32_t bitbuf = 0; int bitcnt = 0;
    void bits(uint32_t v, int n) {
        bitbuf |= v << bitcnt; bitcnt += n;
        while (bitcnt >= 8) { out += (char)(bitbuf & 0xFF); bitbuf >>= 8; bitcnt -= 8; }
    }
    void code(uint32_t c, int n) {  // Huffman codes are written MSB-first
        uint32_t r = 0;
        for (int i = 0; i < n; i++) { r = (r << 1) | (c & 1); c >>= 1; }
        bits(r, n);
    }
    void finish() { if (bitcnt > 0) { out += (char)(bitbuf & 0xFF); bitbuf = 0; bitcnt = 0; } }
};
static void DeflateFixedLit(BitWriter& bw, int sym) {
    if (sym < 144) bw.code(0x30 + sym, 8);
    else if (sym < 256) bw.code(0x190 + (sym - 144), 9);
    else if (sym < 280) bw.code(sym - 256, 7);
    else bw.code(0xC0 + (sym - 280), 8);
}
static std::string ZlibCompress(const std::string& data) {
    static const int lenBase[] = {3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258};
    static const int lenExtra[] = {0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0};
    static const int distBase[] = {1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577};
    static const int distExtra[] = {0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13};
    BitWriter bw;
    bw.bits(1, 1);  // BFINAL
    bw.bits(1, 2);  // BTYPE=fixed
    const int HSIZE = 1 << 15;
    std::vector<int> head(HSIZE, -1), prev(data.size(), -1);
    auto hash3 = [&](size_t i) {
        uint32_t v = ((uint8_t)data[i] << 16) | ((uint8_t)data[i+1] << 8) | (uint8_t)data[i+2];
        return (int)((v * 2654435761u) >> 17) & (HSIZE - 1);
    };
    size_t i = 0, n = data.size();
    while (i < n) {
        int bestLen = 0, bestDist = 0;
        if (i + 2 < n) {
            int h = hash3(i);
            int cand = head[h];
            int tries = 0;
            while (cand >= 0 && i - cand <= 32768 && tries < 64) {
                size_t maxLen = std::min<size_t>(258, n - i);
                size_t len = 0;
                while (len < maxLen && data[cand + len] == data[i + len]) len++;
                if (len >= 3 && (int)len > bestLen) { bestLen = (int)len; bestDist = (int)(i - cand); if (len >= 258) break; }
                cand = prev[cand]; tries++;
            }
            prev[i] = head[h]; head[h] = (int)i;
        }
        if (bestLen >= 3) {
            int li = 28;
            while (li > 0 && lenBase[li] > bestLen) li--;
            DeflateFixedLit(bw, 257 + li);
            if (lenExtra[li]) bw.bits(bestLen - lenBase[li], lenExtra[li]);
            int di = 29;
            while (di > 0 && distBase[di] > bestDist) di--;
            bw.code(di, 5);
            if (distExtra[di]) bw.bits(bestDist - distBase[di], distExtra[di]);
            // insert intermediate positions
            for (size_t k = i + 1; k < i + bestLen && k + 2 < n; k++) {
                int h = hash3(k); prev[k] = head[h]; head[h] = (int)k;
            }
            i += bestLen;
        } else {
            DeflateFixedLit(bw, (uint8_t)data[i]);
            i++;
        }
    }
    DeflateFixedLit(bw, 256);
    bw.finish();
    uint32_t a = 1, b = 0;
    for (uint8_t c : data) { a = (a + c) % 65521; b = (b + a) % 65521; }
    std::string out = "\x78\xDA";
    out += bw.out;
    uint32_t adler = (b << 16) | a;
    out += (char)(adler >> 24); out += (char)(adler >> 16);
    out += (char)(adler >> 8); out += (char)adler;
    return out;
}
// ---- minimal PDF (A4, CJK standard font STSong-Light, compressed streams) ----
static std::string PdfHexText(const std::wstring& w) {
    std::string out = "<";
    char buf[8];
    for (wchar_t c : w) {
        if (c == L'\r' || c == L'\n') continue;
        wsprintfA(buf, "%04X", (unsigned)(uint16_t)c);
        out += buf;
    }
    out += ">";
    return out;
}
static double CharWidthPt(wchar_t c, double fontSize) {
    if (c == L'\t') return fontSize * 2;
    if (c < 0x80) return fontSize * 0.5;
    if (c >= 0xFF61 && c <= 0xFFDC) return fontSize * 0.5;
    return fontSize;
}
static std::string BuildPdf(const std::wstring& title, const std::wstring& content) {
    const double pageW = 595, pageH = 842, margin = 48, fontSize = 11, leading = 16;
    const double usable = pageW - margin * 2;
    // wrap lines
    std::vector<std::wstring> lines;
    std::wstring cur;
    double curW = 0;
    auto flush = [&]() { lines.push_back(cur); cur.clear(); curW = 0; };
    for (size_t i = 0; i < content.size(); i++) {
        wchar_t c = content[i];
        if (c == L'\r') continue;
        if (c == L'\n') { flush(); continue; }
        double w = CharWidthPt(c, fontSize);
        if (curW + w > usable && !cur.empty()) flush();
        cur += c; curW += w;
    }
    flush();
    int perPage = (int)((pageH - margin * 2 - 40) / leading);
    int pages = std::max(1, (int)((lines.size() + perPage - 1) / perPage));
    // objects: 1 catalog, 2 pages, 3 font, 4 descendant font, then per page: page+content
    std::vector<std::string> objs;
    objs.push_back("<< /Type /Catalog /Pages 2 0 R >>");
    std::string kids;
    for (int p = 0; p < pages; p++) {
        char b[32]; wsprintfA(b, "%d 0 R ", 5 + p * 2); kids += b;
    }
    char buf[512];
    wsprintfA(buf, "<< /Type /Pages /Kids [%s] /Count %d >>", kids.c_str(), pages);
    objs.push_back(buf);
    objs.push_back("<< /Type /Font /Subtype /Type0 /BaseFont /STSong-Light "
                   "/Encoding /UniGB-UCS2-H /DescendantFonts [4 0 R] >>");
    objs.push_back("<< /Type /Font /Subtype /CIDFontType0 /BaseFont /STSong-Light "
                   "/CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) /Supplement 2 >> /DW 1000 >>");
    for (int p = 0; p < pages; p++) {
        int contentObj = 6 + p * 2;
        wsprintfA(buf, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] "
                       "/Resources << /Font << /F1 3 0 R >> >> /Contents %d 0 R >>", contentObj);
        objs.push_back(buf);
        std::string cs;
        double y = pageH - margin;
        if (p == 0) {
            cs += "BT /F1 16 Tf 48 " + std::to_string((int)y) + " Td " + PdfHexText(title) + " Tj ET\n";
            y -= 32;
        }
        cs += "BT /F1 11 Tf " + std::to_string((int)leading) + " TL 48 " +
              std::to_string((int)y) + " Td\n";
        int start = p * perPage;
        int end = std::min((int)lines.size(), start + perPage);
        for (int li = start; li < end; li++) {
            if (!lines[li].empty()) cs += PdfHexText(lines[li]) + " Tj\n";
            cs += "T*\n";
        }
        cs += "ET\n";
        std::string comp = ZlibCompress(cs);
        std::string obj;
        wsprintfA(buf, "<< /Length %d /Filter /FlateDecode >>\nstream\n", (int)comp.size());
        obj = buf + comp + "\nendstream";
        objs.push_back(obj);
    }
    std::string pdf = "%PDF-1.4\n%\xE2\xE3\xCF\xD3\n";
    std::vector<size_t> offsets;
    for (size_t i = 0; i < objs.size(); i++) {
        offsets.push_back(pdf.size());
        pdf += std::to_string(i + 1) + " 0 obj\n" + objs[i] + "\nendobj\n";
    }
    size_t xref = pdf.size();
    pdf += "xref\n0 " + std::to_string(objs.size() + 1) + "\n";
    pdf += "0000000000 65535 f \n";
    for (size_t off : offsets) {
        char b[32]; wsprintfA(b, "%010d 00000 n \n", (int)off); pdf += b;
    }
    pdf += "trailer\n<< /Size " + std::to_string(objs.size() + 1) + " /Root 1 0 R >>\n";
    pdf += "startxref\n" + std::to_string(xref) + "\n%%EOF\n";
    return pdf;
}

// ---------- Excel .xlsx import (zip + inflate + xml, no third-party libs) ----------
struct BitReader {
    const uint8_t* p; const uint8_t* end; uint32_t bitbuf = 0; int bitcnt = 0;
    int Bits(int need) {
        while (bitcnt < need) {
            if (p >= end) return -1;
            bitbuf |= (uint32_t)(*p++) << bitcnt; bitcnt += 8;
        }
        int v = (int)(bitbuf & ((1u << need) - 1));
        bitbuf >>= need; bitcnt -= need; return v;
    }
};
struct Huffman {
    int counts[16] = {0};
    std::vector<int> symbols;
    bool Build(const uint8_t* lengths, int n) {
        for (int i = 0; i < n; i++) counts[lengths[i]]++;
        if (counts[0] == n) return false;
        int left = 1;
        for (int len = 1; len < 16; len++) {
            left <<= 1; left -= counts[len];
            if (left < 0) return false;
        }
        int offs[16] = {0};
        for (int len = 1; len < 15; len++) offs[len + 1] = offs[len] + counts[len];
        symbols.assign(n, 0);
        for (int i = 0; i < n; i++)
            if (lengths[i]) symbols[offs[lengths[i]]++] = i;
        return true;
    }
    int Decode(BitReader& br) const {
        int code = 0, first = 0, index = 0;
        for (int len = 1; len < 16; len++) {
            int b = br.Bits(1); if (b < 0) return -1;
            code |= b;
            int count = counts[len];
            if (code - count < first) return symbols[index + (code - first)];
            index += count; first = (first + count) << 1; code <<= 1;
        }
        return -1;
    }
};
static bool InflateRaw(const uint8_t* src, size_t srcLen, std::string& out, size_t expect) {
    static const int lenBase[] = {3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258};
    static const int lenExtra[] = {0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0};
    static const int distBase[] = {1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577};
    static const int distExtra[] = {0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13};
    BitReader br{src, src + srcLen};
    out.clear(); out.reserve(expect);
    for (;;) {
        int bfinal = br.Bits(1), btype = br.Bits(2);
        if (bfinal < 0 || btype < 0 || btype == 3) return false;
        if (btype == 0) {
            br.bitbuf = 0; br.bitcnt = 0;
            if (br.end - br.p < 4) return false;
            int len = br.p[0] | (br.p[1] << 8);
            br.p += 4;
            if (br.end - br.p < len) return false;
            out.append((const char*)br.p, len); br.p += len;
        } else {
            Huffman lit, dist;
            if (btype == 1) {
                uint8_t ll[288], dd[32];
                for (int i = 0; i < 144; i++) ll[i] = 8;
                for (int i = 144; i < 256; i++) ll[i] = 9;
                for (int i = 256; i < 280; i++) ll[i] = 7;
                for (int i = 280; i < 288; i++) ll[i] = 8;
                for (int i = 0; i < 32; i++) dd[i] = 5;
                if (!lit.Build(ll, 288) || !dist.Build(dd, 32)) return false;
            } else {
                int hlit = br.Bits(5), hdist = br.Bits(5), hclen = br.Bits(4);
                if (hlit < 0 || hdist < 0 || hclen < 0) return false;
                hlit += 257; hdist += 1; hclen += 4;
                static const int order[] = {16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15};
                uint8_t cl[19] = {0};
                for (int i = 0; i < hclen; i++) {
                    int v = br.Bits(3); if (v < 0) return false;
                    cl[order[i]] = (uint8_t)v;
                }
                Huffman ch;
                if (!ch.Build(cl, 19)) return false;
                uint8_t lengths[288 + 32] = {0};
                int total = hlit + hdist;
                for (int i = 0; i < total;) {
                    int sym = ch.Decode(br);
                    if (sym < 0) return false;
                    if (sym < 16) lengths[i++] = (uint8_t)sym;
                    else if (sym == 16) {
                        if (i == 0) return false;
                        int prev = lengths[i - 1], rep = 3 + br.Bits(2);
                        if (rep < 3 || i + rep > total) return false;
                        while (rep--) lengths[i++] = (uint8_t)prev;
                    } else if (sym == 17) {
                        int rep = 3 + br.Bits(3);
                        if (rep < 3 || i + rep > total) return false;
                        i += rep;
                    } else {
                        int rep = 11 + br.Bits(7);
                        if (rep < 11 || i + rep > total) return false;
                        i += rep;
                    }
                }
                if (!lit.Build(lengths, hlit) || !dist.Build(lengths + hlit, hdist)) return false;
            }
            for (;;) {
                int sym = lit.Decode(br);
                if (sym < 0) return false;
                if (sym < 256) out += (char)sym;
                else if (sym == 256) break;
                else {
                    sym -= 257;
                    if (sym >= 29) return false;
                    int len = lenBase[sym] + (lenExtra[sym] ? br.Bits(lenExtra[sym]) : 0);
                    int dsym = dist.Decode(br);
                    if (dsym < 0 || dsym >= 30) return false;
                    int d = distBase[dsym] + (distExtra[dsym] ? br.Bits(distExtra[dsym]) : 0);
                    if (d < 1 || (size_t)d > out.size()) return false;
                    size_t from = out.size() - d;
                    for (int i = 0; i < len; i++) out += out[from + i];
                }
                if (out.size() > 256u * 1024 * 1024) return false;
            }
        }
        if (bfinal) break;
    }
    return true;
}
static bool ZipExtract(const std::string& zip, const std::string& name, std::string& out) {
    auto u16 = [&](size_t o) { return (uint32_t)(uint8_t)zip[o] | ((uint32_t)(uint8_t)zip[o + 1] << 8); };
    auto u32 = [&](size_t o) { return u16(o) | (u16(o + 2) << 16); };
    if (zip.size() < 22) return false;
    size_t eocd = std::string::npos;
    for (size_t i = zip.size() - 22;; i--) {
        if (u32(i) == 0x06054b50) { eocd = i; break; }
        if (i == 0) break;
    }
    if (eocd == std::string::npos) return false;
    uint32_t count = u16(eocd + 10);
    size_t pos = u32(eocd + 16);
    for (uint32_t i = 0; i < count; i++) {
        if (pos + 46 > zip.size() || u32(pos) != 0x02014b50) return false;
        uint32_t method = u16(pos + 10);
        uint32_t compSize = u32(pos + 20), rawSize = u32(pos + 24);
        uint32_t nameLen = u16(pos + 28), extraLen = u16(pos + 30), commentLen = u16(pos + 32);
        uint32_t localOff = u32(pos + 42);
        std::string entry = zip.substr(pos + 46, nameLen);
        if (entry == name) {
            if (localOff + 30 > zip.size() || u32(localOff) != 0x04034b50) return false;
            size_t dataOff = localOff + 30 + u16(localOff + 26) + u16(localOff + 28);
            if (dataOff + compSize > zip.size()) return false;
            if (method == 0) { out = zip.substr(dataOff, compSize); return true; }
            if (method == 8)
                return InflateRaw((const uint8_t*)zip.data() + dataOff, compSize, out, rawSize);
            return false;
        }
        pos += 46 + nameLen + extraLen + commentLen;
    }
    return false;
}
static std::wstring XmlUnescape(const std::string& s) {
    std::string o; o.reserve(s.size());
    for (size_t i = 0; i < s.size(); i++) {
        if (s[i] == '&') {
            size_t semi = s.find(';', i);
            if (semi != std::string::npos && semi - i < 12) {
                std::string e = s.substr(i + 1, semi - i - 1);
                if (e == "amp") { o += '&'; i = semi; continue; }
                if (e == "lt") { o += '<'; i = semi; continue; }
                if (e == "gt") { o += '>'; i = semi; continue; }
                if (e == "quot") { o += '"'; i = semi; continue; }
                if (e == "apos") { o += '\''; i = semi; continue; }
                if (e.size() > 1 && e[0] == '#') {
                    int cp = (e[1] == 'x' || e[1] == 'X')
                        ? (int)strtol(e.c_str() + 2, nullptr, 16)
                        : atoi(e.c_str() + 1);
                    if (cp > 0 && cp < 0x110000) {
                        char buf[8]; int n = 0;
                        if (cp < 0x80) buf[n++] = (char)cp;
                        else if (cp < 0x800) { buf[n++] = (char)(0xC0 | (cp >> 6)); buf[n++] = (char)(0x80 | (cp & 63)); }
                        else if (cp < 0x10000) { buf[n++] = (char)(0xE0 | (cp >> 12)); buf[n++] = (char)(0x80 | ((cp >> 6) & 63)); buf[n++] = (char)(0x80 | (cp & 63)); }
                        else { buf[n++] = (char)(0xF0 | (cp >> 18)); buf[n++] = (char)(0x80 | ((cp >> 12) & 63)); buf[n++] = (char)(0x80 | ((cp >> 6) & 63)); buf[n++] = (char)(0x80 | (cp & 63)); }
                        o.append(buf, n); i = semi; continue;
                    }
                }
            }
        }
        o += s[i];
    }
    return U8ToW(o);
}
static std::wstring XmlAttr(const std::string& tag, const char* attr) {
    std::string key = std::string(attr) + "=\"";
    size_t p = tag.find(key);
    if (p == std::string::npos) return L"";
    p += key.size();
    size_t e = tag.find('"', p);
    if (e == std::string::npos) return L"";
    return XmlUnescape(tag.substr(p, e - p));
}
static std::wstring XmlInnerText(const std::string& xml, size_t from, size_t to, const char* tagName) {
    // concatenate all <t>...</t> (or given tag) text in range
    std::wstring out;
    std::string open = std::string("<") + tagName;
    std::string close = std::string("</") + tagName + ">";
    size_t p = from;
    while (p < to) {
        size_t a = xml.find(open, p);
        if (a == std::string::npos || a >= to) break;
        size_t gt = xml.find('>', a);
        if (gt == std::string::npos || gt >= to) break;
        if (gt > a && xml[gt - 1] == '/') { p = gt + 1; continue; }
        size_t b = xml.find(close, gt);
        if (b == std::string::npos || b > to) break;
        out += XmlUnescape(xml.substr(gt + 1, b - gt - 1));
        p = b + close.size();
    }
    return out;
}
static bool ImportXlsx(const std::string& bytes, const std::wstring& fileTitle) {
    std::string workbook;
    if (!ZipExtract(bytes, "xl/workbook.xml", workbook)) return false;
    std::vector<std::wstring> shared;
    std::string ss;
    if (ZipExtract(bytes, "xl/sharedStrings.xml", ss)) {
        size_t p = 0;
        while (true) {
            size_t a = ss.find("<si>", p);
            size_t a2 = ss.find("<si ", p);
            if (a2 < a) a = a2;
            if (a == std::string::npos) break;
            size_t b = ss.find("</si>", a);
            if (b == std::string::npos) break;
            shared.push_back(XmlInnerText(ss, a, b, "t"));
            p = b + 5;
        }
    }
    // sheet names in order
    std::vector<std::wstring> sheetNames;
    size_t p = 0;
    while (true) {
        size_t a = workbook.find("<sheet ", p);
        if (a == std::string::npos) break;
        size_t gt = workbook.find('>', a);
        if (gt == std::string::npos) break;
        sheetNames.push_back(XmlAttr(workbook.substr(a, gt - a), "name"));
        p = gt + 1;
    }
    if (sheetNames.empty()) sheetNames.push_back(L"Sheet1");
    int imported = 0;
    for (size_t si = 0; si < sheetNames.size(); si++) {
        std::string sheet;
        std::string entry = "xl/worksheets/sheet" + std::to_string(si + 1) + ".xml";
        if (!ZipExtract(bytes, entry, sheet)) continue;
        std::wstring text;
        size_t rp = 0;
        while (true) {
            size_t ra = sheet.find("<row", rp);
            if (ra == std::string::npos) break;
            size_t rgt = sheet.find('>', ra);
            if (rgt == std::string::npos) break;
            size_t rb = sheet.find("</row>", rgt);
            size_t rowEnd = (rb == std::string::npos) ? sheet.size() : rb;
            std::wstring line;
            int col = 0;
            size_t cp = rgt;
            while (true) {
                size_t ca = sheet.find("<c ", cp);
                size_t ca2 = sheet.find("<c>", cp);
                if (ca2 < ca) ca = ca2;
                if (ca == std::string::npos || ca >= rowEnd) break;
                size_t cgt = sheet.find('>', ca);
                if (cgt == std::string::npos || cgt > rowEnd) break;
                std::string ctag = sheet.substr(ca, cgt - ca);
                std::wstring ref = XmlAttr(ctag, "r");
                std::wstring type = XmlAttr(ctag, "t");
                int cellCol = 0;
                for (wchar_t ch : ref) {
                    if (ch >= L'A' && ch <= L'Z') cellCol = cellCol * 26 + (ch - L'A' + 1);
                    else break;
                }
                if (cellCol > 0) {
                    while (col < cellCol - 1) { line += L"\t"; col++; }
                }
                std::wstring val;
                if (!(cgt > ca && sheet[cgt - 1] == '/')) {
                    size_t cb = sheet.find("</c>", cgt);
                    if (cb == std::string::npos || cb > rowEnd) cb = rowEnd;
                    if (type == L"inlineStr") {
                        val = XmlInnerText(sheet, cgt, cb, "t");
                    } else {
                        val = XmlInnerText(sheet, cgt, cb, "v");
                        if (type == L"s" && !val.empty()) {
                            int idx = _wtoi(val.c_str());
                            val = (idx >= 0 && idx < (int)shared.size()) ? shared[idx] : L"";
                        }
                    }
                    cp = cb + 4;
                } else cp = cgt + 1;
                if (col > 0 || !line.empty()) line += L"\t";
                line += val;
                col++;
            }
            text += line + L"\r\n";
            rp = (rb == std::string::npos) ? sheet.size() : rb + 6;
        }
        std::wstring title = sheetNames[si].empty() ? fileTitle : sheetNames[si];
        NewTab(title, text, L"", ENC_UTF8);
        imported++;
    }
    return imported > 0;
}

// ---------- commands ----------
static void DoOpenFile() {
    wchar_t path[MAX_PATH] = L"";
    OPENFILENAMEW ofn{}; ofn.lStructSize = sizeof(ofn);
    ofn.hwndOwner = g_hwnd;
    ofn.lpstrFilter = L"文本/Excel (*.txt;*.md;*.log;*.ini;*.json;*.xml;*.csv;*.xlsx)\0*.txt;*.md;*.log;*.ini;*.json;*.xml;*.csv;*.xlsx\0Excel (*.xlsx)\0*.xlsx\0所有文件 (*.*)\0*.*\0";
    ofn.lpstrFile = path; ofn.nMaxFile = MAX_PATH;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    ofn.lpstrTitle = L"打开文件";
    if (!GetOpenFileNameW(&ofn)) return;
    std::string bytes;
    if (!ReadFileBytes(path, bytes)) {
        MessageBoxW(g_hwnd, L"打开文件失败。", L"提示", MB_OK | MB_ICONERROR); return;
    }
    {
        std::wstring low = ToLowerW(path);
        if (low.size() > 5 && low.compare(low.size() - 5, 5, L".xlsx") == 0) {
            std::wstring fn = path;
            size_t slash = fn.find_last_of(L"\\/");
            if (slash != std::wstring::npos) fn = fn.substr(slash + 1);
            size_t dot = fn.find_last_of(L'.');
            if (dot != std::wstring::npos) fn = fn.substr(0, dot);
            if (!ImportXlsx(bytes, fn))
                MessageBoxW(g_hwnd, L"Excel 文件导入失败（仅支持 .xlsx）。", L"提示", MB_OK | MB_ICONERROR);
            return;
        }
    }
    int enc; std::wstring text = DecodeBytes(bytes, enc);
    // normalize line endings to CRLF for RichEdit
    std::wstring norm; norm.reserve(text.size());
    for (size_t i = 0; i < text.size(); i++) {
        if (text[i] == L'\r' && i + 1 < text.size() && text[i+1] == L'\n') { norm += L"\r\n"; i++; }
        else if (text[i] == L'\n' || text[i] == L'\r') norm += L"\r\n";
        else norm += text[i];
    }
    std::wstring fn = path;
    size_t slash = fn.find_last_of(L"\\/");
    if (slash != std::wstring::npos) fn = fn.substr(slash + 1);
    size_t dot = fn.find_last_of(L'.');
    if (dot != std::wstring::npos) fn = fn.substr(0, dot);
    NewTab(fn, norm, path, enc);
}
static void DoExport() {
    Tab* t = Cur(); if (!t) return;
    if (!t->unlocked) { MessageBoxW(g_hwnd, L"当前标签已锁定，请先解锁再导出。", L"提示", MB_OK | MB_ICONINFORMATION); return; }
    SyncFromEditor();
    wchar_t path[MAX_PATH] = L"";
    wcscpy_s(path, (t->title + L".txt").c_str());
    OPENFILENAMEW ofn{}; ofn.lStructSize = sizeof(ofn);
    ofn.hwndOwner = g_hwnd;
    ofn.lpstrFilter = L"TXT 文本文件 (*.txt)\0*.txt\0PDF 文件 (*.pdf)\0*.pdf\0";
    ofn.lpstrFile = path; ofn.nMaxFile = MAX_PATH;
    ofn.lpstrDefExt = L"txt";
    ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    ofn.lpstrTitle = L"导出文件";
    if (!GetSaveFileNameW(&ofn)) return;
    std::wstring p = path;
    std::wstring lower = ToLowerW(p);
    bool pdf = (ofn.nFilterIndex == 2) ||
               (lower.size() > 4 && lower.compare(lower.size() - 4, 4, L".pdf") == 0);
    std::string bytes = pdf ? BuildPdf(t->title, t->content)
                            : EncodeText(t->content, t->encoding);
    if (!WriteFileBytes(path, bytes)) {
        MessageBoxW(g_hwnd, L"导出失败。", L"提示", MB_OK | MB_ICONERROR); return;
    }
    t->filePath = path; MarkDirty();
}
static void DoExportAll() {
    SyncFromEditor();
    BROWSEINFOW bi{}; bi.hwndOwner = g_hwnd;
    bi.lpszTitle = L"选择导出全部标签的文件夹";
    bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
    PIDLIST_ABSOLUTE pidl = SHBrowseForFolderW(&bi);
    if (!pidl) return;
    wchar_t dir[MAX_PATH] = L"";
    SHGetPathFromIDListW(pidl, dir);
    CoTaskMemFree(pidl);
    if (!dir[0]) return;
    int done = 0, skipped = 0;
    for (auto& t : g_tabs) {
        if (!t.unlocked) { skipped++; continue; }
        std::wstring name = t.title;
        for (auto& c : name)
            if (wcschr(L"\\/:*?\"<>|", c)) c = L'_';
        std::wstring path = std::wstring(dir) + L"\\" + name + L".txt";
        if (WriteFileBytes(path, EncodeText(t.content, t.encoding))) done++;
        else skipped++;
    }
    wchar_t msg[256];
    wsprintfW(msg, L"已导出 %d 个标签到所选文件夹%s。", done,
              skipped ? L"，锁定的标签已跳过" : L"");
    MessageBoxW(g_hwnd, msg, L"导出全部标签", MB_OK | MB_ICONINFORMATION);
}
static void DoBackup() {
    SyncFromEditor();
    SYSTEMTIME st; GetLocalTime(&st);
    wchar_t name[MAX_PATH];
    wsprintfW(name, L"Dj记事本备份_%04d%02d%02d.djbak", st.wYear, st.wMonth, st.wDay);
    OPENFILENAMEW ofn{}; ofn.lStructSize = sizeof(ofn);
    ofn.hwndOwner = g_hwnd;
    ofn.lpstrFilter = L"Dj记事本备份 (*.djbak)\0*.djbak\0所有文件 (*.*)\0*.*\0";
    ofn.lpstrFile = name; ofn.nMaxFile = MAX_PATH;
    ofn.lpstrDefExt = L"djbak";
    ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    ofn.lpstrTitle = L"备份数据";
    if (!GetSaveFileNameW(&ofn)) return;
    // smallest size: LZMS maximum compression; encryption state is preserved
    std::string file = "DJBAK1" + CompressMax(BuildStoredBytes());
    if (!WriteFileBytes(name, file)) {
        MessageBoxW(g_hwnd, L"备份失败。", L"提示", MB_OK | MB_ICONERROR); return;
    }
    wchar_t msg[256];
    wsprintfW(msg, L"备份完成，文件大小 %d KB。", (int)((file.size() + 1023) / 1024));
    MessageBoxW(g_hwnd, msg, L"备份数据", MB_OK | MB_ICONINFORMATION);
}

// ---- 悟空记事本 .wkbak backup import ----
// file: "WKBKP11" + u32 version(1) + u32 payloadLen + AES-128-CBC ciphertext
// key = first 16 bytes of SHA256(UTF-16LE fixed string), IV = 16 x 0x37, PKCS7
// plain: "WKNPAD1" + u32 ver + u32 tabCount + wstring globalPwHash + u32 current
//        + wstring fontName + u32 fontSize + u32 catCount + wstring cats[]
//        + tabs[] { wstring title, wstring category, u32 encoding, u32 x3,
//                   wstring content, wstring pwHash }
// wstring = u32 byteLength + UTF-16LE bytes
static bool Aes128CbcDecrypt(const std::string& key, const std::string& iv,
                             const std::string& cipher, std::string& plain) {
    BCRYPT_ALG_HANDLE alg = nullptr;
    BCRYPT_KEY_HANDLE hkey = nullptr;
    bool ok = false;
    DWORD objLen = 0, got = 0;
    std::vector<uint8_t> keyObj;
    if (BCryptOpenAlgorithmProvider(&alg, BCRYPT_AES_ALGORITHM, nullptr, 0) != 0) goto done;
    if (BCryptSetProperty(alg, BCRYPT_CHAINING_MODE,
            (PUCHAR)BCRYPT_CHAIN_MODE_CBC, sizeof(BCRYPT_CHAIN_MODE_CBC), 0) != 0) goto done;
    if (BCryptGetProperty(alg, BCRYPT_OBJECT_LENGTH, (PUCHAR)&objLen, 4, &got, 0) != 0) goto done;
    keyObj.resize(objLen);
    if (BCryptGenerateSymmetricKey(alg, &hkey, keyObj.data(), objLen,
            (PUCHAR)key.data(), (ULONG)key.size(), 0) != 0) goto done;
    {
        std::string ivCopy = iv;
        plain.resize(cipher.size());
        ULONG plainLen = 0;
        if (BCryptDecrypt(hkey, (PUCHAR)cipher.data(), (ULONG)cipher.size(), nullptr,
                (PUCHAR)ivCopy.data(), (ULONG)ivCopy.size(),
                (PUCHAR)plain.data(), (ULONG)plain.size(), &plainLen,
                BCRYPT_BLOCK_PADDING) != 0) goto done;
        plain.resize(plainLen);
        ok = true;
    }
done:
    if (hkey) BCryptDestroyKey(hkey);
    if (alg) BCryptCloseAlgorithmProvider(alg, 0);
    return ok;
}
static bool ParseWkbak(const std::string& file, int& protectedTabs, bool& globalProtected) {
    protectedTabs = 0; globalProtected = false;
    if (file.size() < 15 || file.compare(0, 7, "WKBKP11") != 0) return false;
    uint32_t ver, payloadLen;
    memcpy(&ver, file.data() + 7, 4);
    memcpy(&payloadLen, file.data() + 11, 4);
    if (ver != 1 || payloadLen == 0 || payloadLen % 16 != 0 ||
        15ull + payloadLen != file.size()) return false;
    const wchar_t* seed = L"WukongInternalCipher::qq24519660";
    std::string seedBytes((const char*)seed, wcslen(seed) * 2);
    std::string key = Sha256Of(seedBytes).substr(0, 16);
    std::string plain;
    if (!Aes128CbcDecrypt(key, std::string(16, '\x37'),
                          file.substr(15, payloadLen), plain)) return false;
    if (plain.size() < 7 || plain.compare(0, 7, "WKNPAD1") != 0) return false;
    size_t pos = 7;
    auto u32 = [&](uint32_t& v) -> bool {
        if (pos + 4 > plain.size()) return false;
        memcpy(&v, plain.data() + pos, 4); pos += 4; return true;
    };
    std::function<bool(std::wstring&)> wstr = [&](std::wstring& out) -> bool {
        uint32_t n;
        if (!u32(n) || (n & 1) || pos + n > plain.size()) return false;
        out.assign((const wchar_t*)(plain.data() + pos), n / 2);
        pos += n; return true;
    };
    uint32_t dataVer, tabCount, current, fontSize, catCount;
    std::wstring globalPwHash, fontName;
    if (!u32(dataVer) || !u32(tabCount) || tabCount > 100000) return false;
    if (!wstr(globalPwHash) || !u32(current)) return false;
    if (!wstr(fontName) || !u32(fontSize)) return false;
    if (!u32(catCount) || catCount > 100000) return false;
    std::vector<std::wstring> cats;
    for (uint32_t i = 0; i < catCount; i++) {
        std::wstring c; if (!wstr(c)) return false;
        if (!c.empty()) cats.push_back(c);
    }
    static const int encMap[4] = {ENC_GBK, ENC_UTF8, ENC_UTF16LE, ENC_UTF16BE};
    std::vector<Tab> tabs;
    tabs.reserve(tabCount);
    cats.reserve(catCount);
    for (uint32_t i = 0; i < tabCount; i++) {
        Tab t; uint32_t enc, x1, x2, x3; std::wstring pwHash;
        if (!wstr(t.title) || !wstr(t.category)) return false;
        if (!u32(enc) || !u32(x1) || !u32(x2) || !u32(x3)) return false;
        if (!wstr(t.content) || !wstr(pwHash)) return false;
        if (t.title.empty()) t.title = L"无标题";
        t.encoding = enc < 4 ? encMap[enc] : ENC_UTF8;
        t.unlocked = true;
        if (!pwHash.empty()) protectedTabs++;
        if (!t.category.empty() &&
            std::find(cats.begin(), cats.end(), t.category) == cats.end())
            cats.push_back(t.category);
        tabs.push_back(std::move(t));
    }
    if (tabs.empty()) return false;
    globalProtected = !globalPwHash.empty();
    g_categories = std::move(cats);
    g_tabs = std::move(tabs);
    g_current = std::max(0, std::min((int)current, (int)g_tabs.size() - 1));
    g_filter.clear();
    return true;
}
static void DoRestore() {
    wchar_t path[MAX_PATH] = L"";
    OPENFILENAMEW ofn{}; ofn.lStructSize = sizeof(ofn);
    ofn.hwndOwner = g_hwnd;
    ofn.lpstrFilter = L"记事本备份 (*.djbak;*.wkbak)\0*.djbak;*.wkbak\0Dj记事本备份 (*.djbak)\0*.djbak\0悟空记事本备份 (*.wkbak)\0*.wkbak\0所有文件 (*.*)\0*.*\0";
    ofn.lpstrFile = path; ofn.nMaxFile = MAX_PATH;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    ofn.lpstrTitle = L"恢复数据";
    if (!GetOpenFileNameW(&ofn)) return;
    std::string file;
    if (!ReadFileBytes(path, file) || file.size() < 7) {
        MessageBoxW(g_hwnd, L"这不是有效的备份文件。", L"恢复数据", MB_OK | MB_ICONERROR);
        return;
    }
    if (file.compare(0, 7, "WKBKP11") == 0) {
        // 悟空记事本 .wkbak backup: parse first, apply only after confirm
        std::vector<Tab> savedTabs = g_tabs;
        std::vector<std::wstring> savedCats = g_categories;
        int savedCurrent = g_current;
        int protectedTabs = 0; bool globalProtected = false;
        if (!ParseWkbak(file, protectedTabs, globalProtected)) {
            g_tabs = savedTabs; g_categories = savedCats; g_current = savedCurrent;
            MessageBoxW(g_hwnd, L"悟空记事本备份文件损坏，无法导入。", L"恢复数据", MB_OK | MB_ICONERROR);
            return;
        }
        wchar_t confirm[512];
        wsprintfW(confirm, L"将从悟空记事本备份导入 %d 个标签、%d 个分类，与当前数据合并（原有数据保留），确定继续吗？",
                  (int)g_tabs.size(), (int)g_categories.size());
        if (MessageBoxW(g_hwnd, confirm, L"恢复数据", MB_YESNO | MB_ICONWARNING) != IDYES) {
            g_tabs = savedTabs; g_categories = savedCats; g_current = savedCurrent;
            return;
        }
        MergeTabs(savedTabs, savedCats, savedCurrent);
        g_globalPassword.clear(); g_hasGlobalPassword = false;
        EnsureWelcomeTab();
        SaveData(); LoadCurrentIntoEditor(); RebuildMenu();
        if (protectedTabs > 0 || globalProtected) {
            wchar_t note[512];
            wsprintfW(note, L"导入完成。原备份中有 %d 个标签设了密码%s，内容已导入，但密码保护未随迁，请在 Dj记事本中重新设置。",
                      protectedTabs, globalProtected ? L"，且设了全局密码" : L"");
            MessageBoxW(g_hwnd, note, L"恢复数据", MB_OK | MB_ICONINFORMATION);
        } else {
            MessageBoxW(g_hwnd, L"导入完成。", L"恢复数据", MB_OK | MB_ICONINFORMATION);
        }
        return;
    }
    if (file.size() < 6 || file.compare(0, 6, "DJBAK1") != 0) {
        MessageBoxW(g_hwnd, L"这不是有效的 Dj记事本备份文件。", L"恢复数据", MB_OK | MB_ICONERROR);
        return;
    }
    std::string data;
    if (!DecompressMax(file.substr(6), data)) {
        MessageBoxW(g_hwnd, L"备份文件损坏，无法恢复。", L"恢复数据", MB_OK | MB_ICONERROR);
        return;
    }
    std::vector<Tab> savedTabs2 = g_tabs;
    std::vector<std::wstring> savedCats2 = g_categories;
    int savedCurrent2 = g_current;
    if (MessageBoxW(g_hwnd, L"恢复将与当前标签和分类合并（原有数据保留），确定继续吗？",
                    L"恢复数据", MB_YESNO | MB_ICONWARNING) != IDYES) return;
    if (data.size() > 4 && data.compare(0, 4, "WKNE") == 0) {
        for (int attempt = 0; attempt < 3; attempt++) {
            std::wstring pw;
            if (!ShowInputDialog(g_hwnd, L"恢复数据",
                    L"此备份设置了全局密码，请输入密码：", L"", true, false, pw)) return;
            std::string plain;
            if (DecryptBlob(pw, data.substr(4), plain) && DeserializeInner(plain)) {
                g_globalPassword = pw; g_hasGlobalPassword = true;
                MergeTabs(savedTabs2, savedCats2, savedCurrent2);
                EnsureWelcomeTab();
                SaveData(); LoadCurrentIntoEditor(); RebuildMenu();
                MessageBoxW(g_hwnd, L"恢复完成。", L"恢复数据", MB_OK | MB_ICONINFORMATION);
                return;
            }
            MessageBoxW(g_hwnd, L"密码不正确。", L"提示", MB_OK | MB_ICONWARNING);
        }
        return;
    }
    if (!DeserializeInner(data)) {
        MessageBoxW(g_hwnd, L"备份文件损坏，无法恢复。", L"恢复数据", MB_OK | MB_ICONERROR);
        return;
    }
    g_globalPassword.clear(); g_hasGlobalPassword = false;
    MergeTabs(savedTabs2, savedCats2, savedCurrent2);
    if (g_tabs.empty()) DefaultTabs(); else EnsureWelcomeTab();
    SaveData(); LoadCurrentIntoEditor(); RebuildMenu();
    MessageBoxW(g_hwnd, L"恢复完成。", L"恢复数据", MB_OK | MB_ICONINFORMATION);
}
static void ShowFindReplace(bool replace) {
    if (g_findDlg) { SetForegroundWindow(g_findDlg); return; }
    memset(&g_fr, 0, sizeof(g_fr));
    g_fr.lStructSize = sizeof(g_fr);
    g_fr.hwndOwner = g_hwnd;
    g_fr.lpstrFindWhat = g_findBuf; g_fr.wFindWhatLen = 256;
    g_fr.lpstrReplaceWith = g_replaceBuf; g_fr.wReplaceWithLen = 256;
    g_fr.Flags = FR_DOWN | FR_HIDEUPDOWN;
    g_findDlg = replace ? ReplaceTextW(&g_fr) : FindTextW(&g_fr);
}
static void HandleFindMsg() {
    if (g_fr.Flags & FR_DIALOGTERM) { g_findDlg = nullptr; return; }
    Tab* t = Cur(); if (!t || !t->unlocked) return;
    std::wstring q = g_findBuf;
    if (q.empty()) return;
    bool matchCase = (g_fr.Flags & FR_MATCHCASE) != 0;
    auto findFrom = [&](const std::wstring& text, long from) -> long {
        std::wstring hay = matchCase ? text : ToLowerW(text);
        std::wstring needle = matchCase ? q : ToLowerW(q);
        size_t p = hay.find(needle, from < 0 ? 0 : from);
        return p == std::wstring::npos ? -1 : (long)p;
    };
    std::wstring normContent = NormalizeForIndex(t->content);
    if (g_fr.Flags & FR_FINDNEXT) {
        SyncFromEditor();
        normContent = NormalizeForIndex(t->content);
        CHARRANGE sel{}; SendMessageW(g_editor, EM_EXGETSEL, 0, (LPARAM)&sel);
    POINT scrollPos{}; SendMessageW(g_editor, EM_GETSCROLLPOS, 0, (LPARAM)&scrollPos);
        long p = findFrom(normContent, sel.cpMax);
        if (p < 0) p = findFrom(normContent, 0);
        if (p < 0) { MessageBoxW(g_hwnd, L"找不到指定内容。", L"查找", MB_OK | MB_ICONINFORMATION); return; }
        CHARRANGE r{p, p + (long)q.size()};
        SendMessageW(g_editor, EM_EXSETSEL, 0, (LPARAM)&r);
        SendMessageW(g_editor, EM_SCROLLCARET, 0, 0);
        SetFocus(g_editor);
    } else if (g_fr.Flags & (FR_REPLACE | FR_REPLACEALL)) {
        SyncFromEditor();
        std::wstring rep = g_replaceBuf;
        if (g_fr.Flags & FR_REPLACEALL) {
            std::wstring norm = NormalizeForIndex(t->content);
            std::wstring hay = matchCase ? norm : ToLowerW(norm);
            std::wstring needle = matchCase ? q : ToLowerW(q);
            std::wstring out; size_t pos = 0, found; int count = 0;
            while ((found = hay.find(needle, pos)) != std::wstring::npos) {
                out += norm.substr(pos, found - pos) + rep;
                pos = found + q.size(); count++;
            }
            out += norm.substr(pos);
            if (count == 0) { MessageBoxW(g_hwnd, L"找不到指定内容。", L"替换", MB_OK | MB_ICONINFORMATION); return; }
            // back to CRLF
            std::wstring crlf; crlf.reserve(out.size());
            for (wchar_t ch : out) { if (ch == L'\n') crlf += L"\r\n"; else crlf += ch; }
            t->content = crlf;
            LoadCurrentIntoEditor(); MarkDirty();
            wchar_t m[128]; wsprintfW(m, L"已替换 %d 处。", count);
            MessageBoxW(g_hwnd, m, L"替换", MB_OK | MB_ICONINFORMATION);
        } else {
            CHARRANGE sel{}; SendMessageW(g_editor, EM_EXGETSEL, 0, (LPARAM)&sel);
    POINT scrollPos{}; SendMessageW(g_editor, EM_GETSCROLLPOS, 0, (LPARAM)&scrollPos);
            std::wstring selText = NormalizeForIndex(t->content).substr(sel.cpMin, sel.cpMax - sel.cpMin);
            bool isMatch = matchCase ? (selText == q) : (ToLowerW(selText) == ToLowerW(q));
            if (isMatch) {
                SendMessageW(g_editor, EM_REPLACESEL, TRUE, (LPARAM)rep.c_str());
                SyncFromEditor(); MarkDirty();
            }
            // move to next
            CHARRANGE cur{}; SendMessageW(g_editor, EM_EXGETSEL, 0, (LPARAM)&cur);
            std::wstring norm2 = NormalizeForIndex(t->content);
            long p = findFrom(norm2, cur.cpMax);
            if (p < 0) p = findFrom(norm2, 0);
            if (p >= 0) {
                CHARRANGE r{p, p + (long)q.size()};
                SendMessageW(g_editor, EM_EXSETSEL, 0, (LPARAM)&r);
                SendMessageW(g_editor, EM_SCROLLCARET, 0, 0);
            }
        }
    }
}
static void LockTab(int idx) {
    if (idx < 0 || idx >= (int)g_tabs.size()) return;
    SyncFromEditor();
    Tab& t = g_tabs[idx];
    if (!t.hasPassword || !t.unlocked) return;
    t.lockedBlob = EncryptBlob(t.password, WToU8(t.content));
    t.content.clear(); t.password.clear(); t.unlocked = false;
    if (idx == g_current) LoadCurrentIntoEditor();
    RebuildMenu(); MarkDirty(); SaveData();
}
static bool VerifyPasswordDialog(const std::wstring& title, const std::wstring& label,
                                 const std::wstring& expect) {
    std::wstring pw;
    if (!ShowInputDialog(g_hwnd, title, label, L"", true, false, pw)) return false;
    if (pw != expect) { MessageBoxW(g_hwnd, L"密码不正确。", L"提示", MB_OK | MB_ICONWARNING); return false; }
    return true;
}

// ---- online update ----
#define APP_VERSION_A "1.5.18"
static bool g_updating = false;
static void SpawnCleanup();
static void ShowAbout();
static bool HttpGet(const std::wstring& url, std::string& out, size_t maxSize) {
    HINTERNET net = InternetOpenW(L"DjNotepad/1.4", INTERNET_OPEN_TYPE_PRECONFIG,
                                  nullptr, nullptr, 0);
    if (!net) return false;
    DWORD timeout = 15000;
    InternetSetOptionW(net, INTERNET_OPTION_CONNECT_TIMEOUT, &timeout, sizeof(timeout));
    InternetSetOptionW(net, INTERNET_OPTION_RECEIVE_TIMEOUT, &timeout, sizeof(timeout));
    HINTERNET req = InternetOpenUrlW(net, url.c_str(), nullptr, 0,
        INTERNET_FLAG_RELOAD | INTERNET_FLAG_NO_CACHE_WRITE | INTERNET_FLAG_SECURE, 0);
    if (!req) { InternetCloseHandle(net); return false; }
    DWORD status = 0, slen = sizeof(status);
    HttpQueryInfoW(req, HTTP_QUERY_STATUS_CODE | HTTP_QUERY_FLAG_NUMBER, &status, &slen, nullptr);
    if (status != 200) { InternetCloseHandle(req); InternetCloseHandle(net); return false; }
    char buf[16384]; DWORD rd = 0;
    out.clear();
    bool ok = true;
    while (InternetReadFile(req, buf, sizeof(buf), &rd) && rd > 0) {
        out.append(buf, rd);
        if (out.size() > maxSize) { ok = false; break; }
    }
    InternetCloseHandle(req); InternetCloseHandle(net);
    return ok && !out.empty();
}
// GitHub direct is often unreachable; rotate the same three accelerator
// lines as dj56/Dj驱动备份, direct last. Only for GitHub URLs.
static bool HttpGetMirror(const std::wstring& url, std::string& out, size_t maxSize) {
    if (url.find(L"github.com/") == std::wstring::npos &&
        url.find(L"raw.githubusercontent.com/") == std::wstring::npos)
        return HttpGet(url, out, maxSize);
    static const wchar_t* kMirrors[] = {
        L"https://gh-proxy.com/", L"https://ghfast.top/",
        L"https://ghproxy.net/", L""};
    for (auto* m : kMirrors) {
        if (HttpGet(std::wstring(m) + url, out, maxSize)) return true;
    }
    return false;
}
static int CompareVersion(const std::string& a, const std::string& b) {
    auto parts = [](const std::string& v) {
        std::vector<int> p; std::string cur;
        for (char c : v + ".") {
            if (c == '.') { p.push_back(atoi(cur.c_str())); cur.clear(); }
            else if (c >= '0' && c <= '9') cur += c;
        }
        while (p.size() < 3) p.push_back(0);
        return p;
    };
    auto pa = parts(a), pb = parts(b);
    for (int i = 0; i < 3; i++) if (pa[i] != pb[i]) return pa[i] > pb[i] ? 1 : -1;
    return 0;
}
static std::string HexOf(const std::string& s) {
    std::string o; char b[4];
    for (uint8_t c : s) { wsprintfA(b, "%02x", c); o += b; }
    return o;
}
static bool SetUpdateUrlDialog() {
    std::wstring v;
    if (!ShowInputDialog(g_hwnd, L"设置更新地址",
            L"更新服务器地址（目录或 version.txt 的完整地址）：\r\n"
            L"version.txt 格式：第一行版本号，第二行 exe 下载地址，第三行可选 SHA256",
            g_updateUrl, false, false, v)) return false;
    g_updateUrl = Trim(v);
    MarkDirty(); SaveData();
    return !g_updateUrl.empty();
}
static void CheckUpdate() {
    if (g_updateUrl.empty()) {
        MessageBoxW(g_hwnd, L"还没有设置更新服务器地址，先设置一下。",
                    L"在线更新", MB_OK | MB_ICONINFORMATION);
        if (!SetUpdateUrlDialog()) return;
    }
    std::wstring base = g_updateUrl;
    std::wstring verUrl = base;
    std::wstring lower = ToLowerW(base);
    if (lower.size() < 4 || lower.compare(lower.size() - 4, 4, L".txt") != 0) {
        if (!base.empty() && base.back() != L'/') base += L'/';
        verUrl = base + L"version.txt";
    } else {
        size_t slash = base.find_last_of(L'/');
        base = (slash == std::wstring::npos) ? L"" : base.substr(0, slash + 1);
    }
    std::string verText;
    if (!HttpGetMirror(verUrl, verText, 65536)) {
        MessageBoxW(g_hwnd, L"无法连接更新服务器，请检查更新地址和网络。",
                    L"在线更新", MB_OK | MB_ICONWARNING);
        return;
    }
    // parse lines
    std::vector<std::string> lines;
    std::string cur;
    for (char c : verText + "\n") {
        if (c == '\n') { if (!cur.empty() && cur.back() == '\r') cur.pop_back(); lines.push_back(cur); cur.clear(); }
        else cur += c;
    }
    if (lines.size() < 2 || lines[0].empty() || lines[1].empty()) {
        MessageBoxW(g_hwnd, L"更新服务器返回的 version.txt 格式不正确。",
                    L"在线更新", MB_OK | MB_ICONWARNING);
        return;
    }
    std::string newVer = lines[0];
    if (CompareVersion(newVer, APP_VERSION_A) <= 0) {
        MessageBoxW(g_hwnd, L"当前已是最新版本 V" APP_VERSION_A L"。",
                    L"在线更新", MB_OK | MB_ICONINFORMATION);
        return;
    }
    std::wstring msg = L"发现新版本 V" + U8ToW(newVer) + L"（当前 V" APP_VERSION_A L"），现在下载更新吗？\r\n笔记数据会自动保留。";
    if (MessageBoxW(g_hwnd, msg.c_str(), L"在线更新", MB_YESNO | MB_ICONQUESTION) != IDYES) return;
    std::wstring dlUrl = U8ToW(lines[1]);
    if (dlUrl.find(L"://") == std::wstring::npos) dlUrl = base + dlUrl;
    std::string exeBytes;
    if (!HttpGetMirror(dlUrl, exeBytes, 64 * 1024 * 1024) ||
        exeBytes.size() < 1024 || exeBytes[0] != 'M' || exeBytes[1] != 'Z') {
        MessageBoxW(g_hwnd, L"下载新版本失败。", L"在线更新", MB_OK | MB_ICONERROR);
        return;
    }
    if (lines.size() >= 3 && lines[2].size() >= 64) {
        std::string expect = lines[2].substr(0, 64);
        for (auto& c : expect) if (c >= 'A' && c <= 'F') c += 32;
        if (HexOf(Sha256Of(exeBytes)) != expect) {
            MessageBoxW(g_hwnd, L"下载文件校验失败（SHA256 不一致），已取消更新。",
                        L"在线更新", MB_OK | MB_ICONERROR);
            return;
        }
    }
    SyncFromEditor();
    std::string newBase, dummy;
    SplitExeTail(exeBytes, newBase, dummy);
    std::string().swap(exeBytes);  // free download buffer before building image
    std::string data = CompressMax(BuildStoredBytes());
    std::string image = newBase + data;
    image.append(TAIL_MAGIC, 8);
    uint64_t len = data.size();
    image.append((const char*)&len, 8);
    if (g_exePath.empty()) g_exePath = ExePath();
    wchar_t tmpSuffix[64];
    wsprintfW(tmpSuffix, L".tmp%lu_%lu", GetCurrentProcessId(), GetTickCount());
    std::wstring tmpPath = g_exePath + tmpSuffix;
    if (!WriteFileBytes(tmpPath, image)) {
        MessageBoxW(g_hwnd, L"写入新版本失败（目录可能只读）。", L"在线更新", MB_OK | MB_ICONERROR);
        return;
    }
    wchar_t suffix[64];
    wsprintfW(suffix, L".old%lu_%lu", GetCurrentProcessId(), GetTickCount());
    std::wstring oldPath = g_exePath + suffix;
    // new file name carries the version: Dj记事本-v<ver>-A/B.exe
    std::wstring dir = g_exePath;
    size_t slash = dir.find_last_of(L"\\/");
    dir = slash == std::wstring::npos ? L"" : dir.substr(0, slash + 1);
    std::wstring newPath = dir + L"Dj记事本-v" + U8ToW(newVer) +
#ifdef DJ_VARIANT_B
        L"-B.exe";
#else
        L"-A.exe";
#endif
    DeleteFileW(oldPath.c_str());
    if (newPath != g_exePath) DeleteFileW(newPath.c_str());
    if (!MoveFileW(g_exePath.c_str(), oldPath.c_str()) ||
        !MoveFileW(tmpPath.c_str(), newPath.c_str())) {
        MoveFileW(oldPath.c_str(), g_exePath.c_str());
        DeleteFileW(tmpPath.c_str());
        MessageBoxW(g_hwnd, L"替换旧版本失败。", L"在线更新", MB_OK | MB_ICONERROR);
        return;
    }
    g_exePath = newPath;
    SetFileAttributesW(oldPath.c_str(), FILE_ATTRIBUTE_HIDDEN);
    g_oldExePath = oldPath;
    g_exeBase = newBase;
    g_updating = true;
    STARTUPINFOW si{sizeof(si)}; PROCESS_INFORMATION pi{};
    CreateProcessW(g_exePath.c_str(), nullptr, nullptr, nullptr, FALSE, 0,
                   nullptr, nullptr, &si, &pi);
    if (pi.hThread) CloseHandle(pi.hThread);
    if (pi.hProcess) CloseHandle(pi.hProcess);
    SpawnCleanup();
    PostMessageW(g_hwnd, WM_CLOSE, 0, 0);
}


// ---- about dialog ----
static bool g_aboutDone = false;
static int g_aboutAction = 0;  // 1 = check update
static LRESULT CALLBACK AboutProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_COMMAND: {
            int id = LOWORD(wp);
            if (id == 40) {
                ShellExecuteW(hwnd, L"open", L"https://t.me/djkyc", nullptr, nullptr, SW_SHOWNORMAL);
            } else if (id == 41) {
                g_aboutAction = 1; g_aboutDone = true; DestroyWindow(hwnd);
            } else if (id == IDOK || id == IDCANCEL) {
                g_aboutDone = true; DestroyWindow(hwnd);
            }
            return 0;
        }
        case WM_CLOSE: g_aboutDone = true; DestroyWindow(hwnd); return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}
static void ShowAbout() {
    int w = S(460), h = S(320);
    RECT pr; GetWindowRect(g_hwnd, &pr);
    HWND hwnd = CreateWindowExW(WS_EX_DLGMODALFRAME, L"WknAbout", L"Dj记事本 V1.5.18",
        WS_POPUP | WS_CAPTION | WS_SYSMENU,
        pr.left + ((pr.right-pr.left)-w)/2, pr.top + ((pr.bottom-pr.top)-h)/2, w, h,
        g_hwnd, nullptr, g_inst, nullptr);
    auto mkCtl = [&](const wchar_t* cls, const wchar_t* text, DWORD style,
                     int cx, int cy, int cw, int ch, int id) {
        HWND c = CreateWindowExW(0, cls, text, WS_CHILD | WS_VISIBLE | style,
                                 cx, cy, cw, ch, hwnd, (HMENU)(INT_PTR)id, g_inst, nullptr);
        SendMessageW(c, WM_SETFONT, (WPARAM)g_fontUI, TRUE);
        return c;
    };
    mkCtl(L"STATIC", L"Dj记事本 V1.5.18", SS_LEFT, S(28), S(22), w - S(56), S(30), -1);
    mkCtl(L"STATIC",
          L"支持代码编辑高亮、编码切换、跨标签搜索，\r\n"
          L"以及标签与全局密码保护。\r\n\r\n"
          L"单文件运行，数据压缩保存在 exe 本体里；\r\n"
          L"支持导出 TXT / PDF、备份与恢复数据（兼容 .wkbak 导入）、在线更新，\r\n"
          L"关闭时自动保存。\r\n\r\n"
          L"联系方式 TG:@djkyc",
          SS_LEFT, S(28), S(62), w - S(56), S(150), -1);
    mkCtl(L"BUTTON", L"打开 TG", 0, S(28), h - S(84), S(110), S(36), 40);
    mkCtl(L"BUTTON", L"检查更新", 0, S(150), h - S(84), S(110), S(36), 41);
    mkCtl(L"BUTTON", L"确定", BS_DEFPUSHBUTTON, w - S(138), h - S(84), S(110), S(36), IDOK);
    EnableWindow(g_hwnd, FALSE);
    ShowWindow(hwnd, SW_SHOW);
    g_aboutDone = false; g_aboutAction = 0;
    MSG msg;
    while (!g_aboutDone && GetMessageW(&msg, nullptr, 0, 0) > 0) {
        if (!IsDialogMessageW(hwnd, &msg)) { TranslateMessage(&msg); DispatchMessageW(&msg); }
    }
    EnableWindow(g_hwnd, TRUE); SetForegroundWindow(g_hwnd);
    if (g_aboutAction == 1) CheckUpdate();
}

static void ApplyTheme() {
    SendMessageW(g_editor, EM_SETBKGNDCOLOR, 0, g_dark ? RGB(30,30,30) : RGB(255,255,255));
    LoadCurrentIntoEditor();
    RebuildMenu();
    InvalidateRect(g_hwnd, nullptr, FALSE);
    MarkDirty();
}
static void HandleCommand(int id) {
    if (id >= ID_ACCENT_BASE && id < ID_ACCENT_BASE + 5) {
        g_accent = id - ID_ACCENT_BASE; ApplyTheme(); return;
    }
    Tab* cur = Cur();
    if (id >= ID_CAT_FILTER_BASE && id < ID_CAT_FILTER_BASE + 100) {
        int i = id - ID_CAT_FILTER_BASE;
        if (i < (int)g_categories.size()) {
            SyncFromEditor();
            g_filter = g_categories[i];
            auto vis = VisibleTabs();
            if (vis.empty()) {
                g_filter.clear();
                MessageBoxW(g_hwnd, L"这个分类下还没有标签。先右键标签 → 归入分类，再用分类筛选。",
                            L"分类", MB_OK | MB_ICONINFORMATION);
                LoadCurrentIntoEditor(); RebuildMenu();
                return;
            }
            if (!vis.empty() && std::find(vis.begin(), vis.end(), g_current) == vis.end())
                g_current = vis[0];
            LoadCurrentIntoEditor(); RebuildMenu();
        }
        return;
    }
    if (id >= ID_CAT_ASSIGN_BASE && id < ID_CAT_ASSIGN_BASE + 100) {
        int i = id - ID_CAT_ASSIGN_BASE;
        if (cur && i < (int)g_categories.size()) {
            cur->category = g_categories[i];
            MarkDirty(); RebuildMenu(); InvalidateRect(g_hwnd, nullptr, FALSE);
        }
        return;
    }
    switch (id) {
        case ID_NEW_TAB: NewTab(); break;
        case ID_OPEN: DoOpenFile(); break;
        case ID_SAVE: SyncFromEditor(); SaveData(); break;
        case ID_EXPORT: DoExport(); break;
        case ID_EXPORT_ALL: DoExportAll(); break;
        case ID_RESTORE_CLOSED: RestoreClosedTab(); break;
        case ID_PIN_TAB: TogglePinTab(g_current); break;
        case ID_SET_REMIND: SetRemindTab(g_current); break;
        case ID_THEME_LIGHT: g_dark = false; ApplyTheme(); break;
        case ID_THEME_DARK: g_dark = true; ApplyTheme(); break;
        case ID_BACKUP: DoBackup(); break;
        case ID_CHECK_UPDATE: CheckUpdate(); break;
        case ID_SET_UPDATE_URL: SetUpdateUrlDialog(); break;
        case ID_RESTORE: DoRestore(); break;
        case ID_EXIT: PostMessageW(g_hwnd, WM_CLOSE, 0, 0); break;
        case ID_UNDO: SendMessageW(g_editor, EM_UNDO, 0, 0); break;
        case ID_REDO: SendMessageW(g_editor, EM_REDO, 0, 0); break;
        case ID_CUT: SendMessageW(g_editor, WM_CUT, 0, 0); break;
        case ID_COPY: SendMessageW(g_editor, WM_COPY, 0, 0); break;
        case ID_PASTE: SendMessageW(g_editor, WM_PASTE, 0, 0); break;
        case ID_DELETE: SendMessageW(g_editor, WM_CLEAR, 0, 0); break;
        case ID_SELALL: SendMessageW(g_editor, EM_SETSEL, 0, -1); break;
        case ID_FIND: ShowFindReplace(false); break;
        case ID_REPLACE: ShowFindReplace(true); break;
        case ID_SEARCH_ALL: ShowCrossSearch(); break;
        case ID_RENAME_TAB: RenameTab(g_current); break;
        case ID_CLOSE_TAB: CloseTab(g_current); break;
        case ID_DUP_TAB: {
            if (!cur) break;
            SyncFromEditor();
            Tab copy = *cur;
            copy.title = cur->title + L" 副本";
            copy.filePath.clear();
            g_tabs.insert(g_tabs.begin() + g_current + 1, copy);
            g_current++;
            LoadCurrentIntoEditor(); RebuildMenu(); MarkDirty();
            break;
        }
        case ID_TAB_LEFT:
            if (g_current > 0) { SyncFromEditor(); std::swap(g_tabs[g_current], g_tabs[g_current-1]); g_current--; InvalidateRect(g_hwnd, nullptr, FALSE); MarkDirty(); }
            break;
        case ID_TAB_RIGHT:
            if (g_current + 1 < (int)g_tabs.size()) { SyncFromEditor(); std::swap(g_tabs[g_current], g_tabs[g_current+1]); g_current++; InvalidateRect(g_hwnd, nullptr, FALSE); MarkDirty(); }
            break;
        case ID_CAT_FILTER_ALL:
            SyncFromEditor(); g_filter.clear(); LoadCurrentIntoEditor(); RebuildMenu(); break;
        case ID_CAT_ASSIGN_NONE:
            if (cur) { cur->category.clear(); MarkDirty(); RebuildMenu(); InvalidateRect(g_hwnd, nullptr, FALSE); }
            break;
        case ID_CAT_ASSIGN_NEW: {
            std::wstring v;
            if (cur && ShowInputDialog(g_hwnd, L"新建分类", L"分类名称：", L"", false, false, v) && !Trim(v).empty()) {
                v = Trim(v);
                if (std::find(g_categories.begin(), g_categories.end(), v) == g_categories.end())
                    g_categories.push_back(v);
                cur->category = v; MarkDirty(); RebuildMenu(); InvalidateRect(g_hwnd, nullptr, FALSE);
            }
            break;
        }
        case ID_CAT_NEW: {
            std::wstring v;
            if (ShowInputDialog(g_hwnd, L"新建分类", L"分类名称：", L"", false, false, v) && !Trim(v).empty()) {
                v = Trim(v);
                if (std::find(g_categories.begin(), g_categories.end(), v) == g_categories.end()) {
                    g_categories.push_back(v); MarkDirty(); RebuildMenu();
                }
            }
            break;
        }
        case ID_CAT_MANAGE: ShowCategoryManager(); break;
        case ID_ENC_UTF8: case ID_ENC_GBK: case ID_ENC_UTF16LE: case ID_ENC_UTF16BE: {
            if (!cur) break;
            cur->encoding = (id == ID_ENC_UTF8) ? ENC_UTF8 : (id == ID_ENC_GBK) ? ENC_GBK :
                            (id == ID_ENC_UTF16LE) ? ENC_UTF16LE : ENC_UTF16BE;
            MarkDirty(); RebuildMenu(); UpdateTitleStatus();
            break;
        }
        case ID_SEC_GLOBAL_SET: {
            if (g_hasGlobalPassword &&
                !VerifyPasswordDialog(L"修改全局密码", L"请输入当前全局密码：", g_globalPassword)) break;
            std::wstring pw;
            if (ShowInputDialog(g_hwnd, L"设置全局密码",
                    L"设置后，整个记事本数据将加密保存，启动时需输入密码：",
                    L"", true, true, pw)) {
                SyncFromEditor();
                g_globalPassword = pw; g_hasGlobalPassword = true;
                SaveData(); RebuildMenu();
                MessageBoxW(g_hwnd, L"全局密码已设置，数据已加密保存。请务必记住密码，忘记将无法恢复。",
                            L"提示", MB_OK | MB_ICONINFORMATION);
            }
            break;
        }
        case ID_SEC_GLOBAL_CLEAR: {
            if (!VerifyPasswordDialog(L"取消全局密码", L"请输入当前全局密码：", g_globalPassword)) break;
            SyncFromEditor();
            g_globalPassword.clear(); g_hasGlobalPassword = false;
            SaveData(); RebuildMenu();
            MessageBoxW(g_hwnd, L"全局密码已取消。", L"提示", MB_OK | MB_ICONINFORMATION);
            break;
        }
        case ID_SEC_LOCK_ALL: {
            SyncFromEditor(); SaveData();
            // wipe memory and require password again
            std::wstring savedPw = g_globalPassword;
            for (auto& t : g_tabs) { t.content.clear(); t.password.clear(); if (t.hasPassword) t.unlocked = false; }
            g_tabs.clear(); g_categories.clear(); g_globalPassword.clear();
            LoadCurrentIntoEditor();
            for (int attempt = 0; ; attempt++) {
                std::wstring pw;
                if (!ShowInputDialog(g_hwnd, L"Dj记事本已锁定", L"请输入全局密码解锁：", L"", true, false, pw)) {
                    PostQuitMessage(0); return;
                }
                std::string bytes, plain;
                ReadStoredData(bytes);
                if (bytes.size() > 4 && DecryptBlob(pw, bytes.substr(4), plain) && DeserializeInner(plain)) {
                    g_globalPassword = pw; g_hasGlobalPassword = true;
                    (void)savedPw;
                    LoadCurrentIntoEditor(); RebuildMenu();
                    break;
                }
                MessageBoxW(g_hwnd, L"密码不正确。", L"提示", MB_OK | MB_ICONWARNING);
            }
            break;
        }
        case ID_SEC_TAB_SET: {
            if (!cur) break;
            if (cur->hasPassword && !cur->unlocked) { PromptUnlockTab(g_current); break; }
            if (cur->hasPassword &&
                !VerifyPasswordDialog(L"修改标签密码", L"请输入当前标签密码：", cur->password)) break;
            std::wstring pw;
            if (ShowInputDialog(g_hwnd, L"设置标签密码",
                    L"设置后，此标签内容将加密保存，打开时需输入密码：",
                    L"", true, true, pw)) {
                SyncFromEditor();
                cur->hasPassword = true; cur->password = pw; cur->unlocked = true;
                SaveData(); RebuildMenu(); InvalidateRect(g_hwnd, nullptr, FALSE);
                MessageBoxW(g_hwnd, L"标签密码已设置。请务必记住密码，忘记将无法恢复此标签内容。",
                            L"提示", MB_OK | MB_ICONINFORMATION);
            }
            break;
        }
        case ID_SEC_TAB_CLEAR: {
            if (!cur || !cur->hasPassword) break;
            if (!cur->unlocked) { PromptUnlockTab(g_current); break; }
            if (!VerifyPasswordDialog(L"取消标签密码", L"请输入当前标签密码：", cur->password)) break;
            cur->hasPassword = false; cur->password.clear(); cur->lockedBlob.clear();
            SaveData(); RebuildMenu(); InvalidateRect(g_hwnd, nullptr, FALSE);
            break;
        }
        case ID_SEC_TAB_LOCK: LockTab(g_current); break;
        case ID_SEC_TAB_UNLOCK: case ID_UNLOCK_BTN: PromptUnlockTab(g_current); break;
        case ID_WELCOME: {
            SyncFromEditor();
            int found = -1;
            for (int i = 0; i < (int)g_tabs.size(); i++)
                if (g_tabs[i].title == L"欢迎") { found = i; break; }
            if (found >= 0) {
                if (g_tabs[found].unlocked) g_tabs[found].content = WelcomeText();
                SelectTab(found, true);
            } else {
                NewTab(L"欢迎", WelcomeText(), L"", ENC_UTF8);
            }
            MarkDirty(); SaveData();
            break;
        }
        case ID_ABOUT: ShowAbout(); break;
    }
}

static void SpawnCleanup() {
    if (g_oldExePath.empty()) return;
    std::wstring cmd = L"\"" + g_exePath + L"\" --wkn-cleanup \"" + g_oldExePath + L"\"";
    STARTUPINFOW si{sizeof(si)};
    PROCESS_INFORMATION pi{};
    if (CreateProcessW(g_exePath.c_str(), cmd.data(), nullptr, nullptr, FALSE,
                       CREATE_NO_WINDOW, nullptr, nullptr, &si, &pi)) {
        CloseHandle(pi.hThread); CloseHandle(pi.hProcess);
    }
}
// ---------- main window ----------
// Double-click selects the whole contiguous token (letters/digits plus
// _ - . @ / \ :), so a token like ghp_xxxx, a hyphenated name, a domain,
// an email or a path is selected in one piece instead of stopping at the
// first underscore/hyphen the way RichEdit's default word break does.
// Edge punctuation is trimmed (mm-push: selects mm-push). Anything else
// (Chinese text, spaces, other punctuation) keeps the default behaviour.
static bool IsTokenChar(wchar_t c) {
    return (c >= L'a' && c <= L'z') || (c >= L'A' && c <= L'Z') ||
           (c >= L'0' && c <= L'9') || c == L'_' || c == L'-' || c == L'.' ||
           c == L'@' || c == L'/' || c == L'\\' || c == L':';
}
static bool SelectTokenAtPoint(POINT pt) {
    long idx = (long)SendMessageW(g_editor, EM_CHARFROMPOS, 0, (LPARAM)&pt);
    if (idx < 0) return false;
    std::wstring text = NormalizeForIndex(EditorText());
    if (idx >= (long)text.size() || !IsTokenChar(text[idx])) return false;
    // EM_CHARFROMPOS returns the nearest char; make sure the click really
    // landed on it, not in blank space past the end of the line.
    POINT p0{}, p1{};
    SendMessageW(g_editor, EM_POSFROMCHAR, (WPARAM)&p0, idx);
    SendMessageW(g_editor, EM_POSFROMCHAR, (WPARAM)&p1, idx + 1);
    if (pt.y < p0.y - S(6) || pt.y > p0.y + S(30)) return false;
    if (p1.y == p0.y && (pt.x < p0.x - S(2) || pt.x > p1.x + S(2))) return false;
    long a = idx, b = idx;
    while (a > 0 && IsTokenChar(text[a - 1])) a--;
    while (b < (long)text.size() && IsTokenChar(text[b])) b++;
    auto isEdge = [](wchar_t c) {
        return c == L'.' || c == L'-' || c == L'/' || c == L'\\' ||
               c == L'@' || c == L':';
    };
    while (a < b && isEdge(text[a])) a++;
    while (b > a && isEdge(text[b - 1])) b--;
    bool hasWord = false;
    for (long i = a; i < b; i++)
        if (!isEdge(text[i])) { hasWord = true; break; }
    if (!hasWord || a >= b) return false;
    CHARRANGE r{a, b};
    SendMessageW(g_editor, EM_EXSETSEL, 0, (LPARAM)&r);
    InvalidateRect(g_hwnd, &g_statusRect, FALSE);
    return true;
}
static LRESULT CALLBACK EditorSubProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == WM_KEYDOWN && (GetKeyState(VK_CONTROL) & 0x8000)) {
        bool shift = (GetKeyState(VK_SHIFT) & 0x8000) != 0;
        if (wp == VK_TAB || wp == VK_NEXT || wp == VK_PRIOR) {
            auto vis = VisibleTabs();
            if (!vis.empty()) {
                int pos = 0;
                for (int i = 0; i < (int)vis.size(); i++) if (vis[i] == g_current) pos = i;
                int dir = (wp == VK_PRIOR || shift) ? -1 : 1;
                int next = vis[(pos + dir + (int)vis.size()) % (int)vis.size()];
                SelectTab(next, true);
            }
            return 0;
        }
    }
    if (msg == WM_LBUTTONDBLCLK) {
        Tab* t = Cur();
        if (t && !t->unlocked) { PromptUnlockTab(g_current); return 0; }
        POINT pt{GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
        if (SelectTokenAtPoint(pt)) return 0;
    }
    LRESULT r = CallWindowProcW(g_editorOldProc, hwnd, msg, wp, lp);
    if (msg == WM_MOUSEWHEEL || msg == WM_VSCROLL || msg == WM_KEYUP ||
        msg == WM_LBUTTONUP || msg == WM_HSCROLL) {
        InvalidateRect(g_hwnd, &g_gutterRect, FALSE);
        InvalidateRect(g_hwnd, &g_statusRect, FALSE);
    }
    return r;
}
static LRESULT CALLBACK MainProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == g_findMsg && g_findMsg != 0) { HandleFindMsg(); return 0; }
    switch (msg) {
        case WM_CREATE: {
            g_hwnd = hwnd;
            g_dpi = GetDpiForWindow(hwnd);
            MakeFonts();
            HMODULE rich = LoadLibraryW(L"Msftedit.dll");
            const wchar_t* cls = rich ? L"RICHEDIT50W" : RICHEDIT_CLASSW;
            if (!rich) LoadLibraryW(L"Riched20.dll");
            g_editor = CreateWindowExW(0, cls, L"",
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_HSCROLL |
                ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_NOHIDESEL,
                0, 0, 100, 100, hwnd, (HMENU)1, g_inst, nullptr);
            SendMessageW(g_editor, EM_SETBKGNDCOLOR, 0, g_dark ? RGB(30,30,30) : RGB(255,255,255));
            SendMessageW(g_editor, WM_SETFONT, (WPARAM)g_fontEditor, TRUE);
            SendMessageW(g_editor, EM_SETEVENTMASK, 0, ENM_CHANGE | ENM_SCROLL | ENM_LINK);
            SendMessageW(g_editor, EM_AUTOURLDETECT, TRUE, 0);
            SendMessageW(g_editor, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, MAKELONG(S(8), S(8)));
            SendMessageW(g_editor, EM_SETLIMITTEXT, 0, 0x7FFFFFFF);
            {
                PARAFORMAT2 pf{}; pf.cbSize = sizeof(pf);
                pf.dwMask = PFM_LINESPACING;
                pf.bLineSpacingRule = 5;  // multiple
                pf.dyLineSpacing = 30;    // 1.25x (20 = single)
                SendMessageW(g_editor, EM_SETPARAFORMAT, 0, (LPARAM)&pf);
            }
            g_editorOldProc = (WNDPROC)SetWindowLongPtrW(g_editor, GWLP_WNDPROC, (LONG_PTR)EditorSubProc);
            g_unlockBtn = CreateWindowExW(0, L"BUTTON", L"🔓 输入密码解锁",
                WS_CHILD | BS_PUSHBUTTON, 0, 0, 180, 40, hwnd, (HMENU)ID_UNLOCK_BTN, g_inst, nullptr);
            SendMessageW(g_unlockBtn, WM_SETFONT, (WPARAM)g_fontUI, TRUE);
            ShowWindow(g_unlockBtn, SW_HIDE);
            Layout();
            RebuildMenu();
            LoadCurrentIntoEditor();
            CheckReminders();
            return 0;
        }
        case WM_NOTIFY: {
            NMHDR* nm = (NMHDR*)lp;
            if (nm->hwndFrom == g_editor && nm->code == EN_LINK) {
                ENLINK* link = (ENLINK*)lp;
                if (link->msg == WM_LBUTTONDOWN) {
                    int len = link->chrg.cpMax - link->chrg.cpMin;
                    if (len > 0 && len < 2048) {
                        std::wstring url(len + 1, 0);
                        TEXTRANGEW tr{}; tr.chrg = link->chrg; tr.lpstrText = url.data();
                        SendMessageW(g_editor, EM_GETTEXTRANGE, 0, (LPARAM)&tr);
                        url.resize(len);
                        ShellExecuteW(hwnd, L"open", url.c_str(), nullptr, nullptr, SW_SHOWNORMAL);
                    }
                    return 1;
                }
            }
            return 0;
        }
        case WM_SIZE: Layout(); return 0;
        case WM_DPICHANGED: {
            g_dpi = HIWORD(wp);
            MakeFonts();
            SendMessageW(g_editor, WM_SETFONT, (WPARAM)g_fontEditor, TRUE);
            SendMessageW(g_unlockBtn, WM_SETFONT, (WPARAM)g_fontUI, TRUE);
            RECT* r = (RECT*)lp;
            SetWindowPos(hwnd, nullptr, r->left, r->top, r->right - r->left, r->bottom - r->top,
                         SWP_NOZORDER | SWP_NOACTIVATE);
            Layout(); ApplyHighlight();
            return 0;
        }
        case WM_PAINT: {
            PAINTSTRUCT ps;
            HDC hdc = BeginPaint(hwnd, &ps);
            // double buffer
            RECT rc; GetClientRect(hwnd, &rc);
            HDC mem = CreateCompatibleDC(hdc);
            HBITMAP bmp = CreateCompatibleBitmap(hdc, rc.right, rc.bottom);
            HBITMAP oldBmp = (HBITMAP)SelectObject(mem, bmp);
            IntersectClipRect(mem, ps.rcPaint.left, ps.rcPaint.top,
                              ps.rcPaint.right, ps.rcPaint.bottom);
            PaintMain(mem);
            ExcludeClipRect(hdc, g_editorRect.left, g_editorRect.top,
                            g_editorRect.right, g_editorRect.bottom);
            BitBlt(hdc, ps.rcPaint.left, ps.rcPaint.top,
                   ps.rcPaint.right - ps.rcPaint.left,
                   ps.rcPaint.bottom - ps.rcPaint.top,
                   mem, ps.rcPaint.left, ps.rcPaint.top, SRCCOPY);
            SelectObject(mem, oldBmp); DeleteObject(bmp); DeleteDC(mem);
            EndPaint(hwnd, &ps);
            return 0;
        }
        case WM_ERASEBKGND: return 1;
        case WM_LBUTTONDOWN: {
            POINT pt{GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
            for (int i = 0; i < 6; i++) {
                if (PtInRect(&g_dotHits[i], pt)) {
                    if (i < 5) { g_accent = i; g_dark = false; }
                    else g_dark = !g_dark;
                    ApplyTheme();
                    return 0;
                }
            }
            if (PtInRect(&g_btnPlus, pt)) { NewTab(); return 0; }
            if (PtInRect(&g_btnPrev, pt)) { ScrollTabsToRest(-1); return 0; }
            if (PtInRect(&g_btnNext, pt)) { ScrollTabsToRest(1); return 0; }
            // Press on a tab: a plain click selects it on release;
            // dragging moves it to a new position. The strip itself is
            // not drag-scrolled (original behaviour); scroll buttons step
            // one whole tab so the left edge always aligns, no half tab.
            if (pt.y >= g_tabBarRect.top && pt.y < g_tabBarRect.bottom &&
                pt.x >= g_tabBarRect.left && pt.x < TabStripRight()) {
                g_tabPressIdx = -1;
                for (auto& h : g_tabHits)
                    if (PtInRect(&h.rc, pt)) { g_tabPressIdx = h.idx; break; }
                if (g_tabPressIdx < 0) return 0;
                g_tabDragging = true;
                g_tabDragMoved = false;
                g_tabDragStartX = pt.x;
                g_tabDragStartScroll = g_tabScroll;
                g_tabDragReorder = true;
                g_tabDragMouseX = pt.x;
                g_tabDragTarget = 0; g_tabDragOffsetX = 0; g_tabDragWidth = S(92);
                if (g_tabDragReorder) {
                    std::vector<int> vis, starts; int total, avail, maxScroll;
                    if (TabScrollMetrics(vis, starts, total, avail, maxScroll)) {
                        for (size_t i = 0; i < vis.size(); i++) {
                            if (vis[i] != g_tabPressIdx) continue;
                            g_tabDragWidth = ((i + 1 < starts.size() ? starts[i + 1] : total) - S(3)) - starts[i];
                            g_tabDragOffsetX = pt.x - (g_tabBarRect.left - g_tabScroll + starts[i]);
                            g_tabDragTarget = (int)i;
                            break;
                        }
                    }
                }
                SetCapture(hwnd);
                SetTimer(hwnd, TIMER_TABDRAG, 30, nullptr);
                return 0;
            }
            return 0;
        }
        case WM_MOUSEMOVE: {
            if (g_tabDragging) {
                POINT pt{GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
                g_tabDragMouseX = pt.x;
                int dx = pt.x - g_tabDragStartX;
                if (std::abs(dx) > S(4)) g_tabDragMoved = true;
                if (g_tabDragMoved) {
                    if (pt.x < g_tabBarRect.left + S(28)) g_tabScroll -= S(14);
                    else if (pt.x > TabStripRight() - S(28)) g_tabScroll += S(14);
                    UpdateTabDragTarget();
                    InvalidateRect(hwnd, &g_tabBarRect, FALSE);
                }
                return 0;
            }
            return 0;
        }
        case WM_LBUTTONUP: {
            if (g_tabDragging) {
                POINT pt{GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
                bool moved = g_tabDragMoved;
                bool reorder = g_tabDragReorder;
                int pressIdx = g_tabPressIdx;
                g_tabDragging = false;
                g_tabDragMoved = false;
                g_tabDragReorder = false;
                KillTimer(hwnd, TIMER_TABDRAG);
                ReleaseCapture();
                (void)reorder;
                if (moved) {
                    g_tabPressIdx = pressIdx;
                    ApplyTabReorder();
                    g_tabPressIdx = -1;
                    SnapTabScroll();
                    InvalidateRect(hwnd, &g_tabBarRect, FALSE);
                } else if (pressIdx >= 0 && pressIdx != g_current) {
                    g_tabPressIdx = -1;
                    for (auto& h : g_tabHits)
                        if (h.idx == pressIdx && PtInRect(&h.rc, pt)) {
                            SelectTab(pressIdx, true);
                            break;
                        }
                } else {
                    g_tabPressIdx = -1;
                }
                return 0;
            }
            return 0;
        }
        case WM_CAPTURECHANGED: {
            if (g_tabDragging) {
                g_tabDragging = false;
                g_tabDragMoved = false;
                g_tabDragReorder = false;
                g_tabPressIdx = -1;
                KillTimer(hwnd, TIMER_TABDRAG);
                SnapTabScroll();
                InvalidateRect(hwnd, &g_tabBarRect, FALSE);
            }
            return 0;
        }
        case WM_LBUTTONDBLCLK: {
            POINT pt{GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
            for (auto& h : g_tabHits)
                if (PtInRect(&h.rc, pt)) { RenameTab(h.idx); return 0; }
            return 0;
        }
        case WM_MBUTTONDOWN: {
            POINT pt{GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
            for (auto& h : g_tabHits)
                if (PtInRect(&h.rc, pt)) { CloseTab(h.idx); return 0; }
            return 0;
        }
        case WM_RBUTTONDOWN: {
            POINT pt{GET_X_LPARAM(lp), GET_Y_LPARAM(lp)};
            for (auto& h : g_tabHits) {
                if (PtInRect(&h.rc, pt)) {
                    if (h.idx != g_current) SelectTab(h.idx, false);
                    POINT sp = pt; ClientToScreen(hwnd, &sp);
                    TabContextMenu(h.idx, sp);
                    return 0;
                }
            }
            return 0;
        }
        case WM_COMMAND: {
            int id = LOWORD(wp), code = HIWORD(wp);
            if ((HWND)lp == g_editor && code == EN_CHANGE) {
                if (!g_applyingText) {
                    SyncFromEditor();
                    MarkDirty();
                    SetTimer(hwnd, TIMER_HIGHLIGHT, 350, nullptr);
                    InvalidateRect(hwnd, &g_gutterRect, FALSE);
                    InvalidateRect(hwnd, &g_statusRect, FALSE);
                }
                return 0;
            }
            if ((HWND)lp == g_editor && code == EN_VSCROLL) {
                InvalidateRect(hwnd, &g_gutterRect, FALSE);
                return 0;
            }
            HandleCommand(id);
            return 0;
        }
        case WM_TIMER:
            if (wp == TIMER_TABDRAG) {
                if (g_tabDragging && g_tabDragReorder && g_tabDragMoved) {
                    int before = g_tabScroll;
                    if (g_tabDragMouseX < g_tabBarRect.left + S(28)) g_tabScroll -= S(14);
                    else if (g_tabDragMouseX > TabStripRight() - S(28)) g_tabScroll += S(14);
                    if (g_tabScroll != before) {
                        UpdateTabDragTarget();
                        InvalidateRect(hwnd, &g_tabBarRect, FALSE);
                    }
                }
            } else if (wp == TIMER_AUTOSAVE) {
                KillTimer(hwnd, TIMER_AUTOSAVE);
                SyncFromEditor();
                if (g_dirty) SaveData();
            } else if (wp == TIMER_HIGHLIGHT) {
                KillTimer(hwnd, TIMER_HIGHLIGHT);
                ApplyHighlight();
                InvalidateRect(hwnd, &g_gutterRect, FALSE);
            }
            return 0;
        case WM_QUERYENDSESSION:
            SyncFromEditor(); SaveData();
            return TRUE;
        case WM_ENDSESSION:
            if (wp) { SyncFromEditor(); SaveData(); }
            return 0;
        case WM_CLOSE:
            if (!g_updating) { SyncFromEditor(); SaveData(); }
            SpawnCleanup();
            DestroyWindow(hwnd);
            return 0;
        case WM_DESTROY:
            PostQuitMessage(0);
            return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

#ifndef WKN_TEST
int WINAPI wWinMain(HINSTANCE inst, HINSTANCE, LPWSTR cmdLine, int showCmd) {
    g_inst = inst;
    {
        Gdiplus::GdiplusStartupInput gsi;
        ULONG_PTR gdiToken = 0;
        Gdiplus::GdiplusStartup(&gdiToken, &gsi, nullptr);
    }
    if (cmdLine && wcsstr(cmdLine, L"--wkn-cleanup")) {
        // delete the previous instance's renamed image once it has exited
        const wchar_t* q1 = wcschr(cmdLine, L'"');
        // cmdLine here excludes argv0; find last quoted path
        std::wstring cl = cmdLine;
        size_t a = cl.find(L'"'), b = cl.rfind(L'"');
        if (a != std::wstring::npos && b > a) {
            std::wstring target = cl.substr(a + 1, b - a - 1);
            for (int i = 0; i < 50; i++) {
                SetFileAttributesW(target.c_str(), FILE_ATTRIBUTE_NORMAL);
                if (DeleteFileW(target.c_str())) break;
                if (GetFileAttributesW(target.c_str()) == INVALID_FILE_ATTRIBUTES) break;
                Sleep(200);
            }
        }
        (void)q1;
        return 0;
    }
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    INITCOMMONCONTROLSEX icc{sizeof(icc), ICC_STANDARD_CLASSES};
    InitCommonControlsEx(&icc);
    g_findMsg = RegisterWindowMessageW(FINDMSGSTRINGW);
    g_dpi = GetDpiForSystem();
    MakeFonts();

    WNDCLASSW wc{};
    wc.style = CS_DBLCLKS;
    wc.lpfnWndProc = MainProc;
    wc.hInstance = inst;
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.hIcon = LoadIconW(inst, MAKEINTRESOURCEW(1));
    wc.lpszClassName = L"WukongNotepadMain";
    RegisterClassW(&wc);
    WNDCLASSW dc{};
    dc.lpfnWndProc = InputDlgProc; dc.hInstance = inst;
    dc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    dc.hbrBackground = (HBRUSH)(COLOR_BTNFACE + 1);
    dc.lpszClassName = L"WknDlg";
    RegisterClassW(&dc);
    dc.lpfnWndProc = CatMgrProc; dc.lpszClassName = L"WknCatMgr";
    RegisterClassW(&dc);
    dc.lpfnWndProc = SearchWndProc; dc.lpszClassName = L"WknSearch";
    RegisterClassW(&dc);
    dc.lpfnWndProc = AboutProc; dc.lpszClassName = L"WknAbout";
    RegisterClassW(&dc);

    // load data (prompt for global password before showing main window)
    std::string blob;
    int lr = LoadDataFile(blob);
    if (lr == 1) {
        bool unlocked = false;
        while (!unlocked) {
            std::wstring pw;
            if (!ShowInputDialog(nullptr, L"Dj记事本 V1.5.18",
                    L"记事本已设置全局密码，请输入密码：", L"", true, false, pw)) {
                return 0;
            }
            std::string plain;
            if (DecryptBlob(pw, blob, plain) && DeserializeInner(plain)) {
                g_globalPassword = pw;
                unlocked = true;
            } else {
                MessageBoxW(nullptr, L"密码不正确。", L"提示", MB_OK | MB_ICONWARNING);
            }
        }
    } else if (lr == 0 && g_tabs.empty()) {
        DefaultTabs();
        SaveData();
    } else if (lr == -1) {
        MessageBoxW(nullptr, L"数据文件损坏或无法读取，将以空白记事本启动。原文件未被覆盖，保存后才会写入。",
                    L"提示", MB_OK | MB_ICONWARNING);
        DefaultTabs();
    }
    if (g_tabs.empty()) DefaultTabs();
    for (auto& t : g_tabs) {
        if (t.title == L"欢迎" &&
            t.content.rfind(L"Dj记事本 V", 0) == 0 &&
            t.content.find(L"示例代码高亮") != std::wstring::npos) {
            std::vector<Tab> keep = g_tabs;
            int curKeep = g_current;
            DefaultTabs();
            t.content = g_tabs[0].content;
            g_tabs = keep;
            g_current = curKeep;
            break;
        }
    }

    int w = S(1100), h = S(760);
    int x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
    int y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
    g_hwnd = CreateWindowExW(0, L"WukongNotepadMain", L"Dj记事本 V1.5.18",
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, x, y, w, h, nullptr, nullptr, inst, nullptr);
    if (!g_hwnd) return 1;
    ShowWindow(g_hwnd, showCmd);
    UpdateWindow(g_hwnd);
    SetFocus(g_editor);
    Tab* cur = Cur();
    if (cur && !cur->unlocked) PromptUnlockTab(g_current);

    ACCEL accels[] = {
        {FCONTROL | FVIRTKEY, 'N', ID_NEW_TAB},
        {FCONTROL | FVIRTKEY, 'O', ID_OPEN},
        {FCONTROL | FVIRTKEY, 'S', ID_SAVE},
        {FCONTROL | FSHIFT | FVIRTKEY, 'S', ID_EXPORT},
        {FCONTROL | FVIRTKEY, 'W', ID_CLOSE_TAB},
        {FCONTROL | FVIRTKEY, 'F', ID_FIND},
        {FCONTROL | FVIRTKEY, 'H', ID_REPLACE},
        {FCONTROL | FSHIFT | FVIRTKEY, 'F', ID_SEARCH_ALL},
        {FCONTROL | FSHIFT | FVIRTKEY, 'T', ID_RESTORE_CLOSED},
        {FVIRTKEY, VK_F2, ID_RENAME_TAB},
    };
    HACCEL hacc = CreateAcceleratorTableW(accels, ARRAYSIZE(accels));
    MSG msg;
    while (GetMessageW(&msg, nullptr, 0, 0) > 0) {
        if (g_findDlg && IsDialogMessageW(g_findDlg, &msg)) continue;
        if (g_searchWnd && IsWindowVisible(g_searchWnd) && IsDialogMessageW(g_searchWnd, &msg)) continue;
        if (TranslateAcceleratorW(g_hwnd, hacc, &msg)) continue;
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    return (int)msg.wParam;
}
#endif
