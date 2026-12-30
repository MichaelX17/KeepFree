//! KeepFree isolated store login window (modeled after Heronite's `heronite-epic-login`).
//!
//! Kept out of the main `keepfree` binary so the egui/eframe app has zero WebKitGTK / WebView2
//! dependencies and zero idle browser-engine memory overhead.

#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#![cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]

use url::Url;

/// Exit status when the user closes the window before credentials arrived.
const EXIT_CLOSED: i32 = 4;
/// Exit status on Windows when the WebView2 runtime is not installed.
#[cfg(windows)]
const EXIT_NO_WEBVIEW: i32 = 5;

const GOG_LOGIN_URL: &str = "https://auth.gog.com/auth?client_id=46899977096215655&redirect_uri=https%3A%2F%2Fembed.gog.com%2Fon_login_success%3Forigin%3Dclient&response_type=code&layout=galaxy";
const STEAM_LOGIN_URL: &str =
    "https://store.steampowered.com/login/?redir=dynamicstore%2Fuserdata%2F";
const STEAM_COOKIES_URL: &str = "https://store.steampowered.com/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Store {
    Gog,
    Steam,
}

impl Store {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "gog" => Some(Self::Gog),
            "steam" => Some(Self::Steam),
            _ => None,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Gog => "Sign in to GOG — KeepFree",
            Self::Steam => "Sign in to Steam — KeepFree",
        }
    }

    fn default_url(self) -> &'static str {
        match self {
            Self::Gog => GOG_LOGIN_URL,
            Self::Steam => STEAM_LOGIN_URL,
        }
    }

    fn default_size(self) -> (i32, i32) {
        match self {
            Self::Gog => (520, 720),
            Self::Steam => (940, 740),
        }
    }

    /// Extract GOG authorization code from redirect URL.
    fn gog_code_from_url(url: &str) -> Option<String> {
        let parsed = Url::parse(url).ok()?;
        let host_ok = parsed.host_str() == Some("embed.gog.com")
            && parsed.path().starts_with("/on_login_success");
        if !host_ok {
            return None;
        }
        parsed
            .query_pairs()
            .find(|(k, _)| k == "code")
            .map(|(_, v)| v.into_owned())
            .filter(|c| !c.is_empty())
    }

    /// Whether the Steam window has finished navigating away from `/login` onto `steampowered.com`.
    fn is_steam_logged_in_url(url: &str) -> bool {
        let Ok(parsed) = Url::parse(url) else {
            return false;
        };
        let host = parsed.host_str().unwrap_or("");
        parsed.scheme() == "https"
            && (host == "steampowered.com" || host.ends_with(".steampowered.com"))
            && !parsed.path().starts_with("/login")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LaunchConfig {
    store: Store,
    url: String,
    smoke: bool,
}

fn parse_args(args: &[String]) -> Result<LaunchConfig, String> {
    let mut store = Store::Gog;
    let mut url: Option<String> = None;
    let mut smoke = false;

    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--store" => {
                let val = it.next().ok_or("--store requires a value (gog or steam)")?;
                store = Store::parse(val).ok_or_else(|| format!("unknown store: {val}"))?;
            }
            "--url" => {
                let val = it.next().ok_or("--url requires a value")?;
                let parsed = Url::parse(val).map_err(|e| format!("invalid --url: {e}"))?;
                let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
                let allowed_host = host == "gog.com"
                    || host.ends_with(".gog.com")
                    || host == "steampowered.com"
                    || host.ends_with(".steampowered.com")
                    || host == "steamcommunity.com"
                    || host.ends_with(".steamcommunity.com");
                if parsed.scheme() != "https" || !allowed_host {
                    return Err("--url must be an https:// Steam or GOG URL".into());
                }
                url = Some(val.clone());
            }
            "--smoke" => smoke = true,
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    Ok(LaunchConfig {
        store,
        url: url.unwrap_or_else(|| store.default_url().to_string()),
        smoke,
    })
}

fn extract_steam_id_from_cookie(cookie_val: &str) -> Option<String> {
    let decoded = urlencoding::decode(cookie_val)
        .map(|c| c.into_owned())
        .unwrap_or_else(|_| cookie_val.to_string());
    let prefix = decoded.split("||").next().unwrap_or("").trim();
    if prefix.len() == 17 && prefix.chars().all(|c| c.is_ascii_digit()) {
        Some(prefix.to_string())
    } else {
        None
    }
}

fn format_steam_payload<'a>(
    cookies: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Option<String> {
    let mut steam_id: Option<String> = None;
    let mut pairs: Vec<String> = Vec::new();
    let mut has_login_cookie = false;

    for (name, value) in cookies {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        if name == "steamLoginSecure" {
            has_login_cookie = true;
            steam_id = extract_steam_id_from_cookie(trimmed);
            pairs.push(format!("{name}={trimmed}"));
        } else if name == "sessionid" {
            pairs.push(format!("{name}={trimmed}"));
        }
    }

    if !has_login_cookie {
        return None;
    }

    Some(
        serde_json::json!({
            "steamId": steam_id,
            "cookies": pairs.join("; "),
        })
        .to_string(),
    )
}

#[cfg(target_os = "linux")]
fn main() {
    use std::cell::RefCell;
    use std::io::Write;
    use std::rc::Rc;
    use std::sync::mpsc;
    use std::time::Duration;

    use gtk::glib;
    use gtk::prelude::*;
    use wry::{PageLoadEvent, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let config = match parse_args(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };

    // Match Heronite's NVIDIA/Wayland workaround: avoid WebKitGTK DMA-BUF protocol 71 crashes.
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    glib::set_prgname(Some("keepfree-login"));
    glib::set_application_name(config.store.title());
    if gtk::init().is_err() {
        eprintln!("could not initialise GTK (no display?)");
        std::process::exit(2);
    }

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(config.store.title());
    let (w, h) = config.store.default_size();
    window.set_default_size(w, h);
    window.connect_delete_event(|_, _| {
        std::process::exit(EXIT_CLOSED);
    });

    let (tx, rx) = mpsc::channel::<String>();
    let tx_nav = tx.clone();
    let tx_load = tx.clone();
    let tx_popup = tx.clone();
    let store = config.store;
    let smoke = config.smoke;

    let popups: Rc<RefCell<Vec<(gtk::Window, wry::WebView)>>> = Default::default();
    let popup_parent = window.clone();
    let popup_list = popups.clone();

    // Note (from Heronite): keep WebKitGTK's native User-Agent for GOG so Cloudflare Turnstile passes.
    let mut builder = WebViewBuilder::new()
        .with_incognito(true)
        .with_navigation_handler(move |url| {
            if store == Store::Gog {
                if let Some(code) = Store::gog_code_from_url(&url) {
                    let _ = tx_nav.send(code);
                    return false;
                }
            }
            true
        })
        .with_new_window_req_handler(move |_, features| {
            match open_popup(store, &popup_parent, features.opener.webview, tx_popup.clone()) {
                Some((popup, view)) => {
                    let webview = view.webview();
                    popup_list.borrow_mut().push((popup, view));
                    wry::NewWindowResponse::Create { webview }
                }
                None => wry::NewWindowResponse::Deny,
            }
        });

    builder = if smoke {
        builder.with_html(
            "<html><body style='font-family:sans-serif;background:#192047;color:#f3f6ff;padding:24px'><h2>KeepFree Login Helper</h2><p>Smoke test page.</p></body></html>",
        )
    } else {
        builder.with_url(&config.url)
    };

    let webview = Rc::new(
        builder
            .with_on_page_load_handler(move |event, url| {
                if !matches!(event, PageLoadEvent::Finished) {
                    return;
                }
                if smoke {
                    println!("SMOKE-READY");
                    let _ = std::io::stdout().flush();
                    return;
                }
                if store == Store::Gog {
                    if let Some(code) = Store::gog_code_from_url(&url) {
                        let _ = tx_load.send(code);
                    }
                }
            })
            .build_gtk(&window)
            .expect("creating the web view"),
    );

    // Poll cookies for Steam once navigated off `/login`.
    let steam_view = webview.clone();
    let tx_steam = tx.clone();
    glib::timeout_add_local(Duration::from_millis(500), move || {
        if smoke || store != Store::Steam {
            return glib::ControlFlow::Break;
        }
        let Ok(url) = steam_view.url() else {
            return glib::ControlFlow::Continue;
        };
        if !Store::is_steam_logged_in_url(&url) {
            return glib::ControlFlow::Continue;
        }
        if let Ok(cookies) = steam_view.cookies_for_url(STEAM_COOKIES_URL) {
            if let Some(payload) =
                format_steam_payload(cookies.iter().map(|c| (c.name(), c.value())))
            {
                let _ = tx_steam.send(payload);
                return glib::ControlFlow::Break;
            }
        }
        glib::ControlFlow::Continue
    });

    let started = std::time::Instant::now();
    glib::timeout_add_local(Duration::from_millis(100), move || {
        if let Ok(output) = rx.try_recv() {
            println!("{output}");
            let _ = std::io::stdout().flush();
            gtk::main_quit();
            return glib::ControlFlow::Break;
        }
        if smoke && started.elapsed() > Duration::from_secs(2) {
            gtk::main_quit();
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });

    window.show_all();
    gtk::main();
    drop(popups);
}

#[cfg(target_os = "linux")]
fn open_popup(
    store: Store,
    parent: &gtk::Window,
    opener: webkit2gtk::WebView,
    tx: std::sync::mpsc::Sender<String>,
) -> Option<(gtk::Window, wry::WebView)> {
    use gtk::prelude::*;
    use webkit2gtk::WebViewExt as _;
    use wry::{WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

    let popup = gtk::Window::new(gtk::WindowType::Toplevel);
    popup.set_title(store.title());
    popup.set_transient_for(Some(parent));
    popup.set_default_size(480, 640);
    let built = WebViewBuilder::new()
        .with_related_view(opener)
        .with_navigation_handler(move |url| {
            if store == Store::Gog {
                if let Some(code) = Store::gog_code_from_url(&url) {
                    let _ = tx.send(code);
                    return false;
                }
            }
            true
        })
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .build_gtk(&popup);
    let view = match built {
        Ok(v) => v,
        Err(e) => {
            eprintln!("could not open popup window: {e}");
            return None;
        }
    };
    let closing = popup.clone();
    view.webview().connect_close(move |_| closing.close());
    popup.show_all();
    Some((popup, view))
}

#[cfg(windows)]
fn main() {
    use std::io::Write;
    use std::sync::mpsc;
    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoop};
    use tao::window::WindowBuilder;
    use wry::{PageLoadEvent, WebViewBuilder};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let config = match parse_args(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };

    if let Err(e) = wry::webview_version() {
        eprintln!("Microsoft Edge WebView2 Runtime is not installed ({e})");
        std::process::exit(EXIT_NO_WEBVIEW);
    }

    let event_loop = EventLoop::new();
    let (w, h) = config.store.default_size();
    let window = WindowBuilder::new()
        .with_title(config.store.title())
        .with_inner_size(LogicalSize::new(w as f64, h as f64))
        .build(&event_loop)
        .expect("creating login window");

    let (tx, rx) = mpsc::channel::<String>();
    let tx_nav = tx.clone();
    let tx_load = tx.clone();
    let store = config.store;
    let smoke = config.smoke;

    let mut builder = WebViewBuilder::new()
        .with_incognito(true)
        .with_navigation_handler(move |url| {
            if store == Store::Gog {
                if let Some(code) = Store::gog_code_from_url(&url) {
                    let _ = tx_nav.send(code);
                    return false;
                }
            }
            true
        })
        .with_on_page_load_handler(move |event, url| {
            if !matches!(event, PageLoadEvent::Finished) {
                return;
            }
            if smoke {
                println!("SMOKE-READY");
                let _ = std::io::stdout().flush();
                return;
            }
            if store == Store::Gog {
                if let Some(code) = Store::gog_code_from_url(&url) {
                    let _ = tx_load.send(code);
                }
            }
        });

    builder = if smoke {
        builder.with_html("<html><body><h2>KeepFree Login Helper</h2></body></html>")
    } else {
        builder.with_url(&config.url)
    };

    let webview = builder.build(&window).expect("creating WebView2");
    let started = std::time::Instant::now();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::WaitUntil(
            std::time::Instant::now() + std::time::Duration::from_millis(200),
        );

        if let Ok(output) = rx.try_recv() {
            println!("{output}");
            let _ = std::io::stdout().flush();
            *control_flow = ControlFlow::ExitWithCode(0);
            return;
        }

        if store == Store::Steam && !smoke {
            if let Ok(url) = webview.url() {
                if Store::is_steam_logged_in_url(&url) {
                    if let Ok(cookies) = webview.cookies_for_url(STEAM_COOKIES_URL) {
                        if let Some(payload) =
                            format_steam_payload(cookies.iter().map(|c| (c.name(), c.value())))
                        {
                            println!("{payload}");
                            let _ = std::io::stdout().flush();
                            *control_flow = ControlFlow::ExitWithCode(0);
                            return;
                        }
                    }
                }
            }
        }

        if smoke && started.elapsed() > std::time::Duration::from_secs(2) {
            *control_flow = ControlFlow::ExitWithCode(0);
            return;
        }

        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::ExitWithCode(EXIT_CLOSED);
        }
    });
}

#[cfg(not(any(target_os = "linux", windows)))]
fn main() {
    eprintln!("The login window is only available on Linux and Windows; use the browser method.");
    std::process::exit(2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gog_code_extraction() {
        assert_eq!(
            Store::gog_code_from_url(
                "https://embed.gog.com/on_login_success?origin=client&code=G0G_XYZ"
            )
            .as_deref(),
            Some("G0G_XYZ")
        );
        assert_eq!(
            Store::gog_code_from_url("https://auth.gog.com/auth?code=nope"),
            None
        );
        assert_eq!(
            Store::gog_code_from_url("https://embed.gog.com/on_login_success?origin=client"),
            None
        );
    }

    #[test]
    fn steam_payload_and_url_checks() {
        assert!(!Store::is_steam_logged_in_url(
            "https://store.steampowered.com/login/?redir=dynamicstore%2Fuserdata%2F"
        ));
        assert!(Store::is_steam_logged_in_url(
            "https://store.steampowered.com/dynamicstore/userdata/"
        ));
        assert!(!Store::is_steam_logged_in_url("https://evil.example/"));

        let out = format_steam_payload([
            ("steamLoginSecure", "76561198012345678%7C%7Ctok"),
            ("sessionid", "abc123"),
        ])
        .unwrap();
        let val: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(val["steamId"], "76561198012345678");
        assert_eq!(
            val["cookies"],
            "steamLoginSecure=76561198012345678%7C%7Ctok; sessionid=abc123"
        );
        assert!(format_steam_payload([("sessionid", "only")]).is_none());
    }

    #[test]
    fn cli_arg_parsing() {
        let cfg = parse_args(&["--store".into(), "steam".into()]).unwrap();
        assert_eq!(cfg.store, Store::Steam);
        assert_eq!(cfg.url, STEAM_LOGIN_URL);
        assert!(!cfg.smoke);

        assert!(parse_args(&[
            "--store".into(),
            "gog".into(),
            "--url".into(),
            "http://insecure.example".into()
        ])
        .is_err());

        assert!(parse_args(&[
            "--store".into(),
            "gog".into(),
            "--url".into(),
            "https://evil.example/phish".into()
        ])
        .is_err());
    }
}
