$ErrorActionPreference = 'Stop'
$Toolchain = 'stable-x86_64-pc-windows-gnullvm'

Write-Host 'Checking ProjectAtlas Rust toolchain...' -ForegroundColor Cyan
rustup toolchain list
Write-Host ''

$versionOutput = & rustc "+$Toolchain" -vV 2>&1
if ($LASTEXITCODE -ne 0) {
    Write-Host "Toolchain $Toolchain is not installed." -ForegroundColor Yellow
    Write-Host 'Install it with:'
    Write-Host "rustup toolchain install $Toolchain --profile minimal --component rust-analyzer --component clippy --component rustfmt --component rust-mingw"
    exit 1
}

$versionOutput | ForEach-Object { Write-Host $_ }
if (($versionOutput -join "`n") -notmatch 'host: x86_64-pc-windows-gnullvm') {
    Write-Host 'This is not the GNULLVM host toolchain. Do not confuse an added target with the host toolchain.' -ForegroundColor Red
    exit 2
}

Write-Host ''
Write-Host 'GNULLVM host toolchain detected.' -ForegroundColor Green
Write-Host 'Next: cargo +stable-x86_64-pc-windows-gnullvm check'
