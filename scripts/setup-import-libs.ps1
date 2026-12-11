$ErrorActionPreference = 'Stop'

$ReleaseApi = 'https://api.github.com/repos/mstorsjo/llvm-mingw/releases/latest'
$ImportLibDir = 'D:\Tools\ProjectAtlas\gnullvm-import-libs'
$ArchivePath = Join-Path $env:TEMP 'projectatlas-llvm-mingw-ucrt-x86_64.zip'
$RequiredLibraries = @(
    'libbcrypt.a',
    'libadvapi32.a',
    'libopengl32.a',
    'libshell32.a',
    'libgdi32.a'
)

New-Item -ItemType Directory -Force -Path $ImportLibDir | Out-Null
$MissingLibraries = @($RequiredLibraries | Where-Object { -not (Test-Path (Join-Path $ImportLibDir $_)) })

if ($MissingLibraries.Count -eq 0) {
    Write-Host "All required import libraries already exist in $ImportLibDir." -ForegroundColor Green
    return
}

Write-Host 'Querying the official LLVM-MinGW GitHub release...' -ForegroundColor Cyan
$Release = Invoke-RestMethod -Uri $ReleaseApi -Headers @{ 'User-Agent' = 'ProjectAtlas-Setup' }
$Asset = $Release.assets |
    Where-Object { $_.name -match '-ucrt-x86_64\.zip$' } |
    Select-Object -First 1

if (-not $Asset) {
    throw 'The latest LLVM-MinGW release did not contain a UCRT x86_64 ZIP archive.'
}

Write-Host "Release: $($Release.tag_name)"
Write-Host "Archive: $($Asset.name)"
Write-Host "Temporary download: $([math]::Round($Asset.size / 1MB, 1)) MB"
Write-Host 'Only the missing import libraries will be extracted.' -ForegroundColor Cyan

$PreviousProgressPreference = $ProgressPreference
try {
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -Uri $Asset.browser_download_url -OutFile $ArchivePath
}
finally {
    $ProgressPreference = $PreviousProgressPreference
}

try {
    if ($Asset.digest -and $Asset.digest.StartsWith('sha256:')) {
        $ExpectedHash = $Asset.digest.Substring(7)
        $ActualHash = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($ActualHash -ne $ExpectedHash.ToLowerInvariant()) {
            throw 'LLVM-MinGW archive SHA-256 verification failed.'
        }
        Write-Host 'Archive SHA-256 verified.' -ForegroundColor Green
    }

    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $Zip = [System.IO.Compression.ZipFile]::OpenRead($ArchivePath)
    try {
        foreach ($Library in $MissingLibraries) {
            $Pattern = '(^|/)x86_64-w64-mingw32/lib/' + [regex]::Escape($Library) + '$'
            $Entry = $Zip.Entries |
                Where-Object { $_.FullName -match $Pattern } |
                Select-Object -First 1

            if (-not $Entry) {
                throw "Could not find $Library in the official LLVM-MinGW archive."
            }

            $OutputPath = Join-Path $ImportLibDir $Library
            $InputStream = $Entry.Open()
            $OutputStream = [System.IO.File]::Create($OutputPath)
            try {
                $InputStream.CopyTo($OutputStream)
            }
            finally {
                $InputStream.Dispose()
                $OutputStream.Dispose()
            }

            if ((Get-Item $OutputPath).Length -eq 0) {
                throw "The extracted library $Library is empty."
            }
            Write-Host "Extracted $Library" -ForegroundColor Green
        }
    }
    finally {
        $Zip.Dispose()
    }
}
finally {
    if (Test-Path $ArchivePath) {
        Remove-Item $ArchivePath -Force
    }
}

Write-Host "`nImport library inventory:" -ForegroundColor Cyan
Get-ChildItem $ImportLibDir -File |
    Where-Object { $_.Name -in $RequiredLibraries } |
    Sort-Object Name |
    Format-Table Name, Length -AutoSize

$StillMissing = @($RequiredLibraries | Where-Object { -not (Test-Path (Join-Path $ImportLibDir $_)) })
if ($StillMissing.Count -gt 0) {
    throw "Import library setup incomplete: $($StillMissing -join ', ')"
}

Write-Host 'All ProjectAtlas Windows import libraries are present.' -ForegroundColor Green
