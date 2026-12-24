//! What the user picked in the menu, kept as `name=value` lines.
use std::{fs, io, path::Path};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// None: all physical adapters.
    pub adapter: Option<String>,
    pub show_load: bool,
    pub show_gpu: bool,
    pub floating: bool,
    /// Where the floating window was left.
    pub at: Option<(i32, i32)>,
}

impl Settings {
    pub fn load(file: &Path) -> Settings { fs::read_to_string(file).map(|t| Settings::parse(&t)).unwrap_or_default() }

    fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match name.trim() {
                "adapter" => s.adapter = Some(value.trim().to_string()).filter(|v| !v.is_empty()),
                "show_load" => s.show_load = value.trim() == "1",
                "show_gpu" => s.show_gpu = value.trim() == "1",
                "floating" => s.floating = value.trim() == "1",
                "at" => s.at = value.split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?))),
                _ => {}
            }
        }
        s
    }

    fn text(&self) -> String {
        let at = self.at.map(|(x, y)| format!("{x},{y}")).unwrap_or_default();
        format!("adapter={}\nshow_load={}\nshow_gpu={}\nfloating={}\nat={at}\n", self.adapter.as_deref().unwrap_or_default(), self.show_load as u8, self.show_gpu as u8, self.floating as u8)
    }

    pub fn save(&self, file: &Path) -> io::Result<()> { write(file, &self.text()) }
}

/// Replaces the file in one step, so a crash or power cut cannot leave half of it.
pub fn write(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() { fs::create_dir_all(folder)?; }
    let new = file.with_extension("new");
    let mut f = fs::File::create(&new)?;
    io::Write::write_all(&mut f, text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    fs::rename(new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_round_trip() {
        let s = Settings { adapter: Some("ab12".into()), show_load: true, show_gpu: true, floating: true, at: Some((-300, 40)) };
        assert_eq!(Settings::parse(&s.text()), s);
        assert_eq!(Settings::parse(&Settings::default().text()), Settings::default());
    }

    #[test]
    fn broken_lines_fall_back() { assert_eq!(Settings::parse("floating=1\nat=x\n???"), Settings { floating: true, ..Default::default() }); }
}
