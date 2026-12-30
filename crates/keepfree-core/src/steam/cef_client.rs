//! Heronite-style zero-login Steam desktop client reader.
//!
//! Creates Steam's `.cef-enable-remote-debugging` flag file in the Steam install directory,
//! locates the running `steamwebhelper` DevTools port (`127.0.0.1:<port>`), connects over a
//! lightweight RFC 6455 WebSocket to `SharedJSContext`, and evaluates `appStore.allApps`
//! to read the signed-in user's owned library and exact playtime with zero login and zero API key.

use crate::models::SteamCefAccess;
use crate::steam::SteamGame;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const FLAG_FILE: &str = ".cef-enable-remote-debugging";
const DEFAULT_ADDR: &str = "127.0.0.1:8080";
const SHARED_CONTEXT_TITLES: [&str; 2] = [
    "SharedJSContext",
    "Steam Shared Context presented by Valve\u{2122}",
];
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const EVAL_TIMEOUT: Duration = Duration::from_secs(10);

/// Candidate Steam installation directories on the host machine.
pub fn candidate_steam_roots(configured: &str) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        roots.push(PathBuf::from(trimmed));
    }
    if let Some(home) = dirs::home_dir() {
        for rel in [
            ".local/share/Steam",
            ".steam/steam",
            ".steam/root",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            "snap/steam/common/.local/share/Steam",
        ] {
            let p = home.join(rel);
            if !roots.contains(&p) {
                roots.push(p);
            }
        }
    }
    #[cfg(windows)]
    {
        for p in [
            r"C:\Program Files (x86)\Steam",
            r"C:\Program Files\Steam",
        ] {
            let pb = PathBuf::from(p);
            if !roots.contains(&pb) {
                roots.push(pb);
            }
        }
    }
    roots.into_iter().filter(|p| p.is_dir()).collect()
}

/// Ensure `.cef-enable-remote-debugging` exists in each detected Steam root so the next
/// Steam launch exposes its local debugger.
pub fn ensure_debug_flag(configured: &str) -> bool {
    let roots = candidate_steam_roots(configured);
    let mut created_or_exists = false;
    for root in roots {
        let flag = root.join(FLAG_FILE);
        if flag.exists()
            || std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&flag)
                .is_ok()
        {
            created_or_exists = true;
        }
    }
    created_or_exists
}

/// Remove `.cef-enable-remote-debugging` from all detected Steam roots when the user disables CEF.
pub fn remove_debug_flag(configured: &str) -> bool {
    let roots = candidate_steam_roots(configured);
    let mut removed_any = false;
    for root in roots {
        let flag = root.join(FLAG_FILE);
        if flag.is_file() && std::fs::remove_file(&flag).is_ok() {
            removed_any = true;
        }
    }
    removed_any
}

fn connect_tcp_with_timeout(addr: &str, timeout: Duration) -> Result<TcpStream, String> {
    let sock_addr: SocketAddr = addr
        .parse()
        .map_err(|e| format!("invalid debugger address {}: {}", addr, e))?;
    let stream = TcpStream::connect_timeout(&sock_addr, timeout)
        .map_err(|e| format!("connect {} failed: {}", addr, e))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    Ok(stream)
}
#[derive(Debug, Clone)]
struct RunningWebhelper {
    debugging: bool,
    asked_port: Option<u16>,
    active_port_file: Option<PathBuf>,
}

#[cfg(target_os = "linux")]
fn inspect_running_webhelper() -> Option<RunningWebhelper> {
    let proc_dir = std::fs::read_dir("/proc").ok()?;
    let mut best: Option<RunningWebhelper> = None;

    for entry in proc_dir.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else { continue };
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let cmdline_bytes = match std::fs::read(entry.path().join("cmdline")) {
            Ok(b) if !b.is_empty() => b,
            _ => continue,
        };
        let args: Vec<String> = cmdline_bytes
            .split(|&b| b == 0)
            .filter(|part| !part.is_empty())
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .collect();
        let Some(exe) = args.first() else { continue };
        if !exe.contains("steamwebhelper") {
            continue;
        }

        let mut asked_port = None;
        let mut debugging = false;
        let mut active_port_file = None;

        for arg in &args {
            if let Some(p) = arg.strip_prefix("--remote-debugging-port=") {
                debugging = true;
                if let Ok(port) = p.trim().parse::<u16>() {
                    if port > 0 {
                        asked_port = Some(port);
                    }
                }
            } else if arg == "--remote-debugging-port" {
                debugging = true;
            } else if let Some(dir) = arg
                .strip_prefix("--user-data-dir=")
                .or_else(|| arg.strip_prefix("-cachedir="))
            {
                let clean = dir.trim_matches('"');
                if !clean.is_empty() {
                    let cand = Path::new(clean).join("DevToolsActivePort");
                    if cand.is_file() {
                        active_port_file = Some(cand);
                    }
                }
            }
        }

        let candidate = RunningWebhelper {
            debugging,
            asked_port,
            active_port_file,
        };
        if candidate.debugging || best.is_none() {
            best = Some(candidate);
            if best.as_ref().is_some_and(|w| w.asked_port.is_some()) {
                break;
            }
        }
    }
    best
}

#[cfg(not(target_os = "linux"))]
fn inspect_running_webhelper() -> Option<RunningWebhelper> {
    None
}

fn read_port_file(path: &Path) -> Option<u16> {
    std::fs::read_to_string(path)
        .ok()?
        .lines()
        .next()?
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|&p| p != 0)
}

fn find_devtools_port_on_disk(roots: &[PathBuf]) -> Option<u16> {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for root in roots {
        for rel in [
            "config/htmlcache/DevToolsActivePort",
            "htmlcache/DevToolsActivePort",
        ] {
            let p = root.join(rel);
            if let Ok(meta) = std::fs::metadata(&p) {
                if let Ok(modified) = meta.modified() {
                    files.push((modified, p));
                }
            }
        }
    }
    files.sort_by_key(|(m, _)| std::cmp::Reverse(*m));
    files.into_iter().find_map(|(_, p)| read_port_file(&p))
}

fn candidate_addr(configured: &str, helper: Option<&RunningWebhelper>) -> String {
    if let Some(w) = helper {
        if let Some(p) = w.asked_port {
            return format!("127.0.0.1:{}", p);
        }
        if let Some(ref f) = w.active_port_file {
            if let Some(p) = read_port_file(f) {
                return format!("127.0.0.1:{}", p);
            }
        }
    }
    let roots = candidate_steam_roots(configured);
    if let Some(p) = find_devtools_port_on_disk(&roots) {
        return format!("127.0.0.1:{}", p);
    }
    DEFAULT_ADDR.to_string()
}

fn http_get_json(addr: &str, path: &str, timeout: Duration) -> Result<Value, String> {
    let mut stream = connect_tcp_with_timeout(addr, timeout)?;

    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        path, addr
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("write failed: {}", e))?;

    // Steam's Chromium DevTools HTTP server ignores `Connection: close` and keeps the
    // socket open after writing `Content-Length` bytes, so read headers + exact length.
    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|e| format!("read status failed: {}", e))?;
    if !status_line.contains(" 200 ") {
        return Err(format!("debugger returned {}", status_line.trim()));
    }

    let mut content_length: Option<usize> = None;
    loop {
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| format!("read header failed: {}", e))?;
        if line == "\r\n" || line == "\n" || line.is_empty() {
            break;
        }
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                if let Ok(len) = val.trim().parse::<usize>() {
                    content_length = Some(len);
                }
            }
        }
    }

    let body = if let Some(len) = content_length {
        if len > 16 * 1024 * 1024 {
            return Err(format!("debugger response too large ({} bytes)", len));
        }
        let mut buf = vec![0u8; len];
        reader
            .read_exact(&mut buf)
            .map_err(|e| format!("read body failed: {}", e))?;
        String::from_utf8(buf).map_err(|e| format!("invalid UTF-8 from debugger: {}", e))?
    } else {
        const MAX_BODY: u64 = 16 * 1024 * 1024;
        let mut buf = String::new();
        reader
            .take(MAX_BODY + 1)
            .read_to_string(&mut buf)
            .map_err(|e| format!("read failed: {}", e))?;
        if buf.len() as u64 > MAX_BODY {
            return Err("debugger response exceeded 16 MiB limit".to_string());
        }
        buf
    };

    serde_json::from_str(body.trim())
        .map_err(|e| format!("invalid debugger JSON on {}: {}", path, e))
}

fn find_shared_context_ws_path(addr: &str) -> Result<String, String> {
    let targets = http_get_json(addr, "/json", PROBE_TIMEOUT)?;
    let list = targets
        .as_array()
        .ok_or_else(|| "Steam debugger /json did not return an array".to_string())?;
    fn target_title(t: &Value) -> &str {
        t.get("title").and_then(Value::as_str).unwrap_or_default()
    }
    let ws_url = SHARED_CONTEXT_TITLES
        .iter()
        .find_map(|want| list.iter().find(|t| target_title(t) == *want))
        .and_then(|t| t.get("webSocketDebuggerUrl"))
        .and_then(Value::as_str)
        .ok_or_else(|| "Steam SharedJSContext target not ready yet".to_string())?;
    let rest = ws_url
        .strip_prefix("ws://")
        .ok_or_else(|| format!("unexpected websocket URL {}", ws_url))?;
    Ok(rest
        .find('/')
        .map(|i| rest[i..].to_string())
        .unwrap_or_else(|| "/".to_string()))
}

struct SimpleWebSocket {
    reader: BufReader<TcpStream>,
}

impl SimpleWebSocket {
    fn connect(addr: &str, path: &str, timeout: Duration) -> Result<Self, String> {
        let mut stream = connect_tcp_with_timeout(addr, timeout)
            .map_err(|e| format!("WebSocket {}", e))?;

        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).map_err(|e| format!("rng failed: {}", e))?;
        let key = B64.encode(nonce);

        let req = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
            path, addr, key
        );
        stream
            .write_all(req.as_bytes())
            .map_err(|e| format!("WebSocket handshake write failed: {}", e))?;

        let mut reader = BufReader::new(stream);
        let mut status = String::new();
        reader
            .read_line(&mut status)
            .map_err(|e| format!("WebSocket handshake read failed: {}", e))?;
        if !status.contains(" 101 ") {
            return Err(format!("WebSocket handshake refused: {}", status.trim()));
        }

        let mut expected_hash = Sha1::new();
        expected_hash.update(key.as_bytes());
        expected_hash.update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
        let expected_accept = B64.encode(expected_hash.finalize());
        let mut saw_accept = false;

        loop {
            let mut line = String::new();
            reader
                .read_line(&mut line)
                .map_err(|e| format!("WebSocket header read failed: {}", e))?;
            if line == "\r\n" || line.is_empty() {
                break;
            }
            if let Some((name, val)) = line.split_once(':') {
                if name.trim().eq_ignore_ascii_case("sec-websocket-accept")
                    && val.trim() == expected_accept
                {
                    saw_accept = true;
                }
            }
        }
        if !saw_accept {
            return Err("WebSocket handshake missing valid Sec-WebSocket-Accept".to_string());
        }

        Ok(Self { reader })
    }

    fn send_text(&mut self, text: &str) -> Result<(), String> {
        let payload = text.as_bytes();
        let mut mask = [0u8; 4];
        getrandom::fill(&mut mask).map_err(|e| format!("rng failed: {}", e))?;

        let mut frame = Vec::with_capacity(payload.len() + 14);
        frame.push(0x81); // FIN + Text
        if payload.len() < 126 {
            frame.push(0x80 | (payload.len() as u8));
        } else if payload.len() <= u16::MAX as usize {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(payload.len() as u64).to_be_bytes());
        }
        frame.extend_from_slice(&mask);
        for (i, &b) in payload.iter().enumerate() {
            frame.push(b ^ mask[i % 4]);
        }

        self.reader
            .get_mut()
            .write_all(&frame)
            .map_err(|e| format!("WebSocket send failed: {}", e))
    }

    fn recv_text(&mut self) -> Result<String, String> {
        let mut msg = Vec::new();
        loop {
            let mut hdr = [0u8; 2];
            self.reader
                .read_exact(&mut hdr)
                .map_err(|e| format!("WebSocket read header failed: {}", e))?;
            let fin = (hdr[0] & 0x80) != 0;
            let opcode = hdr[0] & 0x0f;
            let masked = (hdr[1] & 0x80) != 0;
            let mut len = (hdr[1] & 0x7f) as u64;
            if len == 126 {
                let mut ext = [0u8; 2];
                self.reader
                    .read_exact(&mut ext)
                    .map_err(|e| format!("WebSocket len16 failed: {}", e))?;
                len = u16::from_be_bytes(ext) as u64;
            } else if len == 127 {
                let mut ext = [0u8; 8];
                self.reader
                    .read_exact(&mut ext)
                    .map_err(|e| format!("WebSocket len64 failed: {}", e))?;
                len = u64::from_be_bytes(ext);
            }
            if len > 32 * 1024 * 1024 {
                return Err(format!("WebSocket frame too large ({} bytes)", len));
            }
            let mask = if masked {
                let mut m = [0u8; 4];
                self.reader
                    .read_exact(&mut m)
                    .map_err(|e| format!("WebSocket mask read failed: {}", e))?;
                Some(m)
            } else {
                None
            };

            let mut data = vec![0u8; len as usize];
            self.reader
                .read_exact(&mut data)
                .map_err(|e| format!("WebSocket payload read failed: {}", e))?;
            if let Some(m) = mask {
                for (i, b) in data.iter_mut().enumerate() {
                    *b ^= m[i % 4];
                }
            }

            match opcode {
                0x8 => return Err("WebSocket closed by Steam".to_string()),
                0x9 => {
                    // Pong
                    let _ = self.reader.get_mut().write_all(&[0x8a, 0x80, 0, 0, 0, 0]);
                }
                0x0 | 0x1 => {
                    if msg.len().saturating_add(data.len()) > 32 * 1024 * 1024 {
                        return Err("WebSocket message exceeded 32 MiB limit".to_string());
                    }
                    msg.extend_from_slice(&data);
                    if fin {
                        return String::from_utf8(msg)
                            .map_err(|e| format!("WebSocket UTF-8 error: {}", e));
                    }
                }
                _ => {}
            }
        }
    }
}

/// Reusable CDP WebSocket session to Steam's `SharedJSContext` for batch achievement scans.
pub struct CefSession {
    ws: SimpleWebSocket,
    next_id: u64,
}

impl CefSession {
    pub fn connect(addr: &str) -> Result<Self, String> {
        let path = find_shared_context_ws_path(addr)?;
        let ws = SimpleWebSocket::connect(addr, &path, EVAL_TIMEOUT)?;
        Ok(Self { ws, next_id: 1 })
    }

    fn eval_js(&mut self, expression: &str) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let cmd = json!({
            "id": id,
            "method": "Runtime.evaluate",
            "params": {
                "expression": expression,
                "awaitPromise": true,
                "returnByValue": true
            }
        });
        self.ws.send_text(&cmd.to_string())?;

        for _ in 0..64 {
            let raw = self.ws.recv_text()?;
            let doc: Value = serde_json::from_str(&raw)
                .map_err(|e| format!("Invalid CDP reply JSON: {}", e))?;
            if doc.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(err) = doc.get("error") {
                return Err(format!("Steam CDP error: {}", err));
            }
            let result = doc.get("result").and_then(|r| r.get("result"));
            if let Some(exc) = doc.get("result").and_then(|r| r.get("exceptionDetails")) {
                return Err(format!("Steam JS exception: {}", exc));
            }
            return Ok(result
                .and_then(|r| r.get("value"))
                .cloned()
                .unwrap_or(Value::Null));
        }

        Err("Timed out waiting for Steam SharedJSContext reply".to_string())
    }

    pub fn read_achievements(&mut self, appid: u32) -> Result<Vec<CefAchievementRaw>, String> {
        let script = build_achievements_script(appid);
        let val = self.eval_js(&script)?;
        parse_cef_achievements_value(appid, &val)
    }
}

fn eval_js(addr: &str, expression: &str) -> Result<Value, String> {
    let mut session = CefSession::connect(addr)?;
    session.eval_js(expression)
}

/// Check whether the local Steam client debugger is accessible right now (read-only; never creates flag files).
pub fn check_access(configured_steam_path: &str) -> SteamCefAccess {
    let roots = candidate_steam_roots(configured_steam_path);
    let helper = inspect_running_webhelper();
    let addr = candidate_addr(configured_steam_path, helper.as_ref());

    match http_get_json(&addr, "/json/version", PROBE_TIMEOUT) {
        Ok(ver)
            if ver.get("Browser").is_some() || ver.get("webSocketDebuggerUrl").is_some() =>
        {
            match eval_js(
                &addr,
                "(typeof appStore === 'object' && appStore && (typeof appStore.m_bIsInitialized === 'boolean' ? appStore.m_bIsInitialized : appStore.allApps.length > 0))",
            ) {
                Ok(Value::Bool(true)) => SteamCefAccess::Ready { addr },
                Ok(_) => SteamCefAccess::Starting {
                    detail: "Steam is still loading its library.".to_string(),
                },
                Err(e) => SteamCefAccess::Starting { detail: e },
            }
        }
        Ok(_) => SteamCefAccess::PortTaken {
            detail: format!("Another program is answering on {}", addr),
        },
        Err(e) => match helper {
            Some(w) if !w.debugging => SteamCefAccess::NeedsRestart,
            Some(_) => SteamCefAccess::Starting { detail: e },
            None if roots.is_empty() => SteamCefAccess::NotInstalled,
            None => SteamCefAccess::Closed,
        },
    }
}

/// Read the signed-in user's owned Steam games (plus exact playtime) directly from the running Steam client.
pub fn read_owned_games_from_cef(configured_steam_path: &str) -> Result<Vec<SteamGame>, String> {
    let addr = match check_access(configured_steam_path) {
        SteamCefAccess::Ready { addr } => addr,
        other => return Err(other.label().to_string()),
    };

    let script = r#"(() => {
      if (typeof appStore !== 'object' || !appStore || !Array.isArray(appStore.allApps)) return null;
      const games = appStore.allApps.filter((a) =>
        a && a.app_type === 1 &&
        (typeof a.BIsShortcut !== 'function' || !a.BIsShortcut()) &&
        (typeof a.BIsDemo !== 'function' || !a.BIsDemo()) &&
        (typeof a.BIsOwned === 'function' ? a.BIsOwned() : true) &&
        !a.owner_account_id
      );
      return games.map((a) => ({
        appId: Number(a.appid) || 0,
        name: String(a.display_name ?? '').trim(),
        minutes: Number(a.minutes_playtime_forever ?? 0) || 0,
        releaseTs: Number(a.rt_original_release_date || a.rt_steam_release_date || 0) || 0,
      })).filter((g) => g.appId > 0 && g.name.length > 0);
    })()"#;

    let val = eval_js(&addr, script)?;
    let arr = val
        .as_array()
        .ok_or_else(|| "Steam client did not return its appStore library yet.".to_string())?;

    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(appid) = item.get("appId").and_then(Value::as_u64).map(|n| n as u32) else {
            continue;
        };
        let Some(title) = item
            .get("name")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let lower = title.to_ascii_lowercase();
        if lower.contains("test server")
            || lower.contains("playtest")
            || lower.contains("benchmark")
            || lower.contains("public test")
            || lower.contains("soundtrack")
            || lower.starts_with("proton ")
            || lower.starts_with("steam linux runtime")
        {
            continue;
        }
        let playtime_minutes = item
            .get("minutes")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32;
        let release_year = item
            .get("releaseTs")
            .and_then(Value::as_i64)
            .filter(|&ts| ts > 100_000)
            .and_then(|ts| chrono::DateTime::from_timestamp(ts, 0))
            .map(|dt| chrono::Datelike::year(&dt));

        out.push(SteamGame {
            appid,
            title,
            owned_on_steam: true,
            on_wishlist: false,
            playtime_minutes,
            release_year,
            source: "steam_cef_client".to_string(),
        });
    }

    Ok(out)
}

#[derive(Debug, Clone)]
pub struct CefAchievementRaw {
    pub key: String,
    pub name: String,
    pub description: String,
    pub hidden: bool,
    pub unlocked: bool,
    pub unlocked_at: Option<i64>,
    pub rarity_pct: Option<f32>,
    pub icon_unlocked_url: Option<String>,
    pub icon_locked_url: Option<String>,
}

pub(crate) fn normalize_steam_icon_url(appid: u32, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Rewrite Steam desktop client loopback URLs:
    // https://steamloopback.host/clientassets/achievements/<appid>/<hash>.jpg
    // -> https://shared.fastly.steamstatic.com/community_assets/images/apps/<appid>/<hash>.jpg
    if let Some(idx) = trimmed.find("steamloopback.host/") {
        let path = &trimmed[idx + "steamloopback.host/".len()..];
        let filename = path.rsplit('/').next().unwrap_or("").trim();
        if !filename.is_empty() {
            return Some(format!(
                "https://shared.fastly.steamstatic.com/community_assets/images/apps/{}/{}",
                appid, filename
            ));
        }
        return None;
    }
    if trimmed.starts_with("https://") {
        return Some(trimmed.to_string());
    }
    if let Some(rest) = trimmed.strip_prefix("http://") {
        return Some(format!("https://{}", rest));
    }
    let filename = trimmed.trim_start_matches('/');
    Some(format!(
        "https://shared.fastly.steamstatic.com/community_assets/images/apps/{}/{}",
        appid, filename
    ))
}

fn build_achievements_script(appid: u32) -> String {
    format!(
        r#"(async () => {{
      if (typeof SteamClient !== 'object' || !SteamClient || !SteamClient.Apps || typeof SteamClient.Apps.GetMyAchievementsForApp !== 'function') {{
        return {{ ok: false, reason: 'unavailable' }};
      }}
      try {{
        const res = await SteamClient.Apps.GetMyAchievementsForApp("{appid}");
        if (!res) return {{ ok: false, reason: 'empty' }};
        const data = res.data || res;
        const list = Array.isArray(data.rgAchievements)
          ? data.rgAchievements
          : (Array.isArray(data.achievements) ? data.achievements : []);
        // EResult::Fail (2) or EResult::NoMatch (42) with no achievements means this app has no achievements
        if ((res.result === 2 || res.result === 42) && list.length === 0) {{
          return {{ ok: true, items: [] }};
        }}
        if (typeof res.result === 'number' && res.result !== 1 && list.length === 0) {{
          return {{ ok: false, reason: 'result_' + res.result }};
        }}
        return {{
          ok: true,
          items: list.map((a) => ({{
            key: String(a.strID ?? a.strName ?? a.id ?? '').trim(),
            name: String(a.strName ?? a.strID ?? '').trim(),
            desc: String(a.strDescription ?? '').trim(),
            hidden: Boolean(a.bHidden),
            unlocked: Boolean(a.bAchieved),
            unlockTime: Number(a.rtUnlocked ?? 0) || 0,
            rarity: typeof a.flAchieved === 'number' && a.flAchieved > 0 ? a.flAchieved : null,
            icon: String(a.strImage ?? '').trim(),
            iconLocked: String(a.strImageLocked ?? a.strImage ?? '').trim(),
          }})),
        }};
      }} catch (e) {{
        return {{ ok: false, reason: String(e) }};
      }}
    }})()"#
    )
}

fn parse_cef_achievements_value(appid: u32, val: &Value) -> Result<Vec<CefAchievementRaw>, String> {
    if val.get("ok").and_then(Value::as_bool) != Some(true) {
        let reason = val
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        return Err(format!("Steam CEF achievements unavailable ({})", reason));
    }

    let arr = val
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let key = item
            .get("key")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if key.is_empty() {
            continue;
        }
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&key)
            .to_string();
        let description = item
            .get("desc")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let hidden = item.get("hidden").and_then(Value::as_bool).unwrap_or(false);
        let unlocked = item
            .get("unlocked")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let unlocked_at = item
            .get("unlockTime")
            .and_then(Value::as_i64)
            .filter(|&ts| ts > 0 && unlocked);
        let rarity_pct = item
            .get("rarity")
            .and_then(Value::as_f64)
            .filter(|&r| r > 0.0)
            .map(|r| r.clamp(0.0, 100.0) as f32);
        let icon_unlocked_url = item
            .get("icon")
            .and_then(Value::as_str)
            .and_then(|s| normalize_steam_icon_url(appid, s));
        let icon_locked_url = item
            .get("iconLocked")
            .and_then(Value::as_str)
            .and_then(|s| normalize_steam_icon_url(appid, s));

        out.push(CefAchievementRaw {
            key,
            name,
            description,
            hidden,
            unlocked,
            unlocked_at,
            rarity_pct,
            icon_unlocked_url,
            icon_locked_url,
        });
    }

    Ok(out)
}

/// Read a single game's achievements directly from an already-verified Steam CEF address.
/// Works with zero API key and even when the user's Steam profile is private.
pub fn read_achievements_from_cef_at_addr(
    addr: &str,
    appid: u32,
) -> Result<Vec<CefAchievementRaw>, String> {
    let mut session = CefSession::connect(addr)?;
    session.read_achievements(appid)
}

/// Read a single game's achievements directly from the running Steam desktop client via CEF.
pub fn read_achievements_from_cef(
    configured_steam_path: &str,
    appid: u32,
) -> Result<Vec<CefAchievementRaw>, String> {
    let addr = match check_access(configured_steam_path) {
        SteamCefAccess::Ready { addr } => addr,
        other => return Err(other.label().to_string()),
    };
    read_achievements_from_cef_at_addr(&addr, appid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_steam_loopback_icon_url() {
        assert_eq!(
            normalize_steam_icon_url(
                108710,
                "https://steamloopback.host/clientassets/achievements/108710/abc123.jpg"
            )
            .as_deref(),
            Some("https://shared.fastly.steamstatic.com/community_assets/images/apps/108710/abc123.jpg")
        );
        assert_eq!(
            normalize_steam_icon_url(367520, "iconhash.jpg").as_deref(),
            Some("https://shared.fastly.steamstatic.com/community_assets/images/apps/367520/iconhash.jpg")
        );
    }
}
