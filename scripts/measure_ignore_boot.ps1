<#
.SYNOPSIS
Collect raw T01 IGN-03 samples (stdout; redirect outside the checkout).
.DESCRIPTION
Build `cargo test --locked -p projectsight-core --release --test ignore_boot --no-run
--message-format=json` and pass `.executable` from the ignore_boot compiler-artifact.
Archive the build command, rustc -Vv, Cargo.lock and functional test output separately.

Elapsed: Rust Instant, decode + add_line + build only; first compile in a fresh
process, then five repeats. No disk-cache flush; excludes fixture IO, matching and drop.
RSS: fresh processes, one fixture read per process and zero or one compile. Reports
process high-water RSS (Windows peak working set / Linux GNU time max RSS), including
libtest, IO and allocator overhead. Baseline is context, not a subtractable measurement
of matcher memory. Linux needs PowerShell 7+ and /usr/bin/time (GNU time).
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $TestBinary,
    [ValidateRange(1, 100)] [int] $RssSamples = 3
)

$ErrorActionPreference = 'Stop'
$binary = (Get-Item -LiteralPath $TestBinary).FullName
$onWindows = [Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT
if (-not $onWindows -and (-not $IsLinux -or -not (Test-Path -LiteralPath '/usr/bin/time'))) {
    throw 'RSS measurement requires Windows or Linux with GNU /usr/bin/time.'
}

function Measure-WindowsPeak([string] $TestName) {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $binary
    $info.Arguments = "--ignored --exact $TestName --nocapture --test-threads=1"
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $info.EnvironmentVariables['PROJECTSIGHT_IGNORE_BOOT_RSS_WAIT'] = '1'
    $child = [Diagnostics.Process]::Start($info)
    try {
        $lines = [Collections.Generic.List[string]]::new()
        $deadline = [Diagnostics.Stopwatch]::StartNew()
        do {
            $read = $child.StandardOutput.ReadLineAsync()
            $remaining = 30000 - [int]$deadline.ElapsedMilliseconds
            if ($remaining -le 0 -or -not $read.Wait($remaining)) {
                throw "$TestName did not signal RSS readiness within 30 seconds."
            }
            $line = $read.Result
            if ($null -eq $line) { throw "$TestName exited before RSS readiness." }
            $lines.Add($line)
        } until ($line -eq 'IGN03_RSS_READY')
        $child.Refresh()
        $peak = $child.PeakWorkingSet64
        $child.StandardInput.Close()
        if (-not $child.WaitForExit(30000) -or $child.ExitCode -ne 0) {
            throw "$TestName did not exit successfully."
        }
        $lines.Add($child.StandardOutput.ReadToEnd())
        return @{ Peak = $peak; Output = $lines }
    } finally {
        if (-not $child.HasExited) { $child.Kill(); $child.WaitForExit() }
        $child.Dispose()
    }
}

$cases = @('measure_compile_time', 'measure_rss_baseline', 'measure_rss_compile')
$listed = & $binary --list --ignored --format terse
if ($LASTEXITCODE -ne 0) { throw 'Failed to list benchmark tests.' }
foreach ($case in $cases) {
    if ($listed -notcontains "${case}: test") { throw "Missing benchmark test: $case" }
}

"IGN03 utc=$([DateTime]::UtcNow.ToString('o')) binary_sha256=$((Get-FileHash -LiteralPath $binary).Hash) powershell=$($PSVersionTable.PSVersion)"
if ($onWindows) {
    Get-CimInstance Win32_OperatingSystem | Select-Object Caption, Version, BuildNumber, OSArchitecture | Format-List | Out-String
    Get-CimInstance Win32_Processor | Select-Object Name, NumberOfCores, NumberOfLogicalProcessors | Format-List | Out-String
    "IGN03 ram_bytes=$((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory) rss_source=PeakWorkingSet64"
} else {
    Get-Content -LiteralPath /etc/os-release
    & uname -msr
    & lscpu
    Get-Content -LiteralPath /proc/meminfo -TotalCount 1
    'IGN03 rss_source=gnu_time_maxrss_kib'
}

& $binary --ignored --exact $cases[0] --nocapture --test-threads=1
if ($LASTEXITCODE -ne 0) { throw 'Elapsed-time test failed.' }

for ($sample = 1; $sample -le $RssSamples; $sample++) {
    foreach ($case in $cases[1..2]) {
        if ($onWindows) {
            $result = Measure-WindowsPeak $case
            $result.Output
            $peak = $result.Peak
        } else {
            $file = New-TemporaryFile
            try {
                & /usr/bin/time -f '%M' -o $file.FullName -- $binary --ignored --exact $case --nocapture --test-threads=1
                if ($LASTEXITCODE -ne 0) { throw "$case failed under GNU time." }
                $peak = [long](Get-Content -LiteralPath $file.FullName -Raw) * 1024
            } finally {
                Remove-Item -LiteralPath $file.FullName
            }
        }
        if ($peak -le 0) { throw "Invalid process RSS for $case`: $peak" }
        "IGN03 rss_case=$case sample=$sample peak_rss_bytes=$peak"
    }
}
