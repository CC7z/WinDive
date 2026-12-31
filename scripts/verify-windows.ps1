# Run in PowerShell 7 from a Windows checkout. No provider or desktop input required.
param([string]$Exe = "$PSScriptRoot\..\target\release\BörüAI.exe")
$ErrorActionPreference = 'Stop'
$app = Get-Item -LiteralPath $Exe
if ($app.VersionInfo.ProductName -ne 'BörüAI') { throw 'Unexpected Windows product name' }
$version = & $app.FullName --version
if ($LASTEXITCODE -ne 0 -or $version -notmatch '^BörüAI \d+\.\d+\.\d+') {
    throw "Unexpected CLI version output: $version"
}
$report = & $app.FullName arena --trials 50
$exitCode = $LASTEXITCODE
$out = Join-Path $PSScriptRoot '..\target\boru-windows.md'
@(
    "# $version"
    [Environment]::OSVersion.VersionString
    "Executable SHA256: $((Get-FileHash -LiteralPath $app.FullName).Hash)"
    ''
    $report
) | Set-Content -LiteralPath $out -Encoding utf8
$report
if ($exitCode -ne 0 -or !($report -match 'ALL PASSED')) { throw "Arena failed. See $out" }
