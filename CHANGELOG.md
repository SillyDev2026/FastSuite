# FastSuite v0.1.4

- Portable signed-manifest updater with current-path replacement, backup and readiness-based recovery.
- Live bounded native command output, exit status, and a separate visible interactive CMD launcher.
- GitHub draft release assets for portable Windows x64.
- Preserves existing repair approval and disk backup gates.
- Windows compilation and live update/rollback not yet verified.

# v0.1.3 — human-readable storage and Dev Update

- Decimal byte units and usage totals in storage metadata and known diagnostic size fields. Clear internal report status and differentiated NTFS/exFAT limitations.
- Tools → Dev Update: stable GitHub release metadata, signed Tauri update installation with reviewed version recheck, explicit approval, operation lock and progress.
- Configurable repository/public key, draft signed-release workflow and setup guide. No automatic startup polling, unsigned installs, or embedded private key.
- Improved subsecond elapsed display and Storage navigation recovery.
- Node and mocked browser checks passed; native Windows build, signing and live upgrade pending.

# Changelog

## 0.1.2 — executable startup and disk-check stabilization candidate
- One asynchronous startup bootstrap; no second full dashboard render, no automatic disk scans or startup polling. Add opt-in executable launch benchmark with frontend-ready marker.
- Native Win32 local volume discovery and selected-volume validation; no PowerShell for inventory.
- Separate quick metadata/elevated NTFS dirty-bit checks from full read-only CHKDSK and explicit repair.
- Show active volume/phase and elapsed seconds; continue all-volume scans after per-volume failures. Serialize native drive discovery with jobs; prevent ordinary window close while native jobs run. Move settings I/O off the UI thread.
- Preserve end of saved-report preview when truncating; use unique report names; maintain existing repair approval and backup gates.
- Node tests and Chromium mock regression suite passed. No Rust compiler, Windows API execution, actual EXE startup or disk duration measurements in this environment.

## 0.1.1 — performance stabilization candidate
- Replace PowerShell administrator probe with native Win32 token membership check (Windows validation pending).
- Cache display-only drive inventory for 30 seconds; explicit refresh bypasses cache, repairs independently revalidate volumes.
- Bound stdout/stderr to 128 KiB per stream while draining both concurrently; explicitly mark truncation. Save bounded capture locally and send 4 KiB previews per stream when save succeeds. Keep saved report path visible; no loss of captured output on save failure.
- Cap saved-report UI display at 65,536 UTF-16 code units, skip redundant same-page navigation.
- Thin LTO, single codegen unit, release optimization; preserve panic unwinding.
- Add Windows process-tree measurement script and cache/capture regression tests.
- Node and Chromium mock tests passed; native Rust/Windows performance remains unverified.

## 0.1.0 — initial source candidate
- Responsive unified shell, 15 navigation pages, dark/light and compact mode.
- Windows diagnostic and explicit repair command allowlist, per-process job serialization, local JSON reports.
- Settings validation, backup/quarantine and standalone recovery CLI.
- Node and browser mock tests, Rust unit tests and Windows CI definition.
- Known limitations documented in README; no native compilation or installer verification yet.

## December 3 — Day 2 stabilization
Windows validation run 46939698741: npm test and cargo test --workspace passed; Clippy failed on three core lints, release build skipped. Fixed UTF-16 chunk decoding and divisibility lints (ea1704e33cf848112966c0bad2bed2de38554e85), and clipboard now reads latest buffered output (2cb4b0492ef62b5f920755510d0dd74aeda43e6e). v0.1.5 Library candidate has eight passing Node tests; full manual ZIP migration and regenerated lockfiles remain pending. No measured startup/RAM improvement or verified release. Main unchanged.
