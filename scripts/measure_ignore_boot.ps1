<#
.SYNOPSIS
Collect raw T01 IGN-03 samples (stdout; redirect outside the checkout).
.DESCRIPTION
Linux x86_64 GNU only. Build `cargo test --locked -p projectsight-core --release
--test ignore_boot --no-run --message-format=json` and pass `.executable` from the
ignore_boot compiler-artifact. Archive Cargo.lock, rustc -Vv and functional logs too.

Elapsed: Rust Instant, decode + add_line + build only; first compile in a fresh
process, then five repeats. No disk-cache flush; excludes fixture IO, matching and drop.
RSS: GNU time max RSS in KiB converted to bytes, from fresh processes with one
restricted fixture read and zero or one compile. Includes libtest, IO and allocator
overhead; the baseline is context, not a subtractable measurement of matcher memory.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $TestBinary,
    [ValidateRange(1, 100)] [int] $RssSamples = 3
)

$ErrorActionPreference = 'Stop'
if (-not $IsLinux -or -not (Test-Path -LiteralPath '/usr/bin/time' -PathType Leaf)) {
    throw 'IGN03 NOT TESTED: requires Linux x86_64 GNU, PowerShell 7+ and GNU /usr/bin/time; no fallback.'
}
$binary = (Get-Item -LiteralPath $TestBinary).FullName
$cases = @('native::measure_compile_time', 'native::measure_rss_baseline', 'native::measure_rss_compile')
$listed = & $binary --list --ignored --format terse
if ($LASTEXITCODE -ne 0) { throw 'Failed to list benchmark tests.' }
foreach ($case in $cases) {
    if ($listed -notcontains "${case}: test") { throw "Missing restricted benchmark test: $case" }
}

"IGN03 utc=$([DateTime]::UtcNow.ToString('o')) binary_sha256=$((Get-FileHash -LiteralPath $binary).Hash) powershell=$($PSVersionTable.PSVersion)"
Get-Content -LiteralPath /etc/os-release
& uname -msr
& id
& findmnt -T /var/tmp -no TARGET,FSTYPE,SOURCE
if ($LASTEXITCODE -ne 0) { throw 'Could not identify the fixture mount.' }
& lscpu
Get-Content -LiteralPath /proc/meminfo -TotalCount 1
& /usr/bin/time --version | Select-Object -First 1
if ($LASTEXITCODE -ne 0) { throw 'GNU time version check failed.' }
'IGN03 rss_source=gnu_time_maxrss_kib'

& $binary --ignored --exact $cases[0] --nocapture --test-threads=1
if ($LASTEXITCODE -ne 0) { throw 'Elapsed-time test failed.' }

for ($sample = 1; $sample -le $RssSamples; $sample++) {
    foreach ($case in $cases[1..2]) {
        $file = New-TemporaryFile
        try {
            & /usr/bin/time -f '%M' -o $file.FullName -- $binary --ignored --exact $case --nocapture --test-threads=1
            if ($LASTEXITCODE -ne 0) { throw "$case failed under GNU time." }
            $peak = [long](Get-Content -LiteralPath $file.FullName -Raw) * 1024
        } finally {
            Remove-Item -LiteralPath $file.FullName
        }
        if ($peak -le 0) { throw "Invalid process RSS for $case`: $peak" }
        "IGN03 rss_case=$case sample=$sample peak_rss_bytes=$peak"
    }
}
