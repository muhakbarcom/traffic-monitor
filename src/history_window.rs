//! The window with traffic per day, month, and year.
use crate::{history::Period, lang::{t, tw}, units, with};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{Controls::*, HiDpi::*, WindowsAndMessaging::*}}};

const CLASS: PCWSTR = w!("TrafficMonitorRustHistory");
const TABS: i32 = 1;
const LIST: i32 = 2;
const TOTAL: i32 = 3;
/// In English and Indonesian.
const PERIODS: [(&str, &str, Period); 3] = [("Daily", "Harian", Period::Day), ("Monthly", "Bulanan", Period::Month), ("Yearly", "Tahunan", Period::Year)];
const COLUMNS: [(&str, &str); 4] = [("Date", "Tanggal"), ("Upload", "Upload"), ("Download", "Download"), ("Total", "Total")];

fn send(h: HWND, message: u32, w: usize, l: isize) -> isize { unsafe { SendMessageW(h, message, Some(WPARAM(w)), Some(LPARAM(l))) }.0 }

pub fn open() -> Result<()> {
    unsafe {
        if let Ok(open) = FindWindowW(CLASS, None) {
            fill(open);
            let _ = ShowWindow(open, SW_RESTORE);
            let _ = SetForegroundWindow(open);
            return Ok(());
        }
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let controls = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES | ICC_TAB_CLASSES };
        let _ = InitCommonControlsEx(&controls);
        // Does nothing from the second time on.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _), ..Default::default()
        });
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, &tw("Traffic history", "Riwayat trafik"), WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, 0, 0, None, None, Some(inst), None)?;
        let dpi = GetDpiForWindow(hwnd) as i32;
        SetWindowPos(hwnd, None, 0, 0, 480 * dpi / 96, 560 * dpi / 96, SWP_NOMOVE | SWP_NOZORDER)?;
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        Ok(())
    }
}

/// Closes the window if this is Escape pressed in it.
pub fn escape(m: &MSG) -> bool {
    if m.message != WM_KEYDOWN || m.wParam.0 != 0x1B { return false; }
    unsafe {
        let top = GetAncestor(m.hwnd, GA_ROOT);
        FindWindowW(CLASS, None).is_ok_and(|h| h == top && DestroyWindow(h).is_ok())
    }
}

fn create(h: HWND) -> Result<()> {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let child = |class, style: u32, id: i32| {
            CreateWindowExW(WINDOW_EX_STYLE(0), class, None, WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style), 0, 0, 0, 0, Some(h), Some(HMENU(id as usize as *mut _)), Some(inst), None)
        };
        let tabs = child(WC_TABCONTROLW, WS_TABSTOP.0, TABS)?;
        let list = child(WC_LISTVIEWW, WS_TABSTOP.0 | LVS_REPORT | LVS_SINGLESEL | LVS_NOSORTHEADER, LIST)?;
        child(w!("STATIC"), 0, TOTAL)?;
        for (i, &(english, indonesian, _)) in PERIODS.iter().enumerate() {
            let name = tw(english, indonesian);
            let item = TCITEMW { mask: TCIF_TEXT, pszText: PWSTR(name.as_ptr().cast_mut()), ..Default::default() };
            send(tabs, TCM_INSERTITEMW, i, &raw const item as isize);
        }
        for (i, &(english, indonesian)) in COLUMNS.iter().enumerate() {
            let name = tw(english, indonesian);
            let fmt = if i == 0 { LVCFMT_LEFT } else { LVCFMT_RIGHT };
            let column = LVCOLUMNW { mask: LVCF_TEXT | LVCF_FMT | LVCF_WIDTH, fmt, cx: 100, pszText: PWSTR(name.as_ptr().cast_mut()), ..Default::default() };
            send(list, LVM_INSERTCOLUMNW, i, &raw const column as isize);
        }
        let style = (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as usize;
        send(list, LVM_SETEXTENDEDLISTVIEWSTYLE, style, style as isize);
        set_font(h);
        fill(h);
        Ok(())
    }
}

fn set_font(h: HWND) {
    unsafe {
        let font = CreateFontW(-(9 * GetDpiForWindow(h) as i32 / 72), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH.0 as u32, w!("Segoe UI"));
        for id in [TABS, LIST, TOTAL] {
            if let Ok(c) = GetDlgItem(Some(h), id) { send(c, WM_SETFONT, font.0 as usize, 1); }
        }
        drop_font(h);
        SetWindowLongPtrW(h, GWLP_USERDATA, font.0 as isize);
    }
}

fn drop_font(h: HWND) {
    let old = unsafe { SetWindowLongPtrW(h, GWLP_USERDATA, 0) };
    if old != 0 { let _ = unsafe { DeleteObject(HGDIOBJ(old as *mut _)) }; }
}

fn fill(h: HWND) {
    let (Ok(tabs), Ok(list), Ok(total)) = (unsafe { (GetDlgItem(Some(h), TABS), GetDlgItem(Some(h), LIST), GetDlgItem(Some(h), TOTAL)) }) else { return };
    let period = PERIODS.get(send(tabs, TCM_GETCURSEL, 0, 0) as usize).map_or(Period::Day, |p| p.2);
    let Some((rows, sum)) = with(|a| (a.history.by(period), a.history.total())) else { return };
    send(list, WM_SETREDRAW, 0, 0);
    send(list, LVM_DELETEALLITEMS, 0, 0);
    for (i, (name, t)) in rows.iter().enumerate() {
        for (column, text) in [name.clone(), units::size(t.up), units::size(t.down), units::size(t.up + t.down)].iter().enumerate() {
            let mut text: Vec<u16> = text.encode_utf16().chain([0]).collect();
            let item = LVITEMW { mask: LVIF_TEXT, iItem: i as i32, iSubItem: column as i32, pszText: PWSTR(text.as_mut_ptr()), ..Default::default() };
            send(list, if column == 0 { LVM_INSERTITEMW } else { LVM_SETITEMW }, 0, &raw const item as isize);
        }
    }
    send(list, WM_SETREDRAW, 1, 0);
    let text = format!("{}: upload {}, download {}, total {}", t("All", "Semua"), units::size(sum.up), units::size(sum.down), units::size(sum.up + sum.down));
    let _ = unsafe { SetWindowTextW(total, &HSTRING::from(text)) };
}

fn arrange(h: HWND) {
    unsafe {
        let mut r = RECT::default();
        if GetClientRect(h, &mut r).is_err() { return; }
        let dpi = GetDpiForWindow(h);
        let s = |n: i32| n * dpi as i32 / 96;
        let (left, width) = (s(8), r.right - s(16));
        let place = |id, y, height: i32| {
            if let Ok(c) = GetDlgItem(Some(h), id) { let _ = MoveWindow(c, left, y, width.max(0), height.max(0), true); }
        };
        place(TABS, s(8), s(26));
        place(LIST, s(34), r.bottom - s(68));
        place(TOTAL, r.bottom - s(26), s(20));
        if let Ok(list) = GetDlgItem(Some(h), LIST) {
            let column = (width - GetSystemMetricsForDpi(SM_CXVSCROLL, dpi) - s(4)) / COLUMNS.len() as i32;
            for i in 0..COLUMNS.len() { send(list, LVM_SETCOLUMNWIDTH, i, column as isize); }
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => return LRESULT(if create(h).is_ok() { 0 } else { -1 }),
        WM_SIZE => arrange(h),
        WM_NOTIFY if unsafe { (*(l.0 as *const NMHDR)).code } == TCN_SELCHANGE => fill(h),
        WM_CTLCOLORSTATIC => return LRESULT(unsafe { GetSysColorBrush(COLOR_WINDOW) }.0 as isize),
        WM_DPICHANGED => {
            set_font(h);
            let r = unsafe { *(l.0 as *const RECT) };
            let _ = unsafe { SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE) };
        }
        WM_DESTROY => drop_font(h),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}
