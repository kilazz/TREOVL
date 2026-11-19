$out = "E:\Temp\TREOVL_all_prp"
$logPath = Join-Path $out "unpack_log.csv"
$log = Import-Csv $logPath
"packs=$($log.Count) footer_ok=$(($log | Where-Object Footer -eq 'True').Count)"
$totalChunks = 0
foreach ($r in $log) { $totalChunks += [int]$r.Chunks }
"extracted_chunks=$totalChunks"

$bad = @()
$files = 0
$types = @{}
$issues = @{}
Get-ChildItem $out -Directory | ForEach-Object {
    $p = Join-Path $_.FullName "validation_report.json"
    if (-not (Test-Path $p)) { return }
    $r = Get-Content $p | ConvertFrom-Json
    $files += $r.files
    foreach ($rep in $r.reports) {
        $t = $rep.report.type_id_hex
        if ($t) { $types[$t] = 1 + [int]$types[$t] }
        if (-not $rep.report.roundtrip_ok -or $rep.report.trailing_len -gt 0) {
            $bad += "$($_.Name)|$($rep.path)|$t|rt=$($rep.report.roundtrip_ok)|trail=$($rep.report.trailing_len)|diff=$($rep.report.first_diff_offset)"
        }
        foreach ($issue in $rep.report.issues) {
            $key = $issue.code
            $issues[$key] = 1 + [int]$issues[$key]
        }
    }
}
"validated_typed=$files"
"structural_failures=$($bad.Count)"
$bad | Select-Object -First 25
"issues:"
$issues.GetEnumerator() | Sort-Object Value -Descending | ForEach-Object { "  $($_.Name)=$($_.Value)" }
"top_type_ids:"
$types.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 15 | ForEach-Object { "  0x$($_.Name) $($_.Value)" }
