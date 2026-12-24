//! Traffic per day.
use crate::{net::Traffic, settings};
use std::{collections::BTreeMap, fs, io, path::{Path, PathBuf}};

/// Year, month, day.
pub type Day = (u16, u16, u16);

#[derive(Clone, Copy, PartialEq)]
pub enum Period { Day, Month, Year }

#[derive(Default)]
pub struct History {
    days: BTreeMap<Day, Traffic>,
    file: PathBuf,
}

fn parse_day(text: &str) -> Option<Day> {
    let mut parts = text.split(['-', '/']).map(|p| p.parse().ok());
    let day = (parts.next()??, parts.next()??, parts.next()??);
    (parts.next().is_none() && (1..=12).contains(&day.1) && (1..=31).contains(&day.2)).then_some(day)
}

/// `2026-12-24 <bytes sent> <bytes received>`
fn parse_line(line: &str) -> Option<(Day, Traffic)> {
    let mut parts = line.split_whitespace();
    let found = (parse_day(parts.next()?)?, Traffic { up: parts.next()?.parse().ok()?, down: parts.next()?.parse().ok()? });
    parts.next().is_none().then_some(found)
}

/// A line of the original TrafficMonitor: `2026/12/24 <KB sent>/<KB received>`, or one sum for both in old versions.
fn parse_original(line: &str) -> Option<(Day, Traffic)> {
    let (day, amount) = line.trim().split_once(' ')?;
    let kb = |s: &str| s.trim().parse::<u64>().ok()?.checked_mul(1024);
    let traffic = match amount.split_once('/') {
        Some((up, down)) => Traffic { up: kb(up)?, down: kb(down)? },
        None => Traffic { up: 0, down: kb(amount)? },
    };
    Some((parse_day(day)?, traffic))
}

impl History {
    /// Fails if there is a history that cannot be read, because saving would then wipe it.
    pub fn load(file: &Path) -> io::Result<History> {
        let text = match fs::read_to_string(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            other => other?,
        };
        let days: BTreeMap<_, _> = text.lines().filter_map(parse_line).collect();
        // Saving drops the lines that made no sense, so keep a copy of them.
        if days.len() < text.lines().count() { fs::copy(file, file.with_extension("bak"))?; }
        Ok(History { days, file: file.into() })
    }

    pub fn save(&self) -> io::Result<()> {
        let text: String = self.days.iter().map(|((y, m, d), t)| format!("{y:04}-{m:02}-{d:02} {} {}\n", t.up, t.down)).collect();
        settings::write(&self.file, &text)
    }

    pub fn add(&mut self, day: Day, t: Traffic) {
        if t == Traffic::default() { return; }
        let sum = self.days.entry(day).or_default();
        sum.up += t.up;
        sum.down += t.down;
    }

    pub fn on(&self, day: Day) -> Traffic { self.days.get(&day).copied().unwrap_or_default() }

    /// Takes over the history of the original. Where both have a day the larger numbers win, so doing it twice changes
    /// nothing. Returns the number of days that changed.
    pub fn import(&mut self, original: &str) -> usize {
        let mut changed = 0;
        for (day, t) in original.lines().filter_map(parse_original) {
            let ours = self.days.entry(day).or_default();
            let most = Traffic { up: ours.up.max(t.up), down: ours.down.max(t.down) };
            changed += (*ours != most) as usize;
            *ours = most;
        }
        changed
    }

    /// Newest first.
    pub fn by(&self, period: Period) -> Vec<(String, Traffic)> {
        let mut sums: BTreeMap<Day, Traffic> = BTreeMap::new();
        for (&(y, m, d), t) in &self.days {
            let key = match period { Period::Day => (y, m, d), Period::Month => (y, m, 0), Period::Year => (y, 0, 0) };
            let sum = sums.entry(key).or_default();
            sum.up += t.up;
            sum.down += t.down;
        }
        sums.into_iter().rev().map(|((y, m, d), t)| (match period {
            Period::Day => format!("{y:04}-{m:02}-{d:02}"),
            Period::Month => format!("{y:04}-{m:02}"),
            Period::Year => format!("{y:04}"),
        }, t)).collect()
    }

    pub fn total(&self) -> Traffic {
        self.days.values().fold(Traffic::default(), |a, t| Traffic { up: a.up + t.up, down: a.down + t.down })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(up: u64, down: u64) -> Traffic { Traffic { up, down } }

    #[test]
    fn imports_the_original_once() {
        let mut h = History::default();
        h.add((2026, 12, 24), t(1, 9 << 20));
        let original = "lines: \"3\"\n2026/12/24 10/20\n2026/12/23 5/0\n2019/01/02 7\nrusak 1/2\n";
        assert_eq!(h.import(original), 3);
        assert_eq!(h.on((2026, 12, 24)), t(10240, 9 << 20));
        assert_eq!(h.on((2019, 1, 2)), t(0, 7168));
        assert_eq!(h.import(original), 0);
    }

    /// Reads the real history of this PC and shows only how much there is.
    #[test]
    #[ignore]
    fn imports_the_history_of_this_pc() {
        let text = fs::read(crate::original_history().unwrap()).unwrap();
        let mut h = History::default();
        println!("{} days, {} lines", h.import(&String::from_utf8_lossy(&text)), text.split(|&b| b == b'\n').count());
    }

    #[test]
    fn groups_newest_first() {
        let mut h = History::default();
        for (day, n) in [((2025, 12, 31), 1), ((2026, 1, 1), 2), ((2026, 1, 2), 3)] { h.add(day, t(n, n)); }
        assert_eq!(h.by(Period::Month), [("2026-01".to_string(), t(5, 5)), ("2025-12".to_string(), t(1, 1))]);
        assert_eq!(h.by(Period::Year)[0], ("2026".to_string(), t(5, 5)));
        assert_eq!(h.by(Period::Day)[0].0, "2026-01-02");
        assert_eq!(h.total(), t(6, 6));
    }

    #[test]
    fn saves_and_keeps_a_copy_of_broken_lines() {
        let folder = std::env::temp_dir().join(format!("traffic-monitor-test-{}", std::process::id()));
        let file = folder.join("history.txt");
        let mut h = History::load(&file).unwrap();
        h.add((2026, 12, 24), t(3, 4));
        h.save().unwrap();
        assert_eq!(History::load(&file).unwrap().on((2026, 12, 24)), t(3, 4));
        assert!(!folder.join("history.bak").exists());
        fs::write(&file, "2026-12-24 3 4\n2026-99-24 3 4\n").unwrap();
        assert_eq!(History::load(&file).unwrap().total(), t(3, 4));
        assert!(folder.join("history.bak").exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
