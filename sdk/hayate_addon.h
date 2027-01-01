// Hayate のアドオンを C++ (または C の関数を公開できる言語) で書くためのヘッダー。64 ビットの DLL にする。
//
// DLL が公開する関数:
//   HayateStart   (必須) 読み込まれたとき 1 度。host->define で機能を登録し、0 を返す
//   HayateCall    (必須) 登録したものが使われたとき。0 なら成功で、reply に JSON を渡す。0 以外なら失敗で、reply に理由を渡す
//                   kind = L"command" : name はコマンド。json は {}
//                   kind = L"op"      : name は機能。スクリプトの hayate.dll.call / job (job は裏のスレッドから来る)
//                   kind = L"event"   : name は出来事 (open save change close exit suspend notify)
//                   kind = L"part"    : name は操作。json は { "part": 番号, "type": 種類, "v": 値 }
//   HayateCreate  (部品を作るとき) parent の子ウィンドウを作って返す。大きさは本体が合わせる
//   HayateClose   (任意) 終了や再読み込みのとき。裏のスレッドを止める
//
// 文字列はすべて UTF-16。渡されたポインターは、関数から戻るまでの間だけ有効。例外を DLL の外に出してはいけない。
// host の関数は、どのスレッドから呼んでもよい (本体の機能は画面のスレッドで動き、終わるまで待つ)。
//
// この DLL は Hayate とは別のプロセスで動く。落ちても Hayate は止まらず、次に使うときに読み込み直される (1 分に 3 回落ちたら止めたままになる)。
//   - 途中の状態は消える。残したいものは fs.* でファイルに書く
//   - 画面のスレッドを長く止めない。command と op は 5 秒答えないと、止めるかを利用者に尋ねる。部品があるときは 10 秒ほどで自動で止める
//   - command と event は、本体が終わりを待たない。op だけが結果を返す
//   - Hayate のプロセスのメモリや窓を直接さわることはできない。本体の機能は host->call で使う
#pragma once
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <vector>

extern "C" {
typedef void (__cdecl *HayateReply)(void* user, const wchar_t* text, int length);
struct HayateHost {
    int size, version; void* ctx;
    /// kind = L"command" L"op" L"event" L"part"。op の名前は「自分の名前.機能」。0 なら成功
    int (__cdecl *define)(void* ctx, const wchar_t* kind, const wchar_t* name);
    /// 本体の機能を呼ぶ。名前と引数はスクリプトの API と同じ (L"ed.text" L"ui.message" など)。0 なら reply に結果の JSON、0 以外なら理由
    int (__cdecl *call)(void* ctx, const wchar_t* op, const wchar_t* json, HayateReply reply, void* user);
    /// スクリプトに出来事を知らせる (hayate.on)
    int (__cdecl *event)(void* ctx, const wchar_t* name, const wchar_t* json);
    /// 部品の出来事をスクリプトに知らせる (win.get(id).on)
    int (__cdecl *send)(void* ctx, int part, const wchar_t* type, const wchar_t* json);
};
__declspec(dllexport) int __cdecl HayateStart(const HayateHost* host);
__declspec(dllexport) int __cdecl HayateCall(const wchar_t* kind, const wchar_t* name, const wchar_t* json, HayateReply reply, void* user);
__declspec(dllexport) HWND __cdecl HayateCreate(const wchar_t* type, HWND parent, int part, const wchar_t* json);
__declspec(dllexport) void __cdecl HayateClose();
}

namespace hayate {
/// JSON の値。読むだけの、小さなもの。形が正しくないところは null になる。
struct Json {
    enum Kind { Null, Bool, Number, String, Array, Object } kind = Null; double num = 0; std::wstring str; std::vector<std::wstring> keys; std::vector<Json> items;
    const Json& operator[](const wchar_t* k) const { static const Json none; for (size_t i = 0; i < keys.size(); i++) if (keys[i] == k) return items[i]; return none; }
    std::wstring text(const wchar_t* def = L"") const { return kind == String ? str : def; }
    double number(double def = 0) const { return kind == Number || kind == Bool ? num : def; }
    static Json parse(const wchar_t* s) { int deep = 0; return value(s, deep); }
private:
    static void skip(const wchar_t*& s) { while (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n') s++; }
    static bool word(const wchar_t*& s, const wchar_t* w) { const wchar_t* p = s; while (*w) if (*p++ != *w++) return false; s = p; return true; }
    static std::wstring quoted(const wchar_t*& s) {
        std::wstring r; s++;
        while (*s && *s != '"') {
            if (*s != '\\') { r += *s++; continue; }
            wchar_t c = *++s; if (!c) break; s++;
            if (c == 'n') r += L'\n'; else if (c == 't') r += L'\t'; else if (c == 'r') r += L'\r'; else if (c == 'b') r += L'\b'; else if (c == 'f') r += L'\f';
            else if (c == 'u') { int v = 0; for (int i = 0; i < 4 && *s; i++, s++) v = v * 16 + (*s <= '9' ? *s - '0' : (*s | 32) - 'a' + 10); r += (wchar_t)v; }
            else r += c;
        }
        if (*s) s++; return r;
    }
    static Json value(const wchar_t*& s, int& deep) {
        Json j; skip(s); if (++deep > 200) { deep--; return j; }
        if (*s == '"') { j.kind = String; j.str = quoted(s); }
        else if (*s == '{' || *s == '[') {
            bool o = *s++ == '{'; j.kind = o ? Object : Array; skip(s);
            while (*s && *s != '}' && *s != ']') {
                if (o) { if (*s != '"') break; j.keys.push_back(quoted(s)); skip(s); if (*s == ':') s++; }
                const wchar_t* at = s; j.items.push_back(value(s, deep)); if (s == at) break; skip(s); if (*s == ',') { s++; skip(s); }
            }
            if (*s) s++;
        }
        else if (word(s, L"true")) { j.kind = Bool; j.num = 1; } else if (word(s, L"false")) j.kind = Bool; else if (word(s, L"null")) { }
        else { wchar_t* e; double v = wcstod(s, &e); if (e != s) { j.kind = Number; j.num = v; s = e; } }
        deep--; return j;
    }
};
/// 文字列を JSON の形にする。
inline std::wstring quote(const std::wstring& s) {
    std::wstring r = L"\""; for (wchar_t c : s) { if (c == '"' || c == '\\') { r += L'\\'; r += c; } else if (c < 32) { wchar_t b[8]; swprintf(b, 8, L"\\u%04x", (int)c); r += b; } else r += c; } return r + L"\"";
}
/// 本体の機能を呼び、結果を受け取る。失敗なら false で、out は理由。
inline bool call(const HayateHost* h, const wchar_t* op, const std::wstring& json, std::wstring& out) {
    out.clear(); return h->call(h->ctx, op, json.c_str(), [](void* u, const wchar_t* t, int n) { ((std::wstring*)u)->assign(t, n); }, &out) == 0;
}
inline int answer(HayateReply r, void* user, const std::wstring& json, int code = 0) { r(user, json.c_str(), (int)json.size()); return code; }
}
