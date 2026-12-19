# Used by check.ps1: runs each step quietly into a log file,
# prints one line per step as it ends (with the lines that matter when it
# fails), and a summary at the end. Dot-source it, then call Start-Steps.

Set-StrictMode -Version Latest

$script:StepResults = [System.Collections.Generic.List[object]]::new()
$script:StepLogs = $null

# Prepares the environment every step runs in and the directory of the logs.
function Start-Steps {
    param([Parameter(Mandatory)] [string] $Kind)
    $native = Split-Path -Parent $PSScriptRoot
    # Tests and checks never touch the owner's profile or agent server, whatever
    # the calling shell has set.
    foreach ($name in 'LEVELSMITH_PROFILE_DIR', 'LEVELSMITH_AGENT_URL', 'LEVELSMITH_AGENT_TOKEN', 'LEVELSMITH_BACKGROUND') {
        Remove-Item "Env:$name" -ErrorAction SilentlyContinue
    }
    $stamp = (Get-Date).ToString('yyyyMMdd-HHmmss')
    $script:StepLogs = Join-Path $native "target\checks\$Kind-$stamp"
    New-Item -ItemType Directory -Force -Path $script:StepLogs | Out-Null
    $script:StepResults.Clear()
    Write-Host "native $Kind (logs in $script:StepLogs)"
}

function Get-TestCounts {
    param([string] $Log)
    $counts = [ordered]@{ passed = 0; failed = 0; ignored = 0 }
    foreach ($match in Select-String -LiteralPath $Log -Pattern 'test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored') {
        $counts.passed += [int] $match.Matches[0].Groups[1].Value
        $counts.failed += [int] $match.Matches[0].Groups[2].Value
        $counts.ignored += [int] $match.Matches[0].Groups[3].Value
    }
    $counts
}

function Write-StepLine {
    param($Result)
    $color = switch ($Result.Status) {
        'passed' { 'Green' }
        'failed' { 'Red' }
        default { 'Yellow' }
    }
    $line = '  {0,-28} {1,-14} {2,5} s' -f $Result.Name, $Result.Status.ToUpper(), $Result.Seconds
    if ($Result.Detail) { $line += "   $($Result.Detail)" }
    Write-Host $line -ForegroundColor $color
}

# Records a step that did not run as a command, such as one whose tool is missing.
function Add-StepResult {
    param(
        [Parameter(Mandatory)] [string] $Name,
        [Parameter(Mandatory)] [ValidateSet('passed', 'failed', 'not available', 'skipped')] [string] $Status,
        [string] $Detail = '',
        [int] $Seconds = 0,
        [string] $Log = ''
    )
    $result = [pscustomobject] @{ Name = $Name; Status = $Status; Seconds = $Seconds; Detail = $Detail; Log = $Log }
    $script:StepResults.Add($result)
    Write-StepLine $result
    $result
}

# Runs one command with its output in a log file. A non-zero exit fails the
# step; then the lines matching -Digest (or the end of the log) are shown.
# -Tests sums the test counts of the log; -DetailPattern shows the first
# capture of a regular expression instead.
function Invoke-Step {
    param(
        [Parameter(Mandatory)] [string] $Name,
        [Parameter(Mandatory)] [string[]] $Command,
        [string] $Digest = '',
        # Lines shown after each line -Digest matches.
        [int] $DigestContext = 3,
        [switch] $Tests,
        [string] $DetailPattern = ''
    )
    $log = Join-Path $script:StepLogs (($Name -replace '[^A-Za-z0-9]+', '-').Trim('-') + '.log')
    $started = Get-Date
    $executable = $Command[0]
    $arguments = @($Command | Select-Object -Skip 1)
    # What a tool writes to standard error is part of its log, not a failure:
    # the exit code decides.
    $preference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $executable @arguments *> $log
        $code = $LASTEXITCODE
    } catch {
        $_ | Out-File -LiteralPath $log -Append
        $code = 1
    } finally {
        $ErrorActionPreference = $preference
    }
    $seconds = [int] ((Get-Date) - $started).TotalSeconds
    $detail = ''
    if ($Tests) {
        $counts = Get-TestCounts $log
        $detail = '{0} passed, {1} failed, {2} ignored' -f $counts.passed, $counts.failed, $counts.ignored
    } elseif ($DetailPattern) {
        $match = Select-String -LiteralPath $log -Pattern $DetailPattern | Select-Object -First 1
        if ($match) { $detail = $match.Matches[0].Groups[1].Value.Trim() }
    }
    $status = if ($code -eq 0) { 'passed' } else { 'failed' }
    $result = Add-StepResult -Name $Name -Status $status -Detail $detail -Seconds $seconds -Log $log
    if ($code -ne 0) {
        # Case-sensitive: `FAILED` must not match a count of "0 failed".
        # @() around the whole if: an if expression that yields an empty array
        # yields $null, and $null.Count fails under strict mode.
        $lines = @(if ($Digest) {
                Select-String -LiteralPath $log -Pattern $Digest -CaseSensitive -Context 0, $DigestContext | Select-Object -First 15 |
                    ForEach-Object { $_.Line; $_.Context.PostContext }
            })
        if ($lines.Count -eq 0) { $lines = @(Get-Content -LiteralPath $log -Tail 25) }
        foreach ($line in $lines | Select-Object -First 60) { Write-Host "      $line" }
        Write-Host "      full output: $log"
    }
    $result
}

# Prints the summary and returns the exit code: 0 when every step passed, 1
# when one failed, 2 when none failed but one could not run.
function Complete-Steps {
    param([Parameter(Mandatory)] [string] $Kind, [Parameter(Mandatory)] [datetime] $Started)
    $seconds = [int] ((Get-Date) - $Started).TotalSeconds
    $failed = @($script:StepResults | Where-Object Status -EQ 'failed')
    $missing = @($script:StepResults | Where-Object Status -In 'not available', 'skipped')
    Write-Host ''
    Write-Host "native $Kind summary"
    foreach ($result in $script:StepResults) { Write-StepLine $result }
    if ($failed.Count -gt 0) {
        Write-Host ("native {0} FAILED in {1} s: {2}" -f $Kind, $seconds, (($failed | ForEach-Object Name) -join ', ')) -ForegroundColor Red
        return 1
    }
    if ($missing.Count -gt 0) {
        Write-Host ("native {0} INCOMPLETE in {1} s: nothing failed, but {2} did not run" -f $Kind, $seconds, (($missing | ForEach-Object Name) -join ', ')) -ForegroundColor Yellow
        return 2
    }
    Write-Host ("native {0} passed in {1} s" -f $Kind, $seconds) -ForegroundColor Green
    return 0
}
