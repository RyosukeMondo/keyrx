# desktop.ps1 -Encoded BASE64: runs PowerShell text on the desktop of the signed-in user, waits and returns its output.
# A command that comes over ssh has no desktop: there keyboard hooks and Raw Input see nothing.
param([Parameter(Mandatory)][string]$Encoded, [switch]$Elevated)
$ErrorActionPreference = 'Stop'
$name = "keyrx-desktop-$([guid]::NewGuid())"
$output = "$env:TEMP\$name.txt"
$text = [Text.Encoding]::Unicode.GetString([Convert]::FromBase64String($Encoded))
$inner = "`$OutputEncoding = [Console]::OutputEncoding = [Text.Encoding]::UTF8`n" +
    "& { $text`n} *>&1 | Out-File -Encoding utf8 '$output'`nexit [int]`$LASTEXITCODE"
$file = "$env:TEMP\$name.ps1"
Set-Content -Encoding utf8 $file $inner

$action = New-ScheduledTaskAction -Execute powershell.exe -Argument "-NoProfile -ExecutionPolicy Bypass -File `"$file`""
$level = if ($Elevated) { 'Highest' } else { 'Limited' }
$who = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel $level
Register-ScheduledTask -TaskName $name -Action $action -Principal $who | Out-Null
try {
    Start-ScheduledTask $name
    do { Start-Sleep -Milliseconds 200 } while ((Get-ScheduledTask $name).State -in 'Queued', 'Running')
    $code = (Get-ScheduledTaskInfo $name).LastTaskResult
    if (Test-Path $output) { Get-Content -Encoding utf8 $output }
} finally {
    Unregister-ScheduledTask $name -Confirm:$false
    Remove-Item $file, $output -ErrorAction SilentlyContinue
}
# 267011 (0x41303): the task never ran, for example because nobody is signed in.
if ($code -eq 267011) { throw 'nobody is signed in on the desktop' }
exit $code
