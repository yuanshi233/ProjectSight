# Run in a non-elevated Visual Studio x64 Developer PowerShell.
param([switch]$Observe)
$ErrorActionPreference = 'Stop'

function Assert-PlainDirectory([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if (!$item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Not a plain directory: $Path"
    }
}

function Assert-FrozenInput([string]$Revision) {
    $actual = git -C $PSScriptRoot rev-parse HEAD
    if ($LASTEXITCODE -ne 0 -or $actual -cne $Revision) { throw 'Acceptance revision changed' }
    $flags = @(git -C $PSScriptRoot ls-files -v -- ':/')
    if ($LASTEXITCODE -ne 0 -or !$flags -or ($flags -cnotmatch '^H ')) { throw 'Unexpected Git index flags' }
    $changes = git -C $PSScriptRoot status --porcelain=v1 --untracked-files=all
    if ($LASTEXITCODE -ne 0 -or $changes) { throw 'Observation requires a clean frozen revision' }
    foreach ($file in 'probe.c', 'run.ps1', 'trace-health.c') {
        $recorded = git -C $PSScriptRoot rev-parse "${Revision}:tests/fs-boot/windows/$file"
        if ($LASTEXITCODE -ne 0) { throw "Missing committed input: $file" }
        $bytes = git -C $PSScriptRoot hash-object --no-filters -- $file
        if ($LASTEXITCODE -ne 0 -or $recorded -cne $bytes) { throw "Input bytes differ from commit: $file" }
    }
}

function Invoke-Probe([string]$Mode, [string]$Label) {
    $stdout = Join-Path $run "$Label.stdout"
    $stderr = Join-Path $run "$Label.stderr"
    $start = [DateTime]::UtcNow.ToString('o')
    Write-Host "$start start $Label cwd=$fixture image=$exe argument=$Mode"
    $child = Start-Process -FilePath $exe -ArgumentList $Mode -WorkingDirectory $fixture `
        -NoNewWindow -Wait -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $end = [DateTime]::UtcNow.ToString('o')
    $text = @(Get-Content -LiteralPath $stdout -Encoding UTF8)
    $text | Out-Host
    Get-Content -LiteralPath $stderr -Encoding UTF8 | Out-Host
    Write-Host "$end end $Label pid=$($child.Id) exit=$($child.ExitCode)"
    [pscustomobject]@{ Code = $child.ExitCode; Text = $text }
}

for ($directory = Get-Item -LiteralPath $PSScriptRoot; $directory; $directory = $directory.Parent) {
    Assert-PlainDirectory $directory.FullName
}
$os = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$arch = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture
$system = Get-CimInstance Win32_OperatingSystem
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run the fixture without elevation; use a separate authorized observer terminal.'
}
$integrity = @(whoami /groups | Select-String 'S-1-16-[0-9]+' -AllMatches).Matches.Value
if ($LASTEXITCODE -ne 0 -or @($integrity).Count -ne 1) { throw 'Cannot record the probe integrity level' }
Write-Host "probe-integrity=$integrity"
Write-Host "platform=$($system.Caption) version=$($os.DisplayVersion) build=$($os.CurrentBuild).$($os.UBR) arch=$arch"
if ($Observe) {
    if ($os.DisplayVersion -ne '26H2' -or $os.CurrentBuild -ne '26300' -or $arch -ne 'X64' -or
        ![Environment]::Is64BitProcess -or $system.ProductType -ne 1) {
        throw 'NOT TESTED: observation workflow requires native Windows 11 26H2 x64 (build 26300).'
    }
    $revision = git -C $PSScriptRoot rev-parse HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Cannot resolve the acceptance revision' }
    Assert-FrozenInput $revision
    Write-Host "revision=$revision"
} else {
    Write-Host 'Development smoke only; no independent observation.'
}

$cl = Get-Command cl.exe -CommandType Application
$driveRoot = [IO.Path]::GetPathRoot($PSScriptRoot)
$drive = [IO.DriveInfo]::new($driveRoot)
if ($drive.DriveType -ne [IO.DriveType]::Fixed -or $drive.DriveFormat -ne 'NTFS') {
    throw 'Fixture requires a fixed local NTFS volume'
}
Write-Host "fixture-drive=$driveRoot filesystem=$($drive.DriveFormat)"
$buildRoot = Join-Path $PSScriptRoot '.tmp'
[IO.Directory]::CreateDirectory($buildRoot) | Out-Null
Assert-PlainDirectory $buildRoot
$id = [guid]::NewGuid().ToString('N')
$run = Join-Path $buildRoot $id
New-Item -Path $run -ItemType Directory | Out-Null
$fixture = Join-Path $run 'fixture'
$exe = Join-Path $run 'probe.exe'
$junctions = @{'root-alias' = 'outside\sub'; 'ancestor-alias' = 'outside'; 'root\hop' = 'outside\sub'}
$directoryLinks = @('root-sym', 'ancestor-sym', 'root\dir-link') + @($junctions.Keys)
$files = @('root\inner\normal.txt', 'root\inner\mutable.txt', 'root\inner\replacement.txt',
           'root\inner\retired.txt', 'root\inner\replacement-link.txt', 'root\file-link.txt',
           'outside\sub\sentinel.txt')
$directories = @('root\inner', 'root', 'outside\sub', 'outside')

try {
    foreach ($directory in $directories) {
        [IO.Directory]::CreateDirectory((Join-Path $fixture $directory)) | Out-Null
    }
    [IO.File]::WriteAllText((Join-Path $fixture 'root\inner\normal.txt'), 'fixture')
    [IO.File]::WriteAllText((Join-Path $fixture 'outside\sub\sentinel.txt'), 'fixture')
    foreach ($link in $junctions.Keys) {
        $target = Join-Path $fixture $junctions[$link]
        New-Item -Path (Join-Path $fixture $link) -ItemType Junction -Target $target | Out-Null
        Write-Host "junction: $link -> $target"
    }

    Push-Location -LiteralPath $run
    try {
        Write-Host "MSVC=$($cl.Source) SDK=$env:WindowsSDKVersion; cl /nologo /TC /std:c17 /W4 /WX /Fe:probe.exe /link ntdll.lib"
        & $cl.Source /nologo /TC /std:c17 /W4 /WX (Join-Path $PSScriptRoot 'probe.c') /Fe:probe.exe /link ntdll.lib
        if ($LASTEXITCODE -ne 0) { throw "cl exited $LASTEXITCODE" }
    } finally { Pop-Location }
    $hash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
    Write-Host "run=$id fixture=$fixture probe-sha256=$hash"
    $prepare = Invoke-Probe '--prepare' 'prepare'
    $negative = '--negative'
    if ($prepare.Code -ne 0) {
        if ($prepare.Code -ne 2 -or $Observe) { throw "Symlink setup incomplete (exit $($prepare.Code)); do not use this run as evidence" }
        Write-Host 'File and directory symlinks NOT TESTED: permission unavailable.'
        $negative = '--junction-smoke'
    }
    $before = Invoke-Probe '--identify' 'identify-before'
    if ($before.Code -ne 0) { throw 'Sentinel identity unavailable' }
    if ($Observe -and (Read-Host "Start and verify the independent ETW session, then enter $id") -cne $id) {
        throw 'Capture not confirmed; neither phase run'
    }
    try {
        $positive = Invoke-Probe '--positive' 'positive'
        if ($positive.Code -ne 0) { throw "Positive probe exited $($positive.Code)" }
        $result = Invoke-Probe $negative 'negative'
        if ($result.Code -ne 0) { throw "Negative probe exited $($result.Code)" }
    } finally {
        if ($Observe -and (Read-Host "Stop and save the session after these child exits, then enter $id") -cne $id) {
            throw 'Capture stop not confirmed; evidence incomplete'
        }
    }
    $after = Invoke-Probe '--identify' 'identify-after'
    $idLines = '^sentinel(?:-path)?: '
    $beforeId = @($before.Text -match $idLines)
    $afterId = @($after.Text -match $idLines)
    if ($after.Code -ne 0 -or $beforeId.Count -ne 4 -or $afterId.Count -ne 4 -or
        ($beforeId -join "`n") -cne ($afterId -join "`n") -or
        (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -cne $hash) {
        throw 'Sentinel identity/path or executable changed or could not be verified'
    }
    if ($Observe) { Assert-FrozenInput $revision }
    Write-Host 'Fixture assertions finished. The runner does not assess ETW or award an acceptance PASS.'
} finally {
    # Guard every ancestor we traverse. Remove only the known leaves, not their targets.
    foreach ($directory in @($buildRoot, $run, $fixture) + @($directories | ForEach-Object { Join-Path $fixture $_ })) {
        if (Test-Path -LiteralPath $directory) { Assert-PlainDirectory $directory }
    }
    foreach ($link in $directoryLinks) {
        try { [IO.Directory]::Delete((Join-Path $fixture $link), $false) }
        catch [IO.DirectoryNotFoundException] { }
    }
    foreach ($file in $files) {
        $path = Join-Path $fixture $file
        if ([IO.Directory]::Exists([IO.Path]::GetDirectoryName($path))) { [IO.File]::Delete($path) }
    }
    foreach ($directory in $directories) {
        $path = Join-Path $fixture $directory
        if ([IO.Directory]::Exists($path)) { [IO.Directory]::Delete($path, $false) }
    }
    if ([IO.Directory]::Exists($fixture)) { [IO.Directory]::Delete($fixture, $false) }
    foreach ($artifact in 'probe.exe', 'probe.obj') { [IO.File]::Delete((Join-Path $run $artifact)) }
    foreach ($label in 'prepare', 'identify-before', 'positive', 'negative', 'identify-after') {
        foreach ($stream in 'stdout', 'stderr') { [IO.File]::Delete((Join-Path $run "$label.$stream")) }
    }
    [IO.Directory]::Delete($run, $false)
}
