# Compare paired runs, keeping all failures in the denominators.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Boru,
    [Parameter(Mandatory)][string]$SkyDive
)
$ErrorActionPreference = 'Stop'
function Read-BoruRuns([string]$Path) {
    $index = @{}
    foreach ($row in (Import-Csv -LiteralPath $Path -Encoding UTF8)) {
        if (!$row.run_id -or $index.ContainsKey($row.run_id) -or $row.success -notmatch '^[01]$') {
            throw "Missing or duplicate run_id, or invalid success in $Path"
        }
        if ($row.success -eq '1') {
            if ($row.first_action_ms -notmatch '^[0-9]+$' -or $row.total_ms -notmatch '^[0-9]+$' -or
                [long]$row.total_ms -lt [long]$row.first_action_ms) {
                throw "Invalid time in $Path for $($row.run_id)"
            }
        }
        if ($row.api_calls -and $row.api_calls -notmatch '^[0-9]+$') {
            throw "Invalid api_calls in $Path for $($row.run_id)"
        }
        $index[$row.run_id] = $row
    }
    if (!$index.Count) { throw "Empty results in $Path" }
    return $index
}
$a = Read-BoruRuns $Boru
$b = Read-BoruRuns $SkyDive
if (Compare-Object @($a.Keys) @($b.Keys)) { throw 'Both files must contain exactly the same run_id values.' }
$paired = @($a.Keys | Where-Object { $a[$_].success -eq '1' -and $b[$_].success -eq '1' })
$metrics = @('first_action_ms','total_ms')
$incomplete = @($paired | Where-Object { !$a[$_].api_calls -or !$b[$_].api_calls })
if ($paired.Count -and !$incomplete.Count) { $metrics += 'api_calls' }
foreach ($name in 'Boru','SkyDive') {
    $data = if ($name -eq 'Boru') { $a } else { $b }
    $wins = @($data.Values | Where-Object success -eq '1').Count
    foreach ($metric in $metrics) {
        $ms = @($paired | ForEach-Object { [long]$data[$_].$metric } | Sort-Object)
        [pscustomobject]@{
            Product = $name
            Success = "$wins/$($data.Count)"
            Paired = $ms.Count
            Metric = $metric
            P50 = if ($ms.Count) { $ms[[math]::Ceiling($ms.Count * 0.50) - 1] }
            P95 = if ($ms.Count) { $ms[[math]::Ceiling($ms.Count * 0.95) - 1] }
        }
    }
}
