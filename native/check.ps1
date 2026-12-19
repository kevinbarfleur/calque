<#
.SYNOPSIS
The native checks to run after every change: format, lint, and every crate's tests.

.DESCRIPTION
Runs, from this directory and in this order:

  format   cargo fmt --all -- --check
  lint     cargo clippy --workspace --all-targets -- -D warnings
  tests    cargo test --workspace: the unit, contract, component and view
           tests of every crate, the coverage rules of the control surface
           included
  reference  python scripts/reference.py --check: the reference under
           docs/reference is what the sources give, every verb, route and
           command documented (the game repository is read when it is next
           to this one, or at LEVELSMITH_GAME_REPO)

Each command goes through build.ps1, so it runs with the toolchain pinned in
rust-toolchain.toml, at most 8 jobs and below normal priority, like every
other build of this workspace.

Every step runs even when an earlier one failed, quietly, with its output in
target\checks\check-<time>\. A failed step shows the lines that matter and
the path of its log. One summary ends the run.

Nothing here starts the application or needs the release build. The
variables that point an instance at a profile or an agent server are cleared
for the run, so no test reaches the owner's.

Ported from Hideout's native\check.ps1, which calls cargo directly and
first checks for the zig toolchain its terminal crate needs; Levelsmith has
no terminal crate.

Exit code: 0 when every step passed, 1 otherwise.

.EXAMPLE
./check.ps1
#>

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot 'scripts\steps.ps1')

$started = Get-Date
Push-Location $PSScriptRoot
try {
    Start-Steps -Kind 'check'
    # build.ps1 runs cargo in a child process that writes to the console it
    # inherits; a separate pwsh gives it the step's log as that console.
    $build = 'pwsh', '-NoProfile', '-File', (Join-Path $PSScriptRoot 'build.ps1')
    # Arguments are quoted: PowerShell reads a bare `--` or `-D` itself.
    Invoke-Step -Name 'format' -Command ($build + ('fmt', '--all', '--', '--check')) -Digest '^Diff in' | Out-Null
    Invoke-Step -Name 'lint' -Command ($build + ('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings')) `
        -Digest '^(error|warning)(\[|:)' | Out-Null
    Invoke-Step -Name 'tests' -Command ($build + ('test', '--workspace', '--no-fail-fast')) -Tests `
        -Digest '(panicked at|^error(\[|:)|^test .* FAILED|test result: FAILED)' | Out-Null
    $reference = Join-Path (Split-Path $PSScriptRoot -Parent) 'scripts\reference.py'
    Invoke-Step -Name 'reference' -Command ('python', '-X', 'utf8', '-B', $reference, '--check') `
        -Digest '^(UNDOCUMENTED|STALE)' | Out-Null
    $code = Complete-Steps -Kind 'check' -Started $started
} finally {
    Pop-Location
}
exit $code
