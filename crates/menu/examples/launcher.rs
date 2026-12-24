//! The launcher alone, to look at it without the game: `cargo run -p lo12-menu --example launcher [DATA_DIR]`.
//! `RECOMP_MENU_SCRIPT` plays it (third_party/recomp-menu/host/script.h).

fn main() -> Result<(), String> {
    let data = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "data".into()));
    let launcher = lo12_menu::Launcher {
        manifest: concat!(env!("CARGO_MANIFEST_DIR"), "/../../recomplauncher.json").into(),
        settings: data.join("settings.ini"),
        data: data.clone(),
        game: data.join("game"),
        code: data.join("code/any.code"),
        logs: data.join("logs"),
        straight: false,
    };
    println!("{:?}", launcher.run()?);
    Ok(())
}
