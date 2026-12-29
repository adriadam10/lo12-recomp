//! What is this game's own of the launcher, the settings and the menu while playing, which are recomp-wii's (`wii_menu`).

use wii_menu::{Colours, Language, Menu};

/// The setting that shows at 60 pictures a second the events the console shows at 30 (rate.rs).
pub const FULL_RATE: &str = "full_rate";

pub const MENU: Menu = Menu {
    repo: "adriadam10/lo12-recomp",
    version: crate::places::VERSION,
    icon: include_bytes!("../../../packaging/icon.png"),
    colours: Colours {
        ground: [0xFF0B1430, 0xFF1A2C5E],
        surface: 0xFF22366E,
        raised: 0xFF38508F,
        text: 0xFFF5F7FF,
        muted: 0xFFAEBBDD,
        accent: 0xFFF2B632,
        on_accent: 0xFF13224A,
    },
    // The lanes of a running track, across the corner.
    backdrop: &[(620.0, 0xFF20356C), (530.0, 0xFF1A2C5E), (440.0, 0xFF20356C), (350.0, 0xFF1A2C5E), (260.0, 0xFF20356C)],
    // The console's numbers, but for Japanese, its 0, which here is the system's, and Korean.
    languages: &[
        Language { setting: 1, console: 1, systems: &["en"] },
        Language { setting: 2, console: 2, systems: &["de"] },
        Language { setting: 3, console: 3, systems: &["fr"] },
        Language { setting: 4, console: 4, systems: &["es", "ca", "gl", "eu"] },
        Language { setting: 5, console: 5, systems: &["it"] },
        Language { setting: 6, console: 6, systems: &["nl"] },
        Language { setting: 7, console: 0, systems: &["ja"] },
        Language { setting: 8, console: 9, systems: &["ko"] },
    ],
    switches: &[(FULL_RATE, true)],
    words: &[
        [
            "Your copy of the game, from any region (.wbfs, .iso, .rvz, .wia or .ciso)",
            "Tu copia del juego, de cualquier región (.wbfs, .iso, .rvz, .wia o .ciso)",
            "Votre copie du jeu, de n'importe quelle région (.wbfs, .iso, .rvz, .wia ou .ciso)",
            "Deine Kopie des Spiels, aus jeder Region (.wbfs, .iso, .rvz, .wia oder .ciso)",
            "La tua copia del gioco, di qualsiasi regione (.wbfs, .iso, .rvz, .wia o .ciso)",
        ],
        ["Japanese", "Japonés", "Japonais", "Japanisch", "Giapponese"],
        ["Korean", "Coreano", "Coréen", "Koreanisch", "Coreano"],
        [
            "Events at 60 frames a second",
            "Pruebas a 60 imágenes por segundo",
            "Épreuves à 60 images par seconde",
            "Wettbewerbe mit 60 Bildern pro Sekunde",
            "Gare a 60 immagini al secondo",
        ],
        [
            "Many events run at 30 on the console. The game's speed does not change.",
            "En la consola muchas van a 30. La velocidad del juego no cambia.",
            "Sur la console, beaucoup tournent à 30. La vitesse du jeu ne change pas.",
            "Auf der Konsole laufen viele mit 30. Die Spielgeschwindigkeit ändert sich nicht.",
            "Sulla console molte vanno a 30. La velocità del gioco non cambia.",
        ],
    ],
};

#[cfg(test)]
mod tests {
    use super::MENU;
    use wii_menu::Settings;

    /// An option no setting takes would do nothing.
    #[test]
    fn every_option_of_the_manifest_is_read() {
        wii_menu::set(MENU);
        assert_eq!(wii_menu::unread_options(include_str!("../../../recomplauncher.json")), Ok(vec![]));
    }

    #[test]
    fn each_language_is_the_systems_or_the_one_chosen() {
        wii_menu::set(MENU);
        let system = Settings::default();
        let given = ["es_ES.UTF-8", "ca_ES.UTF-8", "de_DE", "nl_NL", "ja_JP", "ko", "pt_PT", "C"].map(|lang| system.console_language(lang));
        assert_eq!(given, [4, 4, 2, 6, 0, 9, 1, 1]);
        for console in [0, 1, 2, 3, 4, 5, 6, 9] {
            assert_eq!(Settings { language: Settings::language_of(console), ..Settings::default() }.console_language("es_ES.UTF-8"), console);
        }
    }
}
