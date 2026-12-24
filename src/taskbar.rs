//! Making room in the Windows taskbar, between the open apps and the tray.
use crate::system;
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::ScreenToClient, UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*}}};

pub struct Taskbar {
    pub parent: HWND,
    pub dpi: u32,
    area: RECT,
    /// The list of open apps, which is made narrower. Windows 11 has none that can be.
    tasks: Option<HWND>,
}

fn rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut r) };
    r
}

/// Finds a place for something this wide as far right as possible, given what others already put there. Returns its left
/// edge, and where the list of apps must end.
fn slot((left, right): (i32, i32), others: &[(i32, i32)], width: i32) -> (i32, i32) {
    let mut others = others.to_vec();
    others.sort_by_key(|o| -o.1);
    let mut end = right;
    for &(l, r) in &others {
        if end - r >= width { break; }
        end = end.min(l);
    }
    let at = (end - width).max(left);
    (at, others.iter().map(|o| o.0).fold(at, i32::min).max(left))
}

/// The new end for the list of apps, or None to leave it. The original TrafficMonitor makes the list narrower by its own
/// width again after every change, and keeps a small gap. Correcting that gap would go on until no list is left.
fn new_end(now: i32, wanted: i32) -> Option<i32> {
    const GAP: i32 = 8;
    (now > wanted || now < wanted - GAP).then_some(wanted)
}

impl Taskbar {
    /// None if there is no taskbar now, or if it stands upright.
    pub fn find() -> Option<Taskbar> {
        unsafe {
            let bar = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
            let (parent, area, tasks) = if system::windows_11() {
                let tray = FindWindowExW(Some(bar), None, w!("TrayNotifyWnd"), None).ok()?;
                (bar, RECT { right: rect(tray).left, ..rect(bar) }, None)
            } else {
                let band = FindWindowExW(Some(bar), None, w!("ReBarWindow32"), None).ok()?;
                (band, rect(band), Some(FindWindowExW(Some(band), None, w!("MSTaskSwWClass"), None).ok()?))
            };
            (area.right - area.left > area.bottom - area.top).then(|| Taskbar { parent, dpi: GetDpiForWindow(bar), area, tasks })
        }
    }

    pub fn height(&self) -> i32 { self.area.bottom - self.area.top }

    /// Widgets next to the list of apps. Those of Explorer never move by themselves.
    fn others(&self, ours: HWND, only_explorer: bool) -> Vec<(i32, i32)> {
        let mut found = Vec::new();
        let Some(tasks) = self.tasks else { return found };
        let process = |h| {
            let mut id = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut id)) };
            id
        };
        let explorer = process(self.parent);
        let mut next = unsafe { GetWindow(self.parent, GW_CHILD) };
        while let Ok(h) = next {
            let r = rect(h);
            let counts = h != ours && h != tasks && r.right > r.left && (!only_explorer || process(h) == explorer);
            if counts && unsafe { IsWindowVisible(h) }.as_bool() { found.push((r.left, r.right)); }
            next = unsafe { GetWindow(h, GW_HWNDNEXT) };
        }
        found
    }

    /// Explorer lays the taskbar out again whenever it likes, so this is called all the time and only moves what is wrong.
    pub fn place(&self, ours: HWND, width: i32) {
        let (at, end) = slot((self.area.left, self.area.right), &self.others(ours, false), width);
        self.fit_tasks(end);
        let now = rect(ours);
        if (now.left, now.top) != (at, self.area.top) {
            let mut p = POINT { x: at, y: self.area.top };
            unsafe {
                let _ = ScreenToClient(self.parent, &mut p);
                let _ = SetWindowPos(ours, Some(HWND_TOP), p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    /// Gives the room back. A widget of another program, such as the original TrafficMonitor, sees the list of apps grow
    /// and takes its place next to it again.
    pub fn leave(&self, ours: HWND) {
        let end = slot((self.area.left, self.area.right), &self.others(ours, true), 0).1;
        self.fit_tasks(end - if end < self.area.right { 4 } else { 0 }); // the original adds a gap on both sides
    }

    fn fit_tasks(&self, end: i32) {
        let Some(tasks) = self.tasks else { return };
        let r = rect(tasks);
        let Some(end) = new_end(r.right, end) else { return };
        // Does not wait for Explorer, which may be busy.
        let _ = unsafe { SetWindowPos(tasks, None, 0, 0, end - r.left, r.bottom - r.top, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
    }
}

#[cfg(test)]
mod tests {
    use super::{new_end, slot};

    #[test]
    fn takes_the_right_end() { assert_eq!(slot((94, 1647), &[], 100), (1547, 1547)); }

    #[test]
    fn goes_left_of_other_widgets() {
        assert_eq!(slot((94, 1647), &[(1490, 1574), (1576, 1647)], 100), (1390, 1390));
    }

    #[test]
    fn uses_a_gap_that_is_wide_enough() {
        assert_eq!(slot((94, 1647), &[(1300, 1400), (1576, 1647)], 100), (1476, 1300));
    }

    #[test]
    fn leaving_gives_the_room_back() {
        assert_eq!(slot((94, 1647), &[], 0).1, 1647);
        assert_eq!(slot((94, 1647), &[(1576, 1647)], 0).1, 1576);
    }

    /// The numbers are from a real taskbar with a battery widget and the original TrafficMonitor, 84 wide.
    #[test]
    fn settles_next_to_the_original() {
        for width in [78, 160] {
            let (mut tasks, mut seen, mut original) = (1488, 1488, (1490, 1574));
            let mut changes = 0;
            for _ in 0..50 {
                let (at, end) = slot((94, 1647), &[original, (1576, 1647)], width);
                if let Some(end) = new_end(tasks, end) { (tasks, changes) = (end, changes + 1); }
                if tasks != seen {
                    tasks -= 84;
                    seen = tasks;
                    original = (tasks + 2, tasks + 86);
                }
                assert!(at >= 94);
            }
            assert!(changes <= 3 && tasks > 1000, "{width}: {changes} changes, list ends at {tasks}");
            let (at, _) = slot((94, 1647), &[original, (1576, 1647)], width);
            assert!(at >= original.1 || at + width <= original.0);
        }
    }

    #[test]
    fn never_leaves_the_taskbar() { assert_eq!(slot((94, 200), &[], 500), (94, 94)); }
}
