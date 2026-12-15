# Build on Windows with both Rust MSVC targets installed.
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Could not read the Drape package.' }
    $version = $metadata.packages[0].version
    $targetDir = $metadata.target_directory
    $flags = @("--remap-path-prefix=$HOME=/build", "--remap-path-prefix=$PWD=/drape")
    if ($previousFlags) { $flags = @($previousFlags) + $flags }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    $out = New-Item -ItemType Directory -Path dist -Force
    $checksums = foreach ($arch in 'arm64','x64') {
        $cpu = if ($arch -eq 'arm64') { 'aarch64' } else { 'x86_64' }
        $target = "$cpu-pc-windows-msvc"
        if ($arch -eq 'x64' -or $env:PROCESSOR_ARCHITECTURE -eq 'ARM64') {
            cargo test --locked --release --target $target -- --include-ignored --skip previews::render | Out-Host
            if ($LASTEXITCODE -ne 0) { throw "Tests failed for $target." }
        } else {
            Write-Warning "Cross-compiling $target. Run its tests on Windows on Arm."
        }
        cargo build --locked --release --target $target | Out-Host
        if ($LASTEXITCODE -ne 0) { throw "Build failed for $target." }
        $name = "Drape-$version-windows-$arch.exe"
        $file = Join-Path $out.FullName $name
        Copy-Item -LiteralPath (Join-Path $targetDir "$target\release\drape.exe") -Destination $file
        (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash.ToLowerInvariant() + '  ' + $name
    }
    $checksums | Set-Content -Path (Join-Path $out.FullName 'SHA256SUMS.txt') -Encoding ascii
    $checksums
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    Pop-Location
}
