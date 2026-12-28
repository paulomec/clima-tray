$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

# Garante cargo no PATH se instalado via rustup nesta sessão
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
}

Write-Host "==> Compilando clima-tray (release)..." -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) {
    throw "Falha no cargo build --release."
}

$isccCandidates = @(
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
)
$iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
    throw "ISCC.exe (Inno Setup 6) não encontrado. Instale via: winget install --id JRSoftware.InnoSetup"
}

Write-Host "==> Gerando instalador com Inno Setup..." -ForegroundColor Cyan
& $iscc "installer\clima-tray.iss"
if ($LASTEXITCODE -ne 0) {
    throw "Falha ao compilar o instalador Inno Setup."
}

$setup = Get-Item "dist\clima-tray-setup-*.exe" | Sort-Object LastWriteTime -Descending | Select-Object -First 1
$sizeMb = [math]::Round($setup.Length / 1MB, 2)
Write-Host "==> Pronto: $($setup.FullName) ($sizeMb MB)" -ForegroundColor Green
