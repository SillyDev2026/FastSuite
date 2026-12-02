# GitHub Dev Update (Windows NSIS and portable x64)

This build checks the public GitHub Releases API only after opening Tools → Dev Update or clicking Check for updates. No automatic startup network requests or background timer. Stable SemVer tags such as v0.1.4 only. Metadata is not a signature; Tauri verifies the downloaded installer using the embedded trusted public key. No arbitrary installer URLs or execution of source ZIPs. The update install command checks the reviewed version again, rejects downgrades and holds the diagnostic operation lock. Use installer mode for NSIS installations, or portable mode for a standalone Windows x64 release EXE. Portable mode replaces the exact current executable and retains a verified previous copy. Private GitHub repositories are not supported in this release (no tokens embedded).

## One-time setup (repository maintainer)
1. Create or confirm the actual public GitHub repository and push this source there. The repository is intentionally not guessed.
2. From the source directory run `npm install`, then `npx tauri signer generate -w "$env:USERPROFILE\.tauri\fastsuite.key"` in PowerShell. Keep the private key and password offline; never commit them. Preserve the same key across releases.
3. In GitHub repository Settings → Secrets and variables → Actions, create variable `FASTSUITE_UPDATE_PUBKEY` with the contents of `fastsuite.key.pub`. Create secrets `TAURI_SIGNING_PRIVATE_KEY` with the private key contents and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` with its password (if used). Do not share private key material in chat.
4. Run the **Signed Windows release candidate** workflow manually. It runs tests, builds NSIS and creates a draft GitHub release with the signed installer, signature and latest.json. Review artifacts, release notes and the Windows build; test installation and upgrade in a VM before publishing the draft. The latest stable release must be marked Latest on GitHub.
5. Manually install the first signed installer, v0.1.4, because old builds have no portable updater. Future versions must increase package/Cargo/Tauri versions consistently, use the same key and identifier and publish signed NSIS assets and latest.json. Open Dev Update and click Update FastSuite when a newer version is available.

## Local build
To monitor a public repository without enabling signed installation (replace owner/repository):
```powershell
.\tools\Configure-Updates.ps1 -Repository 'owner/repository'
```
To build with an embedded trusted key for installation from GitHub:
```powershell
.\tools\Configure-Updates.ps1 -Repository 'owner/repository' -PublicKeyPath "$env:USERPROFILE\.tauri\fastsuite.key.pub"
```
To create signed artifacts locally, set TAURI_SIGNING_PRIVATE_KEY and its password in your local environment, then add `-SignedBuild`. GitHub workflow is preferred for generating latest.json. Local source builds without repository/key remain fully usable for diagnostics, but Dev Update clearly reports configuration missing. Never use an unrelated repository or replace a public key based on remote response.

Reference: https://v2.tauri.app/plugin/updater/ . Native Windows compilation, installer signing and live GitHub upgrade have not been validated in this environment.

## Portable update
The signed-release workflow attaches `fastsuite-portable-windows-x64.exe`, `fastsuite-portable-windows-x64.json` and its `.sig` to the draft release. The manifest signs the version, architecture, size, filename and SHA-256 of the EXE. Keep the same signing key across releases. Manually build or download the first configured v0.1.4 executable, close the old one, and replace it at the desired location. Later, open Tools → Dev Update → Update FastSuite in place. The current path is displayed; only a verified newer stable release is accepted. Run as a standard user with write access to the executable directory. No installer or source extraction required.

The helper stages files in a temporary sibling `.fastsuite-update-*` directory on the same filesystem. It waits for the original process, validates the old and new files again, retains `previous.exe`, replaces the original path and launches the new binary. If launch fails or the process exits before reporting UI readiness, it attempts rollback. If the process remains alive but readiness is not confirmed, it leaves the backup intact and logs a recovery instruction instead of killing it. To recover manually, close all FastSuite processes, locate the transaction directory in `portable-update-status.txt` under the FastSuite local app data folder, and restore the verified `previous.exe` to the original path. Do not run or restore untrusted files. The transaction folder is retained intentionally; clean old backups manually after verifying the new build. Avoid simultaneous portable instances and never update from an untrusted or shared-writable folder. Native Windows replacement, rollback and signing require real-device or VM tests.

