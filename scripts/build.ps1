param(
    [switch]$Check
)

$ErrorActionPreference = 'Stop'
$Toolchain = 'stable-x86_64-pc-windows-gnullvm'
$ImportLibDir = 'D:\Tools\ProjectAtlas\gnullvm-import-libs'
$RequiredLibraries = @(
    'libbcrypt.a',
    'libadvapi32.a',
    'libopengl32.a',
    'libshell32.a',
    'libgdi32.a'
)

$CompilerInfo = & rustc "+$Toolchain" -vV
if ($LASTEXITCODE -ne 0) {
    throw 'The GNULLVM host toolchain is unavailable. Run scripts\verify-gnullvm.ps1 first.'
}
$CompilerInfo | Out-Host
if (($CompilerInfo -join "`n") -notmatch 'host: x86_64-pc-windows-gnullvm') {
    throw 'The selected toolchain is not the GNULLVM host toolchain.'
}

$Missing = @($RequiredLibraries | Where-Object { -not (Test-Path (Join-Path $ImportLibDir $_)) })
if ($Missing.Count -gt 0) {
    throw "Missing import libraries in $ImportLibDir`: $($Missing -join ', '). Run .\scripts\setup-import-libs.ps1."
}

$PreviousRustFlags = $env:RUSTFLAGS
try {
    $NativePath = $ImportLibDir.Replace('\', '/')
    $env:RUSTFLAGS = (@($PreviousRustFlags, "-L native=$NativePath") | Where-Object { $_ -and $_.Trim() }) -join ' '

    if ($Check) {
        Write-Host 'Running optional development-profile check...' -ForegroundColor Cyan
        & cargo "+$Toolchain" check
        if ($LASTEXITCODE -ne 0) {
            throw 'cargo check failed. Keep the complete compiler output for diagnosis.'
        }
    }

    Write-Host 'Building ProjectAtlas release...' -ForegroundColor Cyan
    & cargo "+$Toolchain" build --release
    if ($LASTEXITCODE -ne 0) {
        throw 'Release build failed. Keep the complete compiler output for diagnosis.'
    }

    Write-Host ''
    Write-Host 'Build complete: target\release\project-atlas.exe' -ForegroundColor Green
}
finally {
    if ($null -eq $PreviousRustFlags) {
        Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
    }
    else {
        $env:RUSTFLAGS = $PreviousRustFlags
    }
}
