<#
Runs cargo in this workspace with the toolchain pinned in rust-toolchain.toml.

    .\build.ps1 build -p ui --example gallery --features gallery

A system-wide Rust (for example "C:\Program Files\Rust stable MSVC 1.92") can
sit before rustup's proxies on PATH; its cargo ignores rust-toolchain.toml and
fails on the framework's newer library features. Hideout's scripts put
rustup's proxies first for the same reason (native/run.ps1); so does this one.

Builds are limited to 8 jobs and run below normal priority, because other
agents compile and the owner works on the same machine.
#>
$ErrorActionPreference = 'Stop'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '8' }

$active = (& rustc --version)
$pinned = (Select-String -Path (Join-Path $PSScriptRoot 'rust-toolchain.toml') -Pattern 'channel = "(.+)"').Matches[0].Groups[1].Value
if ($active -notlike "rustc $pinned *") {
    throw "rustc is '$active', expected $pinned from rust-toolchain.toml. Install it with: rustup toolchain install $pinned"
}

$cargo = Start-Process -FilePath (Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe') -ArgumentList $args `
    -WorkingDirectory $PSScriptRoot -NoNewWindow -PassThru
try { $cargo.PriorityClass = 'BelowNormal' } catch { }
$cargo.WaitForExit()
exit $cargo.ExitCode
