#![cfg_attr(windows, windows_subsystem = "windows")]
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
#[cfg(windows)]
use std::{os::windows::process::CommandExt, process::Command};

fn id(s: &str) -> bool {
    matches!(s.len(), 12 | 14) && s.bytes().all(|b| b.is_ascii_alphanumeric())
}
fn arguments(op: &str, q: &str) -> Option<Vec<String>> {
    let mut a = match op {
        "search"
            if !q.is_empty()
                && q.len() <= 100
                && !q.starts_with('-')
                && !q.chars().any(char::is_control) =>
        {
            vec!["search", "--query", q]
        }
        "list" => vec!["list"],
        "updates" => vec!["list", "--upgrade-available"],
        "show" | "install" | "upgrade" if id(q) => vec![op, "--id", q, "--exact"],
        _ => return None,
    };
    a.extend(["--source", "msstore", "--disable-interactivity"]);
    Some(a.iter().map(|x| x.to_string()).collect())
}
#[cfg(windows)]
fn confirm(op: &str, q: &str) -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(h: isize, t: *const u16, c: *const u16, f: u32) -> i32;
    }
    let msg=format!("Confermi il comando winget {op} per {q} da Microsoft Store?\nVerifica l’ID nella scheda prima di continuare.\0").encode_utf16().collect::<Vec<_>>();
    let title = "Vetrina\0".encode_utf16().collect::<Vec<_>>();
    unsafe { MessageBoxW(0, msg.as_ptr(), title.as_ptr(), 0x10000 | 0x124) == 6 }
}
fn run(op: &str, q: &str) -> Result<String, String> {
    let args = arguments(op, q).ok_or("Richiesta non valida")?;
    #[cfg(not(windows))]
    {
        let _ = args;
        Err("WinGet richiede Windows. Puoi usare la selezione locale e le schede web.".into())
    }
    #[cfg(windows)]
    {
        if matches!(op, "install" | "upgrade") && !confirm(op, q) {
            return Err("Operazione annullata.".into());
        }
        let exe = std::path::PathBuf::from(
            std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA assente")?,
        )
        .join(r"Microsoft\WindowsApps\winget.exe");
        let out=Command::new(exe).creation_flags(0x08000000).args(args).output().map_err(|e|format!("WinGet non disponibile. Installa o aggiorna Programma di installazione app. {e}"))?;
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        if out.status.success() {
            Ok(text)
        } else {
            Err(format!("WinGet {:?}\n{}", out.status.code(), text))
        }
    }
}
fn reply(mut s: TcpStream, status: &str, mime: &str, data: &str) {
    let _=write!(s,"HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src https://store-images.s-microsoft.com; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'\r\n\r\n{data}",data.len());
}
struct Session {
    host: String,
    key: String,
    last: Mutex<Instant>,
    busy: Mutex<()>,
}
fn serve(s: TcpStream, state: &Session) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(4)))?;
    let mut r = BufReader::new((&s).take(16384));
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut fields = line.split_whitespace();
    let method = fields.next();
    let path = fields.next().unwrap_or("");
    let mut host = false;
    let mut key = false;
    let mut origin = false;
    let mut size = 0;
    loop {
        let mut header = String::new();
        if r.read_line(&mut header)? == 0 {
            return Ok(());
        }
        if header == "\r\n" {
            break;
        }
        if let Some((k, v)) = header.split_once(':') {
            let v = v.trim();
            match k.to_ascii_lowercase().as_str() {
                "host" => host = v == state.host,
                "origin" => origin = v == format!("http://{}", state.host),
                "x-vetrina" => key = v == state.key,
                "content-length" => size = v.parse().unwrap_or(999),
                _ => {}
            }
        }
    }
    if !host {
        return Ok(());
    }
    if method == Some("GET") && path == "/" {
        reply(s, "200 OK", "text/html", include_str!("app.html"));
        return Ok(());
    }
    if method != Some("POST") || !key || !origin || size > 128 {
        reply(s, "403 Forbidden", "text/plain", "Accesso negato");
        return Ok(());
    }
    let mut data = vec![0; size];
    r.read_exact(&mut data)?;
    let q = String::from_utf8_lossy(&data);
    *state.last.lock().unwrap() = Instant::now();
    if path == "/ping" {
        reply(s, "200 OK", "text/plain", "ok");
        return Ok(());
    }
    let Ok(_guard) = state.busy.try_lock() else {
        reply(
            s,
            "409 Conflict",
            "text/plain",
            "Attendi il completamento del comando in corso.",
        );
        return Ok(());
    };
    let result = run(path.trim_start_matches('/'), q.trim());
    *state.last.lock().unwrap() = Instant::now();
    match result {
        Ok(t) => reply(s, "200 OK", "text/plain", &t),
        Err(t) => reply(s, "400 Bad Request", "text/plain", &t),
    }
    Ok(())
}
fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let host = listener.local_addr()?.to_string();
    use std::hash::{BuildHasher, RandomState};
    let key = format!(
        "{:016x}{:016x}",
        RandomState::new().hash_one(1),
        RandomState::new().hash_one(2)
    );
    let url = format!("http://{host}/#{key}");
    let state = Arc::new(Session {
        host,
        key,
        last: Mutex::new(Instant::now()),
        busy: Mutex::new(()),
    });
    #[cfg(windows)]
    {
        let edge = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
            .iter()
            .filter_map(std::env::var_os)
            .map(|p| std::path::PathBuf::from(p).join(r"Microsoft\Edge\Application\msedge.exe"))
            .find(|p| p.exists());
        if edge.is_none_or(|p| Command::new(p).arg(format!("--app={url}")).spawn().is_err()) {
            let sys = std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into());
            Command::new(std::path::PathBuf::from(sys).join("explorer.exe"))
                .arg(&url)
                .spawn()?;
        }
    }
    #[cfg(not(windows))]
    println!("{url}");
    let clock = state.clone();
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(10));
        if clock.busy.try_lock().is_ok() && clock.last.lock().unwrap().elapsed().as_secs() > 150 {
            std::process::exit(0)
        }
    });
    for stream in listener.incoming().flatten() {
        let shared = state.clone();
        thread::spawn(move || {
            let _ = serve(stream, &shared);
        });
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricted() {
        for v in ["", "..", "--all", "a & calc.exe", "9N0DX20HK701 /S"] {
            assert!(arguments("install", v).is_none())
        }
        assert!(arguments("uninstall", "9N0DX20HK701").is_none());
    }
    #[test]
    fn exact() {
        assert_eq!(
            arguments("upgrade", "XPDC2RH70K22MN").unwrap(),
            [
                "upgrade",
                "--id",
                "XPDC2RH70K22MN",
                "--exact",
                "--source",
                "msstore",
                "--disable-interactivity"
            ]
        )
    }
    #[test]
    fn query() {
        assert_eq!(
            arguments("search", "Visual Studio").unwrap()[2],
            "Visual Studio"
        );
        assert!(arguments("search", "--help").is_none())
    }
}
