# Windows PowerShell 5.1+ or PowerShell 7. Keeps credentials out of arguments and files.
[CmdletBinding()]
param(
    [string]$Exe = (Join-Path $PSScriptRoot 'buadive.exe'),
    [ValidateSet('OPENROUTER','GEMINI','NVIDIA','XAI')]
    [string[]]$Provider = @('OPENROUTER'),
    [ValidateRange(1,100000)][int]$Limit = 100,
    [switch]$GeminiUnbilled,
    [switch]$AllowPaid
)
$ErrorActionPreference = 'Stop'
$start = [Diagnostics.ProcessStartInfo]::new()
$start.FileName = (Get-Item -LiteralPath $Exe).FullName
$start.Arguments = 'gui'
$start.UseShellExecute = $false
$vars = $start.EnvironmentVariables
# Never opt in another account implicitly, even when the parent has old settings.
foreach ($name in @($vars.Keys)) {
    if ($name -like 'BORU_*') { $vars.Remove($name) }
}
$vars['BORU_REQUEST_LIMIT'] = "$Limit"
if ($AllowPaid) { $vars['BORU_ALLOW_PAID'] = '1' }
if ($GeminiUnbilled) { $vars['BORU_GEMINI_UNBILLED'] = '1' }
foreach ($id in ($Provider | Select-Object -Unique)) {
    $id = $id.ToUpperInvariant()
    if (!$AllowPaid -and ($id -in 'NVIDIA','XAI' -or ($id -eq 'GEMINI' -and !$GeminiUnbilled))) {
        throw "$id kapali. Ucretli erisim icin -AllowPaid, faturalandirmasi kapali Gemini projesi icin -GeminiUnbilled gerekir."
    }
    $prefix = "BORU_$($id)_"
    $model = (Read-Host "$id model kimligi").Trim()
    $strong = (Read-Host "$id guclu model kimligi (istege bagli)").Trim()
    if (!$model) { throw 'Model kimligi gerekli.' }
    foreach ($tier in @('', 'STRONG_')) {
        $value = if ($tier) { $strong } else { $model }
        if (!$value) { continue }
        if ($value -cnotmatch '^[a-zA-Z0-9._/:-]+$' -or ($id -eq 'GEMINI' -and $value -match '[/:]')) {
            throw "Gecersiz model kimligi ($id)"
        }
        if (!$AllowPaid -and $id -eq 'OPENROUTER' -and $value -cne 'openrouter/free' -and !$value.EndsWith(':free')) {
            throw 'Ucretsiz modda openrouter/free veya :free ile biten bir model secin.'
        }
        $vars[$prefix + $tier + 'MODEL'] = $value
        if ((Read-Host "$value resim destekliyor ve ekran goruntusu alabilir mi? [e/H]") -eq 'e') {
            $vars[$prefix + $tier + 'VISION'] = '1'
        }
    }
    $secret = Read-Host "$id API anahtari" -AsSecureString
    if (!$secret.Length) { throw 'API anahtari gerekli.' }
    try { $vars[$prefix + 'KEY'] = [Net.NetworkCredential]::new('', $secret).Password }
    finally { $secret.Dispose() }
}
[void][Diagnostics.Process]::Start($start)
