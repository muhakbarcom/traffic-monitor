//! CPU, memory, date, and the Windows settings the monitor looks at.
use windows::{core::*, Win32::{Foundation::{ERROR_SUCCESS, FILETIME}, System::{Registry::*, SystemInformation::*, Threading::GetSystemTimes}}};

#[derive(Default)]
pub struct Cpu { idle: u64, total: u64 }

impl Cpu {
    /// Percent in use since the previous call.
    pub fn usage(&mut self) -> u32 {
        let (mut idle, mut kernel, mut user) = Default::default();
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() { return 0; }
        let ticks = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        let (idle, total) = (ticks(idle), ticks(kernel) + ticks(user)); // kernel time includes idle time
        let (di, dt) = (idle.saturating_sub(self.idle), total.saturating_sub(self.total));
        *self = Cpu { idle, total };
        if dt == 0 { 0 } else { (dt.saturating_sub(di) * 100 + dt / 2).div_euclid(dt) as u32 }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Memory { pub percent: u32, pub used: u64, pub total: u64 }

pub fn memory() -> Memory {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() { return Memory::default(); }
    Memory { percent: m.dwMemoryLoad, used: m.ullTotalPhys - m.ullAvailPhys, total: m.ullTotalPhys }
}

/// Year, month, day.
pub fn today() -> (u16, u16, u16) {
    let t = unsafe { GetLocalTime() };
    (t.wYear, t.wMonth, t.wDay)
}

pub fn light_taskbar() -> bool {
    let (mut value, mut size) = (0u32, 4);
    let found = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD, None, Some((&raw mut value).cast()), Some(&mut size))
    };
    found == ERROR_SUCCESS && value != 0
}

pub fn windows_11() -> bool {
    let (mut text, mut size) = ([0u16; 16], 32);
    let found = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size))
    };
    let text = String::from_utf16_lossy(text.split(|&c| c == 0).next().unwrap_or_default());
    found == ERROR_SUCCESS && text.parse::<u32>().is_ok_and(|build| build >= 22000)
}
