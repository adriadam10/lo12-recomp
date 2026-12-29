//! Runs the translated game in a window.
//!
//! Usage: `lo12-game [--data DIR] [--disc DIR] [--play] [--seconds N] [--prepare COPY]`. The data folder (default
//! `data`, or places.rs's from a package) keeps the settings, the console's storage, the mods and the game's files; `--disc` says where those are
//! instead. It opens with the launcher, but with `--play`, or `--seconds`, which ends it by itself and writes a picture
//! a second in the data folder's `shots`. `--prepare` gets the game ready from a disc image and ends (recomp-wii's `prepare`).
//! For tests: `--dump-audio FILE.wav` (sound.rs) and `--orders FILE` (recomp-wii's `orders`; `tools/live.sh`).

#![cfg_attr(windows, windows_subsystem = "windows")]

mod buttons;
mod code;
mod hold;
mod hooks;
mod language;
mod menu;
mod mods;
mod name;
mod places;
mod rate;
mod remote;
mod sound;
mod speaker;
mod there;

use wii_hw::{GuestOs, Paths, Surround, boot};
use lo12_code::versions::Version;
use wii_runtime::Mem;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

type AnyResult<T> = Result<T, Box<dyn std::error::Error>>;

/// Guest calls nest as host calls, so the guest's first thread gets a deep host stack.
const MAIN_THREAD_STACK: usize = 256 << 20;
const GUEST_OS: GuestOs = GuestOs { dispatch_interrupt: 0x802e_5860, decrementer_callback: 0x802d_f930 };

static FRAMES: AtomicU64 = AtomicU64::new(0);
static DRAWS: AtomicU64 = AtomicU64::new(0);
/// What a test run is told of this game.
const TOLD: wii_orders::Game = wii_orders::Game {
    picture: || FRAMES.load(Ordering::Relaxed),
    stick: |_| 0,
    // `speakers`: what each remote's speaker has been sent, in the log.
    own: &[("speakers", |_| {
        speaker::report();
        None
    })],
    there: there::is,
};

struct Options {
    data: PathBuf,
    disc: Option<PathBuf>,
    play: bool,
    seconds: Option<u64>,
    prepare: Option<PathBuf>,
    again: bool,
    dump_audio: Option<PathBuf>,
    orders: Option<PathBuf>,
}

impl Options {
    fn disc(&self) -> PathBuf {
        self.disc.clone().unwrap_or_else(|| self.data.join("game"))
    }
}

fn options() -> AnyResult<Options> {
    let mut options = Options { data: places::data(), disc: None, play: false, seconds: None, prepare: None, again: false, dump_audio: None, orders: std::env::var_os("LO12_CTL").map(PathBuf::from) };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let switch = match flag.as_str() {
            "--play" => Some(&mut options.play),
            "--again" => Some(&mut options.again),
            _ => None,
        };
        if let Some(switch) = switch {
            *switch = true;
            continue;
        }
        let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--data" => options.data = value.into(),
            "--disc" => options.disc = Some(value.into()),
            "--prepare" => options.prepare = Some(value.into()),
            "--dump-audio" => options.dump_audio = Some(value.into()),
            "--orders" => options.orders = Some(value.into()),
            "--seconds" => options.seconds = Some(value.parse()?),
            _ => return Err(format!("unknown option {flag}").into()),
        }
    }
    Ok(options)
}

const GAME: wii_game::Game = wii_game::Game {
    title: "Mario & Sonic at the London 2012 Olympic Games",
    program: "lo12-recomp",
    app_id: "lo12-recomp",
    versions: &["SIIP8P", "SIIE8P", "SIIJ01", "SIIK01"],
    discord: None,
};

fn main() -> AnyResult<()> {
    wii_game::set(GAME);
    wii_menu::set(menu::MENU);
    let options = options()?;
    let (data, disc) = (options.data.clone(), options.disc());
    if let Some(copy) = &options.prepare {
        return prepare(copy, &disc, &data, options.again);
    }
    // (A timed run has a launcher only if a script plays it.)
    let shown = options.seconds.is_none() || std::env::var_os("RECOMP_MENU_SCRIPT").is_some();
    if shown && launcher(&options)? == wii_menu::Leave::Quit {
        return Ok(());
    }
    places::log_to(&data.join("logs"))?;
    let settings = wii_menu::Settings::read(&data.join("settings.ini"))?;
    mods::turn_on(&data)?;
    let dol = wii_dol::Dol::parse(std::fs::read(disc.join("sys/main.dol"))?)?;
    let (boot_bin, bi2_bin, fst_bin, ios) = boot::read_boot_files(&disc)?;
    let id = String::from_utf8_lossy(&boot_bin[..6]);
    let version = Version::of(&id).map_err(|e| e.to_string())?;
    eprintln!("[game] {} ({})", version.id, version.region);
    wii_hw::crash::install(
        wii_hw::crash::Config { dir: data.join("crashes"), version: places::VERSION.unwrap_or("dev").into(), settings: format!("{settings:?}") },
        None,
    );
    wii_render::on_failure(wii_hw::crash::report_error);
    let mem = Mem::new();
    wii_orders::program_ends_at(dol.sections.iter().map(|section| section.end()).chain([dol.bss_address + dol.bss_size]).max().unwrap_or_default());
    wii_hw::crash::attach_memory(mem);
    for section in &dol.sections {
        mem.write_bytes(section.address, dol.section_bytes(section));
    }
    let ios_version = ios.ok_or("tmd.bin does not say which system software the game wants")?;
    boot::setup(mem, &boot::BootImage { boot_bin: &boot_bin, bi2_bin: &bi2_bin, fst_bin: &fst_bin, ios_version });
    mods::write(mem, &dol);
    code::load(&data.join("code"), version)?;
    name::set_place(version.name_screen);
    if let Some(orders) = &options.orders {
        wii_orders::start(orders, mem, TOLD).map_err(|e| format!("{}: {e}", orders.display()))?;
    }
    let _ = wii_hw::EXIT.set(wii_render::exit);
    wii_menu::pause::install(&places::manifest(), data.join("settings.ini"), settings.clone(), |changed| {
        sound::set_volume(changed.volume as f32 / 100.0);
        rate::set_full(changed.is_on(menu::FULL_RATE));
        wii_input::show_buttons(changed.buttons);
    })?;
    let (display, mut sink) = wii_render::create(window(&settings, &data, disc.join("files")))?;
    let system = wii_menu::system_language();
    let language = settings.console_language(&system);
    eprintln!("[language] the game starts in {language}, the console's number for it (the settings say {}, the system {system:?})", settings.language);
    language::start(language, data.join("settings.ini"));
    let paths = Paths { disc, nand: data.join("nand"), save_backups: None, language: Some(language), surround: Surround::Off };
    wii_hw::install(mem, GUEST_OS, paths, || {})?;
    wii_hw::set_texture_replacements(Some(wii_render::buttons::install(buttons::BUTTONS)?));
    sound::start(settings.volume as f32 / 100.0, options.dump_audio.as_deref())?;
    rate::set_full(settings.is_on(menu::FULL_RATE));
    // The events tell which way a swing goes: a gamepad with sensors is a remote moved as it is.
    wii_input::feel_as_is(true);
    // The second player: a second gamepad, while one is connected, with all that the first one has.
    wii_input::second_is_whole(true);
    wii_input::configure(wii_settings::InputSettings {
        co_star: wii_settings::CoStar::Gamepad,
        prompts: settings.buttons,
        ..wii_settings::InputSettings::as_in_the_readme()
    });
    let mut pictures = options.orders.as_ref().map(|_| wii_orders::Pictures::default());
    wii_hw::set_frame_sink(Box::new(move |mut frame| {
        // When the console would show it, for the window to show each as long as the others.
        frame.due = wii_hw::next_field();
        FRAMES.store(frame.picture, Ordering::Relaxed);
        let draws = frame.commands.iter().filter(|c| matches!(c, wii_hw::gx::Command::Draw(_))).count();
        DRAWS.fetch_add(draws as u64, Ordering::Relaxed);
        if let Some(pictures) = &mut pictures {
            pictures.through(&mut frame);
        }
        sink(frame);
    }));
    // The game waits for the window at its own wait for the screen, where its sound goes on.
    wii_hw::set_field_gate(wii_render::frames_full);

    std::thread::Builder::new().name("guest main".into()).stack_size(MAIN_THREAD_STACK).spawn(move || {
        wii_hw::run_main_thread(dol.entry);
        eprintln!("END: the guest entry point returned");
        wii_render::exit(2);
    })?;
    std::thread::spawn(move || {
        for second in 1.. {
            std::thread::sleep(Duration::from_secs(1));
            eprintln!("[{second:3} s] pictures {} draws {}", FRAMES.load(Ordering::Relaxed), DRAWS.load(Ordering::Relaxed));
            if options.seconds.is_some() {
                wii_render::shoot(data.join(format!("shots/{second:03}.png")));
            }
            if options.seconds == Some(second) {
                wii_hw::finish_saving();
                eprintln!("END: time is up");
                wii_render::exit(0);
            }
        }
    });
    display.run()
}

/// Gets the game ready from the disc image `copy`, or, if it is empty, from the files already there.
fn prepare(copy: &Path, disc: &Path, data: &Path, again: bool) -> AnyResult<()> {
    let code = data.join("code");
    let accepts = |header: &wii_library::prepare::DiscHeader| {
        let version = Version::of(&header.game_id).map_err(|e| e.to_string())?;
        // The library of a version with other code, made or half made: before that version's files go, so that no stop
        // leaves it with this one's.
        if code.exists() && !Version::of_copy(disc).is_ok_and(|before| before.same_code(version)) {
            std::fs::remove_dir_all(&code).map_err(|e| format!("{}: {e}", code.display()))?;
        }
        Ok(())
    };
    let port = wii_library::prepare::Port {
        accepts: &accepts,
        translate: &|game, source| lo12_code::translate::translate(game, source).map(drop),
        profile: Some(&lo12_code::profile),
        stamp: lo12_code::stamp(),
    };
    wii_library::prepare::run(&port, copy, disc, data, again).map_err(|e| e as _)
}

/// The window the program opens with: until the player plays or leaves. From another launcher, or with `--play`, only
/// the set-up, if the game needs it.
fn launcher(options: &Options) -> Result<wii_menu::Leave, String> {
    let data = &options.data;
    let check = wii_menu::Settings::read(&data.join("settings.ini")).is_ok_and(|settings| settings.check_updates);
    if let Some(installed) = places::updatable().filter(|_| check) {
        wii_menu::update::show(wii_menu::update::News {
            update: recomp_update::Update::look(places::releases(), installed, places::VERSION.unwrap_or_default()),
            saves: data.join("nand"),
            backups: data.join("backups"),
        });
    }
    let launcher = wii_menu::Launcher {
        manifest: places::manifest(),
        settings: data.join("settings.ini"),
        data: data.clone(),
        game: options.disc(),
        code: lo12_code::library(&data.join("code")),
        logs: data.join("logs"),
        straight: options.play || std::env::var_os("RECOMPLAUNCHER").is_some(),
    };
    launcher.run()
}

/// The game's window, in front, as the player's settings say.
fn window(settings: &wii_menu::Settings, data: &Path, game_files: PathBuf) -> wii_render::Options {
    use wii_settings::{Vsync, WindowMode};
    wii_render::Options {
        title: "Mario & Sonic at the London 2012 Olympic Games".into(),
        settings: wii_render::Settings {
            aspect: 16.0 / 9.0,
            lines: Some(settings.lines),
            msaa: settings.msaa as u8,
            anisotropy: settings.anisotropy as u8,
            vsync: if settings.vsync { Vsync::On } else { Vsync::Off },
            interpolate: settings.smooth,
            cache_dir: Some(data.join("cache")),
            ..wii_render::example_settings()
        },
        aspect_from_window: false,
        display: wii_settings::DisplaySettings {
            window_mode: if settings.fullscreen { WindowMode::Borderless } else { WindowMode::Windowed },
            width: 1280,
            height: 720,
            ..Default::default()
        },
        validation: false,
        background: false,
        overlay: Default::default(),
        game_files,
        vr: None,
        settings_file: None,
        hd_keys: None,
        hd_pack_built: false,
        texture_pack_files: None,
        menu_host: None,
        hdr_calibration: false,
        early_start: None,
    }
}
