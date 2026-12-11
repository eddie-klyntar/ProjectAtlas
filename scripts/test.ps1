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

    Write-Host 'Running ProjectAtlas regression tests...' -ForegroundColor Cyan
    & cargo "+$Toolchain" test --locked
    if ($LASTEXITCODE -ne 0) {
        throw 'ProjectAtlas tests failed. Keep the complete compiler output for diagnosis.'
    }

    Write-Host ''
    Write-Host 'All ProjectAtlas tests passed.' -ForegroundColor Green
}
finally {
    if ($null -eq $PreviousRustFlags) {
        Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
    }
    else {
        $env:RUSTFLAGS = $PreviousRustFlags
    }
}
