#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod updates;
mod portable;
use fast_core::{Action, Drive, Recovery, Report, Settings};
use serde::Serialize;
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, time::Instant};
use tauri::{Emitter, Manager, State};
#[derive(Default)] struct Busy(Arc<AtomicBool>);
struct Guard(Arc<AtomicBool>);
impl Drop for Guard { fn drop(&mut self) { self.0.store(false, Ordering::Release); } }
impl Busy { fn acquire(&self) -> Result<Guard,String> { self.0.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).map_err(|_| "Another task is running".to_owned())?; Ok(Guard(self.0.clone())) } }
struct Launch { start: Instant, token: Option<String> }
#[derive(Serialize)] struct Bootstrap { version: &'static str, admin: bool, settings: Settings, settings_error: Option<String>, measure_startup: bool }
#[derive(Serialize)] struct Outcome { report: Report, saved_path: Option<String>, save_error: Option<String> }
#[tauri::command] async fn bootstrap(launch: State<'_,Launch>) -> Result<Bootstrap,String> {
    let measure_startup = launch.token.is_some();
    tauri::async_runtime::spawn_blocking(move || {
        let (settings, settings_error) = match fast_core::data_dir().and_then(|p| fast_core::settings(&p)) { Ok(s)=>(s,None), Err(e)=>(Settings::default(),Some(e)) };
        Bootstrap { version: fast_core::VERSION, admin: fast_core::is_admin(), settings, settings_error, measure_startup }
    }).await.map_err(|e| e.to_string())
}
#[tauri::command] async fn startup_ready(launch: State<'_,Launch>) -> Result<u64,String> {
    let elapsed = launch.start.elapsed().as_millis().min(u64::MAX as u128) as u64;
    let Some(token) = launch.token.clone() else { return Ok(elapsed); };
    tauri::async_runtime::spawn_blocking(move || {
        use std::io::Write;
        let dir = fast_core::data_dir()?.join("startup-measurements");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("{}-{}.txt", std::process::id(), token));
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;
        writeln!(f,"{elapsed}").map_err(|e|e.to_string())?;
        Ok(elapsed)
    }).await.map_err(|e| e.to_string())?
}
#[tauri::command] async fn list_drives(busy: State<'_,Busy>) -> Result<Vec<Drive>,String> {
    let guard = busy.acquire()?;
    tauri::async_runtime::spawn_blocking(move || { let _guard = guard; fast_core::drives() }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn run_action(action: Action, drive: Option<String>, approved: bool, backed_up: bool, busy: State<'_,Busy>, window: tauri::WebviewWindow) -> Result<Outcome,String> {
    let guard = busy.acquire()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let mut report = fast_core::execute_with_output(action,drive,approved,backed_up,|phase| { let _ = window.emit("diagnostic-progress", phase); },|line| { let _ = window.emit("diagnostic-output", line); })?;
        let _ = window.emit("diagnostic-progress", "Saving diagnostic report…");
        let saved = fast_core::data_dir().and_then(|p|fast_core::save_report(&p,&report));
        let (saved_path,save_error) = match saved { Ok(p)=>{ for step in &mut report.steps { fast_core::limit_preview(&mut step.output, 4096); fast_core::limit_preview(&mut step.stderr, 4096); } (Some(p),None) }, Err(e)=>(None,Some(e)) };
        Ok(Outcome { report,saved_path,save_error })
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command] async fn load_settings() -> Result<Settings,String> { tauri::async_runtime::spawn_blocking(|| fast_core::settings(&fast_core::data_dir()?)).await.map_err(|e|e.to_string())? }
#[tauri::command] async fn write_settings(settings: Settings, busy: State<'_,Busy>) -> Result<(),String> { let guard = busy.acquire()?; tauri::async_runtime::spawn_blocking(move || { let _guard = guard; fast_core::save_settings(&fast_core::data_dir()?,&settings) }).await.map_err(|e|e.to_string())? }
#[tauri::command] async fn repair_settings(busy: State<'_,Busy>) -> Result<Recovery,String> { let guard = busy.acquire()?; tauri::async_runtime::spawn_blocking(move || { let _guard = guard; fast_core::recover_settings(&fast_core::data_dir()?) }).await.map_err(|e|e.to_string())? }
#[tauri::command] fn open_command_prompt(approved: bool, busy: State<'_,Busy>) -> Result<(),String> {
    if !approved { return Err("Explicit command prompt confirmation required".into()); }
    let _guard = busy.acquire()?;
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        let root=std::env::var_os("SystemRoot").ok_or("SystemRoot unavailable")?;
        let exe=std::path::PathBuf::from(root).join("System32").join("cmd.exe");
        std::process::Command::new(exe).arg("/d").creation_flags(0x10).spawn().map_err(|e|e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))] { Err("Windows only".into()) }
}
fn main() {
    if portable::maybe_run_helper() { return; }
    let start = Instant::now();
    let token = std::env::var("FASTSUITE_STARTUP_TOKEN").ok().filter(|s| s.len() == 32 && s.bytes().all(|b|b.is_ascii_hexdigit()));
    tauri::Builder::default().setup(|app| { if updates::configured() { app.handle().plugin(tauri_plugin_updater::Builder::new().build())?; } Ok(()) }).manage(Launch { start, token }).manage(Busy::default())
        .on_window_event(|window, event| { if let tauri::WindowEvent::CloseRequested { api, .. } = event { if window.state::<Busy>().0.load(Ordering::Acquire) { api.prevent_close(); let _ = window.emit("close-blocked", "An operation is active. Keep FastSuite open until it completes."); } } })
        .invoke_handler(tauri::generate_handler![bootstrap,startup_ready,list_drives,run_action,load_settings,write_settings,repair_settings,updates::update_config,updates::check_release,updates::install_release,open_command_prompt])
        .run(tauri::generate_context!()).expect("FastSuite startup failed");
}
