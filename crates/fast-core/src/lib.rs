use serde::{Deserialize, Serialize};
use std::{fs, io::{self, Read}, path::{Path, PathBuf}, process::{Command, Stdio}, time::{SystemTime, UNIX_EPOCH}};

pub type Result<T> = std::result::Result<T, String>;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action { SystemInfo, Drives, DiskHealth, Network, Startup, Processes, Gpu, WindowsUpdates, Roblox, VerifyWindows, QuickAll, QuickDrive, ScanAll, ScanDrive, RepairWindows, RepairDrive, VerifyNetwork }
impl Action {
    pub fn modifies_system(&self) -> bool { matches!(self, Self::RepairWindows | Self::RepairDrive) }
    pub fn requires_admin(&self) -> bool { matches!(self, Self::VerifyWindows | Self::ScanAll | Self::ScanDrive | Self::RepairWindows | Self::RepairDrive) }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Step { pub program: String, pub arguments: Vec<String>, pub exit_code: Option<i32>, pub output: String, pub stderr: String }
#[derive(Debug, Serialize, Deserialize)]
pub struct Report { pub action: Action, pub started: u64, pub finished: u64, pub steps: Vec<Step>, pub note: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings { pub theme: String, pub compact: bool }
impl Default for Settings { fn default() -> Self { Self { theme: "dark".into(), compact: false } } }
impl Settings { pub fn validate(&self) -> Result<()> { if matches!(self.theme.as_str(), "dark" | "light") { Ok(()) } else { Err("Unknown theme".into()) } } }
#[derive(Debug, Serialize, Deserialize)]
pub struct Recovery { pub status: String, pub detail: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Drive { #[serde(rename="DeviceID")] pub id: String, #[serde(rename="FileSystem")] pub filesystem: Option<String>, #[serde(rename="DriveType")] pub kind: u32, #[serde(rename="Size")] pub size: Option<u64>, #[serde(rename="FreeSpace")] pub free: Option<u64>, #[serde(rename="VolumeName")] pub label: Option<String> }
fn err(e: impl std::fmt::Display) -> String { e.to_string() }
pub fn timestamp() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() }
pub fn data_dir() -> Result<PathBuf> { std::env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("com.fastsuite.desktop")).ok_or_else(|| "LOCALAPPDATA not available".into()) }
#[derive(Clone, Copy)]
enum OutputEncoding { Utf8, Utf16Le }

fn detect_encoding(bytes: &[u8]) -> (OutputEncoding, usize) {
    if bytes.starts_with(&[0xff, 0xfe]) { return (OutputEncoding::Utf16Le, 2); }
    if bytes.starts_with(&[0xef, 0xbb, 0xbf]) { return (OutputEncoding::Utf8, 3); }
    // Inspect a fixed prefix so the live and saved output use the same encoding.
    if bytes.len() >= 4 && bytes[1] == 0 && bytes[3] == 0 {
        return (OutputEncoding::Utf16Le, 0);
    }
    (OutputEncoding::Utf8, 0)
}

fn complete_prefix(bytes: &[u8], encoding: OutputEncoding) -> usize {
    match encoding {
        OutputEncoding::Utf8 => {
            let mut offset = 0;
            while let Err(e) = std::str::from_utf8(&bytes[offset..]) {
                offset += e.valid_up_to();
                match e.error_len() { Some(n) => offset += n, None => return offset }
            }
            bytes.len()
        }
        OutputEncoding::Utf16Le => {
            let end = bytes.len() & !1;
            if end >= 2 {
                let last = u16::from_le_bytes([bytes[end - 2], bytes[end - 1]]);
                if (0xd800..=0xdbff).contains(&last) { return end - 2; }
            }
            end
        }
    }
}

fn decode_as(bytes: &[u8], encoding: OutputEncoding) -> String {
    match encoding {
        OutputEncoding::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
        OutputEncoding::Utf16Le => {
            let units = bytes.as_chunks::<2>().0.iter().map(|v| u16::from_le_bytes(*v));
            let mut text: String = char::decode_utf16(units).map(|v| v.unwrap_or(char::REPLACEMENT_CHARACTER)).collect();
            if !bytes.len().is_multiple_of(2) { text.push(char::REPLACEMENT_CHARACTER); }
            text
        }
    }
}

fn decode(bytes: &[u8]) -> String {
    let (encoding, skip) = detect_encoding(bytes);
    decode_as(&bytes[skip..], encoding)
}

const CAPTURE_LIMIT: usize = 128 * 1024;
#[cfg(test)]
fn capture(reader: impl Read, limit: usize) -> io::Result<(Vec<u8>, bool)> { capture_live(reader, limit, |_| {}) }

fn capture_live(mut reader: impl Read, limit: usize, mut output: impl FnMut(String)) -> io::Result<(Vec<u8>, bool)> {
    let mut kept = Vec::with_capacity(limit.min(8192));
    let mut chunk = [0u8; 8192];
    let mut truncated = false;
    let mut emitted = 0;
    let mut encoding = None;
    loop {
        let n = match reader.read(&mut chunk) { Ok(n) => n, Err(e) if e.kind() == io::ErrorKind::Interrupted => continue, Err(e) => return Err(e) };
        if n == 0 { break; }
        let take = n.min(limit.saturating_sub(kept.len()));
        kept.extend_from_slice(&chunk[..take]);
        let reached_limit = take < n;
        if encoding.is_none() && (kept.len() >= 4 || reached_limit) {
            let (detected, skip) = detect_encoding(&kept);
            encoding = Some(detected);
            emitted = skip;
        }
        if let Some(encoding) = encoding {
            let pending = &kept[emitted..];
            let complete = if reached_limit { pending.len() } else { complete_prefix(pending, encoding) };
            if complete != 0 {
                output(decode_as(&pending[..complete], encoding));
                emitted += complete;
            }
        }
        if reached_limit && !truncated {
            truncated = true;
            output("\n[Live capture limit reached; command continues.]\n".into());
        }
    }
    let encoding = match encoding {
        Some(encoding) => encoding,
        None => { let (detected, skip) = detect_encoding(&kept); emitted = skip; detected }
    };
    if emitted < kept.len() { output(decode_as(&kept[emitted..], encoding)); }
    Ok((kept, truncated))
}
fn captured_text((bytes, truncated): (Vec<u8>, bool)) -> String {
    let mut text = decode(&bytes);
    if truncated { text.push_str("\n[Output truncated at 128 KiB; command continued to completion. Review with native tools if needed.]"); }
    text
}
pub fn limit_preview(text: &mut String, limit: usize) {
    if text.len() <= limit { return; }
    let mut end = limit;
    while !text.is_char_boundary(end) { end -= 1; }
    if limit >= 256 {
        let mut head = limit / 2;
        while !text.is_char_boundary(head) { head -= 1; }
        let mut tail = text.len() - (limit - head);
        while !text.is_char_boundary(tail) { tail += 1; }
        let suffix = text[tail..].to_owned();
        text.truncate(head);
        text.push_str("\n[Preview middle shortened; see saved diagnostic report.]\n");
        text.push_str(&suffix);
    } else {
        text.truncate(end);
        text.push_str("\n[Preview shortened; see saved diagnostic report.]");
    }
}
fn run_observed(program: &str, args: &[&str], output: &(impl Fn(String) + Sync)) -> Result<Step> {
    if !cfg!(target_os = "windows") { return Err("Windows 10/11 required for native diagnostics".into()); }
    let root = std::env::var_os("SystemRoot").ok_or("SystemRoot unavailable")?;
    let exe = PathBuf::from(root).join("System32").join(program);
    let mut command = Command::new(exe);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
    output(format!("\n> {} {}\n",program,args.join(" ")));
    let mut child = command.spawn().map_err(|e| {
        let message = format!("Could not start {program}: {e}");
        output(format!("[error] {message}\n"));
        message
    })?;
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let (status, stdout, stderr) = std::thread::scope(|scope| {
        let out = scope.spawn(|| capture_live(stdout, CAPTURE_LIMIT, output));
        let errors = scope.spawn(|| capture_live(stderr, CAPTURE_LIMIT, |text| output(format!("[stderr] {text}"))));
        (child.wait(), out.join(), errors.join())
    });
    let status = status.map_err(err)?;
    output(format!("\n[Exit code: {:?}]\n",status.code()));
    let stdout = stdout.map_err(|_| "Output reader panicked")?.map_err(err)?;
    let stderr = stderr.map_err(|_| "Error reader panicked")?.map_err(err)?;
    Ok(Step { program: program.into(), arguments: args.iter().map(|s| s.to_string()).collect(), exit_code: status.code(), output: captured_text(stdout), stderr: captured_text(stderr) })
}
fn ps_observed(script: &str, output: &(impl Fn(String) + Sync)) -> Result<Step> {
    let prefix = "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); function Format-FSBytes($n) { if ($null -eq $n) { return 'Unknown' }; $v=[decimal]$n; if ($v -lt 0) { return 'Unknown' }; $units=@('B','KB','MB','GB','TB','PB','EB'); $i=0; while ($v -ge 1000 -and $i -lt 6) { $v/=1000; $i++ }; $v=[math]::Round($v,2,[MidpointRounding]::AwayFromZero); if ($v -ge 1000 -and $i -lt 6) { $v/=1000; $i++ }; return ($v.ToString('0.##',[Globalization.CultureInfo]::InvariantCulture)+' '+$units[$i]) }; ";
    let script = format!("{prefix}{script}");
    run_observed("WindowsPowerShell/v1.0/powershell.exe", &["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", &script], output)
}
#[cfg(windows)]
pub fn is_admin() -> bool {
    use std::ffi::c_void;
    use std::ptr::null_mut;
    #[link(name = "advapi32")]
    extern "system" {
        fn CreateWellKnownSid(kind: i32, domain: *mut c_void, sid: *mut c_void, size: *mut u32) -> i32;
        fn CheckTokenMembership(token: *mut c_void, sid: *mut c_void, member: *mut i32) -> i32;
    }
    let mut storage = [0u32; 17]; // 68 bytes, aligned for a Windows SID.
    let mut size = std::mem::size_of_val(&storage) as u32;
    let sid = storage.as_mut_ptr().cast::<c_void>();
    let mut member = 0i32;
    // WinBuiltinAdministratorsSid = 26. Null token checks the effective token.
    // Both pointers refer to live, correctly aligned storage of the declared sizes.
    unsafe { CreateWellKnownSid(26, null_mut(), sid, &mut size) != 0 && CheckTokenMembership(null_mut(), sid, &mut member) != 0 && member != 0 }
}
#[cfg(not(windows))]
pub fn is_admin() -> bool { false }

pub fn valid_drive(s: &str) -> bool { let b = s.as_bytes(); b.len() == 2 && b[0].is_ascii_uppercase() && b[1] == b':' }
#[cfg(windows)]
mod volumes {
    use super::*;
    use std::ptr::null_mut;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn GetVolumeInformationW(root: *const u16, name: *mut u16, name_len: u32, serial: *mut u32, max_component: *mut u32, flags: *mut u32, filesystem: *mut u16, fs_len: u32) -> i32;
        fn GetDiskFreeSpaceExW(root: *const u16, available: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        fn GetThreadErrorMode() -> u32;
        fn SetThreadErrorMode(mode: u32, old: *mut u32) -> i32;
    }
    struct ErrorMode(u32);
    impl Drop for ErrorMode { fn drop(&mut self) { unsafe { SetThreadErrorMode(self.0, null_mut()); } } }
    fn text(v: &[u16]) -> String { String::from_utf16_lossy(&v[..v.iter().position(|&x| x == 0).unwrap_or(v.len())]) }
    pub fn one(id: &str) -> Option<Drive> {
        if !valid_drive(id) { return None; }
        let root = [u16::from(id.as_bytes()[0]), 58, 92, 0];
        // Suppress modal "insert disk" errors on this worker only, and restore the previous mode.
        let mut old = 0;
        let _mode = unsafe { if SetThreadErrorMode(GetThreadErrorMode() | 1, &mut old) != 0 { Some(ErrorMode(old)) } else { return None; } };
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        if !matches!(kind, 2 | 3) { return None; }
        let (mut name, mut fs) = ([0u16; 261], [0u16; 261]);
        let known = unsafe { GetVolumeInformationW(root.as_ptr(), name.as_mut_ptr(), name.len() as u32, null_mut(), null_mut(), null_mut(), fs.as_mut_ptr(), fs.len() as u32) != 0 };
        let (mut available, mut total) = (0u64, 0u64);
        let capacity = known && unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut available, &mut total, null_mut()) != 0 };
        Some(Drive { id: id.into(), filesystem: known.then(|| text(&fs)), kind, size: capacity.then_some(total), free: capacity.then_some(available), label: known.then(|| text(&name)) })
    }
    pub fn all() -> Result<Vec<Drive>> {
        let mask = unsafe { GetLogicalDrives() };
        if mask == 0 { return Err(err(io::Error::last_os_error())); }
        Ok((0..26).filter(|i| mask & (1u32 << i) != 0).filter_map(|i| one(&format!("{}:", char::from(b'A' + i as u8)))).collect())
    }
}
#[cfg(windows)]
pub fn drives() -> Result<Vec<Drive>> { volumes::all() }
#[cfg(not(windows))]
pub fn drives() -> Result<Vec<Drive>> { Err("Windows 10/11 required for volume discovery".into()) }
fn supported(d: &Drive) -> bool { matches!(d.filesystem.as_deref(), Some("NTFS" | "FAT" | "FAT32" | "exFAT")) && d.size.unwrap_or(0) > 0 }
fn resolve_drive(id: Option<&str>) -> Result<Drive> {
    let id = id.ok_or("Select a drive")?;
    if !valid_drive(id) { return Err("Invalid drive identifier".into()); }
    #[cfg(windows)] let drive = volumes::one(id);
    #[cfg(not(windows))] let drive: Option<Drive> = None;
    drive.filter(supported).ok_or_else(|| "Drive unavailable or unsupported filesystem".into())
}
/// Decimal byte units (1 KB = 1000 B); never interpret arbitrary numeric text.
pub fn format_bytes(value: Option<u64>) -> String {
    let Some(value) = value else { return "Unknown".into(); };
    let units = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];
    let n = u128::from(value);
    let mut scale = 1u128;
    let mut unit = 0;
    while unit < units.len()-1 && n >= scale*1000 { scale *= 1000; unit += 1; }
    if unit == 0 { return format!("{value} B"); }
    let mut rounded = (n*100 + scale/2)/scale;
    if rounded >= 100_000 && unit < units.len()-1 { scale *= 1000; unit += 1; rounded = (n*100+scale/2)/scale; }
    let whole = rounded/100;
    let fraction = rounded%100;
    let number = if fraction == 0 { whole.to_string() } else if fraction.is_multiple_of(10) { format!("{whole}.{}",fraction/10) } else { format!("{whole}.{fraction:02}") };
    format!("{number} {}",units[unit])
}
fn metadata(d: &Drive) -> Step {
    let used = d.size.zip(d.free).and_then(|(size,free)|size.checked_sub(free));
    let percent = match (used,d.size) { (Some(used),Some(size)) if size>0 => format!("{:.1}%",used as f64/size as f64*100.0), _=>"Unknown".into() };
    Step { program: "FastSuite volume metadata".into(), arguments: vec![d.id.clone()], exit_code: None, output: format!("Filesystem: {}\nCapacity: {}\nUsed: {} ({})\nAvailable: {}\nCheck: Volume information only; filesystem integrity and physical health not tested.", d.filesystem.as_deref().unwrap_or("Unknown"), format_bytes(d.size), format_bytes(used), percent, format_bytes(d.free)), stderr: String::new() }
}
fn failed_step(program: &str, id: &str, error: String) -> Step { Step { program: program.into(), arguments: vec![id.into()], exit_code: None, output: String::new(), stderr: error } }
fn emit_step(step: &Step, output: &(impl Fn(String) + Sync)) {
    output(format!("\n> {} {}\n{}\n", step.program, step.arguments.join(" "), step.output));
    if !step.stderr.is_empty() { output(format!("[stderr] {}\n", step.stderr)); }
}
fn quick_drive(d: &Drive, elevated: bool, steps: &mut Vec<Step>, output: &(impl Fn(String) + Sync)) {
    let step = metadata(d);
    emit_step(&step, output);
    steps.push(step);
    if d.filesystem.as_deref() == Some("NTFS") && elevated {
        steps.push(run_observed("fsutil.exe", &["dirty", "query", &d.id], output).unwrap_or_else(|e| failed_step("fsutil dirty query", &d.id, e)));
    } else {
        let step = Step { program: "FastSuite quick check".into(), arguments: vec![d.id.clone()], exit_code: None, output: if d.filesystem.as_deref() != Some("NTFS") { "Dirty-bit check is not supported by FastSuite for this filesystem; integrity unknown. Choose Full scan to verify the filesystem.".into() } else { "Administrator privileges required for the NTFS dirty-bit check; integrity unknown. Choose Full scan to verify the filesystem.".into() }, stderr: String::new() };
        emit_step(&step, output);
        steps.push(step);
    }
}
pub fn execute(action: Action, drive: Option<String>, approved: bool, backed_up: bool) -> Result<Report> {
    execute_with_progress(action, drive, approved, backed_up, |_| {})
}
pub fn execute_with_progress(action: Action, drive: Option<String>, approved: bool, backed_up: bool, progress: impl FnMut(String)) -> Result<Report> { execute_with_output(action,drive,approved,backed_up,progress, |_| {}) }
pub fn execute_with_output(action: Action, drive: Option<String>, approved: bool, backed_up: bool, mut progress: impl FnMut(String), output: impl Fn(String) + Sync) -> Result<Report> {
    let run = |program: &str, args: &[&str]| run_observed(program,args,&output);
    let ps = |script: &str| ps_observed(script,&output);
    if action.modifies_system() && !approved { return Err("Explicit repair approval required".into()); }
    if action == Action::RepairDrive && !backed_up { return Err("Confirm a current backup before filesystem repair".into()); }
    let elevated = is_admin();
    if action.requires_admin() && !elevated { return Err("This action requires an elevated FastSuite session. Close FastSuite and start it using Run as administrator.".into()); }
    let started = timestamp();
    let mut steps = Vec::new();
    let mut note = String::from("Native command output is retained. Exit codes are not a universal health score.");
    progress("Preparing diagnostic…".into());
    match action {
        Action::SystemInfo => steps.push(ps("Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber,@{Name='Total memory';Expression={Format-FSBytes ($_.TotalVisibleMemorySize * 1024)}},@{Name='Free memory';Expression={Format-FSBytes ($_.FreePhysicalMemory * 1024)}},LastBootUpTime | Format-List; Get-CimInstance Win32_Processor | Select-Object Name,NumberOfCores,NumberOfLogicalProcessors,LoadPercentage | Format-List")?),
        Action::Drives => { for drive in drives()? { let step = metadata(&drive); emit_step(&step, &output); steps.push(step); } },
        Action::DiskHealth => steps.push(ps("Get-PhysicalDisk | Select-Object FriendlyName,MediaType,HealthStatus,OperationalStatus,@{Name='Capacity';Expression={Format-FSBytes $_.Size}} | Format-Table -AutoSize")?),
        Action::Network => steps.push(run("ipconfig.exe", &["/all"])?),
        Action::VerifyNetwork => steps.push(ps("Get-NetAdapter | Select-Object Name,Status,LinkSpeed | Format-Table -AutoSize; Get-DnsClientServerAddress | Format-Table -AutoSize")?),
        Action::Startup => steps.push(ps("Get-CimInstance Win32_StartupCommand | Select-Object Name,Location,Command | Format-List")?),
        Action::Processes => steps.push(ps("Get-Process | Sort-Object WorkingSet64 -Descending | Select-Object -First 25 ProcessName,Id,CPU,@{Name='Working set';Expression={Format-FSBytes $_.WorkingSet64}} | Format-Table -AutoSize")?),
        Action::Gpu => steps.push(ps("Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion,VideoProcessor,CurrentRefreshRate | Format-List")?),
        Action::WindowsUpdates => steps.push(ps("Get-HotFix | Sort-Object InstalledOn -Descending | Select-Object -First 20 HotFixID,Description,InstalledOn | Format-Table -AutoSize")?),
        Action::Roblox => steps.push(ps("$p=Join-Path $env:LOCALAPPDATA 'Roblox'; if(Test-Path -LiteralPath $p){Get-ChildItem -LiteralPath (Join-Path $p 'Versions') -Directory -ErrorAction SilentlyContinue | Select-Object Name,LastWriteTime | Format-Table -AutoSize; Get-ChildItem -LiteralPath (Join-Path $p 'logs') -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 10 Name,@{Name='Size';Expression={Format-FSBytes $_.Length}},LastWriteTime | Format-Table -AutoSize}else{'Roblox local directory not found'}")?),
        Action::VerifyWindows => { progress("DISM component store status (1/2)".into()); steps.push(run("Dism.exe", &["/Online","/Cleanup-Image","/CheckHealth"])?); progress("SFC file verification (2/2)".into()); steps.push(run("sfc.exe", &["/verifyonly"])?); },
        Action::QuickAll | Action::ScanAll => {
            let quick = action == Action::QuickAll;
            progress("Discovering local volumes…".into());
            let disks = drives()?;
            let total = disks.iter().filter(|d| supported(d)).count();
            let mut failures = 0;
            if total == 0 { output("[No available supported local volumes to check.]\n".into()); }
            for (i, d) in disks.iter().filter(|d| supported(d)).enumerate() {
                progress(format!("{} {} ({}/{})", if quick { "Quick check" } else { "Full read-only scan" }, d.id, i+1, total));
                if quick { quick_drive(d, elevated, &mut steps, &output); } else {
                    match run("chkdsk.exe", &[&d.id]) { Ok(step) => { if step.exit_code != Some(0) { failures += 1; } steps.push(step); }, Err(e) => { failures += 1; steps.push(failed_step("chkdsk.exe", &d.id, e)); } }
                }
            }
            note = if quick { format!("Quick metadata / elevated NTFS dirty-bit checks on {total} volumes; {} unavailable or unsupported. Not a full filesystem scan or hardware health test. Review each result.", disks.len()-total) } else { format!("Full read-only CHKDSK attempted on {total} volumes; {} unavailable/unsupported, {failures} nonzero or failed commands. No forced dismount or repair. Review results.", disks.len()-total) };
        },
        Action::QuickDrive | Action::ScanDrive => {
            let d = resolve_drive(drive.as_deref())?;
            if action == Action::QuickDrive { progress(format!("Quick check {}", d.id)); quick_drive(&d, elevated, &mut steps, &output); note = "Quick metadata / elevated NTFS dirty-bit check only. Not a complete filesystem scan or hardware health test.".into(); }
            else { progress(format!("Full read-only CHKDSK on {} — duration depends on filesystem and device", d.id)); steps.push(run("chkdsk.exe", &[&d.id])?); note = "Read-only CHKDSK; active volume changes can affect results.".into(); }
        },
        Action::RepairWindows => { progress("DISM component repair (1/2)".into()); let first = run("Dism.exe", &["/Online","/Cleanup-Image","/RestoreHealth"])?; let ok = first.exit_code == Some(0); steps.push(first); if ok { progress("SFC system file repair (2/2)".into()); steps.push(run("sfc.exe", &["/scannow"])?); } else { note = "DISM did not return success; SFC repair was skipped. Review output and retry manually if appropriate.".into(); } },
        Action::RepairDrive => { let d = resolve_drive(drive.as_deref())?; let root = std::env::var("SystemDrive").map_err(err)?; if d.id.eq_ignore_ascii_case(&root) { return Err("System volume repair must be scheduled manually in Windows; v0.1 does not queue boot repairs.".into()); } progress(format!("Filesystem repair on {} — do not interrupt", d.id)); steps.push(run("chkdsk.exe", &[&d.id,"/f"])?); note = "No forced dismount or automatic scheduling. Locked volumes may refuse repair. Review native output and rescan afterwards.".into(); }
    }
    Ok(Report { action, started, finished: timestamp(), steps, note })
}
fn read_settings(path: &Path) -> Result<Settings> { let s: Settings = serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)?; s.validate()?; Ok(s) }
pub fn settings(dir: &Path) -> Result<Settings> { let p = dir.join("settings.json"); if !p.exists() { Ok(Settings::default()) } else { read_settings(&p) } }
pub fn save_settings(dir: &Path, s: &Settings) -> Result<()> {
    s.validate()?; fs::create_dir_all(dir).map_err(err)?;
    let path = dir.join("settings.json"); let tmp = dir.join("settings.tmp");
    if path.exists() && read_settings(&path).is_ok() { fs::copy(&path, dir.join("settings.backup.json")).map_err(err)?; }
    fs::write(&tmp, serde_json::to_vec_pretty(s).map_err(err)?).map_err(err)?;
    fs::rename(&tmp, &path).map_err(err)
}
pub fn recover_settings(dir: &Path) -> Result<Recovery> {
    let path = dir.join("settings.json");
    if path.exists() && read_settings(&path).is_ok() { return Ok(Recovery { status: "healthy".into(), detail: "Settings validated. No changes made.".into() }); }
    let backup = read_settings(&dir.join("settings.backup.json")).ok();
    let had_backup = backup.is_some();
    if path.exists() { let target = dir.join(format!("settings.corrupt.{}.{}.json", timestamp(), std::process::id())); if target.exists() { return Err("Quarantine filename already exists; no changes made".into()); } fs::rename(&path, target).map_err(err)?; }
    save_settings(dir, &backup.unwrap_or_default())?;
    Ok(Recovery { status: "recovered".into(), detail: if had_backup { "Restored validated settings backup." } else { "Restored default settings; invalid original preserved if present." }.into() })
}
pub fn save_report(dir: &Path, report: &Report) -> Result<String> {
    let dir = dir.join("reports"); fs::create_dir_all(&dir).map_err(err)?;
    let unique = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let path = dir.join(format!("{}-{}-{:?}.json", unique, std::process::id(), report.action));
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(err)?;
    serde_json::to_writer_pretty(&mut f, report).map_err(err)?; f.sync_all().map_err(err)?; Ok(path.display().to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn bounded_capture_drains_all() {
        let mut reader = io::Cursor::new(vec![b'x'; 300_000]);
        let (kept, cut) = capture(&mut reader, CAPTURE_LIMIT).unwrap();
        assert_eq!(kept.len(), CAPTURE_LIMIT);
        assert!(cut);
        assert_eq!(reader.position(), 300_000);
    }
    #[test] fn exact_capture_and_unicode_preview() {
        assert!(!capture(&b"abc"[..], 3).unwrap().1);
        let mut text = "aéz".to_owned();
        limit_preview(&mut text, 2);
        assert!(text.starts_with("a\n[Preview"));
    }
    #[test] fn drive_validation() { for x in ["C:","Z:"] { assert!(valid_drive(x)); } for x in ["c:","C:\\","C: /f","C:&", "", "é:"] { assert!(!valid_drive(x)); } }
    #[test] fn approval_gate() { assert!(execute(Action::RepairWindows,None,false,false).unwrap_err().contains("approval")); assert!(execute(Action::RepairDrive,Some("D:".into()),true,false).unwrap_err().contains("backup")); }
    #[test] fn quick_checks_are_not_repairs() { for action in [Action::QuickAll, Action::QuickDrive] { assert!(!action.modifies_system()); assert!(!action.requires_admin()); } }
    #[test] fn metadata_is_not_integrity_result() { let d = Drive { id: "F:".into(), filesystem: Some("exFAT".into()), kind: 3, size: Some(512), free: Some(128), label: None }; let mut steps = Vec::new(); quick_drive(&d, true, &mut steps, &|_| {}); assert_eq!(steps.len(), 2); assert!(steps[1].output.contains("integrity unknown")); assert_eq!(steps[0].exit_code, None); }
    #[test] fn decimal_byte_units() {
        for (n,expected) in [(None,"Unknown"),(Some(0),"0 B"),(Some(999),"999 B"),(Some(1000),"1 KB"),(Some(100_000_000),"100 MB"),(Some(999_999),"1 MB"),(Some(4_000_491_503_616),"4 TB"),(Some(3_242_017_161_216),"3.24 TB"),(Some(u64::MAX),"18.45 EB")] { assert_eq!(format_bytes(n),expected); }
    }
    #[test] fn metadata_readable() { let d = Drive { id:"F:".into(),filesystem:Some("exFAT".into()),kind:3,size:Some(4_000_491_503_616),free:Some(3_242_017_161_216),label:None }; let step=metadata(&d); assert!(step.output.contains("Capacity: 4 TB")); assert!(step.output.contains("Used: 758.47 GB (19.0%)")); assert!(step.output.contains("Available: 3.24 TB")); assert!(!step.output.contains("Some(")); }
    #[test] fn invalid_theme() { assert!(Settings { theme: "other".into(), compact: false }.validate().is_err()); }
    #[test] fn recovery_roundtrip() { let p = std::env::temp_dir().join(format!("fastsuite-test-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())); let s = Settings { theme: "light".into(), compact: true }; save_settings(&p,&s).unwrap(); save_settings(&p,&Settings::default()).unwrap(); fs::write(p.join("settings.json"), "broken").unwrap(); assert_eq!(recover_settings(&p).unwrap().status,"recovered"); assert_eq!(settings(&p).unwrap().theme,"light"); fs::remove_dir_all(p).unwrap(); }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    #[test] fn bounded_live_capture() {
        let mut seen=String::new();
        let result=capture_live(&b"123456789"[..],5,|part|seen.push_str(&part)).unwrap();
        assert_eq!(result.0,b"12345"); assert!(result.1);
        assert!(seen.starts_with("12345")); assert!(seen.contains("capture limit"));
        assert!(!seen.contains("6789"));
    }

    struct Chunked<'a> { bytes: &'a [u8], size: usize }
    impl Read for Chunked<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = self.bytes.len().min(buf.len()).min(self.size);
            buf[..n].copy_from_slice(&self.bytes[..n]);
            self.bytes = &self.bytes[n..];
            Ok(n)
        }
    }

    #[test] fn live_utf8_across_read_boundaries() {
        let text = "Ready: café 🚀\r50%\r100%";
        for size in 1..=8 {
            let mut seen = String::new();
            let captured = capture_live(Chunked { bytes: text.as_bytes(), size }, CAPTURE_LIMIT, |part| seen.push_str(&part)).unwrap();
            assert_eq!(seen, text);
            assert_eq!(captured_text(captured), text);
        }
    }

    #[test] fn live_utf16_across_read_boundaries() {
        let text = "Ready: café 🚀\r100%";
        let mut bytes = vec![0xff, 0xfe];
        for unit in text.encode_utf16() { bytes.extend_from_slice(&unit.to_le_bytes()); }
        for size in 1..=8 {
            let mut seen = String::new();
            let captured = capture_live(Chunked { bytes: &bytes, size }, CAPTURE_LIMIT, |part| seen.push_str(&part)).unwrap();
            assert_eq!(seen, text);
            assert_eq!(captured_text(captured), text);
        }
    }

    #[test] fn quick_metadata_reaches_live_output() {
        let drive = Drive { id: "F:".into(), filesystem: Some("exFAT".into()), kind: 3, size: Some(512), free: Some(128), label: None };
        let seen = std::sync::Mutex::new(String::new());
        let mut steps = Vec::new();
        quick_drive(&drive, true, &mut steps, &|part| seen.lock().unwrap().push_str(&part));
        let seen = seen.into_inner().unwrap();
        assert_eq!(steps.len(), 2);
        assert!(seen.contains("Capacity: 512 B"));
        assert!(seen.contains("integrity unknown"));
    }
}
