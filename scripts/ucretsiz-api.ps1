$ErrorActionPreference = 'Stop'
function Read-SessionKey([string]$Prompt) {
    $secret = Read-Host -Prompt $Prompt -AsSecureString
    try {
        return [System.Net.NetworkCredential]::new('', $secret).Password.Trim()
    } finally {
        $secret.Dispose()
    }
}
$exe = Join-Path $PSScriptRoot 'buadive.exe'
if (-not (Test-Path -LiteralPath $exe)) {
    $exe = Join-Path $PSScriptRoot '..\target\release\buadive.exe'
}
Write-Host 'Börü açıksa önce tepsi menüsünden çık. Anahtarlar bu oturum içindir.'
Write-Host 'Yerel komutlar dışındaki sorular seçilen sağlayıcıya gider. Geçmek için Enter.'
$session = @{}
try {
    $session.BORU_OPENROUTER_KEY = Read-SessionKey 'OpenRouter anahtarı'
    if ($session.BORU_OPENROUTER_KEY) {
        $session.BORU_OPENROUTER_MODEL = Read-Host 'Ücretsiz model (Enter = openrouter/free)'
        $session.BORU_OPENROUTER_STRONG_MODEL = Read-Host 'Zor sorular için ikinci model (isteğe bağlı, sonu :free)'
    }
    if ((Read-Host 'Gemini projesinde faturalandırma kapalı mı? Sadece eminsen EVET yaz') -eq 'EVET') {
        $session.BORU_GEMINI_KEY = Read-SessionKey 'Gemini anahtarı'
        if ($session.BORU_GEMINI_KEY) {
            $session.BORU_GEMINI_UNBILLED = '1'
            $session.BORU_GEMINI_MODEL = Read-Host 'AI Studio ücretsiz model kimliği'
            $session.BORU_GEMINI_STRONG_MODEL = Read-Host 'Zor sorular için ikinci ücretsiz model (isteğe bağlı)'
        }
    }
    $session | ConvertTo-Json -Compress | & $exe focus --keys-stdin
    exit $LASTEXITCODE
} finally {
    $session.Clear()
}
