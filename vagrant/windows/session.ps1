# Runs many commands over one connection: a new ssh, PowerShell and task for each takes 7 to 17 seconds in this VM.
#   session.ps1 -At WHERE            starts the helper for it and waits. WHERE: ssh, desktop, admin-desktop
#   session.ps1 -At WHERE -Listen    the helper: on 127.0.0.1 only, one connection at a time, reached with `ssh -W`.
#                                    Reads lines "ID BASE64", writes "ID CODE BASE64"
param([Parameter(Mandatory)][ValidateSet('ssh', 'desktop', 'admin-desktop')][string]$At, [switch]$Listen)
$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = $OutputEncoding = New-Object Text.UTF8Encoding $false
$port = @{ 'ssh' = 52301; 'desktop' = 52302; 'admin-desktop' = 52303 }[$At]
function Get-Helper {
    Get-NetTCPConnection -State Listen -LocalPort $port -ErrorAction SilentlyContinue | ForEach-Object OwningProcess
}

if (-not $Listen) {
    # An old one can have other code, or a command that hangs.
    Get-Helper | ForEach-Object { Stop-Process -Id $_ -Force }
    $arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File $PSCommandPath -At $At -Listen"
    $level = if ($At -eq 'desktop') { 'Limited' } else { 'Highest' }
    # S4U: also when nobody is signed in, and without a desktop, as over ssh.
    $kind = if ($At -eq 'ssh') { 'S4U' } else { 'Interactive' }
    $action = New-ScheduledTaskAction -Execute powershell.exe -Argument $arguments
    $who = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType $kind -RunLevel $level
    $settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -Priority 5
    Register-ScheduledTask -Force -TaskName "keyrx-$At" -Action $action -Principal $who -Settings $settings | Out-Null
    Start-ScheduledTask "keyrx-$At"
    foreach ($try in 1..1000) { if (Get-Helper) { exit 0 }; Start-Sleep -Milliseconds 200 }
    [Console]::Error.WriteLine('no helper: nobody is signed in on the desktop?')
    exit 1
}

# A program that a command starts must not inherit the connection and keep it open.
Add-Type -Namespace Keyrx -Name Native -MemberDefinition '[DllImport("kernel32.dll")]
    public static extern bool SetHandleInformation(IntPtr handle, uint mask, uint flags);'
# Each command begins with the same environment, as if it had a PowerShell of its own.
function Invoke-One([string]$text) {
    $before = @{}
    Get-ChildItem env: | ForEach-Object { $before[$_.Name] = $_.Value }
    $global:LASTEXITCODE = 0
    $code = 0
    try { $said = & ([scriptblock]::Create($text)) *>&1 | Out-String -Width 4096 }
    catch { $said = "$_`n"; $code = 1 }
    if ($global:LASTEXITCODE) { $code = $global:LASTEXITCODE }
    Get-ChildItem env: | Where-Object { -not $before.ContainsKey($_.Name) } | ForEach-Object { Remove-Item "env:$($_.Name)" }
    foreach ($name in $before.Keys) { [Environment]::SetEnvironmentVariable($name, $before[$name]) }
    "$code " + [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes("$said"))
}
$server = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), $port
$server.Start()
[Keyrx.Native]::SetHandleInformation($server.Server.Handle, 1, 0) | Out-Null
while ($true) {
    $client = $server.AcceptTcpClient()
    [Keyrx.Native]::SetHandleInformation($client.Client.Handle, 1, 0) | Out-Null
    $client.NoDelay = $true
    $reader = New-Object IO.StreamReader $client.GetStream()
    try {
        while ($null -ne ($line = $reader.ReadLine())) {
            $id, $encoded = $line.Split(' ')
            $text = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($encoded))
            $answer = [Text.Encoding]::ASCII.GetBytes("$id $(Invoke-One $text)`n")
            $client.GetStream().Write($answer, 0, $answer.Length)
        }
    } catch { }
    $client.Close()
}
