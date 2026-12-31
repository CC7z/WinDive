$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$base = 'https://generativelanguage.googleapis.com/v1beta'
$model = 'gemini-4-hydrogen'
$prompt = '12 kere 3 kaç eder? Sadece sayıyı yaz.'
$tests = [ordered]@{
    'interactions' = @{ model=$model; input=$prompt; store=$false }
    "models/$($model):streamGenerateContent?alt=sse" = @{
        contents=@(@{role='user'; parts=@(@{text=$prompt})})
    }
}
Write-Host "BörüAI | $model | Anahtar başına iki kısa istek. Süre toplam yanıttır."
if ((Read-Host 'Projelerde faturalandırma kapalıysa EVET yaz') -ne 'EVET') { return }
foreach ($i in 1..2) {
    $secret = Read-Host "Anahtar $i (geçmek için Enter)" -AsSecureString
    try {
        if (!$secret.Length) { continue }
        $headers = @{'x-goog-api-key'=[Net.NetworkCredential]::new('', $secret).Password.Trim()}
        foreach ($path in $tests.Keys) {
            $body = $tests[$path] | ConvertTo-Json -Depth 8 -Compress
            $timer = [Diagnostics.Stopwatch]::StartNew()
            try {
                $reply = Invoke-WebRequest -UseBasicParsing -Uri "$base/$path" -Headers $headers -Method Post -ContentType 'application/json' -Body ([Text.Encoding]::UTF8.GetBytes($body)) -MaximumRedirection 0 -TimeoutSec 20
                $ms = $timer.ElapsedMilliseconds
                $raw = $reply.Content
                if ($raw -is [byte[]]) { $raw = [Text.Encoding]::UTF8.GetString($raw) }
                if ($path -eq 'interactions') {
                    $answer = (($raw | ConvertFrom-Json).outputs.text -join '')
                } else {
                    $answer = (($raw -split "\r?\n" | Where-Object { $_ -match '^data:\s*\{' } | ForEach-Object {
                        ($_.Substring(5) | ConvertFrom-Json).candidates.content.parts.text
                    }) -join '')
                }
                $result = if ("$answer".Trim() -eq '36') { 'Doğru' } else { 'Beklenen yanıt alınamadı' }
                Write-Host "$i $path | HTTP $($reply.StatusCode) | $ms ms | $result"
            } catch {
                $code = [int]$_.Exception.Response.StatusCode
                Write-Host "$i $path | Hata HTTP $code (0 = bağlantı veya yanıt işleme hatası)"
            }
        }
    } finally {
        $headers = $null
        $secret.Dispose()
    }
}
