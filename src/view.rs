//! The window with the numbers, inside the taskbar or floating.
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::{Controls::*, WindowsAndMessaging::*}}};

pub const CLASS: PCWSTR = w!("TrafficMonitorRustView");

/// One number. `widest` keeps the window from changing width with every new value.
pub struct Cell { pub label: &'static str, pub value: String, pub widest: &'static str }

pub struct Look { pub height: i32, pub dpi: u32, pub light: bool }

pub struct View {
    pub hwnd: HWND,
    pub floating: bool,
    pub width: i32,
    tip: HWND,
    tip_text: String,
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// How much of a pixel lies inside a rounded rectangle, 0 to 255.
fn inside((x, y): (i32, i32), (w, h): (i32, i32), radius: f32) -> u32 {
    let from = |at: i32, size: i32| ((at as f32 + 0.5 - size as f32 / 2.0).abs() - size as f32 / 2.0 + radius).max(0.0);
    ((radius + 0.5 - from(x, w).hypot(from(y, h))).clamp(0.0, 1.0) * 255.0) as u32
}

/// A pixel of text over a background, as premultiplied ARGB. All values are 0 to 255.
fn blend(text: u32, text_shade: u32, back: u32, back_shade: u32) -> u32 {
    let back = back * (255 - text) / 255;
    let shade = (text * text_shade + back * back_shade) / 255;
    (text + back) << 24 | shade << 16 | shade << 8 | shade
}

impl View {
    /// Inside `taskbar`, or floating if there is none.
    pub fn new(main: HWND, taskbar: Option<HWND>) -> Result<View> {
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            let (ex, style) = match taskbar {
                Some(_) => (WS_EX_LAYERED | WS_EX_NOACTIVATE, WS_CHILD),
                None => (WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, WS_POPUP),
            };
            let hwnd = CreateWindowExW(ex, CLASS, w!("Traffic Monitor"), style, 0, 0, 0, 0, taskbar, None, Some(inst), None)?;
            let tip = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, None, WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX),
                0, 0, 0, 0, Some(main), None, Some(inst), None)?;
            let view = View { hwnd, floating: taskbar.is_none(), width: 0, tip, tip_text: String::new() };
            view.tip_message(TTM_ADDTOOLW, &mut [0]);
            SendMessageW(tip, TTM_SETMAXTIPWIDTH, None, Some(LPARAM(600))); // allows more than one line
            SendMessageW(tip, TTM_SETDELAYTIME, Some(WPARAM(TTDT_AUTOPOP as usize)), Some(LPARAM(30000)));
            Ok(view)
        }
    }

    pub fn alive(&self) -> bool { unsafe { IsWindow(Some(self.hwnd)) }.as_bool() }

    pub fn close(&self) {
        unsafe {
            let _ = DestroyWindow(self.tip);
            let _ = DestroyWindow(self.hwnd);
        }
    }

    fn tip_message(&self, message: u32, text: &mut [u16]) {
        let info = TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32, uFlags: TTF_IDISHWND | TTF_SUBCLASS, hwnd: self.hwnd, uId: self.hwnd.0 as usize,
            lpszText: PWSTR(text.as_mut_ptr()), ..Default::default()
        };
        unsafe { SendMessageW(self.tip, message, None, Some(LPARAM(&raw const info as isize))) };
    }

    pub fn set_tip(&mut self, text: String) {
        if text == self.tip_text { return; }
        self.tip_message(TTM_UPDATETIPTEXTW, &mut wide(&text));
        self.tip_text = text;
    }

    /// Every column holds two cells, one above the other.
    pub fn draw(&mut self, columns: &[[Cell; 2]], look: &Look) -> Result<()> {
        let scaled = |n: i32| n * look.dpi as i32 / 96;
        unsafe {
            let dc = CreateCompatibleDC(None);
            let font = CreateFontW(-(9 * look.dpi as i32 / 72), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH.0 as u32, w!("Segoe UI"));
            let old_font = SelectObject(dc, font.into());
            let measure = |s: &str| {
                let (s, mut size) = (s.encode_utf16().collect::<Vec<_>>(), SIZE::default());
                let _ = GetTextExtentPoint32W(dc, &s, &mut size);
                size
            };

            // Where each label and value goes.
            let (edge, gap) = (scaled(if self.floating { 10 } else { 4 }), scaled(10));
            let mut x = edge;
            let mut places = Vec::new();
            for column in columns {
                let label = column.iter().map(|c| measure(c.label).cx).max().unwrap_or(0);
                let value = column.iter().map(|c| measure(c.widest).cx.max(measure(&c.value).cx)).max().unwrap_or(0);
                places.push((x, x + label));
                x += label + value + gap;
            }
            let (w, h) = (x - gap + edge, look.height);

            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0);
            let shown = bitmap.and_then(|bitmap| {
                let old_bitmap = SelectObject(dc, bitmap.into());
                // White on black first: the brightness of a pixel is then how much of it the text covers.
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, COLORREF(0xFFFFFF));
                let line = measure("0").cy.min(h / 2);
                let top = (h - 2 * line) / 2;
                for (column, &(label, value)) in columns.iter().zip(&places) {
                    for (row, cell) in column.iter().enumerate() {
                        let y = top + row as i32 * line;
                        let _ = TextOutW(dc, label, y, &cell.label.encode_utf16().collect::<Vec<_>>());
                        let _ = TextOutW(dc, value, y, &cell.value.encode_utf16().collect::<Vec<_>>());
                    }
                }
                let _ = GdiFlush();
                let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (w * h) as usize);
                let shade = if look.light && !self.floating { 0 } else { 255 };
                for (i, p) in pixels.iter_mut().enumerate() {
                    // In the taskbar the background is invisible, but not fully: clicks fall through what is.
                    let back = if self.floating { inside((i as i32 % w, i as i32 / w), (w, h), scaled(8) as f32) * 230 / 255 } else { 1 };
                    // ClearType has thinner letters at this size. Its colors would need a known background, so take the average.
                    let text = ((*p & 255) + (*p >> 8 & 255) + (*p >> 16 & 255)) / 3;
                    *p = blend(text, shade, back, 28);
                }
                let mix = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
                let shown = UpdateLayeredWindow(self.hwnd, None, None, Some(&SIZE { cx: w, cy: h }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&mix), ULW_ALPHA);
                SelectObject(dc, old_bitmap);
                let _ = DeleteObject(bitmap.into());
                shown
            });
            SelectObject(dc, old_font);
            let _ = DeleteObject(font.into());
            let _ = DeleteDC(dc);
            self.width = w;
            shown
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blends() {
        assert_eq!(blend(255, 255, 1, 28), 0xFFFFFFFF);
        assert_eq!(blend(0, 255, 1, 28), 0x01000000);
        assert_eq!(blend(255, 0, 1, 28), 0xFF000000);
        assert_eq!(blend(0, 255, 255, 28), 0xFF1C1C1C);
    }

    #[test]
    fn rounds_only_the_corners() {
        assert_eq!(inside((0, 0), (100, 40), 8.0), 0);
        assert_eq!(inside((50, 0), (100, 40), 8.0), 255);
        assert_eq!(inside((0, 20), (100, 40), 8.0), 255);
    }
}
