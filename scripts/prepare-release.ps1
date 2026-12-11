param(
    [Parameter(Mandatory = $false)]
    [string]$Tag = $env:GITHUB_REF_NAME
)

$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ReleaseInfoPath = Join-Path $ProjectRoot 'src\release_info.rs'
$Executable = Join-Path $ProjectRoot 'target\release\project-atlas.exe'
$DistributionDirectory = Join-Path $ProjectRoot 'dist'

if ([string]::IsNullOrWhiteSpace($Tag)) {
    throw 'Pass the release tag, for example: .\scripts\prepare-release.ps1 -Tag v0.1.5'
}

$ReleaseInfo = Get-Content -LiteralPath $ReleaseInfoPath -Raw
$VersionMatch = [regex]::Match($ReleaseInfo, 'pub const APP_VERSION: &str = "([^"]+)";')
if (-not $VersionMatch.Success) {
    throw 'Could not read APP_VERSION from src\release_info.rs.'
}

$AppVersion = $VersionMatch.Groups[1].Value
$TagVersion = $Tag -replace '^v', ''
if ($TagVersion -ne $AppVersion) {
    throw "Release tag '$Tag' does not match APP_VERSION '$AppVersion'. Update the release metadata or use the matching tag."
}

if (-not (Test-Path -LiteralPath $Executable)) {
    throw 'Release executable not found. Run cargo build --release --locked first.'
}

New-Item -ItemType Directory -Force -Path $DistributionDirectory | Out-Null

$ExecutableName = "ProjectAtlas-$AppVersion-windows-x64.exe"
$SourceArchiveName = "ProjectAtlas-$AppVersion-source.zip"
$ChecksumName = 'SHA256SUMS.txt'

$PackagedExecutable = Join-Path $DistributionDirectory $ExecutableName
$SourceArchive = Join-Path $DistributionDirectory $SourceArchiveName
$ChecksumFile = Join-Path $DistributionDirectory $ChecksumName

Copy-Item -LiteralPath $Executable -Destination $PackagedExecutable -Force

if (Test-Path -LiteralPath $SourceArchive) {
    Remove-Item -LiteralPath $SourceArchive -Force
}
$ArchivePrefix = "ProjectAtlas-$AppVersion-source/"
& git -C $ProjectRoot archive --format=zip "--prefix=$ArchivePrefix" HEAD "--output=$SourceArchive"
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $SourceArchive)) {
    throw 'Could not create the versioned source archive from the release commit.'
}

$ReleaseFiles = @(
    Get-Item -LiteralPath $PackagedExecutable
    Get-Item -LiteralPath $SourceArchive
)
$Checksums = foreach ($File in $ReleaseFiles | Sort-Object Name) {
    $Hash = (Get-FileHash -LiteralPath $File.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$Hash  $($File.Name)"
}
$Checksums | Set-Content -LiteralPath $ChecksumFile -Encoding ascii

Write-Host "Prepared ProjectAtlas $AppVersion release assets:" -ForegroundColor Green
Get-ChildItem -LiteralPath $DistributionDirectory -File |
    Where-Object { $_.Name -in @($ExecutableName, $SourceArchiveName, $ChecksumName) } |
    Sort-Object Name |
    Format-Table Name, Length -AutoSize
Write-Host "Release tag: $Tag" -ForegroundColor Cyan
