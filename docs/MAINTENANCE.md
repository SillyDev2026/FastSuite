# FastSuite engineering maintenance runbook

This repository is the shared source of truth for future FastSuite changes. The FastSuite Four-Day Tracker runs daily at 15:00 America/Anchorage. The cycle is anchored to December 2, 2026 (local calendar date); do not restart it when a run is missed.

## Repeating cycle

| Phase | First date | Engineering work |
|---|---|---|
| Day 1 | 2026-12-02 | Build, correctness, compiler errors, repair safety, lockfiles and Windows CI |
| Day 2 | 2026-12-03 | CPU/RAM, full WebView2 process tree, startup, UI responsiveness, bounded streaming and native diagnostic latency |
| Day 3 | 2026-12-04 | Regression/security/recovery tests, benchmarks, documentation and release readiness |
| Day 4 | 2026-12-05 | Meaningful features and QoL; minor version increment only if release gates pass |

Phase = 1 + (elapsed local calendar days since anchor modulo 4). Next cycle starts December 6. Days 1–3 prioritize real patches rather than reports alone. Do not force a release on day 4.

## Repository resources

- [Tracker](../TRACKER.md), [changelog](../CHANGELOG.md), [README](../README.md)
- [Core diagnostics](../crates/fast-core/src/lib.rs), [Tauri backend](../src-tauri/src/main.rs), [portable updater](../src-tauri/src/portable.rs), [update discovery](../src-tauri/src/updates.rs)
- [Recovery CLI](../apps/recovery/src/main.rs), [UI](../ui/), [tests](../tests/)
- [Cargo lockfile](../Cargo.lock), [Node lockfile](../package-lock.json)
- [Windows CI](../.github/workflows/ci.yml), [signed release workflow](../.github/workflows/release.yml), [update setup](UPDATES.md)
- [Resource measurement](../tools/Measure-FastSuite.ps1), [startup measurement](../tools/Measure-Startup.ps1), [updater configuration](../tools/Configure-Updates.ps1)

## Daily patch procedure

1. Read the latest main commit, tracker, changelog and latest release. Compare with the newest accessible Library candidate; do not overwrite newer remote work with an older ZIP. Record the base commit and distinguish candidate from verified release.
2. Inspect relevant source and open issues; implement scoped changes for the current phase. Use a separate branch and PR when practical, especially for security-sensitive changes. Never force-push or silently overwrite a newer head.
3. Update TRACKER.md and CHANGELOG.md for actual changes. Keep package, Cargo, Tauri and UI versions aligned if a version changes. Keep lockfiles in sync with manifests.
4. Run the available checks below. Inspect Windows CI results for the exact candidate commit. Record failures and unavailable tests explicitly; do not claim unrun tests passed.
5. Commit actual changes and record commit/PR URL, changed paths, test evidence and blockers. Preserve a unique version/date/status source archive in the Library when possible, separately from the verified release.
6. Use signed draft releases only after source validation; publishing a stable release requires successful Windows tests and review. Keep the signing identity stable.

## Validation checklist

Run on Windows from the project root, with Rust MSVC, Node and Tauri prerequisites installed:

```powershell
npm ci
npm test
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
npm run build
cargo build --release --locked -p fastsuite-recovery
```

Run each command successfully before proceeding. If manifests intentionally change, regenerate and review lockfiles before locked validation. Verify the workflow logs, executable artifacts and exact commit; an uploaded source file is not proof of compilation.

Native validation in a VM or approved test environment: launch and close behavior, standard-user/elevated boundaries, read-only quick/full check distinction, multi-volume isolation, bounded Unicode output, disk metadata units, recovery/backup, UI scale and live progress. Never run real repairs on the user's PC without explicit permission.

Performance: measure equivalent release builds on the same system and workload, repeat trials; capture startup, full process-tree CPU/private bytes/working set, navigation and diagnostic overhead separately. Distinguish native CHKDSK duration from application overhead. Do not invent performance results.

## Signed release and rollback gates

Use the existing manually dispatched signed workflow. Configure the trusted public-key variable FASTSUITE_UPDATE_PUBKEY and private signing secrets in GitHub Actions; never commit or log private keys. Preserve the signing key and app identifier. Validate installer signature/latest.json plus portable executable, manifest and signature. In a VM test exact-path replacement, paths containing spaces, renamed executable, rejection of tampering/downgrades, locked files and rollback after startup failure. Do not publish an unverified draft or replace the last verified release. See UPDATES.md.

## Daily evidence template

```text
Date / phase:
Base commit / candidate version:
Changed files / commit or PR:
Actual test commands and outcomes:
Windows CI run URL / status:
Performance baseline and candidate (environment, trials, units):
Security / recovery findings:
Release status: source candidate | verified (with evidence)
Remaining blockers / next phase:
```

## Safety and scope

No arbitrary shell IPC, unattended destructive repairs, forced dismount, unsafe cancellation, credential disclosure, telemetry of local diagnostic reports, unsupported optimization claims or unrelated project changes. Maintain the responsive percentage-based UI. Preserve useful functionality and distinguish metadata from filesystem integrity and physical health.

Initial repository snapshot on December 2, 2026: v0.1.4 source, including corrected four-argument quick_drive calls, workspace license inheritance, both lockfiles, CI and signed release definitions. This is a source inspection, not verified Windows build or signed release evidence.
