param([Parameter(Mandatory=$true)][string]$Repository,[string]$PublicKeyPath,[switch]$SignedBuild)
$ErrorActionPreference='Stop'
if ($Repository -notmatch '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$' -or ($Repository.Split('/') | Where-Object { $_ -in '.', '..' })) { throw 'Use GitHub owner/repository, not a URL.' }
$env:FASTSUITE_UPDATE_REPO=$Repository
Remove-Item Env:FASTSUITE_UPDATE_PUBKEY -ErrorAction SilentlyContinue
$root=Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
 if ($PublicKeyPath) { $env:FASTSUITE_UPDATE_PUBKEY=(Get-Content -Raw -LiteralPath $PublicKeyPath).Trim(); if (-not $env:FASTSUITE_UPDATE_PUBKEY) {throw 'Empty public key'} }
 if ($SignedBuild) {
  if (-not $env:FASTSUITE_UPDATE_PUBKEY -or -not $env:TAURI_SIGNING_PRIVATE_KEY) {throw 'Signed builds require the public key and TAURI_SIGNING_PRIVATE_KEY'}
  $config=@{bundle=@{createUpdaterArtifacts=$true};plugins=@{updater=@{pubkey=$env:FASTSUITE_UPDATE_PUBKEY;endpoints=@("https://github.com/$Repository/releases/latest/download/latest.json")}}} | ConvertTo-Json -Depth 6 -Compress
  $overlay=Join-Path $root 'src-tauri/tauri.release.generated.json'
  [IO.File]::WriteAllText($overlay,$config,[Text.UTF8Encoding]::new($false))
  npm run build -- --config $overlay
 } else { npm run build }
 if ($LASTEXITCODE -ne 0) {throw "Build failed: $LASTEXITCODE"}
} finally { Pop-Location }
