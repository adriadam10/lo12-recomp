//! What is fetched from the internet: the compiler, when the game is prepared, and the program's own update. The game
//! itself connects to nothing.

use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use ureq::Agent;
use ureq::tls::TlsConfig;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Tries at a file before giving up; each goes on from where the last one was cut.
const TRIES: u32 = 5;

fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        // (Its successor needs more than a C compiler to build on Windows.)
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let tls = TlsConfig::builder().unversioned_rustls_crypto_provider(Arc::new(provider)).build();
        // No limit for the whole: a slow line may need long. Only for the silences.
        let wait = Some(Duration::from_secs(30));
        Agent::new_with_config(Agent::config_builder().tls_config(tls).timeout_connect(wait).timeout_recv_response(wait).timeout_per_read(wait).build())
    })
}

/// A short text from the internet, asked for once, with little patience: nothing waits for it.
pub fn text(url: &str) -> Result<String> {
    let request = agent().get(url).config().timeout_global(Some(Duration::from_secs(10))).build();
    Ok(request.header("User-Agent", "lo12-recomp").call()?.body_mut().read_to_string()?)
}

/// Downloads `url` to `file`, checked against its SHA-256. What an earlier try left in `file` with `.part` is kept and
/// gone on from. `progress` is told the bytes there are so far.
pub fn fetch(url: &str, sha256: &str, file: &Path, progress: &dyn Fn(u64)) -> Result<()> {
    let part = file.with_added_extension("part");
    let mut tries = 1;
    loop {
        match go_on(url, &part, progress) {
            Ok(()) => break,
            Err(e) if tries == TRIES => return Err(format!("{url}: {e}").into()),
            Err(_) => std::thread::sleep(Duration::from_secs(1 << tries)),
        }
        tries += 1;
    }
    let found = sha256_of(&part)?;
    if found != sha256 {
        // Not gone on from again: what is wrong may be anywhere in it.
        std::fs::remove_file(&part)?;
        return Err(format!("{url}: what came is not the file expected (SHA-256 {found}); try again").into());
    }
    Ok(std::fs::rename(&part, file)?)
}

fn go_on(url: &str, part: &Path, progress: &dyn Fn(u64)) -> Result<()> {
    let mut have = part.metadata().map_or(0, |m| m.len());
    let mut request = agent().get(url).header("User-Agent", "lo12-recomp");
    if have > 0 {
        request = request.header("Range", format!("bytes={have}-"));
    }
    let answer = match request.call() {
        // Nothing left after what there is: whether it is right, its SHA-256 says.
        Err(ureq::Error::StatusCode(416)) => return Ok(()),
        answer => answer?,
    };
    // A server that does not go on from a point sends it all again.
    let goes_on = answer.status().as_u16() == 206;
    if !goes_on {
        have = 0;
    }
    let mut out = OpenOptions::new().create(true).write(true).append(goes_on).truncate(!goes_on).open(part)?;
    let mut from = answer.into_body().into_reader();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = from.read(&mut buffer)?;
        if read == 0 {
            return Ok(());
        }
        out.write_all(&buffer[..read])?;
        have += read as u64;
        progress(have);
    }
}

pub fn sha256_of(file: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    let mut file = File::open(file)?;
    let mut buffer = vec![0; 1 << 16];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()),
            read => hash.update(&buffer[..read]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    /// Serves `body` on this machine, answering `Range`, and cuts the first answer after `cut` bytes.
    fn serve(body: &'static [u8], cut: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for (i, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                let (mut from, mut ranged) = (0, false);
                for line in BufReader::new(stream.try_clone().unwrap()).lines() {
                    let line = line.unwrap().to_lowercase();
                    if let Some(range) = line.strip_prefix("range: bytes=") {
                        (from, ranged) = (range.trim_end_matches('-').parse().unwrap(), true);
                    }
                    if line.is_empty() {
                        break;
                    }
                }
                let rest = &body[from..];
                let status = if ranged { "206 Partial Content" } else { "200 OK" };
                write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", rest.len()).unwrap();
                stream.write_all(if i == 0 { &rest[..cut] } else { rest }).unwrap();
            }
        });
        url
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("lo12-download-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_download_cut_short_goes_on_and_is_checked() {
        let (folder, body) = (folder("cut"), b"0123456789" as &[u8]);
        let file = folder.join("file");
        let sha = "84d89877f0d4041efb6bf91a16f0248f2fd573e6af05c19f96bedb9f882f7882";
        fetch(&serve(body, 4), sha, &file, &|_| ()).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), body);

        let other = folder.join("other");
        assert!(fetch(&serve(body, 10), &"0".repeat(64), &other, &|_| ()).is_err());
        assert!(!other.exists() && !other.with_added_extension("part").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
