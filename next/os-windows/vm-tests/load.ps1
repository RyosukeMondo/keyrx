# Keeps every processor and the disk busy, for 16-load.sh.
param([int]$Minutes, [string]$Target)
$end = (Get-Date).AddMinutes($Minutes)
$work = { param($end) while ((Get-Date) -lt $end) { } }
1..[Environment]::ProcessorCount | ForEach-Object { Start-Job $work -ArgumentList $end } | Out-Null
$bytes = New-Object byte[] 64MB
while ((Get-Date) -lt $end) {
  [IO.File]::WriteAllBytes($Target, $bytes)
  [IO.File]::ReadAllBytes($Target) | Out-Null
}
Remove-Item $Target
