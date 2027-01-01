//! Plain `mcp` and the open window: the switch, the closed-app choice, the token handshake and the
//! agent folders, against the framework's own control server.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use craft_automation::agents::{Connection, TOKEN_FILE, write_connection};
use craft_automation::security::{self, ProofRole};
use craft_control::ControlRequest;
use craft_control::Effect;
use craft_control::agents::WhenAppClosed;
use craft_control::server::{Hub, Protocol, Stop, Summary};
use serde_json::{Value, json};

use crate::Backend;
use crate::agents::{LiveBackend, LiveConfig, Window, write_settings};

fn temp(label: &str) -> PathBuf {
    #[allow(clippy::disallowed_methods)] // native-only fixture
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("gridcraft-agents-{label}-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn config(dir: &Path, allowed: fn() -> bool, when_closed: WhenAppClosed) -> LiveConfig {
    let mut cfg = LiveConfig::new(dir.to_path_buf());
    cfg.allowed = allowed;
    cfg.when_closed = Some(when_closed);
    cfg.default_folder = None;
    cfg
}

fn yes() -> bool {
    true
}

fn no() -> bool {
    false
}

struct GridCraftProtocol;

impl Protocol for GridCraftProtocol {
    fn summary(&self, method: &str, _: &Value) -> Summary {
        Summary { what: format!("`{method}`"), effect: Effect::Changes, command: None, steps: None, long: false }
    }
    fn document(&self) -> &'static str {
        "workbook"
    }
    fn change_event(&self) -> &'static str {
        "workbook.changed"
    }
    fn revision_method(&self) -> &'static str {
        "document.revision"
    }
    fn docs(&self) -> &'static str {
        "docs/control-protocol.md"
    }
    fn capabilities(&self) -> Value {
        json!({})
    }
}

/// A window: the framework's control server with the token in `dir`, published in `dir` as an
/// app publishes it. The returned receiver gets the requests the "app" runs.
fn window(dir: &Path) -> (Stop, Receiver<ControlRequest>) {
    let token_file = dir.join(TOKEN_FILE);
    let token = craft_automation::security::server_token(None, Some(&token_file)).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (raw_tx, raw_rx) = std::sync::mpsc::channel::<ControlRequest>();
    let (tx, rx) = std::sync::mpsc::channel::<ControlRequest>();

    let auth_token = token.clone();
    std::thread::spawn(move || {
        let mut server_nonce = String::new();
        let mut client_nonce = String::new();
        while let Ok(req) = raw_rx.recv() {
            if req.method == security::CHALLENGE_METHOD {
                client_nonce = req.params.get("clientNonce").and_then(Value::as_str).unwrap_or("").to_string();
                server_nonce = security::generate_nonce().unwrap_or_default();
                let server_proof = security::handshake_proof(&auth_token, ProofRole::Server, &client_nonce, &server_nonce).unwrap_or_default();
                let _ = req.reply.send(json!({"ok": true, "result": {"serverNonce": server_nonce, "serverProof": server_proof}}));
            } else if req.method == security::AUTH_METHOD {
                let proof = req.params.get("proof").and_then(Value::as_str).unwrap_or("");
                if security::proof_matches(&auth_token, ProofRole::Client, &client_nonce, &server_nonce, proof) {
                    let _ = req.reply.send(json!({"ok": true, "result": "ok"}));
                } else {
                    let _ = req.reply.send(json!({"ok": false, "error": "bad token"}));
                }
            } else {
                let _ = tx.send(req);
            }
        }
    });

    let hub = Arc::new(Hub::new(GridCraftProtocol, || {}, 16 << 20));
    let stop = hub.listen_stoppable(listener, token, raw_tx, false).unwrap();
    write_connection(dir, &Connection::new(port, token_file, "GridCraft test")).unwrap();
    (stop, rx)
}

/// Answers requests on another thread: `ping` with the method name, so a reply shows it came
/// from the window.
fn serve(requests: Receiver<ControlRequest>) {
    std::thread::spawn(move || {
        while let Ok(req) = requests.recv() {
            let _ = req.reply.send(json!({"ok": true, "result": format!("window {}", req.method)}));
        }
    });
}

#[test]
fn switch_off_serves_headless_without_the_apps_folders_or_a_start() {
    let dir = temp("off");
    // The person chose to start the app and set agent folders; with the switch off neither applies
    // (the app doesn't listen then either: `agents_link_follows_the_switch` in the app).
    let mut settings = craft_control::agents::AgentSettings::default();
    settings.read_root = dir.display().to_string();
    write_settings(&dir, &settings).unwrap();
    let mut cfg = config(&dir, no, WhenAppClosed::Launch);
    cfg.launch = Some(Box::new(|| panic!("the switch is off: the app must not be started")));
    let mut live = LiveBackend::new(cfg);
    assert_eq!(live.call("ping", json!({})).unwrap(), json!("pong"));
    assert!(!live.has_ui());
    let folders = live.call(crate::agents::FOLDERS_METHOD, json!({})).unwrap();
    // The command gave no folders, and the app's are only for agents let in: nothing is granted.
    assert_eq!((folders["read_folder"].clone(), folders["write_folder"].clone()), (Value::Null, Value::Null), "{folders}");
    assert!(folders.get("unrestricted").is_none(), "{folders}");
}

#[test]
fn switch_on_reaches_the_window() {
    let dir = temp("on");
    let (_server, requests) = window(&dir);
    serve(requests);
    let mut live = LiveBackend::new(config(&dir, yes, WhenAppClosed::Error));
    assert_eq!(live.call("ping", json!({})).unwrap(), json!("window ping"));
    assert!(live.has_ui());
}

#[test]
fn a_closed_app_follows_the_closed_app_choice() {
    let dir = temp("closed");
    // A connection file a crashed app left behind: nothing listens on its port.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    write_connection(&dir, &Connection::new(port, dir.join(TOKEN_FILE), "GridCraft test")).unwrap();
    let err = LiveBackend::new(config(&dir, yes, WhenAppClosed::Error)).call("ping", json!({})).unwrap_err();
    assert!(err.contains("isn't running"), "{err}");

    // Headless with the app's agent folders: file commands stay inside them.
    let folder = dir.join("agent folder");
    std::fs::create_dir_all(&folder).unwrap();
    let mut settings = craft_control::agents::AgentSettings::default();
    settings.read_root = folder.display().to_string();
    settings.write_root = folder.display().to_string();
    write_settings(&dir, &settings).unwrap();
    std::fs::write(dir.join("outside.csv"), "secret,1\n").unwrap();
    let mut live = LiveBackend::new(config(&dir, yes, WhenAppClosed::Headless));
    assert_eq!(live.call("ping", json!({})).unwrap(), json!("pong"));
    let folders = live.call(crate::agents::FOLDERS_METHOD, json!({})).unwrap();
    let shown = folders["read_folder"].as_str().unwrap();
    assert!(Path::new(shown).ends_with("agent folder"), "{folders}");
    let refused = live.call("engine.execute", json!({"command": "file.open", "params": {"path": dir.join("outside.csv")}})).unwrap_err();
    assert!(refused.contains("outside the read root"), "{refused}");
}

#[test]
fn agents_let_in_without_any_folder_may_open_and_save_nothing() {
    // Agents are let in, the app is closed, the choice is headless, and neither a folder setting nor
    // a default agent folder exists: the session gets no file access, never unconfined access.
    let dir = temp("nofolder");
    std::fs::write(
        dir.join("any.csv"),
        "secret,1
",
    )
    .unwrap();
    let mut live = LiveBackend::new(config(&dir, yes, WhenAppClosed::Headless));
    let folders = live.call(crate::agents::FOLDERS_METHOD, json!({})).unwrap();
    assert_eq!((folders["read_folder"].clone(), folders["unrestricted"].clone()), (Value::Null, Value::Null), "{folders}");
    let refused = live.call("engine.execute", json!({"command": "file.open", "params": {"path": dir.join("any.csv")}})).unwrap_err();
    assert!(refused.contains("not granted"), "{refused}");
}

#[test]
fn the_window_must_prove_it_holds_the_token_before_anything_is_sent() {
    let dir = temp("token");
    let (server, requests) = window(&dir);
    let port = server.port();
    // A different token than the window's: as a program on a stale port would hold.
    let wrong = "0".repeat(64);
    let err = Window::new(port, wrong).connect().unwrap_err();
    assert!(err.contains("could not prove") || err.contains("refused"), "{err}");
    assert!(requests.recv_timeout(Duration::from_millis(200)).is_err(), "no request may reach the window");

    let token = std::fs::read_to_string(dir.join(TOKEN_FILE)).unwrap().trim().to_owned();
    serve(requests);
    let mut ok = Window::new(port, token);
    assert_eq!(ok.call("ping", Value::Null).unwrap(), json!("window ping"));
}

#[test]
fn the_control_client_reaches_only_loopback() {
    // Refused before any token is read, so no token can go to another machine.
    for addr in ["192.0.2.1:7979", "example.com:7979", "[::ffff:192.0.2.1]:7979"] {
        let err = crate::agents::control_window(addr).err().unwrap();
        assert!(err.contains("not a loopback address"), "{addr}: {err}");
    }
    assert!(crate::agents::control_window("not a port").is_err());
}
