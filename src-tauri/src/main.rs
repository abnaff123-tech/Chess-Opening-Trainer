#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::Mutex,
};

use chess_opening_trainer::review;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder};

#[derive(Default)]
struct Engines(Mutex<HashMap<u32, Child>>);

impl Engines {
    fn stop(&self, id: u32) {
        if let Some(mut child) = self.0.lock().unwrap().remove(&id) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    fn stop_all(&self) {
        let ids: Vec<u32> = self.0.lock().unwrap().keys().copied().collect();
        ids.into_iter().for_each(|id| self.stop(id));
    }
}

/// The page treats the line "exit" as "this engine died or never started".
fn report_exit(app: &AppHandle, id: u32) {
    let _ = app.emit("sf:line", (id, "exit"));
}

#[tauri::command]
fn engine_start(app: AppHandle, engines: State<Engines>, id: u32) {
    let name = if cfg!(windows) { "stockfish.exe" } else { "stockfish" };
    let Ok(dir) = app.path().resource_dir() else { return report_exit(&app, id) };
    let mut command = Command::new(dir.join("engine").join(name));
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // no console window
    }
    let Ok(mut child) = command.spawn() else { return report_exit(&app, id) };
    let stdout = child.stdout.take().expect("stdout is piped");
    engines.0.lock().unwrap().insert(id, child);

    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let _ = app.emit("sf:line", (id, line.trim()));
        }
        // Still registered means nobody asked it to stop.
        let engines = app.state::<Engines>();
        if engines.0.lock().unwrap().contains_key(&id) {
            engines.stop(id);
            report_exit(&app, id);
        }
    });
}

#[tauri::command]
fn engine_send(engines: State<Engines>, id: u32, command: String) {
    if let Some(stdin) = engines.0.lock().unwrap().get_mut(&id).and_then(|c| c.stdin.as_mut()) {
        let _ = writeln!(stdin, "{command}");
    }
}

#[tauri::command]
fn engine_stop(engines: State<Engines>, id: u32) {
    engines.stop(id);
}

async fn get_json(request: reqwest::RequestBuilder) -> Value {
    let failed = json!({ "status": 0, "json": null });
    let Ok(response) = request.send().await else { return failed };
    let status = response.status();
    if !status.is_success() {
        return json!({ "status": status.as_u16(), "json": null });
    }
    match response.json::<Value>().await {
        Ok(body) => json!({ "status": status.as_u16(), "json": body }),
        Err(_) => failed,
    }
}

#[tauri::command]
async fn explorer(url: String, token: String) -> Value {
    match reqwest::Url::parse(&url) {
        Ok(u) if u.scheme() == "https" && u.host_str() == Some("explorer.lichess.org") => {
            get_json(reqwest::Client::new().get(u).bearer_auth(token)).await
        }
        _ => json!({ "status": 0, "json": null }),
    }
}

#[tauri::command]
async fn chesscom(path: String) -> Value {
    if !path.starts_with("/pub/player/") {
        return json!({ "status": 0, "json": null });
    }
    let url = format!("https://api.chess.com{path}");
    get_json(reqwest::Client::new().get(url).header("User-Agent", "ChessOpeningTrainer/2.0")).await
}

#[tauri::command]
fn classify(game: review::Game) -> Result<review::Review, String> {
    review::classify(&game)
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

fn main() {
    let app = tauri::Builder::default()
        .manage(Engines::default())
        .invoke_handler(tauri::generate_handler![
            engine_start, engine_send, engine_stop, explorer, chesscom, classify, quit
        ])
        .setup(|app| {
            // WebKit has no navigator.deviceMemory, which the "Auto" performance setting reads.
            let mut system = sysinfo::System::new();
            system.refresh_memory();
            let gib = (system.total_memory() as f64 / 1_073_741_824.0).round().min(8.0);
            let script = format!(
                "Object.defineProperty(navigator,'deviceMemory',{{value:{gib}}});\n{}",
                include_str!("bridge.js")
            );
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Chess Opening Trainer")
                .inner_size(1240.0, 900.0)
                .min_inner_size(760.0, 620.0)
                .background_color(tauri::window::Color(0x31, 0x2e, 0x2b, 0xff))
                .initialization_script(&script)
                .build()?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start");
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            app.state::<Engines>().stop_all();
        }
    });
}
