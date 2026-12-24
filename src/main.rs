#![windows_subsystem = "windows"]
//! Network speed in the Windows taskbar, with a history per day.
mod gpu;
mod history;
mod history_window;
mod lang;
mod net;
mod settings;
mod startup;
mod system;
mod taskbar;
mod units;
mod view;

use history::History;
use lang::{t, tw};
use net::{Meter, Traffic};
use settings::Settings;
use std::{cell::RefCell, path::PathBuf, sync::OnceLock, time::{Duration, Instant}};
use system::{Cpu, Memory};
use taskbar::Taskbar;
use view::{Cell, Look, View};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::ReleaseCapture, Shell::*, WindowsAndMessaging::*},
    },
};

const NAME: &str = "Traffic Monitor";
const CLASS: PCWSTR = w!("TrafficMonitorRustMain");
const SAMPLE: usize = 1;
const PLACE: usize = 2;
const SAVE_EVERY: Duration = Duration::from_secs(60);
const WM_TRAY: u32 = WM_APP + 1;
const WM_HISTORY: u32 = WM_APP + 2;

const MENU_QUIT: usize = 1;
const MENU_HISTORY: usize = 2;
const MENU_LOAD: usize = 3;
const MENU_TASKBAR: usize = 4;
const MENU_FLOATING: usize = 5;
const MENU_STARTUP: usize = 6;
const MENU_TASK_MANAGER: usize = 7;
const MENU_IMPORT: usize = 8;
const MENU_GPU: usize = 9;
const MENU_ALL_ADAPTERS: usize = 100;
const MENU_ADAPTER: usize = 101; // and up

struct App {
    main: HWND,
    settings: Settings,
    history: History,
    meter: Meter,
    cpu: Cpu,
    /// Only while it is shown.
    gpu: Option<gpu::Reader>,
    view: Option<View>,
    speed: Traffic,
    cpu_now: u32,
    memory: Memory,
    last_sample: Instant,
    last_save: Instant,
    /// The data folder could not be written.
    unsaved: bool,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// None if the app is closed or already in use further up the stack.
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Everything is kept in a `data` folder next to the exe.
fn data(file: &str) -> std::io::Result<PathBuf> { Ok(std::env::current_exe()?.with_file_name("data").join(file)) }

/// Where the original TrafficMonitor keeps its history.
fn original_history() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("TrafficMonitor").join("history_traffic.dat")).filter(|f| f.exists())
}

fn say(text: &str, icon: MESSAGEBOX_STYLE) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(NAME), icon | MB_SETFOREGROUND) };
}

impl App {
    fn sample(&mut self) {
        let Ok(adapters) = net::adapters() else { return };
        let seconds = self.last_sample.elapsed().as_secs_f64().max(0.1);
        self.last_sample = Instant::now();
        let moved = self.meter.since_last(&adapters, self.settings.adapter.as_deref());
        self.speed = Traffic { up: (moved.up as f64 / seconds) as u64, down: (moved.down as f64 / seconds) as u64 };
        self.history.add(system::today(), moved);
        self.cpu_now = self.cpu.usage();
        self.memory = system::memory();
        if self.last_save.elapsed() >= SAVE_EVERY { self.save_history(); }
    }

    fn save_history(&mut self) {
        self.last_save = Instant::now();
        self.unsaved = self.history.save().is_err();
    }

    fn save_settings(&mut self) {
        self.unsaved |= data("settings.txt").and_then(|f| self.settings.save(&f)).is_err();
    }

    fn columns(&self) -> Vec<[Cell; 2]> {
        let speed = |label, bytes| Cell { label, value: units::speed(bytes), widest: "88.88 MB/s" };
        let percent = |label, n: u32| Cell { label, value: format!("{n} %"), widest: "100 %" };
        let mut columns = vec![[speed("↑: ", self.speed.up), speed("↓: ", self.speed.down)]];
        if self.settings.show_load { columns.push([percent("CPU: ", self.cpu_now), percent("RAM: ", self.memory.percent)]); }
        if let Some(reader) = &self.gpu {
            let gpu = reader.now();
            let cell = |label, value: Option<String>, widest| Cell { label, value: value.unwrap_or("-".into()), widest };
            columns.push([cell("GPU: ", gpu.map(|g| format!("{} %", g.percent)), "100 %"), cell(t("Temp: ", "Suhu: "), gpu.map(|g| format!("{} °C", g.celsius)), "100 °C")]);
        }
        columns
    }

    fn tip(&self) -> String {
        let today = self.history.on(system::today());
        let mut text = format!(
            "Upload: {}\nDownload: {}\n{}: ↑ {}  ↓ {}\nCPU: {} %\nRAM: {} / {} ({} %)",
            units::speed(self.speed.up), units::speed(self.speed.down), t("Today", "Hari ini"), units::size(today.up), units::size(today.down),
            self.cpu_now, units::size(self.memory.used), units::size(self.memory.total), self.memory.percent,
        );
        if let Some(g) = self.gpu.as_ref().and_then(|r| r.now()) { text += &format!("\nGPU: {} %, {} °C", g.percent, g.celsius); }
        if self.unsaved { text += t("\nNot saved: the data folder cannot be written.", "\nBelum tersimpan: folder data tidak bisa ditulis."); }
        text
    }

    /// Draws the newest numbers, after making the window if there is none or Explorer took it down.
    fn show(&mut self) -> Result<()> {
        if self.settings.show_gpu != self.gpu.is_some() { self.gpu = self.settings.show_gpu.then(gpu::Reader::start); }
        if self.view.as_ref().is_some_and(|v| !v.alive() || v.floating != self.settings.floating) { self.close_view(); }
        let bar = if self.settings.floating { None } else {
            let Some(bar) = Taskbar::find() else { return Ok(()) }; // tried again at the next sample
            Some(bar)
        };
        if self.view.is_none() { self.view = Some(View::new(self.main, bar.as_ref().map(|b| b.parent))?); }
        let (columns, tip) = (self.columns(), self.tip());
        let Some(view) = &mut self.view else { return Ok(()) };
        view.set_tip(tip);
        let look = match &bar {
            Some(b) => Look { height: b.height(), dpi: b.dpi, light: system::light_taskbar() },
            None => {
                let dpi = unsafe { GetDpiForWindow(view.hwnd) };
                Look { height: 44 * dpi as i32 / 96, dpi, light: false }
            }
        };
        let first = view.width == 0;
        view.draw(&columns, &look)?;
        match &bar {
            Some(b) => b.place(view.hwnd, view.width),
            None if first => float_at(view.hwnd, self.settings.at),
            None => {}
        }
        let hidden = view.floating && fullscreen();
        let _ = unsafe { ShowWindow(view.hwnd, if hidden { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
        Ok(())
    }

    fn place(&mut self) {
        let Some(view) = self.view.as_ref().filter(|v| !v.floating && v.alive()) else { return };
        if let Some(bar) = Taskbar::find() { bar.place(view.hwnd, view.width); }
    }

    fn close_view(&mut self) {
        let Some(view) = self.view.take() else { return };
        if !view.floating { if let Some(bar) = Taskbar::find() { bar.leave(view.hwnd); } }
        view.close();
    }

    fn refresh(&mut self) { let _ = self.show(); } // the next sample tries again

    fn change(&mut self, f: impl FnOnce(&mut Settings)) {
        f(&mut self.settings);
        self.save_settings();
        self.refresh();
    }
}

/// A game, video, or presentation fills the screen.
fn fullscreen() -> bool {
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE].contains(&s))
}

/// Puts the floating window where it was left, or at the bottom right, and always on a screen that is there.
fn float_at(h: HWND, at: Option<(i32, i32)>) {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() { return; }
        let (w, height) = (r.right - r.left, r.bottom - r.top);
        let monitor = match at {
            Some((x, y)) => MonitorFromRect(&RECT { left: x, top: y, right: x + w, bottom: y + height }, MONITOR_DEFAULTTONEAREST),
            None => MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
        };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() { return; }
        // Over the taskbar is fine if the user put it there.
        let area = if at.is_some() { info.rcMonitor } else { info.rcWork };
        let (x, y) = at.unwrap_or((area.right - w - 16, area.bottom - height - 16));
        let (x, y) = (x.min(area.right - w).max(area.left), y.min(area.bottom - height).max(area.top));
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

// ---- tray and menu ----

fn tray(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() }
}

/// An arrow up in green and one down in blue. Returns red, green, blue, and whether the pixel is filled.
fn icon_pixel(x: i32, y: i32) -> Option<[u8; 3]> {
    let arrow = |center: i32, y: i32| {
        let from = (2 * x + 1 - 2 * center).abs();
        (3..14).contains(&y) && from <= (y - 2) * 4 / 3 || (14..29).contains(&y) && from <= 5
    };
    if arrow(8, y) { Some([0x4C, 0xC3, 0x6A]) } else if arrow(24, 31 - y) { Some([0x3D, 0x9B, 0xF5]) } else { None }
}

fn add_tray(hwnd: HWND) {
    let pixels: Vec<u8> = (0..32 * 32).flat_map(|i| match icon_pixel(i % 32, i / 32) {
        Some([r, g, b]) => [b, g, r, 255],
        None => [0; 4],
    }).collect();
    let mut data = tray(hwnd);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    for (to, from) in data.szTip.iter_mut().zip(NAME.encode_utf16()) { *to = from; }
    unsafe {
        let icon = CreateIcon(None, 32, 32, 1, 32, [0u8; 128].as_ptr(), pixels.as_ptr()).unwrap_or_default();
        data.hIcon = icon;
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
        let _ = DestroyIcon(icon); // the tray keeps its own copy
    }
}

fn show_menu(main: HWND) -> Result<()> {
    let Some(settings) = with(|a| a.settings.clone()) else { return Ok(()) };
    // The chosen adapter stays in the list while it is unplugged.
    let adapters: Vec<_> = net::adapters()?.into_iter().filter(|a| a.in_use() || settings.adapter.as_ref() == Some(&a.id)).collect();
    let startup = startup::is_on();
    let check = |on| if on { MF_CHECKED } else { MF_UNCHECKED };
    let picked = unsafe {
        let list = CreatePopupMenu()?;
        AppendMenuW(list, check(settings.adapter.is_none()), MENU_ALL_ADAPTERS, &tw("Automatic (all physical adapters)", "Otomatis (semua adaptor fisik)"))?;
        AppendMenuW(list, MF_SEPARATOR, 0, None)?;
        for (i, a) in adapters.iter().enumerate() {
            let name = a.name.replace('&', "&&") + if a.connected { "" } else { t(" (not connected)", " (tidak tersambung)") };
            AppendMenuW(list, check(settings.adapter.as_ref() == Some(&a.id)), MENU_ADAPTER + i, &HSTRING::from(name))?;
        }
        let menu = CreatePopupMenu()?;
        AppendMenuW(menu, MF_STRING, MENU_HISTORY, &tw("Traffic history", "Riwayat trafik"))?;
        AppendMenuW(menu, MF_POPUP, list.0 as usize, &tw("Network adapter", "Adaptor jaringan"))?;
        AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
        AppendMenuW(menu, check(!settings.floating), MENU_TASKBAR, &tw("Show in the taskbar", "Tampil di taskbar"))?;
        AppendMenuW(menu, check(settings.floating), MENU_FLOATING, &tw("Show as a floating window", "Tampil sebagai jendela melayang"))?;
        AppendMenuW(menu, check(settings.show_load), MENU_LOAD, &tw("Show CPU and RAM", "Tampilkan CPU dan RAM"))?;
        if settings.show_gpu || gpu::available() { AppendMenuW(menu, check(settings.show_gpu), MENU_GPU, &tw("Show NVIDIA GPU and temperature", "Tampilkan GPU NVIDIA dan suhunya"))?; }
        AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
        if original_history().is_some() { AppendMenuW(menu, MF_STRING, MENU_IMPORT, &tw("Import history from TrafficMonitor", "Ambil riwayat dari TrafficMonitor"))?; }
        AppendMenuW(menu, check(startup), MENU_STARTUP, &tw("Start with Windows", "Nyala bareng Windows"))?;
        AppendMenuW(menu, MF_STRING, MENU_TASK_MANAGER, w!("Task Manager"))?;
        AppendMenuW(menu, MF_SEPARATOR, 0, None)?;
        AppendMenuW(menu, MF_STRING, MENU_QUIT, &tw("Close Traffic Monitor", "Tutup Traffic Monitor"))?;
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(main); // otherwise the menu does not close on an outside click
        let picked = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, p.x, p.y, main, None).0 as usize;
        let _ = DestroyMenu(menu); // and the list in it
        picked
    };
    match picked {
        MENU_HISTORY => history_window::open()?,
        MENU_LOAD => { with(|a| a.change(|s| s.show_load = !s.show_load)); }
        MENU_GPU => { with(|a| a.change(|s| s.show_gpu = !s.show_gpu)); }
        MENU_TASKBAR => { with(|a| a.change(|s| s.floating = false)); }
        MENU_FLOATING => { with(|a| a.change(|s| s.floating = true)); }
        MENU_ALL_ADAPTERS => { with(|a| a.change(|s| s.adapter = None)); }
        MENU_STARTUP => if !startup::set(!startup) { say(t("Starting with Windows could not be changed.", "Pengaturan nyala bareng Windows tidak bisa diubah."), MB_ICONWARNING); },
        MENU_TASK_MANAGER => { unsafe { ShellExecuteW(None, w!("open"), w!("taskmgr.exe"), None, None, SW_SHOWNORMAL) }; }
        MENU_IMPORT => import(),
        MENU_QUIT => unsafe { DestroyWindow(main)? },
        n if n >= MENU_ADAPTER => if let Some(chosen) = adapters.get(n - MENU_ADAPTER) {
            with(|a| a.change(|s| s.adapter = Some(chosen.id.clone())));
        },
        _ => {}
    }
    Ok(())
}

fn import() {
    let Some(text) = original_history().and_then(|f| std::fs::read(f).ok()) else {
        return say(t("The history of TrafficMonitor could not be read.", "Riwayat TrafficMonitor tidak bisa dibaca."), MB_ICONWARNING);
    };
    let Some((changed, unsaved)) = with(|a| {
        let changed = a.history.import(&String::from_utf8_lossy(&text));
        a.save_history();
        (changed, a.unsaved)
    }) else { return };
    if unsaved { return say(t("The history was read but not saved, because the data folder cannot be written.", "Riwayat terbaca, tapi belum tersimpan karena folder data tidak bisa ditulis."), MB_ICONWARNING); }
    say(&format!("{changed} {}", t("days imported from TrafficMonitor. The original data was not changed.", "hari diambil dari TrafficMonitor. Data aslinya tidak diubah.")), MB_ICONINFORMATION);
}

// ---- windows ----

/// Explorer sends this to every window when it restarts, and the tray icon must be added again.
fn taskbar_created() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// The window nobody sees. It stays when Explorer restarts and takes the taskbar with it.
unsafe extern "system" fn main_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TIMER if w.0 == SAMPLE => { with(|a| { a.sample(); a.refresh(); }); }
        WM_TIMER if w.0 == PLACE => { with(|a| a.place()); }
        WM_TRAY => match l.0 as u32 {
            WM_RBUTTONUP => { let _ = show_menu(h); }
            WM_LBUTTONUP => { let _ = history_window::open(); }
            _ => {}
        },
        WM_HISTORY => { let _ = history_window::open(); }
        WM_ENDSESSION if w.0 != 0 => { with(|a| a.save_history()); }
        WM_DESTROY => {
            with(|a| { a.close_view(); a.save_history(); });
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &tray(h));
                PostQuitMessage(0);
            }
        }
        _ if m == taskbar_created() => {
            add_tray(h);
            with(|a| a.refresh());
        }
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

unsafe extern "system" fn view_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN if with(|a| a.settings.floating) == Some(true) => unsafe {
            // Lets Windows drag it as if this were a title bar.
            let _ = ReleaseCapture();
            SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(l));
        },
        WM_EXITSIZEMOVE => {
            let mut r = RECT::default();
            if unsafe { GetWindowRect(h, &mut r) }.is_ok() {
                with(|a| { a.settings.at = Some((r.left, r.top)); a.save_settings(); });
            }
        }
        WM_LBUTTONDBLCLK => { let _ = history_window::open(); }
        WM_RBUTTONUP => if let Some(main) = with(|a| a.main) { let _ = show_menu(main); },
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

fn main() -> Result<()> {
    unsafe {
        let _one = CreateMutexW(None, false, w!("TrafficMonitorRust"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Opening it again shows the history of the one that is running.
            let running = FindWindowW(CLASS, None)?;
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            return PostMessageW(Some(running), WM_HISTORY, WPARAM(0), LPARAM(0));
        }
        let loaded = data("history.txt").and_then(|f| Ok((History::load(&f)?, Settings::load(&data("settings.txt")?))));
        let (history, settings) = match loaded {
            Ok(l) => l,
            Err(e) => {
                say(&format!("{}\n\n{e}", t("The history in the data folder cannot be read. The app was not opened, so that nothing gets overwritten.", "Riwayat di folder data tidak bisa dibaca, jadi aplikasi tidak dibuka supaya isinya tidak tertimpa.")), MB_ICONERROR);
                return Ok(());
            }
        };
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let cursor = LoadCursorW(None, IDC_ARROW)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(main_proc), hInstance: inst, lpszClassName: CLASS, ..Default::default() });
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(view_proc), hInstance: inst, lpszClassName: view::CLASS, hCursor: cursor, ..Default::default() });
        let main = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, &HSTRING::from(NAME), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
        let now = Instant::now();
        let mut app = App {
            main, settings, history, meter: Meter::default(), cpu: Cpu::default(), gpu: None, view: None, speed: Traffic::default(), cpu_now: 0,
            memory: Memory::default(), last_sample: now, last_save: now, unsaved: false,
        };
        app.sample();
        app.refresh();
        APP.with(|a| *a.borrow_mut() = Some(app));
        add_tray(main);
        SetTimer(Some(main), SAMPLE, 1000, None);
        SetTimer(Some(main), PLACE, 200, None);

        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if history_window::escape(&m) { continue; }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        Ok(())
    }
}
