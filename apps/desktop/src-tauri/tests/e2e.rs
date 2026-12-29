//! Drives the real frontend in headless Chrome against the real command handlers. Only the window
//! is replaced: Tauri's mock runtime answers the page's `invoke` calls over HTTP.
//! The steps are in `apps/desktop/e2e/scenarios/`.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder, mock_context, noop_assets};
use tauri::webview::InvokeRequest;

mod replies;

type Window = tauri::WebviewWindow<tauri::test::MockRuntime>;

fn call(window: &Window, body: &str) -> (u16, &'static str, Vec<u8>) {
    const JSON: &str = "application/json";
    let request: serde_json::Value = serde_json::from_str(body).unwrap();
    let response = get_ipc_response(
        window,
        InvokeRequest {
            cmd: request["cmd"].as_str().unwrap().to_string(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(request["args"].clone()),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    );
    match response {
        Ok(InvokeResponseBody::Json(body)) => (200, JSON, body.into_bytes()),
        Ok(InvokeResponseBody::Raw(body)) => (200, "application/octet-stream", body),
        Err(error) => (500, JSON, error.to_string().into_bytes()),
    }
}

/// `POST /invoke` runs a command; anything else is a file of the built frontend.
fn answer(mut stream: TcpStream, window: &Window, dist: &Path) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap() == 0 {
        return;
    }
    let path = line.split_whitespace().nth(1).unwrap().to_string();
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).unwrap();
        if let Some(value) = header.to_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
        if header.trim().is_empty() {
            break;
        }
    }
    let (status, kind, body) = if path == "/invoke" {
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        call(window, std::str::from_utf8(&body).unwrap())
    } else {
        let file = if path == "/" {
            "index.html"
        } else {
            &path[1..]
        };
        let kind = match Path::new(file).extension().and_then(|e| e.to_str()) {
            Some("html") => "text/html",
            Some("js" | "mjs") => "text/javascript",
            Some("css") => "text/css",
            Some("wasm") => "application/wasm",
            _ => "application/octet-stream",
        };
        match std::fs::read(dist.join(file)) {
            Ok(body) => (200, kind, body),
            Err(_) => (404, "text/plain", vec![]),
        }
    };
    let sent = write!(
        stream,
        "HTTP/1.1 {status} -\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .and_then(|()| stream.write_all(&body));
    // The browser drops connections it no longer needs, e.g. when a page closes.
    if let Err(e) = sent
        && !matches!(e.kind(), ErrorKind::BrokenPipe | ErrorKind::ConnectionReset)
    {
        panic!("{path}: {e}");
    }
}

/// Plugins with modules for `plugins.mjs`: one that keeps a log, one that is broken, and one that
/// helps to make characters.
fn make_plugins(folder: &Path) {
    let open = r#"{"problems": ["The log is empty"], "panel": [
        {"kind": "numbers", "numbers": [{"label": "Runs", "value": "0"}]},
        {"kind": "table", "columns": ["Run", "Karma"], "rows": [["<b>None</b> yet", "–"]]},
        {"kind": "heading", "text": "A new run"},
        {"kind": "field", "id": "name", "label": "Name of the run"},
        {"kind": "field", "id": "how", "label": "How it went", "input": "choice",
            "options": ["Well", "Badly"]},
        {"kind": "field", "id": "hurt", "label": "Someone got hurt", "input": "tick"},
        {"kind": "button", "id": "add", "label": "Write it down"}]}"#;
    let press = r#"{"data": {"runs": 1}, "panel": [{"kind": "text", "text": "One run"}], "changes": [
        {"kind": "run", "name": "Milk run", "date": "2080-01-05", "notes": "Nobody\nwas hurt"},
        {"kind": "karma", "amount": 777, "reason": "Milk run"},
        {"kind": "nuyen", "amount": 50, "reason": "Milk"},
        {"kind": "buy", "what": "gear/gears", "name": "Flashlight"},
        {"kind": "damage", "stun": 1}]}"#;
    let log = replies::replies(open, press);
    let help = r#"{"problems": ["Nothing to see by"], "panel": [
        {"kind": "button", "id": "help", "label": "Help me"}]}"#;
    let helps = r#"{"changes": [
        {"kind": "buy", "what": "gear/gears", "name": "Flashlight", "quantity": 2},
        {"kind": "quality", "name": "Ambidextrous"}]}"#;
    let helper = replies::replies(help, helps);
    let broken = replies::replies("<script>alert(1)</script>", "");
    for (id, name, wants, module) in [
        (
            "log",
            "Log",
            r#"["read_character", "propose_changes", "keep_data"]"#,
            log,
        ),
        ("broken", "Broken", "[]", broken),
        (
            "helper",
            "Helper",
            r#"["propose_changes", "during_creation"]"#,
            helper,
        ),
    ] {
        let manifest = format!(
            r#"{{"interface": 1, "id": "{id}", "name": "{name}", "version": "1.0", "wants": {wants}}}"#
        );
        let folder = folder.join(id);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("plugin.json"), manifest).unwrap();
        std::fs::write(folder.join("module.wasm"), module).unwrap();
    }
}

/// Serves the app of this process, with the frontend in `dist`, and returns where.
fn serve(dist: PathBuf) -> String {
    let app = personafix_desktop::configure(mock_builder())
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        // It ends with the thread, which is never.
        let _app = app;
        for stream in listener.incoming() {
            let (window, dist) = (window.clone(), dist.clone());
            std::thread::spawn(move || answer(stream.unwrap(), &window, &dist));
        }
    });
    format!("http://127.0.0.1:{port}/")
}

/// Another player: this test again in a process of its own, as an app's folder is one for each
/// process. It ends when its input does, so also if this one is stopped.
struct Player {
    child: Child,
    url: String,
}

const SERVING: &str = "Serving at ";

impl Player {
    fn start(dist: &Path, data: &Path) -> Self {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--include-ignored", "--nocapture"])
            .env("E2E_SERVE", dist)
            .env("XDG_DATA_HOME", data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let url = lines.find_map(|l| Some(l.unwrap().strip_prefix(SERVING)?.to_string()));
        let url = url.unwrap();
        std::thread::spawn(move || lines.for_each(drop));
        Player { child, url }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        self.child.wait().unwrap();
    }
}

/// The program of the hub, after it is built.
fn hub() -> String {
    let built = Command::new(env!("CARGO"))
        .args(["build", "-p", "personafix-hub", "--message-format=json"])
        .stderr(Stdio::inherit())
        .output()
        .unwrap();
    assert!(built.status.success());
    let lines = String::from_utf8(built.stdout).unwrap();
    let mut messages = lines
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok());
    let found = messages.find_map(|m| Some(m["executable"].as_str()?.to_string()));
    found.unwrap()
}

#[test]
#[ignore = "needs Chrome, Node and game_data.db"]
fn the_app_works_in_a_browser() {
    let app = env!("CARGO_BIN_EXE_personafix-desktop");
    personafix_desktop::hub_viewer::use_program(app.into());
    if let Some(dist) = std::env::var_os("E2E_SERVE") {
        println!("\n{SERVING}{}", serve(dist.into()));
        std::io::copy(&mut std::io::stdin(), &mut std::io::sink()).unwrap();
        return;
    }
    let desktop = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let temp = tempfile::tempdir().unwrap();
    // SAFETY: the only test in this process, and nothing else is running yet.
    // Keeps test campaigns out of the real data directory.
    unsafe { std::env::set_var("XDG_DATA_HOME", temp.path().join("data")) };

    let dist = temp.path().join("dist");
    let built = Command::new("npx")
        .args(["vite", "build", "--logLevel", "error", "--outDir"])
        .arg(&dist)
        // Offers the made-up language of the tests.
        .env("VITE_MARKED", "1")
        .current_dir(&desktop)
        .status()
        .unwrap();
    assert!(built.success());

    make_plugins(&temp.path().join("plugins"));
    let url = serve(dist.clone());
    let player = Player::start(&dist, &temp.path().join("player"));

    let result = Command::new("node")
        .arg("e2e/run.mjs")
        .arg(url)
        .arg(desktop.join("../../game_data.db").canonicalize().unwrap())
        .arg(temp.path())
        .env("E2E_PLAYER", &player.url)
        .env("E2E_HUB", hub())
        .current_dir(&desktop)
        .status()
        .unwrap();
    assert!(result.success(), "see the messages from run.mjs above");
}
