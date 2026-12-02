//! Portable updates use a signed manifest and a short-lived copy of the running executable.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}, time::Duration};

const MAX_EXE: u64 = 128 * 1024 * 1024;
const MANIFEST: &str = "fastsuite-portable-windows-x64.json";
const PAYLOAD: &str = "fastsuite-portable-windows-x64.exe";
#[derive(Deserialize)]
struct Manifest { version: String, architecture: String, file: String, sha256: String, size: u64 }
#[derive(Serialize, Deserialize)]
struct Transaction { target_name: String, version: String, parent_pid: u32, original_hash: String }

fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn file_hash(path: &Path) -> Result<String,String> {
    let mut f=fs::File::open(path).map_err(|e|e.to_string())?;
    let mut h=Sha256::new(); let mut b=[0u8;65536]; let mut total=0u64;
    loop { let n=f.read(&mut b).map_err(|e|e.to_string())?; if n==0 {break} total+=n as u64; if total>MAX_EXE {return Err("Executable exceeds update size limit".into())} h.update(&b[..n]); }
    Ok(format!("{:x}",h.finalize()))
}
fn verify_manifest(raw:&[u8],sig:&str,expected:&str) -> Result<Manifest,String> {
    let key=super::updates::signing_key().ok_or("Missing trusted signing key")?;
    let decode=|s:&str| -> Result<String,String> { String::from_utf8(STANDARD.decode(s.trim()).map_err(|e|e.to_string())?).map_err(|e|e.to_string()) };
    let pk=minisign_verify::PublicKey::decode(&decode(key)?).map_err(|e|e.to_string())?;
    let signature=minisign_verify::Signature::decode(&decode(sig)?).map_err(|e|e.to_string())?;
    pk.verify(raw,&signature,false).map_err(|e|format!("Portable manifest signature rejected: {e}"))?;
    let m:Manifest=serde_json::from_slice(raw).map_err(|e|e.to_string())?;
    validate_manifest(&m,expected)?; Ok(m)
}
fn validate_manifest(m:&Manifest,expected:&str)->Result<(),String>{
    if super::updates::stable_version(&m.version)?!=super::updates::stable_version(expected)? || super::updates::stable_version(&m.version)?<=super::updates::stable_version(env!("CARGO_PKG_VERSION"))? {return Err("Signed version mismatch or downgrade".into())}
    if m.architecture!="x86_64" || m.file!=PAYLOAD || m.size==0 || m.size>MAX_EXE || m.sha256.len()!=64 || !m.sha256.bytes().all(|b|b.is_ascii_hexdigit()) {return Err("Invalid portable manifest".into())} Ok(())
}
fn check_payload(m:&Manifest,bytes:&[u8])->Result<(),String>{
    if bytes.len() as u64!=m.size || !bytes.starts_with(b"MZ") || !digest(bytes).eq_ignore_ascii_case(&m.sha256) {return Err("Portable executable size, format or signed hash mismatch".into())} Ok(())
}
fn safe_name(s:&str)->bool { !s.is_empty() && s.to_ascii_lowercase().ends_with(".exe") && !s.chars().any(|c| matches!(c,'/'|'\\'|':')) && !s.chars().any(|c|c.is_control()) && Path::new(s).file_name().and_then(|n|n.to_str())==Some(s) }
pub fn supported()->bool { cfg!(all(windows,target_arch="x86_64",not(debug_assertions))) && !fast_core::is_admin() }
fn client()->Result<reqwest::Client,String>{
    reqwest::Client::builder().timeout(Duration::from_secs(180)).user_agent("FastSuite-portable-update").redirect(reqwest::redirect::Policy::custom(|attempt|{
        let u=attempt.url(); let host=u.host_str().unwrap_or("");
        if attempt.previous().len()<5 && u.scheme()=="https" && u.username().is_empty() && u.password().is_none() && matches!(host,"github.com"|"release-assets.githubusercontent.com"|"objects.githubusercontent.com") {attempt.follow()} else {attempt.error("Untrusted release redirect")}
    })).build().map_err(|e|e.to_string())
}
async fn fetch(client:&reqwest::Client,repo:&str,version:&str,asset:&str,limit:u64,mut progress:impl FnMut(u64,Option<u64>))->Result<Vec<u8>,String>{
    let url=format!("https://github.com/{repo}/releases/download/v{version}/{asset}");
    let mut r=client.get(url).send().await.map_err(|e|e.to_string())?.error_for_status().map_err(|e|e.to_string())?;
    let total=r.content_length(); if total.is_some_and(|n|n>limit){return Err("Release asset exceeds size limit".into())}
    let mut bytes=Vec::new(); while let Some(chunk)=r.chunk().await.map_err(|e|e.to_string())? { if bytes.len() as u64+chunk.len() as u64>limit {return Err("Release asset exceeds size limit".into())} bytes.extend_from_slice(&chunk);progress(bytes.len() as u64,total); } Ok(bytes)
}
async fn manifest(client:&reqwest::Client,repo:&str,version:&str)->Result<(Manifest,Vec<u8>,String),String>{
    let raw=fetch(client,repo,version,MANIFEST,16384,|_,_|{}).await?;
    let sig=String::from_utf8(fetch(client,repo,version,&format!("{MANIFEST}.sig"),16384,|_,_|{}).await?).map_err(|e|e.to_string())?;
    let m=verify_manifest(&raw,&sig,version)?;Ok((m,raw,sig))
}
pub async fn available(repo:&str,version:&str)->Result<(),String>{
    if !supported(){return Err("Portable updates require a standard-user Windows x64 release build; reopen without administrator privileges".into())} manifest(&client()?,repo,version).await.map(|_|())
}
pub async fn prepare(repo:&str,version:&str,progress:impl FnMut(u64,Option<u64>))->Result<(),String>{
    if !supported(){return Err("Portable updates require a standard-user Windows x64 release build".into())}
    let client=client()?;let (m,raw,sig)=manifest(&client,repo,version).await?;
    let bytes=fetch(&client,repo,version,PAYLOAD,m.size,progress).await?;check_payload(&m,&bytes)?;
    tauri::async_runtime::spawn_blocking(move || stage(&m,&raw,&sig,&bytes)).await.map_err(|e|e.to_string())?
}
fn write_new(path:&Path,data:&[u8])->Result<(),String>{let mut f=fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e|e.to_string())?;f.write_all(data).and_then(|_|f.sync_all()).map_err(|e|e.to_string())}
fn stage(m:&Manifest,raw:&[u8],sig:&str,bytes:&[u8])->Result<(),String>{
    let target=std::env::current_exe().map_err(|e|e.to_string())?;
    let name=target.file_name().and_then(|n|n.to_str()).filter(|n|safe_name(n)).ok_or("Unsupported executable filename")?;
    let parent=target.parent().ok_or("Executable folder unavailable")?;
    let dir=tempfile::Builder::new().prefix(".fastsuite-update-").tempdir_in(parent).map_err(|e|format!("Cannot write to current executable folder: {e}"))?;
    let tx=Transaction{target_name:name.into(),version:m.version.clone(),parent_pid:std::process::id(),original_hash:file_hash(&target)?};
    write_new(&dir.path().join("new.exe"),bytes)?;write_new(&dir.path().join(MANIFEST),raw)?;write_new(&dir.path().join("manifest.sig"),sig.as_bytes())?;
    write_new(&dir.path().join("transaction.json"),&serde_json::to_vec(&tx).map_err(|e|e.to_string())?)?;
    let helper=dir.path().join("helper.exe");fs::copy(&target,&helper).map_err(|e|e.to_string())?;
    let dir=dir.keep();
    if let Err(e)=std::process::Command::new(&helper).arg("--fastsuite-portable-helper").current_dir(&dir).spawn(){let _=fs::remove_dir_all(&dir);return Err(format!("Cannot launch update helper: {e}"))} Ok(())
}
#[cfg(windows)]
fn replace(source:&Path,target:&Path)->Result<(),String>{
    use std::os::windows::ffi::OsStrExt;
    #[link(name="kernel32")] extern "system" {fn MoveFileExW(old:*const u16,new:*const u16,flags:u32)->i32;}
    let w=|p:&Path|p.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();
    let (a,b)=(w(source),w(target)); if unsafe{MoveFileExW(a.as_ptr(),b.as_ptr(),0x1|0x8)}==0 {return Err(std::io::Error::last_os_error().to_string())} Ok(())
}
#[cfg(not(windows))] fn replace(_: &Path,_:&Path)->Result<(),String>{Err("Windows only".into())}
#[cfg(windows)]
fn wait_parent(pid:u32)->Result<(),String>{
    use std::ffi::c_void;
    #[link(name="kernel32")] extern "system"{fn OpenProcess(access:u32,inherit:i32,pid:u32)->*mut c_void;fn WaitForSingleObject(handle:*mut c_void,ms:u32)->u32;fn CloseHandle(handle:*mut c_void)->i32;}
    let handle=unsafe{OpenProcess(0x00100000,0,pid)};if handle.is_null(){let e=std::io::Error::last_os_error();return if e.raw_os_error()==Some(87){Ok(())}else{Err(e.to_string())}}
    let result=unsafe{WaitForSingleObject(handle,60000)};unsafe{CloseHandle(handle)};if result!=0 {return Err("Original process did not exit; update cancelled".into())}Ok(())
}
#[cfg(not(windows))] fn wait_parent(_:u32)->Result<(),String>{Err("Windows only".into())}
fn read_small(p:&Path,limit:u64)->Result<Vec<u8>,String>{let mut bytes=Vec::new();fs::File::open(p).map_err(|e|e.to_string())?.take(limit+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;if bytes.len() as u64>limit{return Err("Update metadata exceeds limit".into())}Ok(bytes)}
fn log(dir:&Path,message:&str){let _=fs::OpenOptions::new().create(true).append(true).open(dir.join("result.log")).and_then(|mut f|writeln!(f,"{message}"));if let Ok(p)=fast_core::data_dir(){let _=fs::create_dir_all(&p);let _=fs::write(p.join("portable-update-status.txt"),format!("{message}\nTransaction: {}",dir.display()));}}
fn helper(dir:&Path)->Result<(),String>{
    if !supported(){return Err("Portable updater cannot run elevated or in debug mode".into())}
    let tx:Transaction=serde_json::from_slice(&read_small(&dir.join("transaction.json"),16384)?).map_err(|e|e.to_string())?;
    if !safe_name(&tx.target_name){return Err("Invalid target filename".into())}
    let parent=dir.parent().ok_or("Missing executable directory")?;let target=parent.join(&tx.target_name);
    let raw=read_small(&dir.join(MANIFEST),16384)?;let sig=String::from_utf8(read_small(&dir.join("manifest.sig"),16384)?).map_err(|e|e.to_string())?;
    let m=verify_manifest(&raw,&sig,&tx.version)?;
    let payload=dir.join("new.exe");let bytes=read_small(&payload,MAX_EXE)?;check_payload(&m,&bytes)?;drop(bytes);
    if file_hash(&dir.join("helper.exe"))?!=tx.original_hash{return Err("Helper integrity mismatch".into())}
    wait_parent(tx.parent_pid)?;
    // An exclusive handle on a shared lock file serializes replacements in this folder.
    #[cfg(windows)] let _lock={use std::os::windows::fs::OpenOptionsExt;fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(parent.join(".fastsuite-update.lock")).map_err(|e|format!("Another updater may be active: {e}"))?};
    if file_hash(&target)?!=tx.original_hash || file_hash(&payload)?.to_ascii_lowercase()!=m.sha256.to_ascii_lowercase(){return Err("Executable changed after approval; update cancelled".into())}
    let backup=dir.join("previous.exe");fs::copy(&target,&backup).map_err(|e|e.to_string())?;if file_hash(&backup)?!=tx.original_hash{return Err("Backup verification failed".into())}
    fs::OpenOptions::new().write(true).open(&backup).and_then(|f|f.sync_all()).map_err(|e|e.to_string())?;
    let data_dir=fast_core::data_dir()?;
    let token=dir.file_name().and_then(|n|n.to_str()).map(|n|digest(n.as_bytes())[..32].to_owned()).ok_or("Invalid update directory")?;
    replace(&payload,&target)?;log(dir,"Executable replaced; checking startup");
    let launch=std::process::Command::new(&target).current_dir(parent).env("FASTSUITE_STARTUP_TOKEN",&token).spawn();
    let mut child=match launch{Ok(c)=>c,Err(e)=>{replace(&backup,&target)?;let _=std::process::Command::new(&target).current_dir(parent).spawn();return Err(format!("New executable failed to launch; previous executable restored: {e}"))}};
    let marker=data_dir.join("startup-measurements").join(format!("{}-{token}.txt",child.id()));
    for _ in 0..240 { if child.try_wait().map_err(|e|e.to_string())?.is_some(){replace(&backup,&target)?;let _=std::process::Command::new(&target).current_dir(parent).spawn();return Err("Updated executable exited before readiness; previous executable restored".into())} if marker.is_file(){let _=fs::remove_file(marker);log(dir,"Portable update completed; previous executable retained for recovery");return Ok(())} std::thread::sleep(Duration::from_millis(250)); }
    // Never kill a live application that may be performing a repair.
    Err("Updated process is still running but readiness was not confirmed. Close it before manually restoring previous.exe if needed.".into())
}
pub fn maybe_run_helper()->bool {
    if std::env::args_os().nth(1).as_deref()!=Some(std::ffi::OsStr::new("--fastsuite-portable-helper")){return false}
    if let Ok(exe)=std::env::current_exe(){if exe.file_name().and_then(|s|s.to_str())==Some("helper.exe"){if let Some(dir)=exe.parent().filter(|d|d.file_name().and_then(|n|n.to_str()).is_some_and(|s|s.starts_with(".fastsuite-update-"))){if let Err(e)=helper(dir){log(dir,&format!("Update failed: {e}"));}}}} true
}
pub fn last_status()->Option<String> { let path=fast_core::data_dir().ok()?.join("portable-update-status.txt"); String::from_utf8(read_small(&path,16384).ok()?).ok() }
pub fn executable_path()->String {std::env::current_exe().map(|p:PathBuf|p.display().to_string()).unwrap_or_else(|_|"Unavailable".into())}
#[cfg(test)] mod tests{use super::*;#[test]fn filenames(){assert!(safe_name("FastSuite.exe"));for n in ["../a.exe","C:a.exe","a/b.exe","a\\b.exe","a.dll"]{assert!(!safe_name(n))}} #[test]fn payload_hash(){let b=b"MZfixture";let m=Manifest{version:"99.0.0".into(),architecture:"x86_64".into(),file:PAYLOAD.into(),sha256:digest(b),size:b.len() as u64};assert!(validate_manifest(&m,"99.0.0").is_ok());assert!(validate_manifest(&m,"98.0.0").is_err());assert!(check_payload(&m,b).is_ok());assert!(check_payload(&m,b"MZtampered").is_err());}}
