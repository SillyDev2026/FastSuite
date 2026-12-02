# FastSuite v0.1.4 — development preview

A Windows 10/11-first local desktop maintenance workspace. Rust backend, Tauri 2 shell, HTML/CSS/JavaScript UI. This is a **source release**, not a signed installer or verified native binary. No automatic telemetry or remote commands.

## Start on Windows

Install Rust stable with MSVC, Visual Studio Build Tools (Desktop development with C++ and Windows SDK), Node.js LTS, and Microsoft Edge WebView2 Runtime if missing. See https://v2.tauri.app/start/prerequisites/ for platform requirements.

Open PowerShell in the extracted project folder:

```powershell
npm install
npm test
cargo test -p fast-core
npm run dev
```

To create a Windows NSIS installer and the independent settings recovery executable:

```powershell
npm run build
cargo build --release -p fastsuite-recovery
```

Look in `target/release/bundle/nsis` and `target/release/fastsuite-recovery.exe`. The GitHub workflow also builds Windows artifacts when pushed to a repository; no repository or release is created by this source package. Dependencies are not yet locked because Cargo is unavailable in the creation environment. Generate and commit Cargo.lock and package-lock.json after the first successful Windows build. The recovery CLI is built separately and not bundled by default.

## Current scope

- Overview: system inventory, disk provider health, process and startup snapshots, networking and installed hotfix records.
- Repair: DISM CheckHealth and SFC verify-only; explicit Windows repair using DISM RestoreHealth and SFC; quick checks (metadata and elevated NTFS dirty-bit queries), sequential read-only full CHKDSK on supported mounted local volumes; targeted non-system volume repair using CHKDSK /f, with explicit approval and a current backup confirmation. No forced dismount, surface scan, automatic reboot, or boot repair.
- Storage: native Win32 volume inventory and available-space meters (caller quotas may apply), separate Quick check and Full scan, physical disk provider status. Not a universal SMART scanner; USB enclosures may not expose health data.
- Gaming, Monitor, Optimize: GPU, process, and startup diagnostics only. No automatic optimization or launcher yet.
- Network: adapter and DNS information; no automatic reset.
- Roblox: local versions and recent log metadata; no installer modifications.
- Updates: installed hotfix inventory; no download/install updater or signing configuration yet.
- Recovery: validated settings backup and quarantine, default fallback, independent command-line recovery. Does not restore executable binaries or roll back Windows repairs.
- Backup, Transfer, Developer, advanced Files: clearly marked future work. Files has volume inventory only.
- Settings: local theme and compact density.

Run as a standard user by default. To enable protected commands, close the application and explicitly launch it as administrator. Never run repairs on a suspected failing drive before backing up irreplaceable data. Native commands may run for hours; do not interrupt them. Close applications accessing a volume before repair. Locked volume repairs can fail; do not interpret process completion as success. Review the raw output and re-scan. No universal repair guarantee or hardware repair capability.

Data is stored in `%LOCALAPPDATA%\com.fastsuite.desktop`; reports may contain private system and network data. Close the desktop before launching the recovery CLI. The single-job guard covers one application process, not multiple instances. Settings recovery does not restore files elsewhere. Native output decoding is best-effort for localized OEM code pages. Each command stream is capped at 128 KiB of captured bytes and explicitly marked if truncated; both pipes continue to drain. Saved reports contain the bounded capture, not unlimited output. The display is a shorter preview when saving succeeds. If saving fails, all bounded captured text is returned. Copy copies displayed text.

## Responsive design

A fraction of 0.2 maps to 20%, not 200 pixels. Major layout uses percentage tracks, fractional CSS Grid, flexible widths and viewport-relative typography. Relative `rem` limits and media queries prevent tiny unreadable controls and collapse the sidebar into a scrollable navigation row at narrow widths. Pixel values are restricted to thin borders and native window defaults. No fixed pixel positioning of content.

## Verification

- Node tests: 3 passed (JS syntax, version consistency, local references).
- Chromium UI QA: 90 page/width checks at 480, 640, 800, 1024, 1280 and 1920; mock quick/full scan routing, progress and navigation, startup handshake and optional marker, repair cancel/backup approval, settings and recovery flows passed. No actual Windows operations were run. `tests/browser_qa.py` is optional, requires Python Playwright and Chromium; change the executable path to suit your system.
- Rust compile, Clippy, Rust unit tests, WebView2 integration, NSIS installer, actual Windows actions, security/signing and performance benchmarks: not executed. A Windows CI workflow is included, but is not yet run. First stabilization pass must validate these before expanding repairs.

## Maintenance cycle

See `TRACKER.md`. Three stabilization days followed by one feature/QoL release day, repeated every four calendar days. Use SemVer; do not bump versions or publish a release solely to meet a calendar target. Keep verified releases separate from unverified source candidates.

## Official references

- Tauri configuration and IPC: https://v2.tauri.app/reference/config/ and https://v2.tauri.app/develop/calling-rust/
- CHKDSK: https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/chkdsk
- SFC: https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/sfc

## Performance stabilization (0.1.1)
The UI retains only the current module, has no periodic polling or continuous animation, and uses one WebView. Drive display inventory has a 30-second on-demand cache; Refresh drives bypasses it. Repairs do not trust this cache. Administrator detection uses Win32 CreateWellKnownSid and CheckTokenMembership rather than launching PowerShell. Release profile uses thin LTO, opt-level 3 and one codegen unit; benefit must be measured.

To measure actual Windows resource use, build both versions in release mode, launch one at a time, find its process ID in Task Manager, then run:

```powershell
.\tools\Measure-FastSuite.ps1 -RootProcessId 12345 -Seconds 60
```

Use the same PC, runtime and power mode; warm up for 30 seconds, measure idle, Storage navigation and diagnostic workloads separately, repeat three times. The script samples the root process and descendants, reports normalized CPU, private committed bytes and summed working sets. It can miss short-lived processes and shared external WebView processes; summed working sets may double-count pages. For full analysis use Windows Performance Recorder/Analyzer and WebView2 DevTools. The script and Win32 backend have not run on Windows in this environment. No measured CPU/RAM reduction is claimed.

References: https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance ; https://nnethercote.github.io/perf-book/build-configuration.html ; https://doc.rust-lang.org/cargo/reference/profiles.html ; https://learn.microsoft.com/windows/win32/api/securitybaseapi/nf-securitybaseapi-checktokenmembership ; https://developer.mozilla.org/en-US/docs/Web/API/Page_Visibility_API


## Startup and storage stabilization (0.1.2)

- Ordinary launch uses one asynchronous bootstrap IPC for administrator state and settings. The initial UI renders immediately, avoids a second complete dashboard render, and does not launch diagnostics or enumerate drives automatically. No periodic idle timer or ordinary-launch startup marker is used. Settings and repair calls use blocking workers rather than the UI thread.
- Drive discovery uses native `GetLogicalDrives`, `GetDriveTypeW`, `GetVolumeInformationW` and `GetDiskFreeSpaceExW`; mapped network and optical volumes are excluded. Unavailable removable media remains visible when the drive type is known. Targeted operations revalidate the selected volume rather than querying every drive. Thread-local error mode prevents critical-error dialog prompts during inventory. A sleeping or failing drive can still delay Windows API calls.
- **Quick check**: metadata only, plus `fsutil dirty query` for elevated NTFS sessions. No CHKDSK or surface scan. Dirty-bit results do not prove integrity; unsupported/non-elevated dirty-bit queries are explicitly unknown. Quick checks are not SMART or hardware tests. Use **Full scan** for actual read-only CHKDSK; full scans remain sequential and have no arbitrary time limit. The OS, filesystem, number of entries, USB speed and drive condition determine runtime. No forced dismount or automatic repair.
- Progress identifies the current volume or repair phase and elapsed time; no fake completion percentage. Ordinary window close is blocked while a guarded native operation is active. OS termination/power failure or multiple app instances remain outside this protection. All-drive full scans record failed volumes and continue; output previews retain beginning and ending where possible, while raw capture remains bounded at 128 KiB per stream.
- Native builds and Windows benchmarks remain unverified; only Node and Chromium mock tests were run here. No claimed speedup in seconds.

### Benchmark the actual EXE startup
Close FastSuite, compile the release (`npm run build`), then run this from the project directory in PowerShell:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\Measure-Startup.ps1 -ExePath .\target\release\fastsuite.exe -Runs 5
```

Use the actual built/installed EXE, not the setup EXE or `npm run dev`. Script measures process launch to the opt-in frontend-ready marker, including bootstrap and two animation frames, plus sampling overhead; it also reports Rust main-to-ready time. It closes the app gracefully between runs and never force-kills it. First run may not be cold; use WPR/WPA WebView2 traces for reliable cold-start measurements. Run separately from repair jobs. Use the same hardware, runtime and build mode for comparisons. A previous version without the marker cannot be measured with this exact script; use WPR/WPA or equivalent instrumentation on both. The script has not been executed on Windows here.

References: https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance ; https://learn.microsoft.com/en-us/windows/apps/develop/performance/app-startup-performance ; https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/fsutil-dirty ; https://learn.microsoft.com/en-us/windows/win32/api/fileapi/ ; https://learn.microsoft.com/en-us/windows/win32/api/errhandlingapi/nf-errhandlingapi-setthreaderrormode

## v0.1.4 report formatting and Dev Update
- Decimal byte units (B, KB, MB, GB, TB, PB, EB; 1000-based). Reports and drive inventory display human-readable capacity, used space and available space. The underlying inventory fields remain bytes. Known PowerShell storage/RAM/process/log-size fields use the same decimal convention; raw native tool output is intentionally preserved. Internal metadata reports show Information rather than an unavailable process exit code. Quick checks remain metadata-only for exFAT in this build, not a claim about the disk's integrity.
- Tools → Dev Update checks public GitHub stable releases on page entry or manual refresh. No startup network activity. Signed Tauri installer delivery is gated on repository/key configuration, explicit approval and the operation lock. See [docs/UPDATES.md](docs/UPDATES.md). Repository could not be verified, so source defaults to unconfigured rather than pointing to an unrelated project.
- Accurate subsecond activity elapsed time, and Storage reloads after navigating during recovery/settings/update operations.
- Validation: four Node tests, 96 mocked responsive page/width checks and mocked install confirmation/cancellation. Rust/Windows compilation, signed release workflow and live install not verified here.

## v0.1.4 portable updates and Command Center
Use Tools → Dev Update → Update FastSuite in place for a configured signed portable Windows x64 release. See [UPDATES.md](docs/UPDATES.md). The source folder does not need to change. Built-in commands show live bounded output in Activity (native buffering may delay updates); Tools → Command Center also launches a separate interactive Windows CMD with explicit approval. It is not an embedded interactive terminal. Native Windows execution and signed replacement still need validation.
