//! 部品「bars」: 数を棒の高さで描く子ウィンドウ。Windows の関数は、使うものだけを自分で宣言している。
//! 画面を多く作るときは、crate の windows-sys などを Cargo.toml に足すとよい。
use crate::hayate::{host, obj};
use std::{collections::HashMap, ffi::c_void, sync::{Mutex, MutexGuard, Once}};

#[repr(C)] #[derive(Default)] struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
#[repr(C)] struct Paint { dc: isize, erase: i32, rect: Rect, restore: i32, update: i32, extra: [u8; 32] }
type Proc = unsafe extern "system" fn(isize, u32, usize, isize) -> isize;
#[repr(C)] struct Class { style: u32, proc: Proc, extra: i32, wextra: i32, module: isize, icon: isize, cursor: isize, back: isize, menu: *const u16, name: *const u16 }
#[link(name = "user32")] extern "system" {
    fn RegisterClassW(c: *const Class) -> u16; fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, module: isize, param: *const c_void) -> isize;
    fn DefWindowProcW(h: isize, m: u32, w: usize, l: isize) -> isize; fn BeginPaint(h: isize, p: *mut Paint) -> isize; fn EndPaint(h: isize, p: *const Paint) -> i32; fn FillRect(dc: isize, r: *const Rect, brush: isize) -> i32;
    fn GetClientRect(h: isize, r: *mut Rect) -> i32; fn InvalidateRect(h: isize, r: *const Rect, erase: i32) -> i32; fn LoadCursorW(module: isize, id: usize) -> isize; fn SetFocus(h: isize) -> isize;
}
#[link(name = "gdi32")] extern "system" { fn CreateSolidBrush(color: u32) -> isize; fn DeleteObject(o: isize) -> i32; }
#[link(name = "kernel32")] extern "system" { fn GetModuleHandleExW(flags: u32, at: *const c_void, out: *mut isize) -> i32; }

struct Bars { part: i32, v: Vec<f64> }
/// HWND ごとの中身。
static ALL: Mutex<Option<HashMap<isize, Bars>>> = Mutex::new(None);
fn all() -> MutexGuard<'static, Option<HashMap<isize, Bars>>> { ALL.lock().unwrap_or_else(|e| e.into_inner()) }
fn find<T>(part: i32, f: impl FnOnce(isize, &mut Bars) -> T) -> Result<T, String> { all().iter_mut().flatten().find(|x| x.1.part == part).map(|(h, b)| f(*h, b)).ok_or("部品がありません".into()) }

unsafe extern "system" fn proc(h: isize, m: u32, w: usize, l: isize) -> isize {
    let (paint, click, gone) = (0x000F, 0x0201, 0x0082);   // WM_PAINT, WM_LBUTTONDOWN, WM_NCDESTROY
    let mut r = Rect::default();
    if m == paint {
        let v = all().iter().flatten().find(|x| *x.0 == h).map_or(vec![], |x| x.1.v.clone()); let mut p: Paint = std::mem::zeroed(); let dc = BeginPaint(h, &mut p); GetClientRect(h, &mut r);
        let (white, blue) = (CreateSolidBrush(0xFFFFFF), CreateSolidBrush(0xC56F1F)); FillRect(dc, &r, white); let top = v.iter().fold(1.0, |a: f64, b| a.max(*b)); let n = v.len() as i64;
        for (i, x) in v.iter().enumerate() { let at = |i: i64| (r.right as i64 * i / n) as i32; FillRect(dc, &Rect { left: at(i as i64) + 2, top: r.bottom - (r.bottom as f64 * x / top) as i32, right: at(i as i64 + 1) - 2, bottom: r.bottom }, blue); }
        DeleteObject(white); DeleteObject(blue); EndPaint(h, &p); return 0;
    }
    if m == click {
        GetClientRect(h, &mut r); let hit = all().iter().flatten().find(|x| *x.0 == h).map(|x| (x.1.part, x.1.v.len()));   // 本体を呼ぶ前に、Mutex を放しておく
        if let Some((part, n)) = hit { if n > 0 && r.right > 0 { let x = (l & 0xFFFF) as i16 as i64; let _ = host().send(part, "pick", obj([("index", ((x * n as i64 / r.right as i64) as i32).into())])); } } SetFocus(h); return 0;
    }
    if m == gone { if let Some(a) = all().as_mut() { a.remove(&h); } }
    DefWindowProcW(h, m, w, l)
}

pub fn create(parent: isize, part: i32) -> Result<isize, String> {
    static ONCE: Once = Once::new(); let name: Vec<u16> = "HayateRustSampleBars\0".encode_utf16().collect();
    unsafe {
        let mut me = 0; GetModuleHandleExW(4 | 2, proc as *const c_void, &mut me);   // この DLL 自身
        ONCE.call_once(|| { RegisterClassW(&Class { style: 0, proc, extra: 0, wextra: 0, module: me, icon: 0, cursor: LoadCursorW(0, 32512), back: 0, menu: std::ptr::null(), name: name.as_ptr() }); });
        let h = CreateWindowExW(0, name.as_ptr(), std::ptr::null(), 0x5000_0000, 0, 0, 10, 10, parent, 0, me, std::ptr::null()); if h == 0 { return Err("窓を作れません".into()); }   // WS_CHILD | WS_VISIBLE
        all().get_or_insert_with(HashMap::new).insert(h, Bars { part, v: vec![] }); Ok(h)
    }
}
pub fn set(part: i32, v: Vec<f64>) -> Result<(), String> { let h = find(part, |h, b| { b.v = v; h })?; unsafe { InvalidateRect(h, std::ptr::null(), 1); } Ok(()) }
pub fn get(part: i32) -> Result<Vec<f64>, String> { find(part, |_, b| b.v.clone()) }
