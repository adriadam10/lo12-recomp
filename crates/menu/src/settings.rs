//! The settings file: `key=value` lines, written by the launcher and read when the game starts.

use std::path::Path;

/// The player's settings. A key that is missing or has another value than those of
/// `recomplauncher.json` takes its default: the picture as the console gives it, but every event at 60 a second.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The console's number for the game's language (1 English, 2 German, 3 French, 4 Spanish, 5 Italian, 6 Dutch), and 7
    /// for Japanese, the console's 0, and 8 for Korean, its 9; 0: the system's.
    pub language: u8,
    pub fullscreen: bool,
    /// The height the game is drawn at (480: the console's).
    pub lines: u32,
    /// Samples a pixel, 1 to 8.
    pub msaa: u32,
    /// Anisotropic filtering, 1 to 16.
    pub anisotropy: u32,
    pub vsync: bool,
    /// The events the console shows at 30 pictures a second, at 60.
    pub full_rate: bool,
    /// Draw pictures between the game's own.
    pub smooth: bool,
    /// The sound's, 0 to 100.
    pub volume: u32,
    /// Look for a newer version of the program at each start.
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { language: 0, fullscreen: false, lines: 480, msaa: 1, anisotropy: 1, vsync: true, full_rate: true, smooth: false, volume: 100, check_updates: true }
    }
}

impl Settings {
    /// Reads the file; one that is not there gives the defaults.
    pub fn read(path: &Path) -> std::io::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(Self::parse(&text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    /// Writes one key in the file and leaves its other lines as they are: whole beside it, then in its place.
    pub fn write(path: &Path, key: &str, value: u32) -> std::io::Result<()> {
        let text = match std::fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            read => read?,
        };
        let is_key = |line: &str| line.split_once('=').is_some_and(|(k, _)| k.trim() == key);
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        let line = format!("{key}={value}");
        match text.lines().position(is_key) {
            Some(at) => lines[at] = line,
            None => lines.push(line),
        }
        let beside = path.with_extension("new");
        std::fs::write(&beside, lines.join("\n") + "\n")?;
        std::fs::rename(&beside, path)
    }

    /// The console's number for the language the game is to be in; `system` is the system's, as `LANG` gives it.
    pub fn console_language(&self, system: &str) -> u8 {
        match (self.language, system.get(..2)) {
            (0, Some("de")) => 2,
            (0, Some("fr")) => 3,
            (0, Some("es" | "ca" | "gl" | "eu")) => 4,
            (0, Some("it")) => 5,
            (0, Some("nl")) => 6,
            (0, Some("ja")) | (7, _) => 0,
            (0, Some("ko")) | (8, _) => 9,
            (0, _) => 1,
            (chosen, _) => chosen,
        }
    }

    /// What `language` is for the console's number.
    pub fn language_of(console: u8) -> u8 {
        match console {
            0 => 7,
            9 => 8,
            same => same,
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let Ok(number) = value.trim().parse::<u32>() else { continue };
            match (key.trim(), number) {
                ("language", 0..=8) => settings.language = number as u8,
                ("fullscreen", 0 | 1) => settings.fullscreen = number == 1,
                ("lines", 480 | 720 | 1080 | 1440 | 2160) => settings.lines = number,
                ("msaa", 1 | 2 | 4 | 8) => settings.msaa = number,
                ("anisotropy", 1 | 2 | 4 | 8 | 16) => settings.anisotropy = number,
                ("vsync", 0 | 1) => settings.vsync = number == 1,
                ("full_rate", 0 | 1) => settings.full_rate = number == 1,
                ("smooth", 0 | 1) => settings.smooth = number == 1,
                ("check_updates", 0 | 1) => settings.check_updates = number == 1,
                ("volume", 0..=100) => settings.volume = number,
                _ => {}
            }
        }
        settings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_file_does_not_say_is_as_on_the_console() {
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(Settings::parse("lines=481\nmsaa=x\nother=1\n# a note"), Settings::default());
    }

    #[test]
    fn the_players_choices_are_read() {
        let read = Settings::parse("language=5\nfullscreen=1\nlines = 1080\nmsaa=4\nanisotropy=16\nvsync=0\nfull_rate=0\nsmooth=1\nvolume=70\n");
        assert_eq!(read, Settings { language: 5, fullscreen: true, lines: 1080, msaa: 4, anisotropy: 16, vsync: false, full_rate: false, smooth: true, volume: 70, check_updates: true });
    }

    #[test]
    fn one_key_is_written_and_the_rest_stays() {
        let file = std::env::temp_dir().join(format!("lo12-settings-{}.ini", std::process::id()));
        std::fs::write(&file, "# a note\r\nlanguage = 4\nlines=1080\n").unwrap();
        Settings::write(&file, "language", 1).unwrap();
        Settings::write(&file, "volume", 70).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(text, "# a note\nlanguage=1\nlines=1080\nvolume=70\n");
    }

    #[test]
    fn the_language_is_the_systems_until_one_is_chosen() {
        let system = Settings::default();
        assert_eq!(["es_ES.UTF-8", "ca_ES.UTF-8", "de_DE", "nl_NL", "ja_JP", "ko", "pt_PT", "C", ""].map(|lang| system.console_language(lang)), [4, 4, 2, 6, 0, 9, 1, 1, 1]);
        for console in [0, 1, 2, 3, 4, 5, 6, 9] {
            assert_eq!(Settings { language: Settings::language_of(console), ..Settings::default() }.console_language("es_ES.UTF-8"), console);
        }
    }

    /// Every option of recomplauncher.json is one this file takes: a value it does not know would be ignored.
    #[test]
    fn every_option_of_the_manifest_is_read() {
        let manifest = include_str!("../../../recomplauncher.json");
        let sets: Vec<&str> = manifest.lines().filter_map(|l| l.split_once("\"set\": { \"")).map(|(_, rest)| rest).collect();
        assert!(sets.len() > 10);
        for set in sets {
            let mut parts = set.split('"');
            let (key, value) = (parts.next().unwrap(), parts.nth(1).unwrap());
            let read = format!("{:?}", Settings::parse(&format!("{key}={value}")));
            let shown = match (key, value) {
                ("language" | "lines" | "msaa" | "anisotropy", v) => format!("{key}: {v}"),
                (_, v) => format!("{key}: {}", v == "1"),
            };
            assert!(read.contains(&shown), "{key}={value}: {read}");
        }
    }
}
