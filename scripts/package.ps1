param(
    [switch]$CleanBuildArtifacts
)

$ErrorActionPreference = 'Stop'
$Toolchain = 'stable-x86_64-pc-windows-gnullvm'
$ProjectRoot = Split-Path -Parent $PSScriptRoot
$Executable = Join-Path $ProjectRoot 'target\release\project-atlas.exe'
$DistributionDirectory = Join-Path $ProjectRoot 'dist'
$PackagedExecutable = Join-Path $DistributionDirectory 'ProjectAtlas.exe'

if (-not (Test-Path $Executable)) {
    throw 'Release executable not found. Run .\scripts\build.ps1 first.'
}

New-Item -ItemType Directory -Force -Path $DistributionDirectory | Out-Null
Copy-Item -Path $Executable -Destination $PackagedExecutable -Force

Write-Host 'Packaged executable:' -ForegroundColor Green
Get-Item $PackagedExecutable | Select-Object FullName, Length | Format-List
Get-FileHash -Path $PackagedExecutable -Algorithm SHA256 | Format-List

if ($CleanBuildArtifacts) {
    Write-Host 'Removing Cargo build artifacts (target directory)...' -ForegroundColor Cyan
    & cargo "+$Toolchain" clean
    if ($LASTEXITCODE -ne 0) {
        throw 'cargo clean failed. The packaged executable remains in dist.'
    }
    Write-Host 'Build artifacts removed. Cargo registry and Rust toolchain caches were preserved.' -ForegroundColor Green
}
else {
    Write-Host 'Build artifacts preserved. To reclaim their disk space, rerun with -CleanBuildArtifacts.' -ForegroundColor Yellow
}
