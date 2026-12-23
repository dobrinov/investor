//! Investor as a desktop app: the same web app in a native window, with
//! native dialogs to open and save `.invest` files in place. The app's files
//! ship inside the bundle. The only network traffic is to the AI model the
//! person sets up in the assistant, when they use it, and the check for a
//! newer version of the app on GitHub.

// No console window next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Manager, RunEvent, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_updater::{Update, UpdaterExt};

/// A `.invest` file the app was asked to open when it started.
#[derive(Default)]
struct Launch(Mutex<Option<PathBuf>>);

#[derive(Serialize)]
struct Picked {
    path: String,
    name: String,
}

fn picked(path: &Path) -> Picked {
    Picked {
        path: path.to_string_lossy().into_owned(),
        name: path.file_name().map_or_else(|| "portfolio.invest".into(), |n| n.to_string_lossy().into_owned()),
    }
}

fn is_invest(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("invest"))
}

/// Asks which file to open.
#[tauri::command]
async fn pick_invest(app: AppHandle) -> Option<Picked> {
    let file = app.dialog().file().add_filter("Investor file", &["invest"]).blocking_pick_file()?;
    file.into_path().ok().map(|p| picked(&p))
}

/// Asks where to save, suggesting `name`.
#[tauri::command]
async fn save_invest_as(app: AppHandle, name: String) -> Option<Picked> {
    let file = app.dialog().file().add_filter("Investor file", &["invest"]).set_file_name(&name).blocking_save_file()?;
    let mut path = file.into_path().ok()?;
    if !is_invest(&path) {
        path.set_extension("invest");
    }
    Some(picked(&path))
}

#[tauri::command]
async fn read_invest(path: String) -> Result<Response, String> {
    std::fs::read(&path).map(Response::new).map_err(|e| e.to_string())
}

/// Writes the encrypted bytes (the request body) to the path in the `path`
/// header, by way of a temporary file so a failed save never leaves half a file.
#[tauri::command]
async fn write_invest(request: Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(bytes) = request.body() else { return Err("expected the file's bytes".into()) };
    let header = request.headers().get("path").and_then(|v| v.to_str().ok()).ok_or("no path given")?;
    let path = PathBuf::from(percent_decode_str(header).decode_utf8().map_err(|e| e.to_string())?.into_owned());
    if !is_invest(&path) {
        return Err("only .invest files are written".into());
    }
    let temporary = path.with_extension("invest.saving");
    std::fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&temporary, &path).map_err(|e| e.to_string())
}

/// The prediction log beside a `.invest` file: the same name with `.log`
/// added. Only a path to a `.invest` file is accepted, so nothing else can
/// be written, read or deleted.
fn log_beside(invest: &str) -> Result<PathBuf, String> {
    let path = Path::new(invest);
    if !is_invest(path) || !path.is_absolute() {
        return Err("the log belongs to a .invest file".into());
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".log");
    Ok(PathBuf::from(name))
}

/// Adds lines to the log. It is plain text, readable by this user only
/// where the system allows that.
#[tauri::command]
async fn append_log(invest: String, lines: Vec<String>) -> Result<(), String> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let path = log_beside(&invest)?;
    let mut text = String::new();
    for line in &lines {
        if line.contains(['\n', '\r']) {
            return Err("an entry must be one line".into());
        }
        text.push_str(line);
        text.push('\n');
    }
    let mut options = std::fs::OpenOptions::new();
    options.create(true).read(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path).map_err(|e| e.to_string())?;
    // A log cut off in the middle of a line costs that line, not the next one.
    if file.metadata().map_err(|e| e.to_string())?.len() > 0 {
        let mut last = [0u8; 1];
        file.seek(SeekFrom::End(-1)).and_then(|_| file.read_exact(&mut last)).map_err(|e| e.to_string())?;
        if last != *b"\n" {
            text.insert(0, '\n');
        }
    }
    file.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

/// The log's text; none when there is no log.
#[tauri::command]
async fn read_log(invest: String) -> Result<Option<String>, String> {
    match std::fs::read(log_beside(&invest)?) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Deletes the log, after the app has asked.
#[tauri::command]
async fn delete_log(invest: String) -> Result<(), String> {
    match std::fs::remove_file(log_beside(&invest)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// A request to the AI model the person set up: a local server such as
/// Ollama or LM Studio, or a provider's API with their own key. Made here
/// rather than in the web view, which may only talk to the app itself.
#[derive(Deserialize)]
struct ModelRequest {
    method: String,
    url: String,
    #[serde(default)]
    headers: HashMap<String, String>,
    #[serde(default)]
    body: Option<serde_json::Value>,
}

#[derive(Serialize)]
struct ModelReply {
    status: u16,
    body: String,
}

#[tauri::command]
async fn model_request(request: ModelRequest) -> Result<ModelReply, String> {
    if !(request.url.starts_with("http://") || request.url.starts_with("https://")) {
        return Err("the model's address must start with http:// or https://".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        // Errors come back as a status and body for the app to explain.
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(600)))
            .build()
            .into();
        let mut response = match (request.method.as_str(), request.body) {
            ("GET", _) => {
                let mut call = agent.get(&request.url);
                for (k, v) in &request.headers {
                    call = call.header(k, v);
                }
                call.call()
            }
            (_, body) => {
                let mut call = agent.post(&request.url);
                for (k, v) in &request.headers {
                    call = call.header(k, v);
                }
                call.send_json(body.unwrap_or(serde_json::Value::Null))
            }
        }
        .map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let body = response.body_mut().with_config().limit(32 * 1024 * 1024).read_to_string().map_err(|e| e.to_string())?;
        Ok(ModelReply { status, body })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Where the Claude Code command line is. Apps started from the Dock or
/// Start menu do not get the shell's PATH, so the usual install places are
/// tried too, then a login shell.
fn claude_code() -> Option<PathBuf> {
    let name = if cfg!(windows) { "claude.exe" } else { "claude" };
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let mut places: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(home) = &home {
        for dir in [".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin", "AppData/Roaming/npm"] {
            places.push(home.join(dir));
        }
    }
    places.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    if let Some(found) = places.iter().flat_map(|d| [d.join(name), d.join("claude.cmd")]).find(|p| p.is_file()) {
        return Some(found);
    }
    #[cfg(unix)]
    {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let out = std::process::Command::new(shell).args(["-lc", "command -v claude"]).output().ok()?;
        let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

/// Whether Claude Code is installed, so it can be offered as a model.
#[tauri::command]
async fn claude_code_path() -> Option<String> {
    tauri::async_runtime::spawn_blocking(|| claude_code().map(|p| p.to_string_lossy().into_owned())).await.ok().flatten()
}

#[derive(Deserialize)]
struct ClaudeReply {
    #[serde(default)]
    result: String,
    #[serde(default)]
    is_error: bool,
    /// Usage by model name; the names are what the log records.
    #[serde(default, rename = "modelUsage")]
    models: HashMap<String, serde_json::Value>,
}

/// Longest wait for an answer.
const CLAUDE_LIMIT: Duration = Duration::from_secs(600);

/// Questions Claude Code is answering, by id, so they can be stopped, and
/// the model that answered last.
#[derive(Default)]
struct Asking {
    running: Mutex<HashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>>,
    model: Mutex<Option<String>>,
}

/// Stops a question; its `claude_code_ask` then fails with "stopped".
#[tauri::command]
fn claude_code_cancel(asking: State<'_, Asking>, id: String) {
    if let Some(stop) = asking.running.lock().ok().and_then(|r| r.get(&id).cloned()) {
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The model behind the last answer, e.g. `claude-opus-5-6`.
#[tauri::command]
fn claude_code_model(asking: State<'_, Asking>) -> Option<String> {
    asking.model.lock().ok()?.clone()
}

/// Waits for a process, ending it when stopped or after `limit`.
fn wait_for(mut child: std::process::Child, stop: &std::sync::atomic::AtomicBool, limit: Duration) -> Result<(Vec<u8>, Vec<u8>), String> {
    use std::io::Read;
    // Read both pipes as it runs, so a long answer cannot fill one and hang.
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let out = read(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err = read(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let started = std::time::Instant::now();
    loop {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            return Ok((out.join().unwrap_or_default(), err.join().unwrap_or_default()));
        }
        let stopped = stop.load(std::sync::atomic::Ordering::Relaxed);
        if stopped || started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(if stopped { "stopped".into() } else { "Claude Code took longer than 10 minutes".into() });
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// One answer from Claude Code with the person's own sign-in. It runs in an
/// empty folder with no tools, so it only reads what it is sent; with `web`
/// it may also search and read public pages, e.g. to look up prices.
#[tauri::command]
async fn claude_code_ask(asking: State<'_, Asking>, system: String, prompt: String, web: Option<bool>, id: Option<String>) -> Result<String, String> {
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    if let Some(id) = &id {
        asking.running.lock().map_err(|e| e.to_string())?.insert(id.clone(), stop.clone());
    }
    let answer = ask_claude_code(system, prompt, web, stop).await;
    if let Some(id) = &id {
        asking.running.lock().map_err(|e| e.to_string())?.remove(id);
    }
    let (text, model) = answer?;
    *asking.model.lock().map_err(|e| e.to_string())? = model;
    Ok(text)
}

async fn ask_claude_code(system: String, prompt: String, web: Option<bool>, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Result<(String, Option<String>), String> {
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::Write;
        let program = claude_code().ok_or("Claude Code was not found on this computer")?;
        let folder = std::env::temp_dir().join("investor-claude");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        // Scripts installed with npm need node, which sits next to them or in the usual places.
        let mut path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
        path.extend(program.parent().map(PathBuf::from));
        path.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
        let tools = if web.unwrap_or(false) { "WebSearch,WebFetch" } else { "" };
        let mut child = std::process::Command::new(&program)
            .args(["-p", "--output-format", "json", "--tools", tools, "--allowedTools", tools, "--strict-mcp-config", "--no-session-persistence", "--system-prompt", &system])
            .current_dir(&folder)
            .env("PATH", std::env::join_paths(path).map_err(|e| e.to_string())?)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("could not start Claude Code: {e}"))?;
        child.stdin.take().ok_or("no input")?.write_all(prompt.as_bytes()).map_err(|e| e.to_string())?;
        let (stdout, stderr) = wait_for(child, &stop, CLAUDE_LIMIT)?;
        let reply: ClaudeReply = serde_json::from_slice(&stdout).map_err(|_| {
            let err = String::from_utf8_lossy(&stderr);
            let text = String::from_utf8_lossy(&stdout);
            format!("Claude Code did not answer: {}", if err.trim().is_empty() { text.trim().chars().take(300).collect::<String>() } else { err.trim().chars().take(300).collect() })
        })?;
        if reply.is_error {
            return Err(format!("Claude Code: {}", reply.result));
        }
        // The one that wrote most, as small helpers may be listed too.
        let wrote = |u: &serde_json::Value| u.get("outputTokens").and_then(serde_json::Value::as_u64).unwrap_or(0);
        let model = reply.models.iter().max_by_key(|(_, u)| wrote(u)).map(|(name, _)| name.clone());
        Ok((reply.result, model))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Opens a web page in the person's browser, e.g. a fund's details. Only
/// http and https addresses, so a page cannot start anything else.
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    let ok = (url.starts_with("https://") || url.starts_with("http://")) && !url.chars().any(|c| c.is_whitespace() || c == '"' || c == '\'' || c.is_control());
    if !ok {
        return Err("only web addresses can be opened".into());
    }
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(&url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// When the file was last changed, in milliseconds since 1970.
#[tauri::command]
async fn modified_invest(path: String) -> Result<u64, String> {
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).map_err(|e| e.to_string())?;
    Ok(modified.duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis() as u64)
}

/// This app's version, e.g. `0.7.0`.
#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

/// A newer version found by `update_check`, waiting to be installed.
#[derive(Default)]
struct Pending(Mutex<Option<Update>>);

#[derive(Serialize)]
struct Available {
    version: String,
    notes: Option<String>,
}

/// Looks for a newer version of the app among the GitHub releases.
#[tauri::command]
async fn update_check(app: AppHandle, pending: State<'_, Pending>) -> Result<Option<Available>, String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let available = update.as_ref().map(|u| Available { version: u.version.clone(), notes: u.body.clone() });
    *pending.0.lock().map_err(|e| e.to_string())? = update;
    Ok(available)
}

/// Downloads and installs the version `update_check` found, then restarts.
#[tauri::command]
async fn update_install(app: AppHandle, pending: State<'_, Pending>) -> Result<(), String> {
    let update = pending.0.lock().map_err(|e| e.to_string())?.take().ok_or("no update is waiting")?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
    app.restart()
}

/// The file the app was opened with, once.
#[tauri::command]
fn launch_file(launch: State<'_, Launch>) -> Option<Picked> {
    launch.0.lock().ok()?.take().map(|p| picked(&p))
}

fn main() {
    // Windows and Linux pass an opened file as an argument.
    let from_args = std::env::args_os().skip(1).map(PathBuf::from).find(|p| is_invest(p));
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Launch(Mutex::new(from_args)))
        .manage(Pending::default())
        .manage(Asking::default())
        .manage(bridge::Bridge::default())
        .invoke_handler(tauri::generate_handler![
            pick_invest,
            save_invest_as,
            read_invest,
            write_invest,
            launch_file,
            model_request,
            modified_invest,
            claude_code_path,
            claude_code_ask,
            claude_code_cancel,
            claude_code_model,
            append_log,
            read_log,
            delete_log,
            open_url,
            app_version,
            update_check,
            update_install,
            bridge::bridge_start,
            bridge::bridge_stop,
            bridge::bridge_next,
            bridge::bridge_reply,
        ])
        .build(tauri::generate_context!())
        .expect("the app starts");
    app.run(|handle, event| {
        // macOS sends files opened from Finder as an event instead.
        #[cfg(target_os = "macos")]
        if let RunEvent::Opened { urls } = &event
            && let Some(path) = urls.iter().filter_map(|u| u.to_file_path().ok()).find(|p| is_invest(p))
            && let Ok(mut slot) = handle.state::<Launch>().0.lock()
        {
            *slot = Some(path);
        }
        let _ = (handle, event);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block<T>(f: impl std::future::Future<Output = T>) -> T {
        tauri::async_runtime::block_on(f)
    }

    #[test]
    fn the_log_sits_beside_its_file_and_only_grows() {
        let folder = std::env::temp_dir().join(format!("investor-log-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let invest = folder.join("family.invest").to_string_lossy().into_owned();
        assert_eq!(block(read_log(invest.clone())).unwrap(), None);
        block(append_log(invest.clone(), vec!["{\"a\":1}".into()])).unwrap();
        // Cut off in the middle of a line: the next entry still gets its own.
        let log = folder.join("family.invest.log");
        std::fs::write(&log, "{\"a\":1}\n{\"half").unwrap();
        block(append_log(invest.clone(), vec!["{\"b\":2}".into()])).unwrap();
        assert_eq!(block(read_log(invest.clone())).unwrap().unwrap(), "{\"a\":1}\n{\"half\n{\"b\":2}\n");
        assert!(block(append_log(invest.clone(), vec!["two\nlines".into()])).is_err());
        block(delete_log(invest.clone())).unwrap();
        block(delete_log(invest)).unwrap();
        assert!(!log.exists());
        for path in ["/etc/hosts", "family.invest", "/tmp/x.invest.log"] {
            assert!(block(append_log(path.into(), vec![])).is_err(), "{path}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_question_can_be_stopped_and_has_a_limit() {
        use std::sync::atomic::AtomicBool;
        let start = |script: &str| std::process::Command::new("sh").args(["-c", script]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
        assert_eq!(wait_for(start("exec sleep 5"), &AtomicBool::new(true), CLAUDE_LIMIT).unwrap_err(), "stopped");
        assert!(wait_for(start("exec sleep 5"), &AtomicBool::new(false), Duration::from_millis(50)).unwrap_err().contains("longer than"));
        assert_eq!(wait_for(start("echo hi"), &AtomicBool::new(false), CLAUDE_LIMIT).unwrap().0, b"hi\n");
    }
}
