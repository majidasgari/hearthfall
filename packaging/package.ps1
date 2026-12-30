# Builds Hearthfall in release mode and packages a Windows zip under dist/.
# Usage: powershell -ExecutionPolicy Bypass -File packaging/package.ps1
# Safe to re-run; stale staging is removed first.
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    & cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed ($LASTEXITCODE)" }

    $Dist = Join-Path $Root "dist"
    $Stage = Join-Path $Dist "hearthfall-windows"
    $Zip = Join-Path $Dist "hearthfall-windows.zip"

    if (Test-Path -LiteralPath $Stage) { Remove-Item -LiteralPath $Stage -Recurse -Force }
    if (Test-Path -LiteralPath $Zip) { Remove-Item -LiteralPath $Zip -Force }
    New-Item -ItemType Directory -Path $Stage -Force | Out-Null

    # Client binary is installed as `hearthfall.exe`.
    Copy-Item -LiteralPath (Join-Path $Root "target\release\hf_client.exe") -Destination (Join-Path $Stage "hearthfall.exe")

    # Relay server and headless tools.
    foreach ($bin in @("hf_server", "gen_assets", "sim_bench", "replay_verify", "ai_match")) {
        Copy-Item -LiteralPath (Join-Path $Root "target\release\$bin.exe") -Destination (Join-Path $Stage "$bin.exe")
    }

    Copy-Item -LiteralPath (Join-Path $Root "assets") -Destination (Join-Path $Stage "assets") -Recurse
    Copy-Item -LiteralPath (Join-Path $Root "docs") -Destination (Join-Path $Stage "docs") -Recurse
    Copy-Item -LiteralPath (Join-Path $Root "README.md") -Destination (Join-Path $Stage "README.md")

    $RunPs1 = @'
Set-Location -LiteralPath $PSScriptRoot
& .\hearthfall.exe @args
exit $LASTEXITCODE
'@
    Set-Content -LiteralPath (Join-Path $Stage "run.ps1") -Value $RunPs1 -Encoding ASCII

    Compress-Archive -Path $Stage -DestinationPath $Zip -Force
    Write-Output "packaged $Zip"
}
finally {
    Pop-Location
}
