//! v1.3.0 additions: address-bar paste-and-go menu, centered rounded
//! password/default-browser prompt, bookmark bar with drag-to-bookmark,
//! star group picker + site-info panel, incognito helpers, mouse
//! gestures, default-browser registration/check.
//! STATE is only accessed via crate::with_state/with_state_mut
//! (try_borrow) and never held across Win32 calls.
use crate::*;
use std::cell::{Cell, RefCell};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, REG_SZ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

const CF_UNICODETEXT: u32 = 13;

// ---------- clipboard ----------
pub fn clipboard_text() -> String {
    unsafe {
        if OpenClipboard(None).is_err() {
            return String::new();
        }
        let mut out = String::new();
        if let Ok(handle) = GetClipboardData(CF_UNICODETEXT) {
            if !handle.0.is_null() {
                let ptr = GlobalLock(HGLOBAL(handle.0));
                if !ptr.is_null() {
                    let mut len = 0usize;
                    let p = ptr as *const u16;
                    while len < 65536 && *p.add(len) != 0 {
                        len += 1;
                    }
                    out = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                    let _ = GlobalUnlock(HGLOBAL(handle.0));
                }
            }
        }
        let _ = CloseClipboard();
        out
    }
}

pub fn clipboard_set_text(text: &str) {
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let wide_text: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        if let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, wide_text.len() * 2) {
            let ptr = GlobalLock(mem);
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(
                    wide_text.as_ptr(),
                    ptr as *mut u16,
                    wide_text.len(),
                );
                let _ = GlobalUnlock(mem);
                // ownership passes to the clipboard on success
                let _ = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

// ---------- 1. address-bar context menu: paste-and-go / paste-and-search ----------
pub fn edit_context_menu(edit: HWND, screen_pt: POINT) {
    let clip = clipboard_text();
    let label = logic::paste_menu_label(&clip);
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        if let Some(label) = &label {
            let w = wide(label);
            let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(w.as_ptr()));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        }
        let can_undo = SendMessageW(edit, 0x00C6, None, None).0 != 0; // EM_CANUNDO
        let (mut sel_start, mut sel_end) = (0i32, 0i32);
        let _ = SendMessageW(
            edit,
            0x00B0, // EM_GETSEL
            Some(WPARAM(&mut sel_start as *mut i32 as usize)),
            Some(LPARAM(&mut sel_end as *mut i32 as isize)),
        );
        let has_sel = sel_end > sel_start;
        let has_clip = !clip.trim().is_empty();
        let items: [(usize, &str, bool); 6] = [
            (2, "撤销", can_undo),
            (3, "剪切", has_sel),
            (4, "复制", has_sel),
            (5, "粘贴", has_clip),
            (6, "删除", has_sel),
            (7, "全选", true),
        ];
        for (id, name, enabled) in items {
            let w = wide(name);
            let flags = if enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
            let _ = AppendMenuW(menu, flags, id, PCWSTR(w.as_ptr()));
        }
        let main = with_state(|s| s.hwnd).unwrap_or_default();
        let _ = SetForegroundWindow(main);
        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_RIGHTBUTTON,
            screen_pt.x,
            screen_pt.y,
            Some(0),
            main,
            None,
        )
        .0;
        let _ = DestroyMenu(menu);
        match cmd {
            1 => navigate_active(clip.trim()),
            2 => { let _ = SendMessageW(edit, WM_UNDO, None, None); }
            3 => { let _ = SendMessageW(edit, WM_CUT, None, None); }
            4 => { let _ = SendMessageW(edit, WM_COPY, None, None); }
            5 => { let _ = SendMessageW(edit, WM_PASTE, None, None); }
            6 => { let _ = SendMessageW(edit, WM_CLEAR, None, None); }
            7 => {
                let _ = SetFocus(Some(edit));
                let _ = SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            }
            _ => {}
        }
    }
}

// ---------- shared popup painting helpers ----------
fn rounded_rect_fill(hdc: Gdi::HDC, rc: &RECT, radius: i32, bg: (u32, u32, u32),
                     border: Option<(u32, u32, u32)>) {
    unsafe {
        let brush = Gdi::CreateSolidBrush(rgb(bg.0, bg.1, bg.2));
        let old_b = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(brush.0));
        let pen = match border {
            Some(c) => Gdi::CreatePen(Gdi::PS_SOLID, tpen(1), rgb(c.0, c.1, c.2)),
            None => Gdi::HPEN(Gdi::GetStockObject(Gdi::NULL_PEN).0),
        };
        let old_p = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(pen.0));
        let r = trect(rc);
        let _ = Gdi::RoundRect(hdc, r.left, r.top, r.right, r.bottom,
                               radius * 2 * ss(), radius * 2 * ss());
        let _ = Gdi::SelectObject(hdc, old_b);
        let _ = Gdi::SelectObject(hdc, old_p);
        let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(brush.0));
        if border.is_some() {
            let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
        }
    }
}

fn draw_text(hdc: Gdi::HDC, text: &str, rc: &RECT, px: i32, bold: bool,
             col: (u32, u32, u32), flags: Gdi::DRAW_TEXT_FORMAT) {
    // Never call DrawTextW with an empty buffer: dialog bodies keep
    // blank lines, and on stripped Windows that empty call crashed
    // the smart-grouping confirm dialog (0xC0000005, v1.3.1 bug 8)
    // before the button labels were painted (bug 7).
    if text.is_empty() {
        return;
    }
    let mut buf: Vec<u16> = text.encode_utf16().collect();
    let font = ui_font(px, bold);
    unsafe {
        let old_f = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(font.0));
        let _ = Gdi::SetBkMode(hdc, Gdi::TRANSPARENT);
        let _ = Gdi::SetTextColor(hdc, rgb(col.0, col.1, col.2));
        let mut trc = *rc;
        let _ = Gdi::DrawTextW(hdc, &mut buf, &mut trc, flags);
        let _ = Gdi::SelectObject(hdc, old_f);
        let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
    }
}

/// Key / globe / sunglasses glyph for prompt title bars (white on theme).
fn draw_prompt_icon(hdc: Gdi::HDC, icon: u8, cx: i32, cy: i32) {
    let white = (0xFF, 0xFF, 0xFF);
    match icon {
        1 => {
            // globe: circle + meridian + equator
            unsafe {
                let pen = Gdi::CreatePen(Gdi::PS_SOLID, tpen(2), rgb(255, 255, 255));
                let old_p = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(pen.0));
                let old_b = Gdi::SelectObject(hdc, Gdi::GetStockObject(Gdi::NULL_BRUSH));
                let r = trect(&RECT { left: cx - 8, top: cy - 8, right: cx + 8, bottom: cy + 8 });
                let _ = Gdi::Ellipse(hdc, r.left, r.top, r.right, r.bottom);
                let r2 = trect(&RECT { left: cx - 4, top: cy - 8, right: cx + 4, bottom: cy + 8 });
                let _ = Gdi::Ellipse(hdc, r2.left, r2.top, r2.right, r2.bottom);
                let _ = Gdi::SelectObject(hdc, old_p);
                let _ = Gdi::SelectObject(hdc, old_b);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
            }
            polyline(hdc, &[(cx - 8, cy), (cx + 8, cy)], white, 2);
        }
        2 => draw_sunglasses(hdc, cx, cy, white),
        3 => {
            // </> script glyph
            polyline(hdc, &[(cx - 4, cy - 6), (cx - 10, cy), (cx - 4, cy + 6)], white, 2);
            polyline(hdc, &[(cx + 4, cy - 6), (cx + 10, cy), (cx + 4, cy + 6)], white, 2);
            polyline(hdc, &[(cx + 2, cy - 7), (cx - 2, cy + 7)], white, 2);
        }
        4 | 5 | 6 | 7 => {
            // info / question / error / warning: ring + glyph
            // (error and warning also recolor the title bar, see
            // prompt_accent)
            unsafe {
                let pen = Gdi::CreatePen(Gdi::PS_SOLID, tpen(2), rgb(255, 255, 255));
                let old_p = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(pen.0));
                let old_b = Gdi::SelectObject(hdc, Gdi::GetStockObject(Gdi::NULL_BRUSH));
                let r = trect(&RECT { left: cx - 9, top: cy - 9, right: cx + 9, bottom: cy + 9 });
                let _ = Gdi::Ellipse(hdc, r.left, r.top, r.right, r.bottom);
                let _ = Gdi::SelectObject(hdc, old_p);
                let _ = Gdi::SelectObject(hdc, old_b);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
            }
            // glyphs as strokes (this runs inside the supersample pass)
            match icon {
                4 => {
                    circle_fill(hdc, &RECT { left: cx - 1, top: cy - 7, right: cx + 2, bottom: cy - 4 }, white);
                    polyline(hdc, &[(cx, cy - 1), (cx, cy + 6)], white, 2);
                }
                5 => {
                    polyline(hdc, &[(cx - 4, cy - 4), (cx - 2, cy - 7), (cx + 2, cy - 7),
                                    (cx + 4, cy - 4), (cx + 4, cy - 1), (cx, cy + 2), (cx, cy + 4)],
                             white, 2);
                    circle_fill(hdc, &RECT { left: cx - 1, top: cy + 6, right: cx + 2, bottom: cy + 8 }, white);
                }
                _ => {
                    polyline(hdc, &[(cx, cy - 6), (cx, cy + 2)], white, 2);
                    circle_fill(hdc, &RECT { left: cx - 1, top: cy + 5, right: cx + 2, bottom: cy + 8 }, white);
                }
            }
        }
        _ => {
            // key: ring + shaft + teeth
            unsafe {
                let pen = Gdi::CreatePen(Gdi::PS_SOLID, tpen(2), rgb(255, 255, 255));
                let old_p = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(pen.0));
                let old_b = Gdi::SelectObject(hdc, Gdi::GetStockObject(Gdi::NULL_BRUSH));
                let r = trect(&RECT { left: cx - 9, top: cy - 5, right: cx + 1, bottom: cy + 5 });
                let _ = Gdi::Ellipse(hdc, r.left, r.top, r.right, r.bottom);
                let _ = Gdi::SelectObject(hdc, old_p);
                let _ = Gdi::SelectObject(hdc, old_b);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(pen.0));
            }
            polyline(hdc, &[(cx + 1, cy), (cx + 10, cy)], white, 2);
            polyline(hdc, &[(cx + 7, cy), (cx + 7, cy + 5)], white, 2);
            polyline(hdc, &[(cx + 10, cy), (cx + 10, cy + 6)], white, 2);
        }
    }
}

/// Sunglasses glyph (incognito), supersampled by callers.
pub fn draw_sunglasses(hdc: Gdi::HDC, cx: i32, cy: i32, c: (u32, u32, u32)) {
    // temples + bridge
    polyline(hdc, &[(cx - 11, cy - 5), (cx - 8, cy - 3)], c, 2);
    polyline(hdc, &[(cx + 11, cy - 5), (cx + 8, cy - 3)], c, 2);
    polyline(hdc, &[(cx - 2, cy - 4), (cx, cy - 5), (cx + 2, cy - 4)], c, 2);
    // two rounded lenses, filled
    for dx in [-6, 6] {
        let rc = RECT { left: cx + dx - 5, top: cy - 4, right: cx + dx + 5, bottom: cy + 5 };
        rounded_rect_fill(hdc, &rc, 4, c, None);
    }
}

// ---------- 2. centered rounded prompt (ALL dialogs, v1.3.0 item 10) ----------
// Baseline rule: every popup in the program (info / confirm / error /
// input / password save-update / script install / ...) goes through
// this self-drawn centered rounded theme window; system MessageBox
// is only the fallback when this window cannot be created, plus the
// panic/crash handlers in main.rs where creating a window is unsafe.
#[derive(Clone)]
struct PromptSpec {
    title: String,
    icon: u8,
    lines: Vec<String>,
    buttons: Vec<String>,
    /// Button chosen by Enter and painted as primary.
    default_idx: usize,
    /// First body line bold (headline style); message dialogs opt out.
    bold_first: bool,
    /// Full text for Ctrl+C.
    copy_text: String,
}
thread_local! {
    static PROMPT: RefCell<Option<PromptSpec>> = const { RefCell::new(None) };
    static PROMPT_RESULT: Cell<i32> = const { Cell::new(-2) };
    static PROMPT_HOVER: Cell<i32> = const { Cell::new(-1) };
    static PROMPT_WIN: Cell<isize> = const { Cell::new(0) };
    static PROMPT_SCROLL: Cell<i32> = const { Cell::new(0) };
    /// Shared modal depth (prompt + input prompt): the main window is
    /// re-enabled only when the outermost dialog closes.
    static MODAL_DEPTH: Cell<i32> = const { Cell::new(0) };
}

fn modal_enter(main: HWND) {
    let depth = MODAL_DEPTH.with(|c| c.get());
    MODAL_DEPTH.with(|c| c.set(depth + 1));
    if depth == 0 && !main.0.is_null() {
        unsafe { let _ = EnableWindow(main, false); }
    }
}

fn modal_exit(main: HWND) {
    let depth = (MODAL_DEPTH.with(|c| c.get()) - 1).max(0);
    MODAL_DEPTH.with(|c| c.set(depth));
    if depth == 0 && !main.0.is_null() {
        unsafe {
            let _ = EnableWindow(main, true);
            let _ = SetForegroundWindow(main);
        }
    }
}

/// Title-bar / primary-button color: theme, except error (red) and
/// warning (amber) dialogs carry their own error styling.
fn prompt_accent(icon: u8) -> (u32, u32, u32) {
    match icon {
        6 => (0xC0, 0x39, 0x2B),
        7 => (0xD9, 0x8E, 0x00),
        _ => theme_primary(),
    }
}

fn prompt_size(spec: &PromptSpec) -> (i32, i32) {
    let text_w = spec.lines.iter()
        .map(|l| logic::text_width_est(l, 13)).max().unwrap_or(0) + 48;
    let btn_w: i32 = spec.buttons.iter()
        .map(|b| (logic::text_width_est(b, 13) + 38).max(92) + 10).sum::<i32>() + 26;
    let (screen_w, screen_h) = unsafe {
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    };
    let w = text_w.max(btn_w).clamp(420, 600).min((screen_w - 32).max(320));
    // Body lines start at y=66, 23px each, clip bottom is h-58:
    // height must cover 66 + lines*23 + 58 plus padding, or even a
    // one-line dialog overflows by 6px and shows a scrollbar
    // (v1.3.2 bug 5). +78 leaves the body fully visible.
    let h = (52 + spec.lines.len() as i32 * 23 + 78)
        .min((screen_h - 80).max(260));
    (w, h)
}

/// How far the body can scroll (0 when everything fits).
fn prompt_max_scroll(h: i32, line_count: usize) -> i32 {
    (66 + line_count as i32 * 23 - (h - 58)).max(0)
}

fn prompt_scroll_by(hwnd: HWND, delta: i32) {
    let lines = PROMPT.with(|p| {
        p.try_borrow().ok().and_then(|p| p.as_ref().map(|s| s.lines.len()))
    }).unwrap_or(0);
    let mut rc = RECT::default();
    unsafe { let _ = GetClientRect(hwnd, &mut rc); }
    let max = prompt_max_scroll(rc.bottom, lines);
    let next = (PROMPT_SCROLL.with(|c| c.get()) + delta).clamp(0, max);
    if next != PROMPT_SCROLL.with(|c| c.get()) {
        PROMPT_SCROLL.with(|c| c.set(next));
        unsafe { let _ = Gdi::InvalidateRect(Some(hwnd), None, false); }
    }
}

fn prompt_btn_rects(w: i32, h: i32, buttons: &[String]) -> Vec<RECT> {
    let mut rects = Vec::new();
    let mut right = w - 18;
    for label in buttons.iter().rev() {
        let bw = (logic::text_width_est(label, 13) + 38).max(92);
        rects.push(RECT { left: right - bw, top: h - 50, right, bottom: h - 16 });
        right -= bw + 10;
    }
    rects.reverse();
    rects
}

fn prompt_close(result: i32) {
    PROMPT_RESULT.with(|c| c.set(result));
    let win = PROMPT_WIN.with(|c| c.get());
    PROMPT_WIN.with(|c| c.set(0));
    if win != 0 {
        unsafe { let _ = DestroyWindow(HWND(win as *mut _)); }
    }
}

extern "system" fn prompt_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = Gdi::PAINTSTRUCT::default();
                let hdc = Gdi::BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let spec = PROMPT.with(|p| {
                    p.try_borrow().ok().and_then(|p| p.as_ref().cloned())
                });
                if let Some(spec) = spec {
                    let (title, icon, lines, buttons) =
                        (spec.title, spec.icon, spec.lines, spec.buttons);
                    let hover = PROMPT_HOVER.with(|c| c.get());
                    let scroll = PROMPT_SCROLL.with(|c| c.get());
                    let primary = prompt_accent(icon);
                    let max_scroll = prompt_max_scroll(rc.bottom, lines.len());
                    with_supersample(hdc, &rc, |mem| {
                        fill(mem, &rc, (0xFF, 0xFF, 0xFF));
                        rounded_rect_fill(mem, &rc, 16, (0xFF, 0xFF, 0xFF),
                                          Some(if icon == 6 { (0xE6, 0xB8, 0xB0) } else { (0xD5, 0xDC, 0xE8) }));
                        // theme title bar (rounded top, square bottom overlap)
                        let bar = RECT { left: 0, top: 0, right: rc.right, bottom: 52 };
                        rounded_rect_fill(mem, &bar, 16, primary, None);
                        fill(mem, &RECT { left: 0, top: 36, right: rc.right, bottom: 52 }, primary);
                        draw_prompt_icon(mem, icon, 30, 26);
                        // scrollbar thumb when the body overflows
                        if max_scroll > 0 {
                            let track = RECT { left: rc.right - 11, top: 60,
                                               right: rc.right - 5, bottom: rc.bottom - 60 };
                            rounded_rect_fill(mem, &track, 3, (0xE6, 0xED, 0xF5), None);
                            let view = (rc.bottom - 58 - 66).max(1);
                            let total = view + max_scroll;
                            let thumb_h = ((track.bottom - track.top) * view / total).max(28);
                            let thumb_y = track.top + (track.bottom - track.top - thumb_h)
                                * scroll.min(max_scroll) / max_scroll;
                            rounded_rect_fill(mem, &RECT { left: track.left, top: thumb_y,
                                right: track.right, bottom: thumb_y + thumb_h }, 3,
                                (0xB9, 0xC6, 0xD6), None);
                        }
                        // button shapes
                        for (i, brc) in prompt_btn_rects(rc.right, rc.bottom, &buttons).iter().enumerate() {
                            if i == spec.default_idx {
                                rounded_rect_fill(mem, brc, 10,
                                    if hover == i as i32 { logic::darken(primary, 0.12) } else { primary }, None);
                            } else {
                                rounded_rect_fill(mem, brc, 10,
                                    if hover == i as i32 { theme_hover() } else { (0xFF, 0xFF, 0xFF) },
                                    Some((0xC9, 0xD4, 0xE0)));
                            }
                        }
                    });
                    draw_text(hdc, &title,
                              &RECT { left: 52, top: 0, right: rc.right - 44, bottom: 52 },
                              15, true, (0xFF, 0xFF, 0xFF),
                              Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                    draw_text(hdc, "×",
                              &RECT { left: rc.right - 44, top: 0, right: rc.right - 8, bottom: 52 },
                              18, false, (0xFF, 0xFF, 0xFF),
                              Gdi::DT_CENTER | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                    for (i, (label, brc)) in buttons.iter()
                        .zip(prompt_btn_rects(rc.right, rc.bottom, &buttons)).enumerate()
                    {
                        draw_text(hdc, label, &brc, 13, i == spec.default_idx,
                                  if i == spec.default_idx { (0xFF, 0xFF, 0xFF) } else { COL_TEXT },
                                  Gdi::DT_CENTER | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                    }
                    // body text, clipped between title bar and buttons
                    let saved_dc = Gdi::SaveDC(hdc);
                    let _ = Gdi::IntersectClipRect(hdc, 0, 52, rc.right, rc.bottom - 58);
                    for (i, line) in lines.iter().enumerate() {
                        let y = 66 + i as i32 * 23 - scroll;
                        if y + 23 < 52 || y > rc.bottom - 58 {
                            continue;
                        }
                        draw_text(hdc, line,
                                  &RECT { left: 22, top: y, right: rc.right - 22, bottom: y + 23 },
                                  13, spec.bold_first && i == 0, COL_TEXT,
                                  Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                    }
                    let _ = Gdi::RestoreDC(hdc, saved_dc);
                }
                let _ = Gdi::EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let buttons = PROMPT.with(|p| {
                    p.try_borrow().ok().and_then(|p| p.as_ref().map(|s| s.buttons.clone()))
                }).unwrap_or_default();
                let hover = prompt_btn_rects(rc.right, rc.bottom, &buttons)
                    .iter().position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
                    .map(|i| i as i32).unwrap_or(-1);
                if PROMPT_HOVER.with(|c| c.get()) != hover {
                    PROMPT_HOVER.with(|c| c.set(hover));
                    let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                if x >= rc.right - 44 && y < 52 {
                    prompt_close(-1);
                    return LRESULT(0);
                }
                let buttons = PROMPT.with(|p| {
                    p.try_borrow().ok().and_then(|p| p.as_ref().map(|s| s.buttons.clone()))
                }).unwrap_or_default();
                if let Some(i) = prompt_btn_rects(rc.right, rc.bottom, &buttons)
                    .iter().position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
                {
                    prompt_close(i as i32);
                }
                LRESULT(0)
            }
            0x020A => {
                // WM_MOUSEWHEEL: scroll long dialog bodies
                let delta = (((wparam.0 >> 16) & 0xffff) as i16) as i32;
                prompt_scroll_by(hwnd, -delta / 120 * 69);
                LRESULT(0)
            }
            WM_KEYDOWN => {
                match wparam.0 {
                    0x1B => prompt_close(-1), // Esc
                    0x0D => {
                        // Enter = default button
                        let idx = PROMPT.with(|p| {
                            p.try_borrow().ok()
                                .and_then(|p| p.as_ref().map(|s| s.default_idx))
                        }).unwrap_or(0);
                        prompt_close(idx as i32);
                    }
                    0x26 => prompt_scroll_by(hwnd, -23),  // Up
                    0x28 => prompt_scroll_by(hwnd, 23),   // Down
                    0x21 => prompt_scroll_by(hwnd, -230), // PgUp
                    0x22 => prompt_scroll_by(hwnd, 230),  // PgDn
                    0x24 => prompt_scroll_by(hwnd, -100000), // Home
                    0x23 => prompt_scroll_by(hwnd, 100000),  // End
                    0x43 => {
                        // Ctrl+C copies the full dialog text
                        if GetKeyState(VK_CONTROL.0 as i32) < 0 {
                            let text = PROMPT.with(|p| {
                                p.try_borrow().ok()
                                    .and_then(|p| p.as_ref().map(|s| s.copy_text.clone()))
                            }).unwrap_or_default();
                            if !text.is_empty() {
                                clipboard_set_text(&text);
                            }
                        }
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                prompt_close(-1);
                LRESULT(0)
            }
            WM_DESTROY => {
                if PROMPT_WIN.with(|c| c.get()) == hwnd.0 as isize {
                    PROMPT_WIN.with(|c| c.set(0));
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// Modal centered rounded prompt following the theme color.
/// Returns the clicked button index, or -1 for ×/Esc/close (and if
/// the window cannot be created, logged — never silently "yes").
/// Lines are wrapped to the dialog width; long bodies scroll with
/// the wheel / arrow keys, Ctrl+C copies the full text. This is the
/// one dialog every popup in the program must use (item 10 baseline).
pub fn show_prompt(title: &str, icon: u8, lines: Vec<String>, buttons: Vec<String>) -> i32 {
    let copy_text = lines.join("\n");
    let wrapped: Vec<String> = lines.iter()
        .flat_map(|l| logic::wrap_dialog_text(l, 552, 13)).collect();
    show_prompt_spec(PromptSpec {
        title: title.to_string(), icon, lines: wrapped, buttons,
        default_idx: 0, bold_first: true, copy_text,
    }).unwrap_or(-1)
}

/// MessageBox-style dialog on the same rounded window: `style` is a
/// raw MB_* bitmask, the return is the raw ID* result, preserving
/// 是/否 and 确定/取消 semantics (×/Esc map to 否/取消). None means
/// the window could not be created and the caller must fall back to
/// the system MessageBox so the message is never lost.
pub fn show_message_dialog(text: &str, style: u32) -> Option<i32> {
    let (labels, results, close_result): (Vec<&str>, Vec<i32>, i32) =
        match style & 0x0000_000F {
            0x1 => (vec!["确定", "取消"], vec![1, 2], 2),          // MB_OKCANCEL
            0x2 => (vec!["中止", "重试", "忽略"], vec![3, 4, 5], 3), // MB_ABORTRETRYIGNORE
            0x3 => (vec!["是", "否", "取消"], vec![6, 7, 2], 2),  // MB_YESNOCANCEL
            0x4 => (vec!["是", "否"], vec![6, 7], 7),             // MB_YESNO
            0x5 => (vec!["重试", "取消"], vec![4, 2], 2),          // MB_RETRYCANCEL
            0x6 => (vec!["取消", "重试", "继续"], vec![2, 10, 11], 2), // MB_CANCELTRYCONTINUE
            _ => (vec!["确定"], vec![1], 1),                      // MB_OK
        };
    let (icon, title) = match style & 0x0000_00F0 {
        0x10 => (6, "出错了"),   // MB_ICONERROR
        0x20 => (5, "请确认"),   // MB_ICONQUESTION
        0x30 => (7, "注意"),     // MB_ICONWARNING
        0x40 => (4, "提示"),     // MB_ICONINFORMATION
        _ => (4, "Median Browser"),
    };
    // MB_DEFBUTTON2/3/4 shift the Enter/default button
    let default_idx = match style & 0x0000_0F00 {
        0x0100 => 1,
        0x0200 => 2,
        0x0300 => 3,
        _ => 0,
    }.min(labels.len() - 1);
    let choice = show_prompt_spec(PromptSpec {
        title: title.to_string(),
        icon,
        lines: logic::wrap_dialog_text(text, 552, 13),
        buttons: labels.iter().map(|s| s.to_string()).collect(),
        default_idx,
        bold_first: false,
        copy_text: text.to_string(),
    })?;
    if choice < 0 {
        Some(close_result)
    } else {
        Some(results.get(choice as usize).copied().unwrap_or(close_result))
    }
}

fn show_prompt_spec(spec: PromptSpec) -> Option<i32> {
    let main = with_state(|s| s.hwnd).unwrap_or_default();
    let (w, h) = prompt_size(&spec);
    // A dialog can be re-entered from the modal loop (net completion,
    // timer): stack the previous dialog and hide its window so the
    // two never paint over each other, restore it afterwards.
    let prev_spec = PROMPT.with(|p| {
        p.try_borrow_mut().ok().and_then(|mut p| p.replace(spec))
    });
    let prev_result = PROMPT_RESULT.with(|c| c.get());
    let prev_hover = PROMPT_HOVER.with(|c| c.get());
    let prev_scroll = PROMPT_SCROLL.with(|c| c.get());
    let prev_win = PROMPT_WIN.with(|c| c.get());
    PROMPT_RESULT.with(|c| c.set(-2));
    PROMPT_HOVER.with(|c| c.set(-1));
    PROMPT_SCROLL.with(|c| c.set(0));
    let restore = |result: Option<i32>| -> Option<i32> {
        PROMPT.with(|p| {
            if let Ok(mut p) = p.try_borrow_mut() {
                *p = prev_spec.clone();
            }
        });
        PROMPT_RESULT.with(|c| c.set(prev_result));
        PROMPT_HOVER.with(|c| c.set(prev_hover));
        PROMPT_SCROLL.with(|c| c.set(prev_scroll));
        PROMPT_WIN.with(|c| c.set(prev_win));
        if prev_win != 0 {
            unsafe {
                let _ = ShowWindow(HWND(prev_win as *mut _), SW_SHOW);
                let _ = SetForegroundWindow(HWND(prev_win as *mut _));
                let _ = SetFocus(Some(HWND(prev_win as *mut _)));
                let _ = Gdi::InvalidateRect(Some(HWND(prev_win as *mut _)), None, false);
            }
        }
        result
    };
    unsafe {
        let class_name = wide("MedianPromptWnd");
        let hinstance = GetModuleHandleW(None).map(|hh| HINSTANCE(hh.0)).unwrap_or_default();
        let wc = WNDCLASSW {
            style: WNDCLASS_STYLES(0x0002_0000), // CS_DROPSHADOW
            lpfnWndProc: Some(prompt_wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: Gdi::CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF)),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        // centered on the main window, or on screen before it exists
        // (early startup dialogs like the WebView2 runtime question)
        let mut mrc = RECT::default();
        let have_main = !main.0.is_null() && GetWindowRect(main, &mut mrc).is_ok()
            && mrc.right > mrc.left;
        let (cx, cy) = if have_main {
            ((mrc.left + mrc.right) / 2, (mrc.top + mrc.bottom) / 2)
        } else {
            (GetSystemMetrics(SM_CXSCREEN) / 2, GetSystemMetrics(SM_CYSCREEN) / 2)
        };
        let x = (cx - w / 2).max(0);
        let y = (cy - h / 2).max(0);
        let win = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            x, y, w, h,
            if have_main { Some(main) } else { None },
            None,
            Some(hinstance),
            None,
        );
        let win = match win {
            Ok(win) if !win.0.is_null() => win,
            _ => {
                log("prompt: window creation failed");
                return restore(None);
            }
        };
        let rgn = Gdi::CreateRoundRectRgn(0, 0, w + 1, h + 1, 32, 32);
        let _ = Gdi::SetWindowRgn(win, Some(rgn), true);
        if prev_win != 0 {
            let _ = ShowWindow(HWND(prev_win as *mut _), SW_HIDE);
        }
        PROMPT_WIN.with(|c| c.set(win.0 as isize));
        modal_enter(main);
        let _ = ShowWindow(win, SW_SHOW);
        let _ = SetForegroundWindow(win);
        let _ = SetFocus(Some(win));
        // nested modal loop; STATE is not borrowed here
        let mut msg = MSG::default();
        while PROMPT_RESULT.with(|c| c.get()) == -2 {
            let r = GetMessageW(&mut msg, None, 0, 0).0;
            if r <= 0 {
                PROMPT_RESULT.with(|c| c.set(-1));
                PostQuitMessage(0);
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        modal_exit(main);
        let result = PROMPT_RESULT.with(|c| c.get());
        restore(Some(result))
    }
}

// ---------- small list popup (star group picker / site info) ----------
struct PopupSpec {
    title: String,
    lines: Vec<String>,
    items: Vec<(String, String)>, // (label, action)
}
#[derive(Default, Clone)]
struct PopupCtx {
    url: String,
    title: String,
    host: String,
}
thread_local! {
    static POPUP: RefCell<Option<PopupSpec>> = const { RefCell::new(None) };
    static POPUP_CTX: RefCell<PopupCtx> = const { RefCell::new(PopupCtx { url: String::new(), title: String::new(), host: String::new() }) };
    static POPUP_HOVER: Cell<i32> = const { Cell::new(-1) };
    static POPUP_WIN: Cell<isize> = const { Cell::new(0) };
}

const POPUP_W: i32 = 308;
fn popup_height(spec: &PopupSpec) -> i32 {
    44 + spec.lines.len() as i32 * 21 + spec.items.len() as i32 * 33 + 12
}
fn popup_item_y(spec: &PopupSpec, i: usize) -> i32 {
    44 + spec.lines.len() as i32 * 21 + i as i32 * 33
}

fn close_list_popup() {
    let win = POPUP_WIN.with(|c| c.get());
    POPUP_WIN.with(|c| c.set(0));
    POPUP_HOVER.with(|c| c.set(-1));
    if win != 0 {
        unsafe { let _ = DestroyWindow(HWND(win as *mut _)); }
    }
}

extern "system" fn popup_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = Gdi::PAINTSTRUCT::default();
                let hdc = Gdi::BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let spec = POPUP.with(|p| {
                    p.try_borrow().ok().and_then(|p| {
                        p.as_ref().map(|s| (s.title.clone(), s.lines.clone(), s.items.clone()))
                    })
                });
                if let Some((title, lines, items)) = spec {
                    let hover = POPUP_HOVER.with(|c| c.get());
                    let tmp = PopupSpec { title: title.clone(), lines: lines.clone(), items: items.clone() };
                    with_supersample(hdc, &rc, |mem| {
                        fill(mem, &rc, (0xFF, 0xFF, 0xFF));
                        rounded_rect_fill(mem, &rc, 14, (0xFF, 0xFF, 0xFF),
                                          Some((0xD5, 0xDC, 0xE8)));
                        // theme accent strip under the title
                        fill(mem, &RECT { left: 16, top: 38, right: 52, bottom: 41 }, theme_primary());
                        for i in 0..items.len() {
                            if hover == i as i32 {
                                let y = popup_item_y(&tmp, i);
                                rounded_rect_fill(mem,
                                    &RECT { left: 8, top: y + 2, right: rc.right - 8, bottom: y + 31 },
                                    9, theme_hover(), None);
                            }
                        }
                    });
                    draw_text(hdc, &title,
                              &RECT { left: 16, top: 6, right: rc.right - 40, bottom: 38 },
                              14, true, COL_TEXT,
                              Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                    draw_text(hdc, "×",
                              &RECT { left: rc.right - 40, top: 4, right: rc.right - 8, bottom: 38 },
                              16, false, COL_TAB_TEXT,
                              Gdi::DT_CENTER | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                    for (i, line) in lines.iter().enumerate() {
                        let y = 44 + i as i32 * 21;
                        draw_text(hdc, line,
                                  &RECT { left: 16, top: y, right: rc.right - 16, bottom: y + 21 },
                                  12, false, COL_TAB_TEXT,
                                  Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                    }
                    for (i, (label, _)) in items.iter().enumerate() {
                        let y = popup_item_y(&tmp, i);
                        draw_text(hdc, label,
                                  &RECT { left: 18, top: y, right: rc.right - 14, bottom: y + 33 },
                                  13, false, COL_TEXT,
                                  Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                    }
                }
                let _ = Gdi::EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let hover = POPUP.with(|p| {
                    p.try_borrow().ok().and_then(|p| {
                        p.as_ref().and_then(|s| {
                            (0..s.items.len()).find(|&i| {
                                let top = popup_item_y(s, i);
                                y >= top && y < top + 33
                            }).map(|i| i as i32)
                        })
                    })
                }).unwrap_or(-1);
                if POPUP_HOVER.with(|c| c.get()) != hover {
                    POPUP_HOVER.with(|c| c.set(hover));
                    let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                if x >= rc.right - 40 && y < 40 {
                    close_list_popup();
                    return LRESULT(0);
                }
                let action = POPUP.with(|p| {
                    p.try_borrow().ok().and_then(|p| {
                        p.as_ref().and_then(|s| {
                            (0..s.items.len()).find(|&i| {
                                let top = popup_item_y(s, i);
                                y >= top && y < top + 33
                            }).map(|i| s.items[i].1.clone())
                        })
                    })
                });
                close_list_popup();
                if let Some(action) = action {
                    popup_action(&action);
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if wparam.0 == 0x1B {
                    close_list_popup();
                }
                LRESULT(0)
            }
            WM_ACTIVATE => {
                if (wparam.0 & 0xffff) == 0 {
                    close_list_popup();
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                if POPUP_WIN.with(|c| c.get()) == hwnd.0 as isize {
                    POPUP_WIN.with(|c| c.set(0));
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn show_list_popup(anchor: POINT, spec: PopupSpec) {
    close_list_popup();
    let main = with_state(|s| s.hwnd).unwrap_or_default();
    let h = popup_height(&spec);
    POPUP.with(|p| {
        if let Ok(mut p) = p.try_borrow_mut() {
            *p = Some(spec);
        }
    });
    POPUP_HOVER.with(|c| c.set(-1));
    unsafe {
        let class_name = wide("MedianListPopupWnd");
        let hinstance = GetModuleHandleW(None).map(|hh| HINSTANCE(hh.0)).unwrap_or_default();
        let wc = WNDCLASSW {
            style: WNDCLASS_STYLES(0x0002_0000), // CS_DROPSHADOW
            lpfnWndProc: Some(popup_wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: Gdi::CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF)),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let x = anchor.x.clamp(2, (screen_w - POPUP_W - 2).max(2));
        let mut y = anchor.y;
        if y + h > screen_h {
            y = (anchor.y - h).max(2);
        }
        let win = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            x, y, POPUP_W, h,
            Some(main),
            None,
            Some(hinstance),
            None,
        );
        if let Ok(win) = win {
            if !win.0.is_null() {
                let rgn = Gdi::CreateRoundRectRgn(0, 0, POPUP_W + 1, h + 1, 28, 28);
                let _ = Gdi::SetWindowRgn(win, Some(rgn), true);
                POPUP_WIN.with(|c| c.set(win.0 as isize));
                let _ = ShowWindow(win, SW_SHOW);
                let _ = SetForegroundWindow(win);
                let _ = SetFocus(Some(win));
            }
        }
    }
}

// ---------- one-line input prompt (same rounded theme window) ----------
thread_local! {
    static INPUT_RESULT: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
    static INPUT_EDIT: Cell<isize> = const { Cell::new(0) };
    static INPUT_TITLE: RefCell<String> = const { RefCell::new(String::new()) };
    static INPUT_HOVER: Cell<i32> = const { Cell::new(-1) };
}

/// Painted 确定/取消 button rects (no system BUTTON children).
fn input_btn_rects(w: i32, h: i32) -> [RECT; 2] {
    [RECT { left: w - 108, top: h - 52, right: w - 18, bottom: h - 18 },
     RECT { left: w - 206, top: h - 52, right: w - 116, bottom: h - 18 }]
}

fn input_close(hwnd: HWND, ok: bool) {
    let text = if ok {
        let edit = HWND(INPUT_EDIT.with(|c| c.get()) as *mut _);
        let mut buf = vec![0u16; 512];
        let n = unsafe { GetWindowTextW(edit, &mut buf) };
        if n > 0 {
            String::from_utf16_lossy(&buf[..n as usize]).trim().to_string()
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    INPUT_RESULT.with(|r| {
        if let Ok(mut r) = r.try_borrow_mut() {
            *r = Some(if text.is_empty() { None } else { Some(text) });
        }
    });
    unsafe { let _ = DestroyWindow(hwnd); }
}

extern "system" fn input_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = Gdi::PAINTSTRUCT::default();
                let hdc = Gdi::BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let title = INPUT_TITLE.with(|t| {
                    t.try_borrow().map(|t| t.clone()).unwrap_or_default()
                });
                let hover = INPUT_HOVER.with(|c| c.get());
                let primary = theme_primary();
                with_supersample(hdc, &rc, |mem| {
                    fill(mem, &rc, (0xFF, 0xFF, 0xFF));
                    rounded_rect_fill(mem, &rc, 16, (0xFF, 0xFF, 0xFF),
                                      Some((0xD5, 0xDC, 0xE8)));
                    let bar = RECT { left: 0, top: 0, right: rc.right, bottom: 52 };
                    rounded_rect_fill(mem, &bar, 16, primary, None);
                    fill(mem, &RECT { left: 0, top: 36, right: rc.right, bottom: 52 }, primary);
                    draw_prompt_icon(mem, 4, 30, 26);
                    // rounded input frame behind the EDIT child
                    rounded_rect_fill(mem,
                        &RECT { left: 18, top: 66, right: rc.right - 18, bottom: 104 },
                        10, (0xFF, 0xFF, 0xFF), Some((0xC9, 0xD4, 0xE0)));
                    for (i, brc) in input_btn_rects(rc.right, rc.bottom).iter().enumerate() {
                        if i == 0 {
                            rounded_rect_fill(mem, brc, 10,
                                if hover == 0 { logic::darken(primary, 0.12) } else { primary }, None);
                        } else {
                            rounded_rect_fill(mem, brc, 10,
                                if hover == 1 { theme_hover() } else { (0xFF, 0xFF, 0xFF) },
                                Some((0xC9, 0xD4, 0xE0)));
                        }
                    }
                });
                draw_text(hdc, &title,
                          &RECT { left: 52, top: 0, right: rc.right - 44, bottom: 52 },
                          15, true, (0xFF, 0xFF, 0xFF),
                          Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                draw_text(hdc, "×",
                          &RECT { left: rc.right - 44, top: 0, right: rc.right - 8, bottom: 52 },
                          18, false, (0xFF, 0xFF, 0xFF),
                          Gdi::DT_CENTER | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                for (i, (label, brc)) in ["确定", "取消"].iter()
                    .zip(input_btn_rects(rc.right, rc.bottom)).enumerate()
                {
                    draw_text(hdc, label, &brc, 13, i == 0,
                              if i == 0 { (0xFF, 0xFF, 0xFF) } else { COL_TEXT },
                              Gdi::DT_CENTER | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                }
                let _ = Gdi::EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let hover = input_btn_rects(rc.right, rc.bottom).iter()
                    .position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
                    .map(|i| i as i32).unwrap_or(-1);
                if INPUT_HOVER.with(|c| c.get()) != hover {
                    INPUT_HOVER.with(|c| c.set(hover));
                    let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                if x >= rc.right - 44 && y < 52 {
                    input_close(hwnd, false);
                    return LRESULT(0);
                }
                if let Some(i) = input_btn_rects(rc.right, rc.bottom).iter()
                    .position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
                {
                    input_close(hwnd, i == 0);
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                // Enter in the edit is forwarded here as id 1
                if wparam.0 & 0xffff == 1 {
                    input_close(hwnd, true);
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if wparam.0 == 0x1B {
                    input_close(hwnd, false);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                input_close(hwnd, false);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

pub fn show_input_prompt(title: &str, hint: &str) -> Option<String> {
    let main = with_state(|s| s.hwnd).unwrap_or_default();
    INPUT_TITLE.with(|t| {
        if let Ok(mut t) = t.try_borrow_mut() {
            *t = title.to_string();
        }
    });
    INPUT_RESULT.with(|r| {
        if let Ok(mut r) = r.try_borrow_mut() {
            *r = None;
        }
    });
    INPUT_HOVER.with(|c| c.set(-1));
    unsafe {
        let class_name = wide("MedianInputWnd");
        let hinstance = GetModuleHandleW(None).map(|hh| HINSTANCE(hh.0)).unwrap_or_default();
        let wc = WNDCLASSW {
            style: WNDCLASS_STYLES(0x0002_0000),
            lpfnWndProc: Some(input_wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: Gdi::CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF)),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let (w, h) = (400, 176);
        let mut mrc = RECT::default();
        let have_main = !main.0.is_null() && GetWindowRect(main, &mut mrc).is_ok()
            && mrc.right > mrc.left;
        let (cx, cy) = if have_main {
            ((mrc.left + mrc.right) / 2, (mrc.top + mrc.bottom) / 2)
        } else {
            (GetSystemMetrics(SM_CXSCREEN) / 2, GetSystemMetrics(SM_CYSCREEN) / 2)
        };
        let win = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            (cx - w / 2).max(0), (cy - h / 2).max(0), w, h,
            if have_main { Some(main) } else { None },
            None,
            Some(hinstance),
            None,
        );
        let Ok(win) = win else { return None };
        if win.0.is_null() {
            return None;
        }
        let rgn = Gdi::CreateRoundRectRgn(0, 0, w + 1, h + 1, 32, 32);
        let _ = Gdi::SetWindowRgn(win, Some(rgn), true);
        // borderless EDIT inside the painted rounded frame
        let edit_class = wide("EDIT");
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(edit_class.as_ptr()),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            28, 75, w - 56, 22,
            Some(win),
            Some(HMENU(3 as *mut _)),
            Some(hinstance),
            None,
        ).unwrap_or_default();
        let font = ui_font(14, false);
        let _ = SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        let cue = wide(hint);
        let _ = SendMessageW(edit, 0x1501, Some(WPARAM(1)), Some(LPARAM(cue.as_ptr() as isize)));
        INPUT_EDIT.with(|c| c.set(edit.0 as isize));
        modal_enter(main);
        let _ = ShowWindow(win, SW_SHOW);
        let _ = SetForegroundWindow(win);
        let _ = SetFocus(Some(edit));
        let mut msg = MSG::default();
        loop {
            let done = INPUT_RESULT.with(|r| {
                r.try_borrow().map(|r| r.is_some()).unwrap_or(true)
            });
            if done {
                break;
            }
            let r = GetMessageW(&mut msg, None, 0, 0).0;
            if r <= 0 {
                PostQuitMessage(0);
                break;
            }
            if msg.message == WM_KEYDOWN && msg.hwnd == edit && msg.wParam.0 == 0x0D {
                let _ = SendMessageW(win, WM_COMMAND, Some(WPARAM(1)), None);
                continue;
            }
            if msg.message == WM_KEYDOWN && msg.wParam.0 == 0x1B {
                input_close(win, false);
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        modal_exit(main);
        INPUT_RESULT.with(|r| {
            r.try_borrow_mut().ok().and_then(|mut r| r.take()).flatten()
        })
    }
}

// ---------- bookmark add / move / remove ----------
/// Add a bookmark, or move the existing one for this URL into
/// `folder` ("" = single on the bar), optionally before `before_url`.
pub fn add_or_move_bookmark(url: &str, title: &str, folder: &str, before_url: Option<&str>) {
    if !url.starts_with("http") {
        return;
    }
    let title = if title.trim().is_empty() { url.to_string() } else { title.to_string() };
    with_state_mut(|s| {
        let existing = s.store.bookmarks.iter().position(|b| b.url == url)
            .map(|i| s.store.bookmarks.remove(i));
        let mut bm = existing.unwrap_or(data::Bookmark {
            title: title.clone(),
            url: url.to_string(),
            added: now_secs(),
            folder: String::new(),
        });
        if !title.is_empty() {
            bm.title = title.clone();
        }
        bm.folder = folder.to_string();
        if !folder.is_empty() && !s.store.bookmark_groups.iter().any(|g| g == folder) {
            s.store.bookmark_groups.push(folder.to_string());
        }
        let pos = before_url
            .and_then(|u| s.store.bookmarks.iter().position(|b| b.url == u))
            .unwrap_or(s.store.bookmarks.len());
        s.store.bookmarks.insert(pos, bm);
    });
    save_store();
    sync_address_bar();
    refresh_bookmark_bar();
    log(&format!("bookmark: {url} -> folder '{folder}'"));
}

pub fn remove_bookmark(url: &str) {
    with_state_mut(|s| s.store.bookmarks.retain(|b| b.url != url));
    save_store();
    sync_address_bar();
    refresh_bookmark_bar();
}

fn current_page() -> Option<(String, String, TabKind)> {
    let (id, _, _, url, kind) = active_webview()?;
    let title = with_state(|s| {
        s.tabs.iter().find(|t| t.id == id)
            .map(|t| if t.title.is_empty() { url.clone() } else { t.title.clone() })
            .unwrap_or_default()
    }).unwrap_or_default();
    Some((url, title, kind))
}

fn anchor_below(hwnd: HWND) -> POINT {
    let mut rc = RECT::default();
    unsafe { let _ = GetWindowRect(hwnd, &mut rc); }
    POINT { x: rc.left - 120, y: rc.bottom + 6 }
}

/// Star button (v1.3.0): pick a group (or create one) when adding;
/// when already bookmarked, an edit popup (move group / remove).
pub fn star_clicked() {
    let Some((url, title, kind)) = current_page() else { return };
    if kind != TabKind::Web || !url.starts_with("http") {
        msg_box("当前页不能收藏，先打开一个网页。", MB_OK | MB_ICONINFORMATION);
        return;
    }
    let (existing_folder, groups) = with_state(|s| {
        let folder = s.store.bookmarks.iter().find(|b| b.url == url)
            .map(|b| b.folder.clone());
        let vals: Vec<String> = s.store.bookmarks.iter().map(|b| b.folder.clone()).collect();
        (folder, logic::bookmark_folders(&s.store.bookmark_groups, &vals))
    }).unwrap_or((None, Vec::new()));
    POPUP_CTX.with(|c| {
        if let Ok(mut c) = c.try_borrow_mut() {
            *c = PopupCtx { url: url.clone(), title: title.clone(), host: logic::host_of(&url) };
        }
    });
    let star = with_state(|s| s.star).unwrap_or_default();
    let short_title: String = title.chars().take(30).collect();
    let mut items: Vec<(String, String)> = Vec::new();
    let (popup_title, lines) = if let Some(folder) = &existing_folder {
        items.push(("移到未分组（书签栏单个）".into(), "bm_add:".into()));
        for g in &groups {
            if g != folder {
                items.push((format!("移到分组「{g}」"), format!("bm_add:{g}")));
            }
        }
        items.push(("＋ 新建分组…".into(), "bm_new_group".into()));
        items.push(("取消收藏".into(), "bm_remove".into()));
        ("编辑收藏", vec![
            short_title,
            if folder.is_empty() {
                "现在在：未分组（书签栏单个）".to_string()
            } else {
                format!("现在在分组：{folder}")
            },
        ])
    } else {
        items.push(("未分组（书签栏单个）".into(), "bm_add:".into()));
        for g in &groups {
            items.push((format!("收藏到分组「{g}」"), format!("bm_add:{g}")));
        }
        items.push(("＋ 新建分组…".into(), "bm_new_group".into()));
        ("收藏到分组", vec![short_title, logic::host_of(&url)])
    };
    show_list_popup(anchor_below(star), PopupSpec {
        title: popup_title.to_string(),
        lines,
        items,
    });
}

/// Site-info button click (v1.3.0): domain / connection / permissions.
pub fn site_info_clicked() {
    let Some((url, title, kind)) = current_page() else { return };
    let site_btn = with_state(|s| s.site_btn).unwrap_or_default();
    if kind != TabKind::Web || !url.starts_with("http") {
        POPUP_CTX.with(|c| {
            if let Ok(mut c) = c.try_borrow_mut() {
                *c = PopupCtx::default();
            }
        });
        show_list_popup(anchor_below(site_btn), PopupSpec {
            title: "网站信息".into(),
            lines: vec!["这是浏览器内部页面".into(), "打开网页后可查看域名与连接安全".into()],
            items: vec![("关闭".into(), "close".into())],
        });
        return;
    }
    let host = logic::host_of(&url);
    let https = url.to_ascii_lowercase().starts_with("https://");
    let (private, adblock_on, site_off, bookmarked, never_pw) = with_state(|s| {
        (
            s.private,
            s.store.settings.adblock,
            s.store.adblock_off_sites.contains(&host),
            s.store.bookmarks.iter().any(|b| b.url == url),
            s.store.pw_never_sites.iter().any(|x| pw_site_matches(x, &host)),
        )
    }).unwrap_or((false, true, false, false, false));
    POPUP_CTX.with(|c| {
        if let Ok(mut c) = c.try_borrow_mut() {
            *c = PopupCtx { url: url.clone(), title, host: host.clone() };
        }
    });
    let lines = vec![
        format!("域名：{host}"),
        if https {
            "连接：HTTPS 加密连接".to_string()
        } else {
            "连接：HTTP 未加密，请勿输入密码".to_string()
        },
        "证书：由系统 WebView2 验证".to_string(),
        format!("广告过滤：{}", if !adblock_on {
            "总开关已关"
        } else if site_off {
            "此站已停用"
        } else {
            "此站过滤中"
        }),
        format!("Cookie：{}", if private {
            "无痕模式，关窗清除"
        } else {
            "正常保存"
        }),
        format!("密码保存：{}", if never_pw { "此站永不保存" } else { "登录时询问" }),
    ];
    let items = vec![
        (if bookmarked { "取消收藏".into() } else { "收藏此页".into() },
         if bookmarked { "bm_remove".into() } else { "bm_add:".into() }),
        (if site_off { "在此站启用广告过滤".into() } else { "在此站停用广告过滤".into() },
         "site_adblock_toggle".into()),
        ("重置此站权限".into(), "site_reset".into()),
        ("复制网址".into(), "site_copy".into()),
        ("关闭".into(), "close".into()),
    ];
    show_list_popup(anchor_below(site_btn), PopupSpec {
        title: "网站信息".into(),
        lines,
        items,
    });
}

fn popup_action(action: &str) {
    let ctx = POPUP_CTX.with(|c| {
        c.try_borrow().map(|c| c.clone()).unwrap_or_default()
    });
    if let Some(folder) = action.strip_prefix("bm_add:") {
        add_or_move_bookmark(&ctx.url, &ctx.title, folder, None);
    } else {
        match action {
            "bm_new_group" => {
                if let Some(name) = show_input_prompt("新建收藏分组", "分组名，如：工作") {
                    add_or_move_bookmark(&ctx.url, &ctx.title, name.trim(), None);
                }
            }
            "bm_remove" => remove_bookmark(&ctx.url),
            "site_adblock_toggle" => {
                with_state_mut(|s| {
                    if s.store.adblock_off_sites.contains(&ctx.host) {
                        s.store.adblock_off_sites.retain(|h| h != &ctx.host);
                    } else if !ctx.host.is_empty() {
                        s.store.adblock_off_sites.push(ctx.host.clone());
                    }
                });
                save_store();
                log(&format!("site-info: adblock toggled for {}", ctx.host));
            }
            "site_reset" => {
                // reset this site's stored permissions: adblock-off and
                // never-save-password entries go back to defaults
                with_state_mut(|s| {
                    s.store.adblock_off_sites.retain(|h| h != &ctx.host);
                    s.store.pw_never_sites.retain(|x| !pw_site_matches(x, &ctx.host));
                });
                save_store();
                log(&format!("site-info: permissions reset for {}", ctx.host));
            }
            "site_copy" => clipboard_set_text(&ctx.url),
            _ => {}
        }
    }
}

// ---------- 3. bookmark bar (native row under the toolbar) ----------
#[derive(Clone)]
enum BmKind {
    Folder(String),
    Single(String, String), // url, title
    Overflow,
}
#[derive(Clone)]
struct BmItem {
    rect: RECT,
    kind: BmKind,
    label: String,
    count: usize,
}
thread_local! {
    static BM_ITEMS: RefCell<Vec<BmItem>> = const { RefCell::new(Vec::new()) };
    static BM_HIDDEN: RefCell<Vec<BmItem>> = const { RefCell::new(Vec::new()) };
    static BM_HOVER: Cell<i32> = const { Cell::new(-1) };
    static BM_DROP_HOVER: Cell<i32> = const { Cell::new(-1) };
}

pub fn refresh_bookmark_bar() {
    if let Some(bar) = with_state(|s| s.bm_bar) {
        if !bar.0.is_null() {
            unsafe { let _ = Gdi::InvalidateRect(Some(bar), None, false); }
        }
    }
}

fn bm_logo_width() -> i32 {
    if PRIVATE_MODE.with(|c| c.get()) { 222 } else { 146 }
}

/// Visible chips + overflow-hidden items for the current bar width.
/// Folder chips first, then single bookmarks, mixed in one row;
/// whatever does not fit goes behind the » overflow button.
fn bm_compute(width: i32) -> (Vec<BmItem>, Vec<BmItem>) {
    let (folders, singles) = with_state(|s| {
        let vals: Vec<String> = s.store.bookmarks.iter().map(|b| b.folder.clone()).collect();
        let folders = logic::bookmark_folders(&s.store.bookmark_groups, &vals)
            .into_iter()
            .map(|name| {
                let count = s.store.bookmarks.iter().filter(|b| b.folder == name).count();
                (name, count)
            })
            .collect::<Vec<_>>();
        let singles = s.store.bookmarks.iter()
            .filter(|b| b.folder.trim().is_empty())
            .map(|b| (b.url.clone(), b.title.clone()))
            .collect::<Vec<_>>();
        (folders, singles)
    }).unwrap_or_default();
    let mut all: Vec<BmItem> = Vec::new();
    for (name, count) in folders {
        // chip shows only the folder name, no path, no count (bug 6)
        let w = 40 + logic::text_width_est(logic::bookmark_folder_label(&name), 13);
        all.push(BmItem {
            rect: RECT { left: 0, top: 3, right: w.min(190), bottom: BOOKMARK_BAR_H - 3 },
            kind: BmKind::Folder(name.clone()),
            label: name,
            count,
        });
    }
    for (url, title) in singles {
        let shown: String = title.chars().take(14).collect();
        let w = 42 + logic::text_width_est(&shown, 13);
        all.push(BmItem {
            rect: RECT { left: 0, top: 3, right: w.min(180), bottom: BOOKMARK_BAR_H - 3 },
            kind: BmKind::Single(url, title),
            label: shown,
            count: 0,
        });
    }
    let mut visible: Vec<BmItem> = Vec::new();
    let mut hidden: Vec<BmItem> = Vec::new();
    let mut x = bm_logo_width() + 4;
    for (i, mut item) in all.into_iter().enumerate() {
        let w = item.rect.right;
        // reserve room for » when more items follow
        let limit = width - 8;
        if x + w <= limit || (visible.is_empty() && hidden.is_empty()) {
            if x + w > limit - 40 {
                // would crowd out the overflow button: check if it is last
                // (unknown here) -> keep simple: fit if within limit
            }
            item.rect.left = x;
            item.rect.right = x + w;
            x += w + 6;
            visible.push(item);
            let _ = i;
        } else {
            hidden.push(item);
        }
    }
    if !hidden.is_empty() {
        // make room for » by moving trailing visible chips to hidden
        while visible.len() > 1 {
            let last_right = visible.last().map(|it| it.rect.right).unwrap_or(0);
            if last_right <= width - 48 {
                break;
            }
            let moved = visible.pop().unwrap();
            hidden.insert(0, moved);
        }
        visible.push(BmItem {
            rect: RECT { left: width - 40, top: 3, right: width - 8, bottom: BOOKMARK_BAR_H - 3 },
            kind: BmKind::Overflow,
            label: "»".into(),
            count: hidden.len(),
        });
    }
    (visible, hidden)
}

fn bm_item_at(x: i32, y: i32) -> Option<usize> {
    BM_ITEMS.with(|items| {
        items.try_borrow().ok().and_then(|items| {
            items.iter().position(|it| {
                x >= it.rect.left && x < it.rect.right && y >= it.rect.top && y < it.rect.bottom
            })
        })
    })
}

extern "system" fn bm_bar_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = Gdi::PAINTSTRUCT::default();
                let hdc = Gdi::BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let (visible, hidden) = bm_compute(rc.right);
                BM_ITEMS.with(|items| {
                    if let Ok(mut items) = items.try_borrow_mut() {
                        *items = visible.clone();
                    }
                });
                BM_HIDDEN.with(|items| {
                    if let Ok(mut items) = items.try_borrow_mut() {
                        *items = hidden;
                    }
                });
                let hover = BM_HOVER.with(|c| c.get());
                let drop_hover = BM_DROP_HOVER.with(|c| c.get());
                let private = PRIVATE_MODE.with(|c| c.get());
                let bg = chrome_bg();
                with_supersample(hdc, &rc, |mem| {
                    fill(mem, &rc, bg);
                    fill(mem, &RECT { left: 0, top: rc.bottom - 1, right: rc.right, bottom: rc.bottom },
                         if private { logic::darken(theme_primary(), 0.55) } else { (0xE2, 0xE7, 0xF0) });
                    if private {
                        // incognito badge after the name, never over
                        // it (v1.3.1 bug 3): dark pill + sunglasses
                        let pill = RECT { left: 146, top: 4, right: 214, bottom: 26 };
                        rounded_rect_fill(mem, &pill, 11,
                                          logic::incognito_palette(theme_primary()).3, None);
                        draw_sunglasses(mem, 162, 15, (0xFF, 0xFF, 0xFF));
                    }
                    for (i, item) in visible.iter().enumerate() {
                        let is_folder = matches!(item.kind, BmKind::Folder(_));
                        let chip_bg = if drop_hover == i as i32 {
                            theme_press()
                        } else if hover == i as i32 {
                            theme_hover()
                        } else if is_folder {
                            if private { logic::incognito_palette(theme_primary()).2 }
                            else { logic::mix_white(theme_primary(), 0.93) }
                        } else {
                            bg
                        };
                        rounded_rect_fill(mem, &item.rect, 9, chip_bg,
                                          if drop_hover == i as i32 {
                                              Some(theme_primary())
                                          } else if is_folder {
                                              Some(if private {
                                                  logic::darken(theme_primary(), 0.35)
                                              } else {
                                                  (0xDB, 0xE1, 0xEC)
                                              })
                                          } else {
                                              None
                                          });
                        match &item.kind {
                            BmKind::Folder(_) => {
                                // folder outline icon
                                let (ix, iy) = (item.rect.left + 13, 15);
                                let c = if private { (0xFF, 0xFF, 0xFF) } else { theme_primary() };
                                polyline(mem, &[
                                    (ix - 7, iy + 5), (ix - 7, iy - 4), (ix - 2, iy - 4),
                                    (ix, iy - 1), (ix + 7, iy - 1), (ix + 7, iy + 5),
                                    (ix - 7, iy + 5),
                                ], c, 2);
                            }
                            BmKind::Single(_, _) => {
                                let cx = item.rect.left + 13;
                                circle_fill(mem, &RECT {
                                    left: cx - 7, top: 8, right: cx + 7, bottom: 22,
                                }, theme_primary());
                            }
                            BmKind::Overflow => {}
                        }
                    }
                });
                // official icon at native resolution (bug 1)
                draw_official_icon(hdc, 10, 5, 20);
                // text at native resolution
                let text_col = chrome_text();
                draw_text(hdc, "Median Browser",
                          &RECT { left: 36, top: 0, right: 36 + 104, bottom: BOOKMARK_BAR_H },
                          12, true, text_col,
                          Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                if private {
                    draw_text(hdc, "无痕",
                              &RECT { left: 178, top: 0, right: 212, bottom: BOOKMARK_BAR_H },
                              12, true, (0xFF, 0xFF, 0xFF),
                              Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                }
                for item in &visible {
                    match &item.kind {
                        BmKind::Folder(name) => {
                            draw_text(hdc, logic::bookmark_folder_label(name),
                                      &RECT { left: item.rect.left + 24, top: item.rect.top,
                                              right: item.rect.right - 8, bottom: item.rect.bottom },
                                      13, false, text_col,
                                      Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                        }
                        BmKind::Single(_, title) => {
                            let first = title.chars().next().unwrap_or('站').to_string();
                            draw_text(hdc, &first,
                                      &RECT { left: item.rect.left + 6, top: 8,
                                              right: item.rect.left + 20, bottom: 22 },
                                      10, true, (0xFF, 0xFF, 0xFF),
                                      Gdi::DT_CENTER | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                            draw_text(hdc, &item.label,
                                      &RECT { left: item.rect.left + 24, top: item.rect.top,
                                              right: item.rect.right - 6, bottom: item.rect.bottom },
                                      13, false, text_col,
                                      Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                        }
                        BmKind::Overflow => {
                            draw_text(hdc, "»", &item.rect, 16, true, text_col,
                                      Gdi::DT_CENTER | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                        }
                    }
                }
                if visible.is_empty() {
                    draw_text(hdc, "点收藏星收藏网页，或把地址栏左侧图标拖到这里",
                              &RECT { left: bm_logo_width() + 8, top: 0, right: rc.right - 8, bottom: BOOKMARK_BAR_H },
                              12, false, COL_TAB_TEXT,
                              Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                }
                let _ = Gdi::EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let hover = bm_item_at(x, y).map(|i| i as i32).unwrap_or(-1);
                if BM_HOVER.with(|c| c.get()) != hover {
                    BM_HOVER.with(|c| c.set(hover));
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            0x02A3 => { // WM_MOUSELEAVE
                BM_HOVER.with(|c| c.set(-1));
                let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                if let Some(i) = bm_item_at(x, y) {
                    let item = BM_ITEMS.with(|items| {
                        items.try_borrow().ok().and_then(|items| items.get(i).cloned())
                    });
                    if let Some(item) = item {
                        let mut pt = POINT { x, y };
                        let _ = ClientToScreen(hwnd, &mut pt);
                        bm_item_clicked(&item, pt);
                    }
                }
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                if let Some(i) = bm_item_at(x, y) {
                    let item = BM_ITEMS.with(|items| {
                        items.try_borrow().ok().and_then(|items| items.get(i).cloned())
                    });
                    if let Some(item) = item {
                        let mut pt = POINT { x, y };
                        let _ = ClientToScreen(hwnd, &mut pt);
                        bm_item_context(&item, pt);
                    }
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

pub fn create_bookmark_bar(parent: HWND) -> HWND {
    unsafe {
        let class_name = wide("MedianBmBarWnd");
        let hinstance = GetModuleHandleW(None).map(|h| HINSTANCE(h.0)).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(bm_bar_wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: Gdi::CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF)),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE,
            0, TOOLBAR_H, 10, BOOKMARK_BAR_H,
            Some(parent),
            None,
            Some(hinstance),
            None,
        )
        .unwrap_or_default()
    }
}

enum MenuAction {
    Navigate(String),
    NavigateNew(String),
    OpenAll(String),
    DeleteBookmark(String),
    DeleteGroup(String),
}

// ---------- self-drawn bookmark dropdown (v1.3.1 bug 6) ----------
// Rounded themed panel replacing the native popup menu: height
// limited with scrolling, search box, top/bottom triangle zones
// that auto-scroll while hovered/pressed, wheel + keyboard.
// Incognito follows the dark theme palette.
struct BmMenuState {
    labels: Vec<String>,
    actions: Vec<Option<MenuAction>>,
    filtered: Vec<usize>,
    scroll: i32,
    hover: i32,
    search: bool,
    win: isize,
    edit: isize,
    arrow_dir: i32,
}
thread_local! {
    static BM_MENU: RefCell<Option<BmMenuState>> = const { RefCell::new(None) };
    static BM_MENU_BRUSH: Cell<isize> = const { Cell::new(0) };
}
const BM_MENU_W: i32 = 360;
const BM_MENU_ROW: i32 = 34;
const BM_MENU_SEARCH_H: i32 = 46;
const BM_MENU_ARROW_H: i32 = 22;
const BM_MENU_MAX_LIST: i32 = 340;

fn bm_menu_list_top(search: bool) -> i32 {
    if search { BM_MENU_SEARCH_H } else { 8 }
}
fn bm_menu_height(rows: usize, search: bool) -> i32 {
    let list = (rows as i32 * BM_MENU_ROW).min(BM_MENU_MAX_LIST);
    bm_menu_list_top(search) + list + 8
}
fn bm_menu_max_scroll() -> i32 {
    BM_MENU.with(|m| {
        m.try_borrow().ok().and_then(|m| {
            m.as_ref().map(|st| {
                (st.filtered.len() as i32 * BM_MENU_ROW - BM_MENU_MAX_LIST).max(0)
            })
        })
    }).unwrap_or(0)
}
fn bm_menu_close() {
    let win = BM_MENU.with(|m| {
        m.try_borrow_mut().ok().and_then(|mut m| m.take().map(|st| st.win))
    }).unwrap_or(0);
    if win != 0 {
        unsafe {
            let _ = KillTimer(Some(HWND(win as *mut _)), 1);
            let _ = DestroyWindow(HWND(win as *mut _));
        }
    }
}
fn bm_menu_choose(filtered_idx: usize) {
    let action = BM_MENU.with(|m| {
        m.try_borrow_mut().ok().and_then(|mut m| {
            m.as_mut().and_then(|st| {
                let orig = *st.filtered.get(filtered_idx)?;
                if st.labels.get(orig).map(|l| l.is_empty()).unwrap_or(true) {
                    return None;
                }
                st.actions.get_mut(orig).and_then(|a| a.take())
            })
        })
    });
    if let Some(action) = action {
        bm_menu_close();
        run_menu_action(action);
    }
}
fn bm_menu_refilter(query: &str) {
    let q = query.trim().to_lowercase();
    BM_MENU.with(|m| {
        if let Ok(mut m) = m.try_borrow_mut() {
            if let Some(st) = m.as_mut() {
                st.filtered = st.labels.iter().enumerate()
                    .filter(|(_, l)| !l.is_empty()
                        && (q.is_empty() || l.to_lowercase().contains(&q)))
                    .map(|(i, _)| i)
                    .collect();
                st.scroll = 0;
                st.hover = -1;
            }
        }
    });
}
fn bm_menu_scroll_by(hwnd: HWND, delta: i32) {
    let max = bm_menu_max_scroll();
    let changed = BM_MENU.with(|m| {
        m.try_borrow_mut().ok().and_then(|mut m| {
            m.as_mut().map(|st| {
                let next = (st.scroll + delta).clamp(0, max);
                let changed = next != st.scroll;
                st.scroll = next;
                changed
            })
        })
    }).unwrap_or(false);
    if changed {
        unsafe { let _ = Gdi::InvalidateRect(Some(hwnd), None, false); }
    }
}

extern "system" fn bm_menu_edit_proc(
    hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if msg == WM_KEYDOWN {
            let parent = GetParent(hwnd).unwrap_or_default();
            match wparam.0 {
                0x1B => { bm_menu_close(); return LRESULT(0); }
                0x0D => {
                    let hover = BM_MENU.with(|m| {
                        m.try_borrow().ok()
                            .and_then(|m| m.as_ref().map(|st| st.hover))
                    }).unwrap_or(-1);
                    bm_menu_choose(if hover >= 0 { hover as usize } else { 0 });
                    return LRESULT(0);
                }
                0x26 => { bm_menu_scroll_by(parent, -BM_MENU_ROW); return LRESULT(0); }
                0x28 => { bm_menu_scroll_by(parent, BM_MENU_ROW); return LRESULT(0); }
                _ => {}
            }
        }
        match orig_proc(hwnd) {
            Some(p) => CallWindowProcW(p, hwnd, msg, wparam, lparam),
            None => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

extern "system" fn bm_menu_wnd_proc(
    hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = Gdi::PAINTSTRUCT::default();
                let hdc = Gdi::BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let private = PRIVATE_MODE.with(|c| c.get());
                let pal = logic::incognito_palette(theme_primary());
                let bg = if private { pal.1 } else { (0xFF, 0xFF, 0xFF) };
                let border = if private {
                    logic::darken(theme_primary(), 0.35)
                } else {
                    (0xD5, 0xDC, 0xE8)
                };
                let text_col = if private { (0xFF, 0xFF, 0xFF) } else { COL_TEXT };
                let snapshot = BM_MENU.with(|m| {
                    m.try_borrow().ok().and_then(|m| {
                        m.as_ref().map(|st| (
                            st.labels.clone(), st.filtered.clone(),
                            st.scroll, st.hover, st.search,
                        ))
                    })
                });
                if let Some((labels, filtered, scroll, hover, search)) = snapshot {
                    let top = bm_menu_list_top(search);
                    let list_bottom = rc.bottom - 8;
                    let max_scroll = (filtered.len() as i32 * BM_MENU_ROW
                        - BM_MENU_MAX_LIST).max(0);
                    with_supersample(hdc, &rc, |mem| {
                        fill(mem, &rc, bg);
                        rounded_rect_fill(mem, &rc, 14, bg, Some(border));
                        if search {
                            let box_rc = RECT { left: 10, top: 8,
                                right: rc.right - 10, bottom: 38 };
                            rounded_rect_fill(mem, &box_rc, 10,
                                if private { pal.0 } else { (0xF2, 0xF5, 0xFA) },
                                Some(border));
                        }
                        for (fi, orig) in filtered.iter().enumerate() {
                            let y = top + fi as i32 * BM_MENU_ROW - scroll;
                            if y + BM_MENU_ROW < top || y > list_bottom {
                                continue;
                            }
                            if hover == fi as i32 {
                                let row = RECT { left: 8, top: y + 2,
                                    right: rc.right - 8, bottom: y + BM_MENU_ROW - 2 };
                                rounded_rect_fill(mem, &row, 9,
                                    if private { pal.3 } else { theme_hover() }, None);
                            }
                            let _ = orig;
                        }
                        // top/bottom auto-scroll triangles
                        if max_scroll > 0 {
                            let cx = rc.right / 2;
                            if scroll > 0 {
                                polyline(mem, &[(cx - 7, top + 14), (cx, top + 6),
                                                (cx + 7, top + 14)],
                                         theme_primary(), 2);
                            }
                            if scroll < max_scroll {
                                polyline(mem, &[(cx - 7, list_bottom - 14),
                                                (cx, list_bottom - 6),
                                                (cx + 7, list_bottom - 14)],
                                         theme_primary(), 2);
                            }
                        }
                    });
                    // row text clipped to the list viewport
                    let saved = Gdi::SaveDC(hdc);
                    let _ = Gdi::IntersectClipRect(hdc, 0, top, rc.right, list_bottom);
                    if filtered.is_empty() {
                        draw_text(hdc, "没有匹配的书签",
                                  &RECT { left: 18, top, right: rc.right - 18,
                                          bottom: top + BM_MENU_ROW },
                                  13, false, COL_TAB_TEXT,
                                  Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                    }
                    for (fi, orig) in filtered.iter().enumerate() {
                        let y = top + fi as i32 * BM_MENU_ROW - scroll;
                        if y + BM_MENU_ROW < top || y > list_bottom {
                            continue;
                        }
                        if let Some(label) = labels.get(*orig) {
                            draw_text(hdc, label,
                                      &RECT { left: 18, top: y, right: rc.right - 14,
                                              bottom: y + BM_MENU_ROW },
                                      13, false, text_col,
                                      Gdi::DT_LEFT | Gdi::DT_VCENTER
                                          | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
                        }
                    }
                    let _ = Gdi::RestoreDC(hdc, saved);
                }
                let _ = Gdi::EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let (top, scroll, max_scroll) = BM_MENU.with(|m| {
                    m.try_borrow().ok().and_then(|m| {
                        m.as_ref().map(|st| (
                            bm_menu_list_top(st.search), st.scroll,
                            (st.filtered.len() as i32 * BM_MENU_ROW
                                - BM_MENU_MAX_LIST).max(0),
                        ))
                    })
                }).unwrap_or((8, 0, 0));
                // arrow zones: hover starts auto-scroll, leave stops
                let dir = if max_scroll > 0 && y >= top && y < top + BM_MENU_ARROW_H {
                    -1
                } else if max_scroll > 0 && y > rc.bottom - 8 - BM_MENU_ARROW_H
                    && y <= rc.bottom - 8 {
                    1
                } else {
                    0
                };
                BM_MENU.with(|m| {
                    if let Ok(mut m) = m.try_borrow_mut() {
                        if let Some(st) = m.as_mut() {
                            st.arrow_dir = dir;
                            let fi = (y - top + scroll) / BM_MENU_ROW;
                            st.hover = if y >= top && y <= rc.bottom - 8
                                && fi >= 0
                                && (fi as usize) < st.filtered.len() {
                                fi
                            } else {
                                -1
                            };
                        }
                    }
                });
                let _ = x;
                let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                // press in an arrow zone also auto-scrolls (timer)
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let top = BM_MENU.with(|m| {
                    m.try_borrow().ok()
                        .and_then(|m| m.as_ref().map(|st| bm_menu_list_top(st.search)))
                }).unwrap_or(8);
                if bm_menu_max_scroll() > 0
                    && ((y >= top && y < top + BM_MENU_ARROW_H)
                        || (y > rc.bottom - 8 - BM_MENU_ARROW_H && y <= rc.bottom - 8))
                {
                    return LRESULT(0);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let (top, scroll) = BM_MENU.with(|m| {
                    m.try_borrow().ok().and_then(|m| {
                        m.as_ref().map(|st| (bm_menu_list_top(st.search), st.scroll))
                    })
                }).unwrap_or((8, 0));
                if y >= top && y <= rc.bottom - 8 {
                    let fi = (y - top + scroll) / BM_MENU_ROW;
                    if fi >= 0 {
                        bm_menu_choose(fi as usize);
                    }
                }
                LRESULT(0)
            }
            0x020A => { // WM_MOUSEWHEEL
                let delta = (((wparam.0 >> 16) & 0xffff) as i16) as i32;
                bm_menu_scroll_by(hwnd, -delta / 120 * BM_MENU_ROW * 2);
                LRESULT(0)
            }
            WM_TIMER => {
                let dir = BM_MENU.with(|m| {
                    m.try_borrow().ok()
                        .and_then(|m| m.as_ref().map(|st| st.arrow_dir))
                }).unwrap_or(0);
                if dir != 0 {
                    bm_menu_scroll_by(hwnd, dir * 14);
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                // EN_CHANGE from the search edit
                if (wparam.0 >> 16) == 0x0300 {
                    let edit = HWND(lparam.0 as *mut _);
                    let mut buf = [0u16; 256];
                    let n = GetWindowTextW(edit, &mut buf).max(0) as usize;
                    let query = String::from_utf16_lossy(&buf[..n.min(255)]);
                    bm_menu_refilter(&query);
                    let _ = Gdi::InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_CTLCOLOREDIT => {
                let private = PRIVATE_MODE.with(|c| c.get());
                let bg = if private {
                    logic::incognito_palette(theme_primary()).0
                } else {
                    (0xF2, 0xF5, 0xFA)
                };
                let hdc = Gdi::HDC(wparam.0 as *mut _);
                let _ = Gdi::SetBkColor(hdc, rgb(bg.0, bg.1, bg.2));
                let _ = Gdi::SetTextColor(hdc, rgb(
                    if private { 0xFF } else { COL_TEXT.0 },
                    if private { 0xFF } else { COL_TEXT.1 },
                    if private { 0xFF } else { COL_TEXT.2 },
                ));
                let old = BM_MENU_BRUSH.with(|c| c.get());
                if old != 0 {
                    let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(old as *mut _));
                }
                let brush = Gdi::CreateSolidBrush(rgb(bg.0, bg.1, bg.2));
                BM_MENU_BRUSH.with(|c| c.set(brush.0 as isize));
                LRESULT(brush.0 as isize)
            }
            WM_ACTIVATE => {
                if (wparam.0 & 0xffff) == 0 {
                    bm_menu_close();
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                match wparam.0 {
                    0x1B => bm_menu_close(),
                    0x26 => bm_menu_scroll_by(hwnd, -BM_MENU_ROW),
                    0x28 => bm_menu_scroll_by(hwnd, BM_MENU_ROW),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                BM_MENU.with(|m| {
                    if let Ok(mut m) = m.try_borrow_mut() {
                        if m.as_ref().map(|st| st.win) == Some(hwnd.0 as isize) {
                            *m = None;
                        }
                    }
                });
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn track_menu(actions: Vec<(String, MenuAction)>, pt: POINT, search: bool) {
    bm_menu_close();
    let (labels, acts): (Vec<String>, Vec<Option<MenuAction>>) = actions
        .into_iter().map(|(l, a)| (l, Some(a))).unzip();
    let rows = labels.iter().filter(|l| !l.is_empty()).count();
    let h = bm_menu_height(rows, search);
    unsafe {
        let class_name = wide("MedianBmMenuWnd");
        let hinstance = GetModuleHandleW(None)
            .map(|hh| HINSTANCE(hh.0)).unwrap_or_default();
        let wc = WNDCLASSW {
            style: WNDCLASS_STYLES(0x0002_0000), // CS_DROPSHADOW
            lpfnWndProc: Some(bm_menu_wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: Gdi::CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF)),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let main = with_state(|s| s.hwnd).unwrap_or_default();
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let x = pt.x.min(screen_w - BM_MENU_W - 8).max(8);
        let mut y = pt.y + 6;
        if y + h > screen_h - 8 {
            y = (pt.y - h - 6).max(8);
        }
        let win = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            x, y, BM_MENU_W, h,
            if main.0.is_null() { None } else { Some(main) },
            None,
            Some(hinstance),
            None,
        );
        let Ok(win) = win else { return };
        if win.0.is_null() {
            return;
        }
        let rgn = Gdi::CreateRoundRectRgn(0, 0, BM_MENU_W + 1, h + 1, 28, 28);
        let _ = Gdi::SetWindowRgn(win, Some(rgn), true);
        let mut edit = HWND::default();
        if search {
            let cls = wide("EDIT");
            let cue = wide("搜索书签");
            if let Ok(e) = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(cls.as_ptr()),
                PCWSTR(cue.as_ptr()),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(0x0080), // ES_AUTOHSCROLL
                18, 13, BM_MENU_W - 36, 20,
                Some(win),
                None,
                Some(hinstance),
                None,
            ) {
                edit = e;
                let font = ui_font(13, false);
                let _ = SendMessageW(edit, WM_SETFONT,
                                     Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
                subclass(edit, bm_menu_edit_proc);
            }
        }
        BM_MENU.with(|m| {
            if let Ok(mut m) = m.try_borrow_mut() {
                *m = Some(BmMenuState {
                    filtered: labels.iter().enumerate()
                        .filter(|(_, l)| !l.is_empty()).map(|(i, _)| i).collect(),
                    labels,
                    actions: acts,
                    scroll: 0,
                    hover: -1,
                    search,
                    win: win.0 as isize,
                    edit: edit.0 as isize,
                    arrow_dir: 0,
                });
            }
        });
        let _ = ShowWindow(win, SW_SHOW);
        let _ = SetForegroundWindow(win);
        if search && !edit.0.is_null() {
            let _ = SetFocus(Some(edit));
            // select the cue text so typing replaces it
            let _ = SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        } else {
            let _ = SetFocus(Some(win));
        }
        let _ = SetTimer(Some(win), 1, 40, None);
    }
}

fn run_menu_action(action: MenuAction) {
    match action {
        MenuAction::Navigate(url) => navigate_active(&url),
        MenuAction::NavigateNew(url) => {
            let _ = create_tab(TabTarget::Url(url), true);
        }
        MenuAction::OpenAll(folder) => {
            let urls: Vec<String> = with_state(|s| {
                s.store.bookmarks.iter()
                    .filter(|b| b.folder == folder)
                    .map(|b| b.url.clone())
                    .collect()
            }).unwrap_or_default();
            for url in urls {
                let _ = create_tab(TabTarget::Url(url), false);
            }
            refresh_tab_buttons();
        }
        MenuAction::DeleteBookmark(url) => remove_bookmark(&url),
        MenuAction::DeleteGroup(folder) => {
            with_state_mut(|s| {
                s.store.bookmark_groups.retain(|g| g != &folder);
                for b in s.store.bookmarks.iter_mut() {
                    if b.folder == folder {
                        b.folder = String::new();
                    }
                }
            });
            save_store();
            refresh_bookmark_bar();
        }
    }
}

fn folder_menu_actions(folder: &str) -> Vec<(String, MenuAction)> {
    let mut actions: Vec<(String, MenuAction)> = with_state(|s| {
        s.store.bookmarks.iter()
            .filter(|b| b.folder == folder)
            .map(|b| {
                let label: String = b.title.chars().take(36).collect();
                (label, MenuAction::Navigate(b.url.clone()))
            })
            .collect()
    }).unwrap_or_default();
    if actions.is_empty() {
        actions.push(("（这个分组还是空的）".into(), MenuAction::Navigate(String::new())));
    }
    actions.push(("打开全部（新标签）".into(), MenuAction::OpenAll(folder.to_string())));
    actions
}

fn bm_item_clicked(item: &BmItem, pt: POINT) {
    match &item.kind {
        BmKind::Single(url, _) => navigate_active(url),
        BmKind::Folder(name) => track_menu(folder_menu_actions(name), pt, true),
        BmKind::Overflow => {
            let hidden = BM_HIDDEN.with(|items| {
                items.try_borrow().map(|items| items.clone()).unwrap_or_default()
            });
            // overflow: folders expand inline as a section, singles direct
            let mut actions: Vec<(String, MenuAction)> = Vec::new();
            for it in &hidden {
                match &it.kind {
                    BmKind::Folder(name) => {
                        actions.push((format!("{} — 打开全部", logic::bookmark_folder_label(name)),
                                      MenuAction::OpenAll(name.clone())));
                        for (label, act) in folder_menu_actions(name) {
                            if !label.is_empty() && !label.starts_with("打开全部") {
                                actions.push((format!("　{label}"), act));
                            }
                        }
                    }
                    BmKind::Single(url, title) => {
                        let label: String = title.chars().take(36).collect();
                        actions.push((label, MenuAction::Navigate(url.clone())));
                    }
                    BmKind::Overflow => {}
                }
            }
            track_menu(actions, pt, true);
        }
    }
}

fn bm_item_context(item: &BmItem, pt: POINT) {
    match &item.kind {
        BmKind::Single(url, _) => track_menu(vec![
            ("打开".into(), MenuAction::Navigate(url.clone())),
            ("在新标签打开".into(), MenuAction::NavigateNew(url.clone())),
            ("删除书签".into(), MenuAction::DeleteBookmark(url.clone())),
        ], pt, false),
        BmKind::Folder(name) => track_menu(vec![
            ("打开全部（新标签）".into(), MenuAction::OpenAll(name.clone())),
            ("删除此分组（书签移到未分组）".into(), MenuAction::DeleteGroup(name.clone())),
        ], pt, false),
        BmKind::Overflow => bm_item_clicked(item, pt),
    }
}

// ---------- drag to bookmark bar (site icon / sidebar tab) ----------
struct DragInfo {
    start: POINT,
    dragging: bool,
    url: String,
    title: String,
}
thread_local! {
    static DRAG: RefCell<Option<DragInfo>> = const { RefCell::new(None) };
}

pub fn drag_begin(url: String, title: String) {
    let mut pt = POINT::default();
    unsafe { let _ = GetCursorPos(&mut pt); }
    DRAG.with(|d| {
        if let Ok(mut d) = d.try_borrow_mut() {
            *d = Some(DragInfo { start: pt, dragging: false, url, title });
        }
    });
}

/// Returns true once the drag threshold is passed (caller suppresses
/// the normal click). Highlights the drop chip under the cursor.
pub fn drag_move() -> bool {
    let mut pt = POINT::default();
    unsafe { let _ = GetCursorPos(&mut pt); }
    let dragging = DRAG.with(|d| {
        d.try_borrow_mut().ok().and_then(|mut d| {
            d.as_mut().map(|info| {
                if !info.dragging
                    && ((pt.x - info.start.x).abs() > 6 || (pt.y - info.start.y).abs() > 6)
                {
                    info.dragging = true;
                }
                info.dragging
            })
        }).unwrap_or(false)
    });
    if dragging {
        unsafe {
            if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                let _ = SetCursor(Some(cur));
            }
        }
        bm_set_drop_hover(pt);
    }
    dragging
}

/// Finish a drag: drop on the bookmark bar if released over it.
/// Returns true if this was a real drag (suppress the click).
pub fn drag_end() -> bool {
    let info = DRAG.with(|d| {
        d.try_borrow_mut().ok().and_then(|mut d| d.take())
    });
    bm_clear_drop_hover();
    let Some(info) = info else { return false };
    if !info.dragging {
        return false;
    }
    let mut pt = POINT::default();
    unsafe { let _ = GetCursorPos(&mut pt); }
    bm_drop_bookmark(&info.url, &info.title, pt);
    true
}

pub fn drag_cancel() {
    DRAG.with(|d| {
        if let Ok(mut d) = d.try_borrow_mut() {
            *d = None;
        }
    });
    bm_clear_drop_hover();
}

fn bm_bar_client_pt(screen_pt: POINT) -> Option<(HWND, i32, i32)> {
    let bar = with_state(|s| s.bm_bar)?;
    if bar.0.is_null() {
        return None;
    }
    let mut rc = RECT::default();
    unsafe { let _ = GetWindowRect(bar, &mut rc); }
    if screen_pt.x < rc.left || screen_pt.x >= rc.right
        || screen_pt.y < rc.top || screen_pt.y >= rc.bottom
    {
        return None;
    }
    Some((bar, screen_pt.x - rc.left, screen_pt.y - rc.top))
}

fn bm_set_drop_hover(screen_pt: POINT) {
    let hover = bm_bar_client_pt(screen_pt)
        .and_then(|(_, x, y)| bm_item_at(x, y))
        .map(|i| i as i32)
        .unwrap_or(-1);
    if BM_DROP_HOVER.with(|c| c.get()) != hover {
        BM_DROP_HOVER.with(|c| c.set(hover));
        refresh_bookmark_bar();
    }
}

fn bm_clear_drop_hover() {
    if BM_DROP_HOVER.with(|c| c.get()) != -1 {
        BM_DROP_HOVER.with(|c| c.set(-1));
        refresh_bookmark_bar();
    }
}

/// Drop a dragged page onto the bar: folder chip -> into that group,
/// single chip -> insert before it as a single, empty bar area ->
/// append as a single bookmark. False when released outside the bar.
pub fn bm_drop_bookmark(url: &str, title: &str, screen_pt: POINT) -> bool {
    let Some((_, x, y)) = bm_bar_client_pt(screen_pt) else { return false };
    let item = bm_item_at(x, y).and_then(|i| {
        BM_ITEMS.with(|items| {
            items.try_borrow().ok().and_then(|items| items.get(i).cloned())
        })
    });
    match item.map(|it| it.kind) {
        Some(BmKind::Folder(name)) => add_or_move_bookmark(url, title, &name, None),
        Some(BmKind::Single(before, _)) => {
            if before != url {
                add_or_move_bookmark(url, title, "", Some(&before));
            }
        }
        _ => add_or_move_bookmark(url, title, "", None),
    }
    true
}

// ---------- 4. incognito window ----------
pub fn open_new_window(private: bool) {
    if private && with_state(|s| s.private).unwrap_or(false) {
        msg_box("已经在无痕窗口里了。无痕窗口不保存历史与 Cookie，关窗即清除。",
                MB_OK | MB_ICONINFORMATION);
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = std::process::Command::new(exe);
        if private {
            cmd.arg("--private");
        }
        match cmd.spawn() {
            Ok(_) => log(if private { "incognito window spawned" } else { "new window spawned" }),
            Err(e) => {
                msg_box(&format!("{}窗口启动失败：{e}", if private { "无痕" } else { "新" }),
                        MB_OK | MB_ICONERROR);
            }
        }
    }
}

// ---------- 6. mouse gestures ----------
/// Injected at document creation. Right-drag beyond the threshold
/// draws a trail + action label and posts the gesture to the host;
/// a short right-click is untouched, so the page context menu
/// (and WebView2's own menu) still opens normally.
pub fn gesture_script(enabled: bool, theme_hex: &str) -> String {
    let js = r##"(function(){
if(window.__mbGestureInjected)return;window.__mbGestureInjected=true;
window.__mbGesturesOn=__ENABLED__;
var COLOR='__COLOR__',SEG=24;
var down=null,points=[],dirs=[],anchor=null,gestured=false,canvas=null,label=null,suppressUntil=0;
var NAMES={back:'← 后退',forward:'→ 前进',top:'↑ 回到顶部',refresh:'↓ 刷新',close_tab:'L 关闭标签'};
function actionOf(d){
  var k=d.join('');
  if(k==='L')return 'back';if(k==='R')return 'forward';
  if(k==='U')return 'top';if(k==='D')return 'refresh';
  if(k==='DR'||k==='DL')return 'close_tab';
  return null;}
function ensureCanvas(){
  if(canvas)return;
  canvas=document.createElement('canvas');
  canvas.style.cssText='position:fixed;inset:0;z-index:2147483646;pointer-events:none';
  canvas.width=window.innerWidth;canvas.height=window.innerHeight;
  (document.body||document.documentElement).appendChild(canvas);
  label=document.createElement('div');
  label.style.cssText='position:fixed;left:50%;bottom:44px;transform:translateX(-50%);z-index:2147483647;'
    +'background:rgba(20,26,38,.88);color:#fff;border-radius:99px;padding:7px 18px;'
    +'font:14px "Microsoft YaHei UI",sans-serif;pointer-events:none;display:none';
  (document.body||document.documentElement).appendChild(label);}
function draw(){
  if(!canvas)return;
  var ctx=canvas.getContext('2d');
  ctx.clearRect(0,0,canvas.width,canvas.height);
  if(points.length<2)return;
  ctx.strokeStyle=COLOR;ctx.lineWidth=3;ctx.lineJoin='round';ctx.lineCap='round';
  ctx.beginPath();ctx.moveTo(points[0][0],points[0][1]);
  for(var i=1;i<points.length;i++)ctx.lineTo(points[i][0],points[i][1]);
  ctx.stroke();}
function cleanup(){
  if(canvas){canvas.remove();canvas=null;}
  if(label){label.remove();label=null;}
  down=null;points=[];dirs=[];anchor=null;gestured=false;}
document.addEventListener('mousedown',function(e){
  if(e.button!==2||!window.__mbGesturesOn)return;
  down=[e.clientX,e.clientY];anchor=[e.clientX,e.clientY];
  points=[[e.clientX,e.clientY]];dirs=[];gestured=false;
},true);
document.addEventListener('mousemove',function(e){
  if(!down||!window.__mbGesturesOn)return;
  points.push([e.clientX,e.clientY]);
  var dx=e.clientX-anchor[0],dy=e.clientY-anchor[1];
  if(Math.abs(dx)>=SEG||Math.abs(dy)>=SEG){
    var d=Math.abs(dx)>=Math.abs(dy)?(dx>0?'R':'L'):(dy>0?'D':'U');
    if(dirs[dirs.length-1]!==d)dirs.push(d);
    anchor=[e.clientX,e.clientY];
    gestured=true;
  }
  if(gestured){
    ensureCanvas();draw();
    var act=actionOf(dirs);
    if(label){label.textContent=act?NAMES[act]:'手势…';label.style.display='block';}
  }
},true);
document.addEventListener('mouseup',function(e){
  if(e.button!==2||!down)return;
  var was=gestured,act=actionOf(dirs);
  cleanup();
  if(was&&act){
    suppressUntil=Date.now()+600;
    try{window.chrome.webview.postMessage(JSON.stringify({action:'gesture',dir:act}));}catch(err){}
  }else if(was){
    suppressUntil=Date.now()+600;
  }
},true);
document.addEventListener('contextmenu',function(e){
  if(Date.now()<suppressUntil){e.preventDefault();e.stopPropagation();}
},true);
})();"##;
    js.replace("__ENABLED__", if enabled { "true" } else { "false" })
        .replace("__COLOR__", theme_hex)
}

pub fn handle_gesture(tab_id: u64, dir: &str) {
    if !with_state(|s| s.store.settings.mouse_gestures).unwrap_or(false) {
        return;
    }
    log(&format!("gesture: {dir} tab {tab_id}"));
    match dir {
        "back" => {
            if let Some(wv) = tab_webview(tab_id) {
                unsafe { let _ = wv.GoBack(); }
            }
        }
        "forward" => {
            if let Some(wv) = tab_webview(tab_id) {
                unsafe { let _ = wv.GoForward(); }
            }
        }
        "refresh" => {
            if let Some(wv) = tab_webview(tab_id) {
                unsafe { let _ = wv.Reload(); }
            }
        }
        "top" => {
            if let Some(wv) = tab_webview(tab_id) {
                let js = wide("window.scrollTo({top:0,behavior:'smooth'});");
                unsafe {
                    let _ = wv.ExecuteScript(
                        PCWSTR(js.as_ptr()),
                        None::<&ICoreWebView2ExecuteScriptCompletedHandler>,
                    );
                }
            }
        }
        "close_tab" => {
            let idx = with_state(|s| {
                s.tabs.iter().position(|t| t.id == tab_id && !t.split_pane)
            }).flatten();
            if let Some(idx) = idx {
                close_tab(idx);
            }
        }
        _ => {}
    }
}

// ---------- 7. default browser ----------
fn reg_set_string(path: &str, name: Option<&str>, value: &str) -> bool {
    unsafe {
        let path_w = wide(path);
        let mut key = HKEY::default();
        let err = RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(path_w.as_ptr()), &mut key);
        if err.is_err() {
            return false;
        }
        let name_w = name.map(wide);
        let data: Vec<u8> = value.encode_utf16().chain(std::iter::once(0))
            .flat_map(|u| u.to_le_bytes()).collect();
        let err = RegSetValueExW(
            key,
            name_w.as_ref().map(|w| PCWSTR(w.as_ptr())).unwrap_or(PCWSTR::null()),
            None,
            REG_SZ,
            Some(&data),
        );
        let _ = RegCloseKey(key);
        err.is_ok()
    }
}

fn reg_get_string(path: &str, name: &str) -> Option<String> {
    unsafe {
        let path_w = wide(path);
        let mut key = HKEY::default();
        let err = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path_w.as_ptr()),
            None,
            KEY_READ,
            &mut key,
        );
        if err.is_err() {
            return None;
        }
        let name_w = wide(name);
        let mut buf = vec![0u8; 1024];
        let mut len = buf.len() as u32;
        let err = RegQueryValueExW(
            key,
            PCWSTR(name_w.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut len),
        );
        let _ = RegCloseKey(key);
        if err.is_err() || len < 2 {
            return None;
        }
        let units: Vec<u16> = buf[..len as usize]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|u| *u != 0)
            .collect();
        Some(String::from_utf16_lossy(&units))
    }
}

/// Register Median Browser as a default-browser candidate (HKCU only,
/// no admin): ProgId + StartMenuInternet capabilities, so it shows up
/// in the system default-apps list for the user to pick. Refreshed on
/// every normal launch so a moved exe path stays correct.
pub fn register_browser_candidate() {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.to_string_lossy().to_string();
    let open_cmd = format!("\"{exe}\" \"%1\"");
    let icon = format!("\"{exe}\",0");
    let mut ok = true;
    ok &= reg_set_string(r"Software\Classes\MedianBrowserHTML", None, "Median Browser 网页");
    ok &= reg_set_string(r"Software\Classes\MedianBrowserHTML\DefaultIcon", None, &icon);
    ok &= reg_set_string(r"Software\Classes\MedianBrowserHTML\shell\open\command", None, &open_cmd);
    ok &= reg_set_string(r"Software\Clients\StartMenuInternet\MedianBrowser", None, "Median Browser");
    ok &= reg_set_string(r"Software\Clients\StartMenuInternet\MedianBrowser\DefaultIcon", None, &icon);
    ok &= reg_set_string(
        r"Software\Clients\StartMenuInternet\MedianBrowser\shell\open\command",
        None,
        &format!("\"{exe}\""),
    );
    let caps = r"Software\Clients\StartMenuInternet\MedianBrowser\Capabilities";
    ok &= reg_set_string(caps, Some("ApplicationName"), "Median Browser");
    ok &= reg_set_string(caps, Some("ApplicationDescription"),
                         "轻量浏览器：左侧竖排标签、分屏、广告过滤、用户脚本");
    ok &= reg_set_string(caps, Some("ApplicationIcon"), &icon);
    ok &= reg_set_string(&format!(r"{caps}\URLAssociations"), Some("http"), "MedianBrowserHTML");
    ok &= reg_set_string(&format!(r"{caps}\URLAssociations"), Some("https"), "MedianBrowserHTML");
    ok &= reg_set_string(&format!(r"{caps}\FileAssociations"), Some(".htm"), "MedianBrowserHTML");
    ok &= reg_set_string(&format!(r"{caps}\FileAssociations"), Some(".html"), "MedianBrowserHTML");
    ok &= reg_set_string(r"Software\RegisteredApplications", Some("MedianBrowser"), caps);
    log(&format!("default-browser: candidate registered ok={ok}"));
}

/// True when the http (or https) UserChoice ProgId is ours.
pub fn is_default_browser() -> bool {
    for scheme in ["http", "https"] {
        let path = format!(
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}\UserChoice"
        );
        if let Some(prog_id) = reg_get_string(&path, "ProgId") {
            if logic::is_our_prog_id(&prog_id) {
                return true;
            }
        }
    }
    false
}

/// Open the system default-apps settings so the user confirms the
/// switch themselves (Windows does not allow silent changes).
pub fn open_default_browser_settings() {
    let verb = wide("open");
    for uri in [
        "ms-settings:defaultapps?registeredAppUser=Median%20Browser",
        "ms-settings:defaultapps",
    ] {
        let uri_w = wide(uri);
        let r = unsafe {
            ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(uri_w.as_ptr()),
                          PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
        };
        if r.0 as isize > 32 {
            log(&format!("default-browser: opened {uri}"));
            return;
        }
    }
    // Win10 fallback: classic Default Programs control panel page
    let exe = wide("control.exe");
    let args = wide("/name Microsoft.DefaultPrograms /page pageDefaultProgram");
    unsafe {
        let _ = ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(exe.as_ptr()),
                              PCWSTR(args.as_ptr()), PCWSTR::null(), SW_SHOWNORMAL);
    }
    log("default-browser: opened classic default programs page");
}

/// First-run prompt (once): offer to set Median Browser as default,
/// with a "never ask" choice. Both flags persist in settings.
pub fn maybe_prompt_default_browser() {
    let (private, shown, never) = with_state(|s| {
        (
            s.private,
            s.store.settings.default_prompt_shown,
            s.store.settings.default_prompt_never,
        )
    }).unwrap_or((true, true, true));
    if private || shown || never || is_default_browser() {
        return;
    }
    let choice = show_prompt(
        "设为默认浏览器",
        1,
        vec![
            "把 Median Browser 设为默认浏览器吗？".to_string(),
            "之后点其他软件里的链接，会用 Median Browser 打开。".to_string(),
            "点「去设置」会打开系统默认应用设置，由你确认。".to_string(),
        ],
        vec!["去设置".into(), "以后再说".into(), "不再提示".into()],
    );
    with_state_mut(|s| {
        s.store.settings.default_prompt_shown = true;
        if choice == 2 {
            s.store.settings.default_prompt_never = true;
        }
    });
    save_store();
    if choice == 0 {
        open_default_browser_settings();
    }
    log(&format!("default-browser: first-run prompt choice={choice}"));
}

// ---------- 8. one-click userscript install (.user.js intercept) ----------
thread_local! {
    /// URLs the user chose to download normally after a failed
    /// validation/fetch: let the next navigation/download through.
    static US_BYPASS: RefCell<Vec<(String, Instant)>> = const { RefCell::new(Vec::new()) };
}

pub fn userscript_should_intercept(url: &str) -> bool {
    if !logic::is_userscript_url(url) {
        return false;
    }
    // consume a one-time bypass for this exact URL
    let bypassed = US_BYPASS.with(|c| {
        c.try_borrow_mut().ok().map(|mut c| {
            c.retain(|(_, at)| at.elapsed() < Duration::from_secs(120));
            if let Some(pos) = c.iter().position(|(u, _)| u == url) {
                c.remove(pos);
                true
            } else {
                false
            }
        }).unwrap_or(false)
    });
    !bypassed
}

/// A .user.js link was clicked / download started: fetch the content
/// first and validate it before deciding install vs normal download.
/// Plain .js is never intercepted (see is_userscript_url).
pub fn intercept_userscript(tab_id: u64, url: &str) {
    log(&format!("userscript: intercepting {url}"));
    let url_owned = url.to_string();
    spawn_net("userscript_fetch", tab_id, url.to_string(), move || {
        let headers = vec![("Accept".to_string(), "*/*".to_string())];
        let r = net::http_request("GET", &url_owned, &headers, &[])?;
        if r.status >= 400 {
            return Err(format!("服务器返回 {}", r.status));
        }
        if r.body.len() > 5 * 1024 * 1024 {
            return Err("脚本文件超过 5MB，不像正常用户脚本".into());
        }
        Ok(String::from_utf8_lossy(&r.body).to_string())
    });
}

pub fn on_userscript_fetched(tab_id: u64, url: &str, ok: bool, msg: &str, body: &str) {
    let host = logic::host_of(url);
    if !ok {
        let choice = show_prompt(
            "用户脚本下载失败",
            6,
            vec![
                format!("来源：{host}"),
                format!("失败原因：{msg}"),
                "没有安装任何脚本。".to_string(),
            ],
            vec!["按普通下载重试".into(), "取消".into()],
        );
        if choice == 0 {
            US_BYPASS.with(|c| {
                if let Ok(mut c) = c.try_borrow_mut() {
                    c.push((url.to_string(), Instant::now()));
                }
            });
            navigate_tab(tab_id, url);
        }
        return;
    }
    let meta = match logic::parse_userscript_meta(body) {
        Ok(meta) => meta,
        Err(reason) => {
            // not a valid userscript: say so clearly, never install;
            // offer to keep it as a normal downloaded file instead
            let choice = show_prompt(
                "不是有效的用户脚本",
                6,
                vec![
                    format!("来源：{host}"),
                    format!("校验不通过：{reason}"),
                    "没有安装。可以按普通文件下载保存。".to_string(),
                ],
                vec!["按普通文件下载".into(), "取消".into()],
            );
            if choice == 0 {
                save_as_normal_download(url, body);
            }
            return;
        }
    };
    let existing_version = with_state(|s| {
        s.store.scripts.iter().find(|x| x.name == meta.name)
            .map(|x| x.version.clone())
    }).flatten();
    let match_line = if meta.matches.len() <= 2 {
        format!("匹配站点：{}", meta.matches.join("、"))
    } else {
        format!("匹配站点：{}、{} 等 {} 条",
                meta.matches[0], meta.matches[1], meta.matches.len())
    };
    let grant_line = if meta.grants.is_empty()
        || meta.grants.iter().all(|g| g == "none")
    {
        "权限：无特殊权限".to_string()
    } else {
        format!("权限：{}", meta.grants.join("、"))
    };
    let mut lines = vec![
        format!("脚本：{}", meta.name),
        format!("版本：{}　作者：{}",
                if meta.version.is_empty() { "未标注" } else { &meta.version },
                if meta.author.is_empty() { "未标注" } else { &meta.author }),
        match_line,
        grant_line,
        format!("来源：{host}"),
    ];
    if let Some(old) = &existing_version {
        lines.push(format!(
            "已安装同名脚本（版本 {}），安装将更新覆盖，脚本数据保留。",
            if old.is_empty() { "未标注" } else { old }
        ));
    }
    lines.push("只安装可信来源的脚本，安装后新开标签页生效。".to_string());
    let choice = show_prompt(
        if existing_version.is_some() { "更新用户脚本" } else { "安装用户脚本" },
        3,
        lines,
        vec![
            if existing_version.is_some() { "更新覆盖".into() } else { "安装".into() },
            "取消".into(),
        ],
    );
    if choice == 0 {
        install_script_code(body);
        open_panel("scripts");
        log(&format!("userscript: installed {} from {url}", meta.name));
    } else {
        log(&format!("userscript: install cancelled for {}", meta.name));
    }
}

/// Keep a rejected .user.js as a normal file in the download folder.
fn save_as_normal_download(url: &str, body: &str) {
    let name = url.split(['?', '#']).next().unwrap_or(url)
        .rsplit('/').next().unwrap_or("script.user.js");
    let name = if name.is_empty() { "script.user.js" } else { name };
    let dest = unique_path(&download_dir(), name);
    match std::fs::write(&dest, body) {
        Ok(()) => {
            with_state_mut(|s| {
                let id = s.store.next_download_id;
                s.store.next_download_id += 1;
                s.store.downloads.push(data::DownloadRec {
                    id,
                    url: url.to_string(),
                    path: dest.to_string_lossy().to_string(),
                    total: body.len() as i64,
                    received: body.len() as i64,
                    state: "已完成".into(),
                    time: now_secs(),
                    speed: 0,
                    multithread: false,
                });
            });
            save_store();
            set_msg(&format!("已按普通文件下载到 {}", dest.display()), false);
            open_panel("downloads");
        }
        Err(e) => {
            msg_box(&format!("保存文件失败：{e}"), MB_OK | MB_ICONERROR);
        }
    }
}

// ---------- 9. userscript online update (check / check all) ----------
// Per-card "检查更新" and the page-top "全部检查更新" share one
// sequential job: fetch @updateURL (or @downloadURL when there is no
// update address), compare @version, and only after the user
// confirms overwrite with a validated, same-name full script.
// Enabled state and GM values are never touched. Scripts without
// @updateURL/@downloadURL are reported as not supporting online
// update; check-all walks the list one by one and ends with a
// summary banner on the scripts page.
#[derive(Clone)]
struct ScriptUpdateCurrent {
    identity: String,
    display: String,
    version: String,
    update_url: String,
    download_url: String,
}

struct ScriptUpdateJob {
    all: bool,
    tab_id: u64,
    total: usize,
    queue: std::collections::VecDeque<String>,
    lines: Vec<String>,
    latest: usize,
    unsupported: usize,
    failed: usize,
    updated: usize,
    skipped: usize,
    current: Option<ScriptUpdateCurrent>,
}

thread_local! {
    static SCRIPT_UPDATE_JOB: RefCell<Option<ScriptUpdateJob>> = const { RefCell::new(None) };
}

fn script_identity(script: &data::UserScript) -> String {
    match logic::parse_userscript_meta(&script.code) {
        Ok(meta) if !meta.name.trim().is_empty() => meta.name,
        _ => script.name.clone(),
    }
}

fn script_update_busy() -> bool {
    SCRIPT_UPDATE_JOB.with(|c| c.borrow().is_some())
}

fn spawn_script_update_fetch(tab_id: u64, phase: &str, url: &str) {
    let url_owned = url.to_string();
    spawn_net("script_update", tab_id, phase.to_string(), move || {
        let headers = vec![("Accept".to_string(), "*/*".to_string())];
        let r = net::http_request("GET", &url_owned, &headers, &[])?;
        if r.status >= 400 {
            return Err(format!("服务器返回 {}", r.status));
        }
        if r.body.len() > 5 * 1024 * 1024 {
            return Err("脚本文件超过 5MB，不像正常用户脚本".into());
        }
        Ok(String::from_utf8_lossy(&r.body).to_string())
    });
}

pub fn script_check_update(idx: usize, tab_id: u64) {
    if script_update_busy() {
        set_msg("正在检查脚本更新，请稍候。", false);
        refresh_active_panel();
        return;
    }
    let found = with_state(|s| {
        s.store.scripts.get(idx)
            .map(|sc| (script_identity(sc), sc.name.clone()))
    }).flatten();
    let Some((identity, display)) = found else {
        set_msg("这个脚本不存在了（可能已删除），刷新页面再试。", true);
        refresh_active_panel();
        return;
    };
    set_msg(&format!("正在检查「{display}」的更新…"), false);
    refresh_active_panel();
    advance_script_update(ScriptUpdateJob {
        all: false,
        tab_id,
        total: 1,
        queue: [identity].into_iter().collect(),
        lines: Vec::new(),
        latest: 0,
        unsupported: 0,
        failed: 0,
        updated: 0,
        skipped: 0,
        current: None,
    });
}

pub fn script_check_all_updates(tab_id: u64) {
    if script_update_busy() {
        set_msg("正在检查脚本更新，请稍候。", false);
        refresh_active_panel();
        return;
    }
    let identities: Vec<String> = with_state(|s| {
        s.store.scripts.iter().map(script_identity).collect()
    }).unwrap_or_default();
    if identities.is_empty() {
        set_msg("还没有用户脚本，没有可检查更新的脚本。", false);
        refresh_active_panel();
        return;
    }
    let total = identities.len();
    set_msg(&format!("正在逐个检查全部 {total} 个脚本的更新…"), false);
    refresh_active_panel();
    advance_script_update(ScriptUpdateJob {
        all: true,
        tab_id,
        total,
        queue: identities.into_iter().collect(),
        lines: Vec::new(),
        latest: 0,
        unsupported: 0,
        failed: 0,
        updated: 0,
        skipped: 0,
        current: None,
    });
}

/// Move the job to its next script: unsupported / vanished scripts
/// are recorded immediately, the first script with an update
/// address starts an async fetch. An empty queue ends the job.
fn advance_script_update(mut job: ScriptUpdateJob) {
    loop {
        let Some(identity) = job.queue.pop_front() else {
            finish_script_update(job);
            return;
        };
        let snapshot = with_state(|s| {
            s.store.scripts.iter()
                .find(|sc| script_identity(sc) == identity)
                .map(|sc| (sc.name.clone(), sc.code.clone(), sc.version.clone()))
        }).flatten();
        let Some((display, code, stored_version)) = snapshot else {
            job.failed += 1;
            job.lines.push(format!("「{identity}」检查时已被删除或改名，已跳过。"));
            continue;
        };
        let meta = match logic::parse_userscript_meta(&code) {
            Ok(meta) => meta,
            Err(reason) => {
                job.unsupported += 1;
                job.lines.push(format!(
                    "「{display}」脚本头不完整（{reason}），读不到更新地址，不支持在线更新。"));
                continue;
            }
        };
        let update_url = meta.update_url.trim().to_string();
        let download_url = meta.download_url.trim().to_string();
        if update_url.is_empty() && download_url.is_empty() {
            job.unsupported += 1;
            job.lines.push(format!(
                "「{display}」没有 @updateURL/@downloadURL，不支持在线更新。"));
            continue;
        }
        let version = if meta.version.trim().is_empty() {
            stored_version
        } else {
            meta.version.clone()
        };
        let check_url = if update_url.is_empty() {
            download_url.clone()
        } else {
            update_url.clone()
        };
        if job.all {
            set_msg(&format!(
                "正在逐个检查更新（已完成 {}/{}）：「{}」…",
                job.lines.len(), job.total, display), false);
        }
        job.current = Some(ScriptUpdateCurrent {
            identity,
            display,
            version,
            update_url,
            download_url,
        });
        let tab_id = job.tab_id;
        SCRIPT_UPDATE_JOB.with(|c| *c.borrow_mut() = Some(job));
        spawn_script_update_fetch(tab_id, "check", &check_url);
        return;
    }
}

fn finish_script_update(job: ScriptUpdateJob) {
    if job.all {
        set_msg(&format!(
            "全部检查更新完成（共 {} 个）：已更新 {} 个，有新版未更新 {} 个，已是最新 {} 个，不支持在线更新 {} 个，失败 {} 个。{}",
            job.total, job.updated, job.skipped, job.latest,
            job.unsupported, job.failed, job.lines.join(" ")),
            job.failed > 0);
    } else {
        set_msg(job.lines.first().map(|s| s.as_str()).unwrap_or("检查更新完成。"),
                job.failed > 0);
    }
    refresh_active_panel();
}

/// Fetch result for one script update check. Phase "check" fetched
/// the update address; when a separate @downloadURL exists and a
/// newer version was found, phase "download" fetches the full
/// script before prompting, so what gets installed is validated.
pub fn on_script_update_fetched(phase: &str, ok: bool, msg: &str, body: &str) {
    let mut job = match SCRIPT_UPDATE_JOB.with(|c| c.borrow_mut().take()) {
        Some(job) => job,
        None => return,
    };
    let Some(cur) = job.current.take() else {
        advance_script_update(job);
        return;
    };
    if !ok {
        job.failed += 1;
        job.lines.push(format!("「{}」检查更新失败：{}。", cur.display, msg));
        advance_script_update(job);
        return;
    }
    let meta = match logic::parse_userscript_meta(body) {
        Ok(meta) => meta,
        Err(reason) => {
            job.failed += 1;
            job.lines.push(format!(
                "「{}」检查更新失败：拉取到的内容不是合法用户脚本（{}），未覆盖。",
                cur.display, reason));
            advance_script_update(job);
            return;
        }
    };
    if meta.name != cur.identity {
        job.failed += 1;
        job.lines.push(format!(
            "「{}」检查更新失败：拉取到的脚本名「{}」与当前脚本不一致，未覆盖。",
            cur.display, meta.name));
        advance_script_update(job);
        return;
    }
    if logic::compare_script_versions(&meta.version, &cur.version)
        != std::cmp::Ordering::Greater
    {
        job.latest += 1;
        job.lines.push(format!(
            "「{}」已是最新版（当前 {}，更新源 {}）。",
            cur.display,
            if cur.version.trim().is_empty() { "版本未标注".to_string() }
            else { format!("v{}", cur.version.trim()) },
            if meta.version.trim().is_empty() { "版本未标注".to_string() }
            else { format!("v{}", meta.version.trim()) }));
        advance_script_update(job);
        return;
    }
    // A newer version exists. With a separate @downloadURL, fetch
    // the full script from there first (the update address may be
    // a header-only .meta.js that must never overwrite the code).
    let check_url = if cur.update_url.is_empty() {
        cur.download_url.as_str()
    } else {
        cur.update_url.as_str()
    };
    if phase == "check" && !cur.download_url.is_empty() && cur.download_url != check_url {
        let download_url = cur.download_url.clone();
        set_msg(&format!(
            "「{}」发现新版 v{}，正在下载…", cur.display, meta.version.trim()), false);
        job.current = Some(cur);
        let tab_id = job.tab_id;
        SCRIPT_UPDATE_JOB.with(|c| *c.borrow_mut() = Some(job));
        spawn_script_update_fetch(tab_id, "download", &download_url);
        return;
    }
    if !logic::userscript_has_code(body) {
        job.failed += 1;
        job.lines.push(format!(
            "「{}」发现新版 v{}，但更新地址只返回了版本信息、没有可覆盖的脚本代码（缺少 @downloadURL 或下载内容不完整），未覆盖。",
            cur.display, meta.version.trim()));
        advance_script_update(job);
        return;
    }
    let source = if cur.download_url.is_empty() {
        cur.update_url.as_str()
    } else {
        cur.download_url.as_str()
    };
    let match_line = if meta.matches.len() <= 2 {
        format!("匹配站点：{}", meta.matches.join("、"))
    } else {
        format!("匹配站点：{}、{} 等 {} 条",
                meta.matches[0], meta.matches[1], meta.matches.len())
    };
    let choice = show_prompt(
        "用户脚本有新版",
        3,
        vec![
            format!("脚本：{}", cur.display),
            format!("当前版本：{}　新版本：v{}",
                    if cur.version.trim().is_empty() { "未标注".to_string() }
                    else { format!("v{}", cur.version.trim()) },
                    meta.version.trim()),
            format!("作者：{}",
                    if meta.author.trim().is_empty() { "未标注" } else { meta.author.trim() }),
            match_line,
            format!("来源：{}", logic::host_of(source)),
            "确认后覆盖安装，启用状态和 GM 数据保留，新开标签页生效。".to_string(),
        ],
        vec!["更新覆盖".into(), "暂不更新".into()],
    );
    if choice != 0 {
        job.skipped += 1;
        job.lines.push(format!(
            "「{}」有新版 v{}，已跳过（未更新）。", cur.display, meta.version.trim()));
        advance_script_update(job);
        return;
    }
    let identity = cur.identity.clone();
    let applied = with_state_mut(|s| {
        match s.store.scripts.iter_mut()
            .find(|sc| script_identity(sc) == identity)
        {
            Some(sc) => {
                // Overwrite code/matches/version only: the enabled
                // flag, display name and GM values stay untouched.
                sc.code = body.to_string();
                sc.matches = meta.matches.clone();
                sc.version = meta.version.clone();
                sc.updated = now_secs();
                true
            }
            None => false,
        }
    }).unwrap_or(false);
    if applied {
        save_store();
        job.updated += 1;
        job.lines.push(format!(
            "「{}」已更新到 v{}（启用状态和 GM 数据保留），新开标签页生效。",
            cur.display, meta.version.trim()));
        log(&format!("userscript: updated {} to {}", cur.identity, meta.version.trim()));
    } else {
        job.failed += 1;
        job.lines.push(format!(
            "「{}」更新失败：脚本已被删除或改名，未覆盖。", cur.display));
    }
    advance_script_update(job);
}

// ---------- 12. self-drawn caption overlay (title left, version right) ----------
// Format: left official icon + page title (incognito: icon +
// self-drawn sunglasses + "无痕模式 | 网页标题", whole caption
// dark theme color), right plain text "Median Browser-v1.3.1"
// immediately left of the — □ × buttons. The window text itself
// stays the full "网页标题 - Median Browser v1.3.1（无痕）" so the
// taskbar keeps
// the app name + version; only the visual caption is self-drawn.
//
// Why an overlay instead of WM_NCPAINT / a fully custom caption:
// on Windows 10/11 the caption is drawn by DWM, which overwrites
// WM_NCPAINT painting, and replacing the caption wholesale would
// lose snap/shadow/system buttons. This is a click-through owned
// popup strip over the caption (left of the buttons): WM_NCHITTEST
// returns HTTRANSPARENT, so dragging the title bar, double-click
// maximize, the right-click system menu and the caption buttons
// all keep working exactly as the system provides them. It follows
// the main window on move/resize/maximize/restore (main wnd_proc
// calls sync_caption_overlay), hides when minimized or too narrow
// (system caption then shows the full title as fallback), and
// needs no theme service: dwmapi is loaded dynamically for the
// exact caption-button bounds, with system-metrics / GetSysColor
// fallbacks for classic themes and stripped Windows.
thread_local! {
    static CAPTION_WIN: Cell<isize> = const { Cell::new(0) };
    static CAPTION_MAIN: Cell<isize> = const { Cell::new(0) };
    static CAPTION_ACTIVE: Cell<bool> = const { Cell::new(true) };
    static CAPTION_PAGE_TITLE: RefCell<String> = const { RefCell::new(String::new()) };
    /// Last strip rect (screen coords) to avoid redundant moves.
    static CAPTION_STRIP: Cell<(i32, i32, i32, i32)> = const { Cell::new((0, 0, 0, 0)) };
    /// Pill rect relative to the strip, for painting.
    static CAPTION_PILL: Cell<(i32, i32, i32, i32)> = const { Cell::new((0, 0, 0, 0)) };
    static CAPTION_PILL_W: Cell<i32> = const { Cell::new(0) };
    /// Cached (bg, text, active) caption colors; cleared on
    /// theme/setting changes via refresh_caption_overlay.
    static CAPTION_COLORS: RefCell<Option<((u32, u32, u32), (u32, u32, u32), bool)>> =
        const { RefCell::new(None) };
    static DWM_TRIED: Cell<bool> = const { Cell::new(false) };
    /// (DwmGetWindowAttribute, DwmIsCompositionEnabled,
    /// DwmGetColorizationColor) proc addresses, 0 when unavailable.
    static DWM_PROCS: Cell<(isize, isize, isize)> = const { Cell::new((0, 0, 0)) };
}

fn dwm_procs() -> (isize, isize, isize) {
    if !DWM_TRIED.with(|c| c.get()) {
        DWM_TRIED.with(|c| c.set(true));
        unsafe {
            let dll = wide("dwmapi.dll");
            if let Ok(module) = LoadLibraryW(PCWSTR(dll.as_ptr())) {
                let get = |name: &[u8]| {
                    GetProcAddress(module, PCSTR(name.as_ptr()))
                        .map(|p| p as isize).unwrap_or(0)
                };
                DWM_PROCS.with(|c| c.set((
                    get(b"DwmGetWindowAttribute\0"),
                    get(b"DwmIsCompositionEnabled\0"),
                    get(b"DwmGetColorizationColor\0"),
                )));
            }
        }
    }
    DWM_PROCS.with(|c| c.get())
}

fn dwm_composition() -> bool {
    let proc_ = dwm_procs().1;
    if proc_ == 0 {
        return false;
    }
    unsafe {
        let func: unsafe extern "system" fn(*mut i32) -> HRESULT =
            std::mem::transmute(proc_);
        let mut enabled = 0i32;
        func(&mut enabled).is_ok() && enabled != 0
    }
}

/// Exact caption-button bounds from DWM (screen coords), when the
/// answer is plausible for this window. The sanity check also
/// rejects physical-pixel answers on scaled displays (this app is
/// DPI-unaware, so its coordinates are virtualized); the metrics
/// fallback below is then used instead.
fn dwm_caption_buttons(main: HWND, win: &RECT) -> Option<RECT> {
    let proc_ = dwm_procs().0;
    if proc_ == 0 {
        return None;
    }
    unsafe {
        let func: unsafe extern "system" fn(HWND, u32, *mut core::ffi::c_void, u32)
            -> HRESULT = std::mem::transmute(proc_);
        let mut rc = RECT::default();
        // DWMWA_CAPTION_BUTTON_BOUNDS = 5
        let hr = func(main, 5, &mut rc as *mut RECT as *mut core::ffi::c_void,
                      std::mem::size_of::<RECT>() as u32);
        if hr.is_err() {
            return None;
        }
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        let plausible = (60..=320).contains(&w) && (18..=80).contains(&h)
            && rc.left > win.left && rc.right <= win.right + 4
            && rc.right >= win.right - 40
            && rc.top >= win.top - 4 && rc.top <= win.top + 40;
        if plausible { Some(rc) } else { None }
    }
}

/// Visible frame bounds from DWM (screen coords): the window rect
/// includes the invisible resize border on each side, and painting
/// the caption overlay over that border made the blue title bar
/// stick out a section beyond the client area on the left (and the
/// icon look cut). The overlay must align to these visible bounds,
/// the same left/right edges as the sidebar and client below.
fn dwm_extended_frame_bounds(main: HWND, win: &RECT) -> Option<RECT> {
    let proc_ = dwm_procs().0;
    if proc_ == 0 {
        return None;
    }
    unsafe {
        let func: unsafe extern "system" fn(HWND, u32, *mut core::ffi::c_void, u32)
            -> HRESULT = std::mem::transmute(proc_);
        let mut rc = RECT::default();
        // DWMWA_EXTENDED_FRAME_BOUNDS = 9
        let hr = func(main, 9, &mut rc as *mut RECT as *mut core::ffi::c_void,
                      std::mem::size_of::<RECT>() as u32);
        if hr.is_err() {
            return None;
        }
        let plausible = rc.left >= win.left - 2 && rc.left <= win.left + 24
            && rc.right <= win.right + 2 && rc.right >= win.right - 24
            && rc.top >= win.top - 2 && rc.top <= win.top + 24
            && rc.bottom <= win.bottom + 2 && rc.bottom >= win.bottom - 24
            && rc.right - rc.left > 200 && rc.bottom - rc.top > 200;
        if plausible { Some(rc) } else { None }
    }
}

fn dwm_colorization() -> Option<(u32, u32, u32)> {
    let proc_ = dwm_procs().2;
    if proc_ == 0 {
        return None;
    }
    unsafe {
        let func: unsafe extern "system" fn(*mut u32, *mut i32) -> HRESULT =
            std::mem::transmute(proc_);
        let (mut color, mut opaque) = (0u32, 0i32);
        if func(&mut color, &mut opaque).is_err() {
            return None;
        }
        Some(((color >> 16) & 0xFF, (color >> 8) & 0xFF, color & 0xFF))
    }
}

fn reg_dword(path: &str, name: &str) -> Option<u32> {
    unsafe {
        let path_w = wide(path);
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(path_w.as_ptr()), None,
                         KEY_READ, &mut key).is_err() {
            return None;
        }
        let name_w = wide(name);
        let mut buf = [0u8; 4];
        let mut len = 4u32;
        let err = RegQueryValueExW(key, PCWSTR(name_w.as_ptr()), None, None,
                                   Some(buf.as_mut_ptr()), Some(&mut len));
        let _ = RegCloseKey(key);
        if err.is_err() || len < 4 {
            None
        } else {
            Some(u32::from_le_bytes(buf))
        }
    }
}

/// Caption background + text colors matching the system caption
/// as closely as plain Win32 allows: accent-colored title bars
/// (ColorPrevalence), dark/light system theme, inactive dimming,
/// and exact GetSysColor values on classic themes / no DWM.
fn caption_colors(active: bool) -> ((u32, u32, u32), (u32, u32, u32)) {
    if PRIVATE_MODE.with(|c| c.get()) {
        // incognito title bar whole dark theme color (bug 11)
        let pal = logic::incognito_palette(theme_primary());
        return (pal.1, if active { (0xFF, 0xFF, 0xFF) } else { pal.4 });
    }
    if let Some((bg, text, cached_active)) =
        CAPTION_COLORS.with(|c| c.try_borrow().ok().and_then(|c| *c))
    {
        if cached_active == active {
            return (bg, text);
        }
    }
    let colors = if dwm_composition() {
        let accent_on = reg_dword("Software\\Microsoft\\Windows\\DWM",
                                  "ColorPrevalence") == Some(1);
        let dark = reg_dword(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            "SystemUsesLightTheme") == Some(0);
        if accent_on && active {
            match dwm_colorization() {
                Some(bg) => {
                    let lum = (0.299 * bg.0 as f64 + 0.587 * bg.1 as f64
                        + 0.114 * bg.2 as f64) / 255.0;
                    (bg, if lum > 0.6 { (0, 0, 0) } else { (0xFF, 0xFF, 0xFF) })
                }
                None => ((0xFF, 0xFF, 0xFF), (0, 0, 0)),
            }
        } else if dark {
            ((0x20, 0x20, 0x20),
             if active { (0xFF, 0xFF, 0xFF) } else { (0xA0, 0xA0, 0xA0) })
        } else if active {
            ((0xFF, 0xFF, 0xFF), (0, 0, 0))
        } else {
            ((0xF3, 0xF3, 0xF3), (0x99, 0x99, 0x99))
        }
    } else {
        // Classic theme / stripped Windows without composition:
        // the system colors are exact here.
        let get = |index: Gdi::SYS_COLOR_INDEX| {
            let c = unsafe { Gdi::GetSysColor(index) };
            (c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF)
        };
        if active {
            (get(Gdi::COLOR_ACTIVECAPTION), get(Gdi::COLOR_CAPTIONTEXT))
        } else {
            (get(Gdi::COLOR_INACTIVECAPTION), get(Gdi::COLOR_INACTIVECAPTIONTEXT))
        }
    };
    CAPTION_COLORS.with(|c| {
        if let Ok(mut c) = c.try_borrow_mut() {
            *c = Some((colors.0, colors.1, active));
        }
    });
    colors
}

/// System caption font (lfCaptionFont), falling back to the UI font.
fn caption_font() -> Gdi::HFONT {
    unsafe {
        let mut ncm = NONCLIENTMETRICSW::default();
        ncm.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
        let ok = SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS, ncm.cbSize,
            Some(&mut ncm as *mut NONCLIENTMETRICSW as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        ).is_ok();
        if ok {
            let font = Gdi::CreateFontIndirectW(&ncm.lfCaptionFont);
            if !font.0.is_null() {
                return font;
            }
        }
    }
    ui_font(12, false)
}

fn caption_pill_width(overlay: HWND) -> i32 {
    let cached = CAPTION_PILL_W.with(|c| c.get());
    if cached > 0 {
        return cached;
    }
    let text = logic::caption_right_text(VERSION);
    let mut w = logic::text_width_est(&text, 11) + 10;
    unsafe {
        let hdc = Gdi::GetDC(Some(overlay));
        if !hdc.0.is_null() {
            let font = ui_font(11, true);
            let old_f = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(font.0));
            let buf: Vec<u16> = text.encode_utf16().collect();
            let mut size = SIZE::default();
            if Gdi::GetTextExtentPoint32W(hdc, &buf, &mut size).as_bool()
                && size.cx > 0
            {
                w = size.cx + 8;
            }
            let _ = Gdi::SelectObject(hdc, old_f);
            let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
            let _ = Gdi::ReleaseDC(Some(overlay), hdc);
        }
    }
    CAPTION_PILL_W.with(|c| c.set(w));
    w
}

pub fn create_caption_overlay(main: HWND) {
    if main.0.is_null() || CAPTION_WIN.with(|c| c.get()) != 0 {
        return;
    }
    unsafe {
        let class_name = wide("MedianCaptionWnd");
        let hinstance = GetModuleHandleW(None)
            .map(|h| HINSTANCE(h.0)).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(caption_wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: Gdi::CreateSolidBrush(rgb(0xFF, 0xFF, 0xFF)),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc); // already-registered is fine
        // Owned popup (stays above the main window, hidden with it
        // when minimized), never activates, click-through.
        let win = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            0, 0, 10, 10,
            Some(main),
            None,
            Some(hinstance),
            None,
        );
        match win {
            Ok(win) if !win.0.is_null() => {
                CAPTION_WIN.with(|c| c.set(win.0 as isize));
                CAPTION_MAIN.with(|c| c.set(main.0 as isize));
                log("caption: self-drawn title overlay created");
                sync_caption_overlay();
            }
            _ => log("caption: overlay creation failed, system caption only"),
        }
    }
}

/// Reposition/show/hide the overlay to match the main window.
/// Called on move/resize/maximize/restore/minimize; cheap and
/// idempotent, no STATE borrow held.
pub fn sync_caption_overlay() {
    let overlay = CAPTION_WIN.with(|c| c.get());
    let main = CAPTION_MAIN.with(|c| c.get());
    if overlay == 0 || main == 0 {
        return;
    }
    let overlay = HWND(overlay as *mut _);
    let main = HWND(main as *mut _);
    unsafe {
        let hide = |overlay: HWND| {
            if IsWindowVisible(overlay).as_bool() {
                let _ = ShowWindow(overlay, SW_HIDE);
            }
            CAPTION_STRIP.with(|c| c.set((0, 0, 0, 0)));
        };
        if IsIconic(main).as_bool() || !IsWindowVisible(main).as_bool() {
            hide(overlay);
            return;
        }
        let mut win = RECT::default();
        if GetWindowRect(main, &mut win).is_err() {
            return;
        }
        let zoomed = IsZoomed(main).as_bool();
        // Align to the VISIBLE frame, not the window rect: the
        // window rect includes the invisible resize border, and
        // painting over it made the title bar stick out a blue
        // section beyond the client on both sides (v1.3.2 bugs
        // 1/2). Extended frame bounds are the visible edges the
        // sidebar/client align to; maximized they are the screen
        // edges. Fallback insets by the frame metrics.
        let visible = dwm_extended_frame_bounds(main, &win).unwrap_or_else(|| {
            if zoomed {
                win
            } else {
                let fx = GetSystemMetrics(SM_CXSIZEFRAME)
                    + GetSystemMetrics(SM_CXPADDEDBORDER);
                let fy = GetSystemMetrics(SM_CYSIZEFRAME)
                    + GetSystemMetrics(SM_CXPADDEDBORDER);
                RECT {
                    left: win.left + fx, top: win.top + fy,
                    right: win.right - fx, bottom: win.bottom - fy,
                }
            }
        });
        let (caption_top, caption_bottom, buttons_left) =
            match dwm_caption_buttons(main, &win) {
                Some(buttons) => (
                    buttons.top.max(visible.top),
                    buttons.bottom,
                    buttons.left.min(visible.right),
                ),
                None if dwm_composition() => {
                    // DWM caption but bounds unavailable/implausible:
                    // Windows 10/11 caption is 32px, buttons 3x46,
                    // inside the visible frame.
                    (visible.top, visible.top + 32, visible.right - 138)
                }
                None => {
                    // Classic caption: system metrics are exact.
                    let top = visible.top;
                    (top, top + GetSystemMetrics(SM_CYCAPTION),
                     visible.right - 3 * GetSystemMetrics(SM_CXSIZE) - 2)
                }
            };
        let pill_w = caption_pill_width(overlay);
        let Some((strip, pill)) = logic::caption_overlay_geometry(
            (visible.left, visible.top, visible.right, visible.bottom),
            caption_top, caption_bottom, buttons_left, pill_w,
        ) else {
            hide(overlay);
            return;
        };
        CAPTION_PILL.with(|c| c.set((
            pill.0 - strip.0, pill.1 - strip.1,
            pill.2 - strip.0, pill.3 - strip.1,
        )));
        let last = CAPTION_STRIP.with(|c| c.get());
        if last != strip || !IsWindowVisible(overlay).as_bool() {
            CAPTION_STRIP.with(|c| c.set(strip));
            let _ = SetWindowPos(
                overlay, None,
                strip.0, strip.1, strip.2 - strip.0, strip.3 - strip.1,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = Gdi::InvalidateRect(Some(overlay), None, false);
        }
    }
}

/// Current page title for the caption left side (item 12); the
/// full window text is set separately by update_window_title.
pub fn set_caption_page_title(page_title: &str) {
    let changed = CAPTION_PAGE_TITLE.with(|c| {
        c.try_borrow_mut().map(|mut t| {
            if *t == page_title { false } else { *t = page_title.to_string(); true }
        }).unwrap_or(false)
    });
    if changed {
        refresh_caption_overlay();
    }
}

pub fn set_caption_active(active: bool) {
    if CAPTION_ACTIVE.with(|c| c.get()) != active {
        CAPTION_ACTIVE.with(|c| c.set(active));
        refresh_caption_overlay();
    }
}

/// Repaint after theme color / system theme / accent changes.
pub fn refresh_caption_overlay() {
    CAPTION_COLORS.with(|c| {
        if let Ok(mut c) = c.try_borrow_mut() {
            *c = None;
        }
    });
    let overlay = CAPTION_WIN.with(|c| c.get());
    if overlay != 0 {
        unsafe {
            let _ = Gdi::InvalidateRect(Some(HWND(overlay as *mut _)), None, false);
        }
    }
}

extern "system" fn caption_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            // Click-through: the main window's caption below gets
            // every mouse event (drag, double-click, system menu).
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(3), // MA_NOACTIVATE
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = Gdi::PAINTSTRUCT::default();
                let hdc = Gdi::BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let private = PRIVATE_MODE.with(|c| c.get());
                let active = CAPTION_ACTIVE.with(|c| c.get());
                let (bg, text_col) = caption_colors(active);
                let page = CAPTION_PAGE_TITLE.with(|c| {
                    c.try_borrow().map(|t| t.clone()).unwrap_or_default()
                });
                // Pill rect (relative), with a computed fallback.
                let mut pill = CAPTION_PILL.with(|c| c.get());
                if pill.2 <= pill.0 || pill.3 <= pill.1 {
                    let pill_w = caption_pill_width(hwnd);
                    let pill_h = (rc.bottom - 10).clamp(14, 22);
                    pill = (rc.right - 8 - pill_w, (rc.bottom - pill_h) / 2,
                            rc.right - 8, (rc.bottom + pill_h) / 2);
                }
                let pill_rc = RECT { left: pill.0, top: pill.1, right: pill.2, bottom: pill.3 };
                let cy = rc.bottom / 2;
                let text_x = if private { 60 } else { 32 };
                with_supersample(hdc, &rc, |mem| {
                    fill(mem, &rc, bg);
                    if private {
                        // self-drawn sunglasses after the official icon
                        draw_sunglasses(mem, 42, cy, text_col);
                    }
                });
                // official app icon at native resolution (bug 1),
                // never a theme-colored triangle
                draw_official_icon(hdc, 8, cy - 8, 16);
                let left_text = logic::caption_left_text(&page, private);
                let font = caption_font();
                let old_f = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(font.0));
                let _ = Gdi::SetBkMode(hdc, Gdi::TRANSPARENT);
                let _ = Gdi::SetTextColor(hdc, rgb(text_col.0, text_col.1, text_col.2));
                let mut buf: Vec<u16> = left_text.encode_utf16().collect();
                let mut trc = RECT {
                    left: text_x, top: 0,
                    right: (pill.0 - 12).max(text_x), bottom: rc.bottom,
                };
                let _ = Gdi::DrawTextW(hdc, &mut buf, &mut trc,
                    Gdi::DT_LEFT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE
                        | Gdi::DT_END_ELLIPSIS);
                let _ = Gdi::SelectObject(hdc, old_f);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
                // Version as plain text (no pill, bug 9),
                // right-aligned immediately left of the buttons
                let right_text = logic::caption_right_text(VERSION);
                let font = ui_font(11, false);
                let old_f = Gdi::SelectObject(hdc, Gdi::HGDIOBJ(font.0));
                let _ = Gdi::SetTextColor(hdc, rgb(text_col.0, text_col.1, text_col.2));
                let mut buf: Vec<u16> = right_text.encode_utf16().collect();
                let mut trc = pill_rc;
                let _ = Gdi::DrawTextW(hdc, &mut buf, &mut trc,
                    Gdi::DT_RIGHT | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE);
                let _ = Gdi::SelectObject(hdc, old_f);
                let _ = Gdi::DeleteObject(Gdi::HGDIOBJ(font.0));
                let _ = Gdi::EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_DESTROY => {
                if CAPTION_WIN.with(|c| c.get()) == hwnd.0 as isize {
                    CAPTION_WIN.with(|c| c.set(0));
                    CAPTION_STRIP.with(|c| c.set((0, 0, 0, 0)));
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
