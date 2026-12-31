# Recreate the optional WeSpeaker model directory next to a locally compiled executable.
param([string]$Exe = (Join-Path $PSScriptRoot 'buadive.exe'))
$ErrorActionPreference = 'Stop'
$dir = Join-Path (Split-Path (Resolve-Path -LiteralPath $Exe)) 'speaker'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$tmp = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $tmp | Out-Null
function Get-VerifiedFile([string]$Url, [string]$File, [string]$Hash) {
    Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $File
    if ((Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash -ne $Hash) { throw 'SHA256 mismatch' }
}
try {
    Get-VerifiedFile 'https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/wespeaker_en_voxceleb_CAM%2B%2B.onnx' "$tmp\speaker.onnx" '00eddc01af58afef93d870df1138e41711619b4b7c1c505b48106ee003daa833'
    Get-VerifiedFile 'https://github.com/microsoft/onnxruntime/releases/download/v1.24.4/onnxruntime-win-x64-1.24.4.zip' "$tmp\ort.zip" 'd2319fddfb6ea4db99ccc4b60c85c517bcd855721f5daa6a06d40d7cb2ee2357'
    Expand-Archive -LiteralPath "$tmp\ort.zip" -DestinationPath $tmp
    $ort = "$tmp\onnxruntime-win-x64-1.24.4"
    Copy-Item -Path "$ort\lib\*.dll","$ort\LICENSE","$ort\ThirdPartyNotices.txt","$tmp\speaker.onnx" -Destination $dir
} finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force
}
