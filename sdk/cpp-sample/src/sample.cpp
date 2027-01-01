// C++ で書くアドオンの見本。コマンド「count」、機能「cpp.count」、部品「bars」、保存の知らせの 4 つを持つ。
#include "../../hayate_addon.h"
#include <map>

static const HayateHost* host;
struct Bars { HWND h; std::vector<double> v; };
static std::map<int, Bars> bars;   // 画面のスレッドだけで使う

static std::wstring count(const std::wstring& s) {
    long long chars = 0, lines = 1, words = 0; bool in = false;
    for (wchar_t c : s) { if (c == '\n') lines++; bool w = c > 32; if (w && !in) words++; in = w; if (c != '\r' && c != '\n' && (c & 0xFC00) != 0xDC00) chars++; }   // サロゲートの組は 1 文字
    wchar_t b[128]; swprintf(b, 128, L"{\"chars\":%lld,\"lines\":%lld,\"words\":%lld}", chars, lines, words); return b;
}

static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    int id = (int)GetWindowLongPtrW(h, GWLP_USERDATA); auto it = bars.find(id); if (it == bars.end()) return DefWindowProcW(h, m, w, l); auto& v = it->second.v; RECT r; GetClientRect(h, &r); int n = (int)v.size();
    if (m == WM_PAINT) {
        PAINTSTRUCT p; HDC dc = BeginPaint(h, &p); FillRect(dc, &r, (HBRUSH)GetStockObject(WHITE_BRUSH)); HBRUSH b = CreateSolidBrush(RGB(31, 111, 197)); double top = 1; for (double x : v) if (x > top) top = x;
        for (int i = 0; i < n; i++) { RECT q = { (LONG)((long long)r.right * i / n + 2), r.bottom - (LONG)(r.bottom * v[i] / top), (LONG)((long long)r.right * (i + 1) / n - 2), r.bottom }; FillRect(dc, &q, b); }
        DeleteObject(b); EndPaint(h, &p); return 0;
    }
    if (m == WM_LBUTTONDOWN && n > 0 && r.right > 0) { wchar_t b[64]; swprintf(b, 64, L"{\"index\":%d}", (int)((long long)(short)LOWORD(l) * n / r.right)); host->send(host->ctx, id, L"pick", b); SetFocus(h); return 0; }
    if (m == WM_NCDESTROY) bars.erase(it);
    return DefWindowProcW(h, m, w, l);
}

int HayateStart(const HayateHost* h) {
    if (h->version < 1) return 1; host = h; return h->define(h->ctx, L"command", L"count") | h->define(h->ctx, L"op", L"cpp.count") | h->define(h->ctx, L"part", L"bars") | h->define(h->ctx, L"event", L"save");
}

int HayateCall(const wchar_t* kind, const wchar_t* name, const wchar_t* json, HayateReply reply, void* user) {
    try {
        std::wstring k = kind, n = name, out; hayate::Json a = hayate::Json::parse(json);
        if (k == L"command") {
            if (!hayate::call(host, L"ed.text", L"{}", out)) return hayate::answer(reply, user, out, 1); hayate::Json r = hayate::Json::parse(count(hayate::Json::parse(out.c_str()).text()).c_str());
            wchar_t b[128]; swprintf(b, 128, L"文字 %.0f / 単語 %.0f / 行 %.0f\n", r[L"chars"].number(), r[L"words"].number(), r[L"lines"].number());
            if (!hayate::call(host, L"ed.new", L"{\"title\":\"文字数\",\"text\":" + hayate::quote(b) + L"}", out)) return hayate::answer(reply, user, out, 1); return 0;
        }
        if (k == L"op") { if (a[L"text"].kind != hayate::Json::String) return hayate::answer(reply, user, L"text を指定してください", 1); return hayate::answer(reply, user, count(a[L"text"].str)); }
        if (k == L"event") { hayate::call(host, L"status", L"{\"text\":\"C++ の見本: 保存しました\"}", out); return 0; }
        if (k == L"part") {
            auto it = bars.find((int)a[L"part"].number()); if (it == bars.end()) return hayate::answer(reply, user, L"部品がありません", 1);
            if (n == L"set") { it->second.v.clear(); for (auto& x : a[L"v"].items) it->second.v.push_back(x.number()); InvalidateRect(it->second.h, nullptr, TRUE); return 0; }
            if (n == L"get") { std::wstring r = L"["; for (double x : it->second.v) { wchar_t b[40]; swprintf(b, 40, L"%s%g", r.size() > 1 ? L"," : L"", x); r += b; } return hayate::answer(reply, user, r + L"]"); }
            return hayate::answer(reply, user, L"使えない操作: " + n, 1);
        }
        return hayate::answer(reply, user, L"不明な種類です", 1);
    } catch (...) { return hayate::answer(reply, user, L"C++ の側で失敗しました", 1); }
}

HWND HayateCreate(const wchar_t*, HWND parent, int part, const wchar_t*) {
    static ATOM cls = 0; HINSTANCE me; GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, (LPCWSTR)&proc, &me);
    if (!cls) { WNDCLASSW c = {}; c.lpfnWndProc = proc; c.hInstance = me; c.hCursor = LoadCursorW(nullptr, (LPCWSTR)IDC_ARROW); c.lpszClassName = L"HayateSampleBars"; cls = RegisterClassW(&c); }
    HWND h = CreateWindowExW(0, L"HayateSampleBars", L"", WS_CHILD | WS_VISIBLE, 0, 0, 10, 10, parent, nullptr, me, nullptr); if (!h) return nullptr; auto v = bars[part].v; bars[part] = { h, v }; SetWindowLongPtrW(h, GWLP_USERDATA, part); return h;
}
void HayateClose() { }
