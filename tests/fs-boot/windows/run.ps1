# Run from a Visual Studio x64 Developer shell.
$ErrorActionPreference = 'Stop'
$cl = Get-Command cl.exe -CommandType Application
for ($directory = Get-Item -LiteralPath $PSScriptRoot; $directory; $directory = $directory.Parent) {
    if ($directory.Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw 'Run from a workspace with no reparse-point ancestors'
    }
}
$buildRoot = Join-Path $PSScriptRoot '.tmp'
[IO.Directory]::CreateDirectory($buildRoot) | Out-Null
if ((Get-Item -LiteralPath $buildRoot -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
    throw 'Refusing a reparse-point scratch directory'
}
$run = Join-Path $buildRoot ([guid]::NewGuid().ToString('N'))
New-Item -Path $run -ItemType Directory | Out-Null
$fixture = Join-Path $run 'fixture'
$links = @('root-alias', 'ancestor-alias', 'root\hop', 'root\dir-link')
$files = @('root\inner\normal.txt', 'root\inner\mutable.txt', 'root\inner\replacement.txt',
           'root\inner\retired.txt', 'root\file-link.txt', 'outside\sentinel.txt')
$directories = @('root\inner', 'root', 'outside\sub', 'outside')

try {
    foreach ($directory in $directories) {
        [IO.Directory]::CreateDirectory((Join-Path $fixture $directory)) | Out-Null
    }
    [IO.File]::WriteAllText((Join-Path $fixture 'root\inner\normal.txt'), 'fixture')
    [IO.File]::WriteAllText((Join-Path $fixture 'outside\sentinel.txt'), 'synthetic outside')
    $outside = Join-Path $fixture 'outside'
    foreach ($link in $links[0..2]) {
        New-Item -Path (Join-Path $fixture $link) -ItemType Junction -Target $outside | Out-Null
    }

    Push-Location -LiteralPath $run
    try {
        & $cl.Source /nologo /TC /std:c17 /W4 /WX (Join-Path $PSScriptRoot 'probe.c') /Fe:probe.exe /link ntdll.lib
        if ($LASTEXITCODE -ne 0) { throw "cl exited $LASTEXITCODE" }
        Push-Location -LiteralPath $fixture
        try {
            & (Join-Path $run 'probe.exe')
            if ($LASTEXITCODE -ne 0) { throw "probe exited $LASTEXITCODE" }
        } finally { Pop-Location }
    } finally { Pop-Location }
} finally {
    # Remove only known leaves; never recurse through a reparse point.
    foreach ($link in $links) {
        $path = Join-Path $fixture $link
        if ([IO.Directory]::Exists($path)) { [IO.Directory]::Delete($path, $false) }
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
    [IO.Directory]::Delete($run, $false)
}
