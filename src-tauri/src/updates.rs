//! Signed installer and portable executable updates.
use serde::{Deserialize, Serialize};
use semver::Version;
use std::time::{Duration, Instant};
use tauri::{Emitter, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use crate::Busy;

const REPO: Option<&str> = option_env!("FASTSUITE_UPDATE_REPO");
const KEY: Option<&str> = option_env!("FASTSUITE_UPDATE_PUBKEY");
const CURRENT: &str = env!("CARGO_PKG_VERSION");
fn valid_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let valid = |s: &str| !s.is_empty() && s.len() <= 100 && s != "." && s != ".." && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b,b'-'|b'_'|b'.'));
    matches!((parts.next(),parts.next(),parts.next()),(Some(a),Some(b),None) if valid(a) && valid(b))
}
fn repository() -> Result<&'static str,String> { REPO.filter(|r|valid_repo(r)).ok_or_else(||"Update repository not configured. See docs/UPDATES.md to configure your GitHub repository at build time.".into()) }
pub(crate) fn signing_key() -> Option<&'static str> { KEY.filter(|k|!k.trim().is_empty()) }
pub fn configured() -> bool { repository().is_ok() && signing_key().is_some() }
#[derive(Serialize)] pub struct UpdateConfig { repository: Option<&'static str>, current: &'static str, signed: bool, executable_path: String, portable_supported: bool, last_portable_result: Option<String> }
#[tauri::command] pub fn update_config() -> UpdateConfig { UpdateConfig { repository:repository().ok(), current:CURRENT, signed:configured(), executable_path:crate::portable::executable_path(), portable_supported:crate::portable::supported(), last_portable_result:crate::portable::last_status() } }
#[derive(Deserialize)] struct Release { tag_name:String, body:Option<String>, draft:bool, prerelease:bool }
#[derive(Serialize)] pub struct ReleaseStatus { current:String, latest:String, notes:String, available:bool, installable:bool, portable_installable:bool, portable_message:String, message:String }
pub(crate) fn stable_version(tag:&str) -> Result<Version,String> {
    let version=Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_|"Release tag must be a semantic version such as v0.1.4".to_string())?;
    if !version.pre.is_empty() { return Err("Pre-release versions are not installed on the stable channel".into()); }
    Ok(version)
}
async fn latest_release() -> Result<Release,String> {
    let repo=repository()?;
    let client=reqwest::Client::builder().timeout(Duration::from_secs(20)).redirect(reqwest::redirect::Policy::none()).user_agent("FastSuite-release-check").build().map_err(|e|e.to_string())?;
    let mut response=client.get(format!("https://api.github.com/repos/{repo}/releases/latest")).header("Accept","application/vnd.github+json").send().await.map_err(|e|e.to_string())?;
    if !response.status().is_success() { return Err(format!("GitHub release check returned HTTP {}. Check repository access, rate limits and published stable releases.",response.status())); }
    let mut data=Vec::new();
    while let Some(chunk)=response.chunk().await.map_err(|e|e.to_string())? { if data.len()+chunk.len()>1024*1024 { return Err("GitHub release response exceeded 1 MiB".into()); } data.extend_from_slice(&chunk); }
    let release:Release=serde_json::from_slice(&data).map_err(|e|e.to_string())?;
    if release.draft || release.prerelease { return Err("No published stable release found".into()); }
    Ok(release)
}
async fn signed_update(app:&tauri::AppHandle, expected:&Version) -> Result<Update,String> {
    let repo=repository()?;
    let key=signing_key().ok_or("Update signing public key not configured")?;
    let url=format!("https://github.com/{repo}/releases/latest/download/latest.json").parse().map_err(|_|"Invalid updater URL")?;
    let update=app.updater_builder().pubkey(key).endpoints(vec![url]).map_err(|e|e.to_string())?.timeout(Duration::from_secs(30)).build().map_err(|e|e.to_string())?.check().await.map_err(|e|e.to_string())?.ok_or("No newer signed installer manifest found")?;
    let version=stable_version(&update.version)?;
    if &version!=expected || version<=stable_version(CURRENT)? { return Err("The installer version does not match the reviewed release or is not newer. Check again.".into()); }
    let path=update.download_url.path().to_ascii_lowercase();
    let prefix=format!("/{repo}/releases/").to_ascii_lowercase();
    if update.download_url.scheme()!="https" || update.download_url.host_str()!=Some("github.com") || !update.download_url.username().is_empty() || update.download_url.password().is_some() || !path.starts_with(&prefix) { return Err("Installer must be hosted in the configured GitHub repository's Releases".into()); }
    Ok(update)
}
#[tauri::command] pub async fn check_release(app:tauri::AppHandle,busy:State<'_,Busy>) -> Result<ReleaseStatus,String> {
    let _guard=busy.acquire()?;
    let release=latest_release().await?;
    let latest=stable_version(&release.tag_name)?;
    let available=latest>stable_version(CURRENT)?;
    let (installable,message)=if !available { (false,"You are on the current version or newer.".into()) } else if !configured() { (false,"New GitHub release found; this build has no trusted signing key. Installation is disabled.".into()) } else { match signed_update(&app,&latest).await { Ok(_)=>(true,"Installer manifest found. Its signature will be verified before installation.".into()),Err(e)=>(false,format!("New release found, but installer is not available: {e}")) } };
    let (portable_installable,portable_message)=if available && configured() { match crate::portable::available(repository()?, &latest.to_string()).await { Ok(())=>(true,"Signed portable manifest verified; updates replace this exact executable.".into()), Err(e)=>(false,e) } } else { (false,"No configured newer signed portable release.".into()) };
    let notes=release.body.unwrap_or_default().chars().take(12_000).collect();
    Ok(ReleaseStatus{current:CURRENT.into(),latest:latest.to_string(),notes,available,installable,portable_installable,portable_message,message})
}
#[tauri::command] pub async fn install_release(app:tauri::AppHandle,window:tauri::WebviewWindow,busy:State<'_,Busy>,expected_version:String,approved:bool,portable:Option<bool>) -> Result<(),String> {
    if !approved { return Err("Explicit update confirmation required".into()); }
    let _guard=busy.acquire()?;
    let expected=stable_version(&expected_version)?;
    if expected<=stable_version(CURRENT)? { return Err("Downgrades and same-version installation are disabled".into()); }
    let release=latest_release().await?;
    if stable_version(&release.tag_name)?!=expected { return Err("Latest release changed; check again before installing".into()); }
    if portable.unwrap_or(false) {
        let mut last=Instant::now();
        let _=window.emit("diagnostic-progress","Downloading and verifying signed portable update…");
        crate::portable::prepare(repository()?, &expected.to_string(), |received,total| { if last.elapsed()>=Duration::from_millis(250) { last=Instant::now(); let _=window.emit("diagnostic-progress",format!("Downloading {} / {}",fast_core::format_bytes(Some(received)),fast_core::format_bytes(total))); } }).await?;
        app.exit(0);
        return Ok(());
    }
    let update=signed_update(&app,&expected).await?;
    let mut received=0u64;
    let mut last=Instant::now();
    let _=window.emit("diagnostic-progress","Downloading signed update…");
    update.download_and_install(|chunk,total| { received=received.saturating_add(chunk as u64); if last.elapsed()>=Duration::from_millis(250) { last=Instant::now(); let message=match total { Some(n) if n>0=>format!("Downloading update: {} / {}",fast_core::format_bytes(Some(received)),fast_core::format_bytes(Some(n))),_=>format!("Downloaded {}",fast_core::format_bytes(Some(received))) }; let _=window.emit("diagnostic-progress",message); } },||{ let _=window.emit("diagnostic-progress","Download finished; verifying signature and installing…"); }).await.map_err(|e|e.to_string())?;
    Ok(())
}
#[cfg(test)] mod tests { use super::*; #[test] fn repository_validation(){ assert!(valid_repo("owner/FastSuite")); for r in ["https://github.com/a/b","a/../b","a/b?c","a/b/c","/b","a/..","a\\b"] { assert!(!valid_repo(r)); } } #[test] fn stable_tags(){ assert!(stable_version("v0.1.10").unwrap()>stable_version("0.1.9").unwrap()); assert!(stable_version("v0.2.0-beta.1").is_err()); assert!(stable_version("latest").is_err()); } }
