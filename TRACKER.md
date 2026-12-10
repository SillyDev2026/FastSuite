# FastSuite maintenance tracker
Baseline: v0.1.0, source candidate. Latest candidate: v0.1.4 readable sizes and signed updater foundation (Windows verification pending). Created December 1, 2026 (America/Anchorage).

| Date | Phase | Scope |
|---|---|---|
| Dec 2 | Day 1 | Build/toolchain, Rust compile errors, Windows CI, dependency lockfiles, safety audit |
| Dec 3 | Day 2 | Performance, UI responsiveness, background jobs, output handling and benchmark harness |
| Dec 4 | Day 3 | Regression/security tests, recovery failures, documentation, release readiness |
| Dec 5 | Day 4 | Feature/QoL increment, likely v0.2.0 candidate if gates pass |
| Dec 6–8 | Next days 1–3 | Stabilization |
| Dec 9 | Next day 4 | Feature/QoL increment |

## Release gates
- Never label a source candidate verified without real build/test evidence.
- Keep previous known-good artifacts and record test environment, commands and outcomes.
- No arbitrary shell IPC, forced dismount, automatic destructive repair, registry cleaners, unsupported speed claims or fabricated tests.
- Document any new feature, regression, migration, performance measurements, and unresolved blockers.
- Ensure consistent package/Cargo/Tauri/UI version and changelog.
- Priorities: Windows build, close/operation lifecycle, per-volume error isolation, live progress, cross-process locking, signed updates, app recovery, backup, monitoring and remaining modules.
- Keep user data local; avoid transmitting diagnostics.

## Performance focus
Initial 0.1.x optimization was one-time; keep the original four-day cycle with feature/minor increments when gates pass. Measure full process tree including WebView2, avoid idle timers, benchmark before changing allocator or UI framework. Preserve earlier candidates; do not promote to 0.2 unless release gates pass.

December 2 feedback: user reports smooth UI but slow disk checks and wants faster actual EXE launch. Verify native inventory, quick/full distinction, scan progress, busy-close guard, executable startup benchmarking on Windows. Preserve previous source and do not claim measured performance until tested.

December 2 follow-up: verify human-readable size output on exFAT/NTFS, configure actual public GitHub repository and trusted signing key, validate draft release assets and Windows NSIS upgrade from 0.1.4 to next version in a VM. Never publish unverified builds or expose private keys. Preserve existing four-day cadence.

## v0.1.4 candidate
Portable signed update and visible command output added. Preserve four-day cycle. Next: compile on Windows, test trusted release signing, verify exact-path replacement including spaces and renamed EXEs, reject tampering, test locked file and rollback in VM, verify live command encoding/streaming. No native results claimed.

## GitHub maintenance integration
The public repository is [SillyDev2026/FastSuite](https://github.com/SillyDev2026/FastSuite). Follow [the engineering runbook](docs/MAINTENANCE.md) for the daily four-day cycle, candidate commits, test evidence, and signed release gates. Use the latest remote main as the starting point and reconcile Library candidates before editing. Both dependency lockfiles and the quick_drive callback fix are present in the v0.1.4 repository snapshot. Windows build and portable update verification remain pending until actual evidence is recorded.

## December 2: release staging and v0.1.5 performance
Release branch created from verified source history (not a verified binary). Startup subscriptions and bootstrap now run in parallel, and diagnostic output painting is batched. The full v0.1.5 manual ZIP source candidate must still be synchronized with this branch; the branch remains v0.1.4 until then. Release workflow intentionally fails until migration is complete and lockfiles and Windows validation pass. Publish reviewed Windows ZIP + SHA-256 via GitHub Releases only; no signed auto-updater in v0.1.5. Main remains unchanged. Keep existing four-day tracker schedule. Baseline user screenshot 77.3 MB whole app, 3.7 MB Rust; actual Windows performance comparison remains pending.

## December 3 — Day 2 stabilization
Windows validation run 46939698741: npm test and cargo test --workspace passed; Clippy failed on three core lints, release build skipped. Fixed UTF-16 chunk decoding and divisibility lints (ea1704e33cf848112966c0bad2bed2de38554e85), and clipboard now reads latest buffered output (2cb4b0492ef62b5f920755510d0dd74aeda43e6e). v0.1.5 Library candidate has eight passing Node tests; full manual ZIP migration and regenerated lockfiles remain pending. No measured startup/RAM improvement or verified release. Main unchanged.

## December 5 — Day 4
Release head a94b6faf failed Windows CI run 47077984547. Scoped report-tail fix 3f82365fc8884a00d7020a9b03f67e63c6578fe9 committed. Local v0.1.5 manual ZIP candidate: 10 Node tests passed; Cargo unavailable and npm offline lockfile generation ENOTCACHED. Full migration and native validation pending; minor bump deferred. No measured performance change or published release.

## December 10 — cycle 3, day 1
Windows validation run 48269379854 succeeded for ace633791a2987ddcd1dfeda56152736d04f8900 (legacy remote source, not manual ZIP candidate). Local v0.1.5 source Update.cmd now uses npm ci when locked, explicit x64 tests and Clippy, and is included in the migration allowlist. 13 Node tests passed, including static helper regression. Windows CMD execution and full migration remain pending; local Cargo unavailable, npm offline ENOTCACHED and direct Git DNS failure. No verified stable binary or performance measurements. Main unchanged.
