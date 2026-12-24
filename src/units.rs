//! Turning byte counts into text.

const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];

/// Never below KB, so an idle connection does not jump between units.
pub fn size(bytes: u64) -> String {
    let (mut value, mut unit) = (bytes as f64 / 1024.0, 0);
    // 999.5 would be shown as 1000, which is wider than the space kept for it.
    while value >= 999.5 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    let digits = if value < 9.995 { 2 } else if value < 99.95 { 1 } else { 0 };
    format!("{value:.digits$} {}", UNITS[unit])
}

pub fn speed(bytes_per_second: u64) -> String { size(bytes_per_second) + "/s" }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_three_digits() {
        assert_eq!(size(0), "0.00 KB");
        assert_eq!(size(1536), "1.50 KB");
        assert_eq!(size(20 * 1024), "20.0 KB");
        assert_eq!(size(500 * 1024), "500 KB");
        assert_eq!(speed(3 << 20), "3.00 MB/s");
        assert_eq!(size(5 << 40), "5.00 TB");
    }

    #[test]
    fn moves_up_a_unit_before_a_fourth_digit() {
        assert_eq!(size(1000 * 1024), "0.98 MB");
        assert_eq!(size(1023 * 1024), "1.00 MB");
        assert_eq!(size(10230), "9.99 KB");
        assert_eq!(size(10239), "10.0 KB");
    }
}
