//! Hayate のアドオンを Rust で書くための部品。このファイルだけで完結し、Hayate のソースも、ほかの crate も要らない。
//! ふつうは書き換えない。新しい版が出たら、このファイルだけを差し替える。
//!
//! 使い方: `AddOn` を実装し、`addon!(作り方)` を 1 度書く。例は lib.rs。
//!
//! この DLL は Hayate とは別のプロセスで動く。落ちても Hayate と編集中の文書は残り、次に使うときに読み込み直される。
//!   - 途中の状態は消える。残したいものは fs.* でファイルに書く
//!   - command と op は 5 秒答えないと、止めるかを利用者に尋ねる。部品があるときは 10 秒ほどで自動で止める
//!   - panic は受け止めて、呼んだ側に失敗として伝える (panic = "abort" にはしない)
//!   - op は裏のスレッドから、同時に呼ばれることがある。ほかは画面のスレッドから来る。
//!     画面のスレッドでも、host() の機能を呼んでいる間に次の呼び出しが来ることがあるので、Mutex は持ったまま呼ばない
#![allow(dead_code)]
use std::ffi::c_void;
use std::fmt::{self, Display, Write};
use std::ops::Index;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::OnceLock;

/// アドオン本体。使わないものは書かなくてよい。失敗の理由は Err で返す。
pub trait AddOn: Send + Sync {
    /// 読み込まれたとき 1 度。host().define で、使うものを登録する。
    fn start(&self) -> Result<(), String>;
    /// コマンドが選ばれた。
    fn command(&self, name: &str) -> Result<(), String> { Err(format!("不明なコマンド: {name}")) }
    /// 機能が呼ばれた (スクリプトの hayate.dll.call と job)。
    fn op(&self, name: &str, _args: &Json) -> Result<Json, String> { Err(format!("不明な機能: {name}")) }
    /// 本体の出来事 (open save change close exit suspend notify)。
    fn event(&self, _name: &str, _args: &Json) -> Result<(), String> { Ok(()) }
    /// parent の子ウィンドウを作って、その HWND を返す。大きさは本体が合わせる。part は部品の番号。
    fn create(&self, _kind: &str, _parent: isize, _part: i32, _args: &Json) -> Result<isize, String> { Err("部品はありません".into()) }
    /// 部品への操作 (win.get(id).do)。
    fn part(&self, _part: i32, _kind: &str, name: &str, _v: &Json) -> Result<Json, String> { Err(format!("使えない操作: {name}")) }
    /// 終了や再読み込みのとき。裏のスレッドを止める。
    fn close(&self) {}
}

/// 登録するものの種類。機能の名前は「自分の名前.機能」にする。
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Command, Op, Event, Part }

/// 本体。どのスレッドから使ってもよい (本体の機能は画面のスレッドで動き、終わるまで待つ)。
pub struct Host { table: &'static Table }
/// 本体を使う。start より前には使えない。
pub fn host() -> &'static Host { HOST.get().expect("まだ始まっていません") }
impl Host {
    pub fn version(&self) -> i32 { self.table.version }
    /// 使うものを登録する。
    pub fn define(&self, kind: Kind, name: &str) -> Result<(), String> {
        let k = match kind { Kind::Command => "command", Kind::Op => "op", Kind::Event => "event", Kind::Part => "part" };
        self.ok((self.table.define)(self.table.ctx, wide(k).as_ptr(), wide(name).as_ptr()), || format!("登録できません: {k} {name}"))
    }
    /// 本体の機能を呼ぶ。名前と引数はスクリプトの API と同じ ("ed.text" "ui.message" など)。
    pub fn call(&self, op: &str, args: Json) -> Result<Json, String> {
        unsafe extern "C" fn got(user: *mut c_void, p: *const u16, n: i32) { if let Ok(n) = usize::try_from(n) { if !p.is_null() { *(user as *mut String) = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)); } } }
        let mut out = String::new();
        match (self.table.call)(self.table.ctx, wide(op).as_ptr(), wide(&args.to_string()).as_ptr(), Some(got), &mut out as *mut String as *mut c_void) { 0 if out.is_empty() => Ok(Json::Null), 0 => Json::parse(&out), _ => Err(out) }
    }
    /// スクリプトに出来事を知らせる (hayate.on)。
    pub fn event(&self, name: &str, v: Json) -> Result<(), String> { self.ok((self.table.event)(self.table.ctx, wide(name).as_ptr(), wide(&v.to_string()).as_ptr()), || format!("知らせられません: {name}")) }
    /// 部品の出来事をスクリプトに知らせる (win.get(id).on)。
    pub fn send(&self, part: i32, kind: &str, v: Json) -> Result<(), String> { self.ok((self.table.send)(self.table.ctx, part, wide(kind).as_ptr(), wide(&v.to_string()).as_ptr()), || format!("知らせられません: {kind}")) }
    /// いまの文書の本文。
    pub fn text(&self) -> Result<String, String> { Ok(self.call("ed.text", obj([]))?.str().unwrap_or("").to_string()) }
    /// 新しい文書を開く。
    pub fn new_file(&self, title: &str, text: &str) -> Result<(), String> { self.call("ed.new", obj([("title", title.into()), ("text", text.into())])).map(|_| ()) }
    /// ステータスバーに出す。
    pub fn status(&self, text: &str) -> Result<(), String> { self.call("status", obj([("text", text.into())])).map(|_| ()) }
    fn ok(&self, code: i32, why: impl FnOnce() -> String) -> Result<(), String> { if code == 0 { Ok(()) } else { Err(why()) } }
}

// ------------------------------------------------ JSON
/// JSON の値。v["名前"] と v[番号] で中を読める (なければ Null)。to_string() で JSON の文字列になる。
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Json { #[default] Null, Bool(bool), Num(f64), Str(String), Arr(Vec<Json>), Obj(Vec<(String, Json)>) }
/// { 名前: 値, ... } を作る。
pub fn obj<const N: usize>(v: [(&str, Json); N]) -> Json { Json::Obj(v.into_iter().map(|(k, x)| (k.to_string(), x)).collect()) }
static NULL: Json = Json::Null;
impl Json {
    pub fn str(&self) -> Option<&str> { if let Json::Str(s) = self { Some(s) } else { None } }
    pub fn num(&self) -> Option<f64> { if let Json::Num(n) = self { Some(*n) } else { None } }
    pub fn bool(&self) -> Option<bool> { if let Json::Bool(b) = self { Some(*b) } else { None } }
    /// 配列の中身。配列でなければ空。
    pub fn items(&self) -> &[Json] { if let Json::Arr(v) = self { v } else { &[] } }
    pub fn is_null(&self) -> bool { *self == Json::Null }
    pub fn parse(s: &str) -> Result<Json, String> {
        let mut p = Parser { s, i: 0 }; let v = p.value(0)?; p.space(); if p.i < s.len() { return Err(p.bad()); } Ok(v)
    }
}
impl Index<&str> for Json { type Output = Json; fn index(&self, k: &str) -> &Json { if let Json::Obj(v) = self { v.iter().find(|x| x.0 == k).map_or(&NULL, |x| &x.1) } else { &NULL } } }
impl Index<usize> for Json { type Output = Json; fn index(&self, i: usize) -> &Json { self.items().get(i).unwrap_or(&NULL) } }
impl From<&str> for Json { fn from(s: &str) -> Json { Json::Str(s.into()) } }
impl From<String> for Json { fn from(s: String) -> Json { Json::Str(s) } }
impl From<bool> for Json { fn from(b: bool) -> Json { Json::Bool(b) } }
impl From<f64> for Json { fn from(n: f64) -> Json { Json::Num(n) } }
impl From<i32> for Json { fn from(n: i32) -> Json { Json::Num(n.into()) } }
/// 2 の 53 乗を超える数は、JSON の数の決まりで、下の桁が丸められる。
impl From<usize> for Json { fn from(n: usize) -> Json { Json::Num(n as f64) } }
impl<T: Into<Json>> From<Vec<T>> for Json { fn from(v: Vec<T>) -> Json { Json::Arr(v.into_iter().map(Into::into).collect()) } }
impl Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fn quoted(s: &str, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_char('"')?; let mut from = 0;
            for (i, c) in s.bytes().enumerate() { if c == b'"' || c == b'\\' || c < 32 { f.write_str(&s[from..i])?; from = i + 1; match c { b'"' => f.write_str("\\\"")?, b'\\' => f.write_str("\\\\")?, b'\n' => f.write_str("\\n")?, _ => write!(f, "\\u{c:04x}")? } } }
            f.write_str(&s[from..])?; f.write_char('"')
        }
        match self {
            Json::Null => f.write_str("null"), Json::Bool(b) => write!(f, "{b}"), Json::Num(n) if n.is_finite() => write!(f, "{n}"), Json::Num(_) => f.write_str("null"), Json::Str(s) => quoted(s, f),
            Json::Arr(v) => { f.write_char('[')?; for (i, x) in v.iter().enumerate() { if i > 0 { f.write_char(',')?; } write!(f, "{x}")?; } f.write_char(']') }
            Json::Obj(v) => { f.write_char('{')?; for (i, (k, x)) in v.iter().enumerate() { if i > 0 { f.write_char(',')?; } quoted(k, f)?; write!(f, ":{x}")?; } f.write_char('}') }
        }
    }
}
struct Parser<'a> { s: &'a str, i: usize }
impl Parser<'_> {
    fn bad(&self) -> String { format!("JSON の形が正しくありません ({} バイト目)", self.i) }
    fn peek(&self) -> u8 { self.s.as_bytes().get(self.i).copied().unwrap_or(0) }
    fn space(&mut self) { while matches!(self.peek(), b' ' | b'\t' | b'\r' | b'\n') { self.i += 1; } }
    fn eat(&mut self, c: u8) -> bool { self.space(); let y = self.peek() == c; self.i += y as usize; y }
    fn word(&mut self, w: &str, v: Json) -> Result<Json, String> { if self.s[self.i..].starts_with(w) { self.i += w.len(); Ok(v) } else { Err(self.bad()) } }
    fn value(&mut self, deep: usize) -> Result<Json, String> {
        self.space(); if deep > 200 { return Err("JSON の入れ子が深すぎます".into()); }
        match self.peek() {
            b'"' => Ok(Json::Str(self.string()?)), b't' => self.word("true", Json::Bool(true)), b'f' => self.word("false", Json::Bool(false)), b'n' => self.word("null", Json::Null),
            b'[' => { self.i += 1; let mut v = vec![]; if self.eat(b']') { return Ok(Json::Arr(v)); } loop { v.push(self.value(deep + 1)?); if self.eat(b']') { return Ok(Json::Arr(v)); } if !self.eat(b',') { return Err(self.bad()); } } }
            b'{' => { self.i += 1; let mut v = vec![]; if self.eat(b'}') { return Ok(Json::Obj(v)); } loop { self.space(); if self.peek() != b'"' { return Err(self.bad()); } let k = self.string()?; if !self.eat(b':') { return Err(self.bad()); } v.push((k, self.value(deep + 1)?)); if self.eat(b'}') { return Ok(Json::Obj(v)); } if !self.eat(b',') { return Err(self.bad()); } } }
            b'-' | b'0'..=b'9' => { let a = self.i; while matches!(self.peek(), b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') { self.i += 1; } self.s[a..self.i].parse().map(Json::Num).map_err(|_| self.bad()) }
            _ => Err(self.bad()),
        }
    }
    fn string(&mut self) -> Result<String, String> {
        self.i += 1; let mut o = String::new();
        loop {
            let a = self.i; while !matches!(self.peek(), b'"' | b'\\') { if self.i >= self.s.len() { return Err(self.bad()); } self.i += 1; } o.push_str(&self.s[a..self.i]); self.i += 1; if self.s.as_bytes()[self.i - 1] == b'"' { return Ok(o); }
            let c = self.peek(); self.i += 1;
            o.push(match c {
                b'n' => '\n', b't' => '\t', b'r' => '\r', b'b' => '\x08', b'f' => '\x0c', b'"' | b'\\' | b'/' => c as char,
                b'u' => { let a = self.hex()?; if (0xD800..0xDC00).contains(&a) && self.s[self.i..].starts_with("\\u") { let back = self.i; self.i += 2; let b = self.hex()?; if (0xDC00..0xE000).contains(&b) { char::from_u32(0x10000 + ((a - 0xD800) << 10) + (b - 0xDC00)).unwrap() } else { self.i = back; '\u{FFFD}' } } else { char::from_u32(a).unwrap_or('\u{FFFD}') } }
                _ => return Err(self.bad()),
            });
        }
    }
    fn hex(&mut self) -> Result<u32, String> { let v = self.s.get(self.i..self.i + 4).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit())).and_then(|h| u32::from_str_radix(h, 16).ok()).ok_or_else(|| self.bad())?; self.i += 4; Ok(v) }
}

// ------------------------------------------------ DLL の入り口。形は hayate_addon.h と同じ
pub type Reply = unsafe extern "C" fn(*mut c_void, *const u16, i32);
#[repr(C)]
pub struct Table {
    size: i32, version: i32, ctx: *mut c_void,
    define: extern "C" fn(*mut c_void, *const u16, *const u16) -> i32,
    call: extern "C" fn(*mut c_void, *const u16, *const u16, Option<Reply>, *mut c_void) -> i32,
    event: extern "C" fn(*mut c_void, *const u16, *const u16) -> i32,
    send: extern "C" fn(*mut c_void, i32, *const u16, *const u16) -> i32,
}
// 本体の関数は、どのスレッドから呼んでもよい決まり
unsafe impl Send for Host {}
unsafe impl Sync for Host {}
static HOST: OnceLock<Host> = OnceLock::new();
static ADDON: OnceLock<Box<dyn AddOn>> = OnceLock::new();
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
unsafe fn text(p: *const u16) -> String { if p.is_null() { return String::new(); } let mut n = 0; while *p.add(n) != 0 { n += 1; } String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) }
/// panic を、失敗の理由に変える。
fn guard<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|e| Err(format!("アドオンの中で失敗しました: {}", e.downcast_ref::<String>().map(|s| s.as_str()).or(e.downcast_ref::<&str>().copied()).unwrap_or("理由は不明"))))
}
fn me() -> Result<&'static dyn AddOn, String> { ADDON.get().map(|a| &**a).ok_or("まだ始まっていません".into()) }
#[doc(hidden)]
pub unsafe fn start(t: *const Table, make: fn() -> Box<dyn AddOn>) -> i32 {
    if t.is_null() || (*t).version < 1 || (*t).size < std::mem::size_of::<Table>() as i32 { return 1; }
    let _ = HOST.set(Host { table: &*t }); match guard(|| { let _ = ADDON.set(make()); me()?.start() }) { Ok(()) => 0, Err(e) => { let _ = host().status(&e); 1 } }
}
#[doc(hidden)]
pub unsafe fn call(kind: *const u16, name: *const u16, json: *const u16, reply: Option<Reply>, user: *mut c_void) -> i32 {
    let (k, n, j) = (text(kind), text(name), text(json));
    let r = guard(|| { let (a, j) = (me()?, Json::parse(&j)?); match k.as_str() { "command" => a.command(&n).map(|_| None), "event" => a.event(&n, &j).map(|_| None), "op" => a.op(&n, &j).map(Some), "part" => a.part(j["part"].num().unwrap_or(0.0) as i32, j["type"].str().unwrap_or(""), &n, &j["v"]).map(Some), _ => Err(format!("不明な種類: {k}")) } });
    let (code, s) = match r { Ok(None) => return 0, Ok(Some(v)) => (0, v.to_string()), Err(e) => (1, e) }; if let Some(f) = reply { let v = wide(&s); f(user, v.as_ptr(), v.len() as i32 - 1); } code
}
#[doc(hidden)]
pub unsafe fn create(kind: *const u16, parent: isize, part: i32, json: *const u16) -> isize { let (k, j) = (text(kind), text(json)); guard(|| me()?.create(&k, parent, part, &Json::parse(&j).unwrap_or_default())).unwrap_or(0) }
#[doc(hidden)]
pub fn close() { let _ = guard(|| { me()?.close(); Ok(()) }); }

/// DLL の入り口を作る。crate の一番上に `mod hayate;` を置き、1 度だけ書く。
#[macro_export]
macro_rules! addon {
    ($make:expr) => {
        #[no_mangle] #[allow(non_snake_case)] pub unsafe extern "C" fn HayateStart(t: *const $crate::hayate::Table) -> i32 { $crate::hayate::start(t, || Box::new($make)) }
        #[no_mangle] #[allow(non_snake_case)] pub unsafe extern "C" fn HayateCall(kind: *const u16, name: *const u16, json: *const u16, reply: Option<$crate::hayate::Reply>, user: *mut std::ffi::c_void) -> i32 { $crate::hayate::call(kind, name, json, reply, user) }
        #[no_mangle] #[allow(non_snake_case)] pub unsafe extern "C" fn HayateCreate(kind: *const u16, parent: isize, part: i32, json: *const u16) -> isize { $crate::hayate::create(kind, parent, part, json) }
        #[no_mangle] #[allow(non_snake_case)] pub extern "C" fn HayateClose() { $crate::hayate::close() }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn round_trip() { for s in [r#"{"a":[1,2.5,-3,true,null],"b":"x\"\\\ny","c":{}}"#, "[]", r#""日本語""#, "100000000000000000000"] { assert_eq!(Json::parse(s).unwrap().to_string(), s); } }
    #[test] fn escapes() { assert_eq!(Json::parse(r#""\u3042\ud842\udfb7\/\ud800x\t""#).unwrap().str(), Some("あ𠮷/\u{FFFD}x\t")); assert_eq!(Json::from("\u{1}\t").to_string(), r#""\u0001\u0009""#); assert_eq!(Json::from(f64::NAN).to_string(), "null"); }
    #[test] fn broken() { for s in ["", "{", "[1,]", "[1 2]", r#""a"#, r#""\"#, r#""\u12"#, r#""\uあ""#, "tru", "1 2", "-", r#"{"a"}"#, "{a:1}"] { assert!(Json::parse(s).is_err(), "{s}"); } assert!(Json::parse(&"[".repeat(100_000)).is_err()); }
    #[test] fn index() { let j = Json::parse(r#"{"a":[1,{"b":"c"}]}"#).unwrap(); assert_eq!(j["a"][1]["b"].str(), Some("c")); assert!(j["x"][9]["y"].is_null()); }
    #[test] fn panics() { assert_eq!(guard::<()>(|| panic!("だめ {}", 1)), Err("アドオンの中で失敗しました: だめ 1".into())); }
}
