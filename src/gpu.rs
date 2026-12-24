//! Usage and temperature of an NVIDIA graphics card, through the library that comes with its driver.
use std::{ffi::c_void, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, thread, time::Duration};
use windows::{core::*, Win32::{Foundation::{FreeLibrary, HMODULE}, System::LibraryLoader::*}};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gpu { pub percent: u32, pub celsius: u32 }

type Card = *mut c_void;

struct Nvml {
    library: HMODULE,
    card: Card,
    usage: unsafe extern "C" fn(Card, *mut [u32; 2]) -> i32,
    temperature: unsafe extern "C" fn(Card, i32, *mut u32) -> i32,
    shutdown: unsafe extern "C" fn() -> i32,
}

fn load() -> Result<HMODULE> { unsafe { LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) } }

pub fn available() -> bool { load().map(|l| unsafe { FreeLibrary(l) }).is_ok() }

impl Nvml {
    /// The first card only.
    fn open() -> Option<Nvml> {
        unsafe {
            let library = load().ok()?;
            let found = (|| {
                // The types are those in nvml.h.
                let init: unsafe extern "C" fn() -> i32 = std::mem::transmute(GetProcAddress(library, s!("nvmlInit_v2"))?);
                let first: unsafe extern "C" fn(u32, *mut Card) -> i32 = std::mem::transmute(GetProcAddress(library, s!("nvmlDeviceGetHandleByIndex_v2"))?);
                let usage: unsafe extern "C" fn(Card, *mut [u32; 2]) -> i32 = std::mem::transmute(GetProcAddress(library, s!("nvmlDeviceGetUtilizationRates"))?);
                let temperature: unsafe extern "C" fn(Card, i32, *mut u32) -> i32 = std::mem::transmute(GetProcAddress(library, s!("nvmlDeviceGetTemperature"))?);
                let shutdown: unsafe extern "C" fn() -> i32 = std::mem::transmute(GetProcAddress(library, s!("nvmlShutdown"))?);
                if init() != 0 { return None; }
                let mut card = std::ptr::null_mut();
                if first(0, &mut card) != 0 {
                    shutdown();
                    return None;
                }
                Some(Nvml { library, card, usage, temperature, shutdown })
            })();
            if found.is_none() { let _ = FreeLibrary(library); }
            found
        }
    }

    fn read(&self) -> Option<Gpu> {
        let (mut usage, mut celsius) = ([0; 2], 0); // usage of the chip, then of its memory
        let ok = unsafe { (self.usage)(self.card, &mut usage) == 0 && (self.temperature)(self.card, 0, &mut celsius) == 0 };
        ok.then_some(Gpu { percent: usage[0], celsius })
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            (self.shutdown)();
            let _ = FreeLibrary(self.library);
        }
    }
}

/// Reads every second on its own thread: a slow driver must not hold up the taskbar. Stops when dropped, because asking
/// keeps the card of a laptop awake.
pub struct Reader { now: Arc<Mutex<Option<Gpu>>>, stop: Arc<AtomicBool> }

impl Reader {
    pub fn start() -> Reader {
        let reader = Reader { now: Arc::default(), stop: Arc::default() };
        let (now, stop) = (reader.now.clone(), reader.stop.clone());
        thread::spawn(move || {
            let mut nvml = None;
            while !stop.load(Relaxed) {
                if nvml.is_none() { nvml = Nvml::open(); }
                let read = nvml.as_ref().and_then(Nvml::read);
                *now.lock().unwrap() = read;
                // After a driver update everything has to be opened again.
                if read.is_none() { nvml = None; }
                thread::sleep(Duration::from_secs(if read.is_some() { 1 } else { 5 }));
            }
        });
        reader
    }

    pub fn now(&self) -> Option<Gpu> { *self.now.lock().unwrap() }
}

impl Drop for Reader {
    fn drop(&mut self) { self.stop.store(true, Relaxed); }
}

#[cfg(test)]
mod tests {
    /// Needs an NVIDIA card.
    #[test]
    #[ignore]
    fn reads_the_card_of_this_pc() {
        let gpu = super::Nvml::open().unwrap().read().unwrap();
        println!("{gpu:?}");
        assert!(gpu.percent <= 100 && (10..120).contains(&gpu.celsius));
    }
}
