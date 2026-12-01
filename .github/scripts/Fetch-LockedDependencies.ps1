$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
. (Join-Path $PSScriptRoot 'Log.ps1')

$delays = 5, 10, 20, 30
for ($attempt = 1; $attempt -le 5; $attempt++) {
    cargo fetch --locked
    $status = $LASTEXITCODE
    if ($status -eq 0) { exit 0 }
    if ($attempt -eq 5) {
        Write-CiLog ERROR 'Locked dependency fetch failed after five attempts'
        exit $status
    }
    $delay = $delays[$attempt - 1]
    Write-CiLog WARNING "Locked dependency fetch attempt $attempt of 5 failed; retrying in ${delay}s"
    Start-Sleep -Seconds $delay
}
