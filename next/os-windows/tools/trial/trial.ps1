# Five minutes with real keys: start, status, stop. Everything of the trial is in
# one folder of this user, nothing is installed and no administrator is asked.
# It ends by itself after ten minutes. The programs are beside this file.
param([ValidateSet('start', 'status', 'stop', 'timer')][string]$Do, [string]$Number, [int]$Seconds = 600)
$ErrorActionPreference = 'Stop'
$folder = Join-Path $env:LOCALAPPDATA 'keyrx-trial'
$exe = Join-Path $folder 'keyrx.exe'
$numberFile = Join-Path $folder 'number'

function Keyrx {
    # What it says on the error stream is text for the user, no reason to end.
    $ErrorActionPreference = 'Continue'
    & $exe --profiles "$folder\profiles" --state "$folder\state" @args 2>&1 | ForEach-Object { "$_" }
}
function Mode { if ("$(Keyrx --json status)" -match '"mode":"([a-z_]+)"') { $Matches[1] } else { 'none' } }
# Only programs that were started from the folder of the trial.
function Running { @(Get-Process keyrx, keyrx-background -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$folder\*" }) }
function Wait-Until([int]$Tenths, [scriptblock]$Is) {
    foreach ($i in 1..$Tenths) { if (& $Is) { return $true }; Start-Sleep -Milliseconds 100 }
    $false
}

function Start-Trial {
    if (Test-Path $folder) { Write-Host '前の試用が残っています。先に stop.cmd を開いてください。'; return 1 }
    if (Get-Process keyrx, keyrx-background -ErrorAction SilentlyContinue) { Write-Host 'ほかの keyrx が動いています。それを終えてから、もう一度開いてください。'; return 1 }
    New-Item -ItemType Directory "$folder\profiles" | Out-Null
    Copy-Item "$PSScriptRoot\keyrx.exe", "$PSScriptRoot\keyrx-background.exe" $folder
    Copy-Item "$PSScriptRoot\trial.toml" "$folder\profiles"
    # From the internet or a chat: Windows would ask again for each program.
    Get-ChildItem $folder -Filter *.exe | Unblock-File
    Set-Content $numberFile $PID
    $options = "--profiles `"$folder\profiles`" --state `"$folder\state`" run --all-keyboards"
    Start-Process $exe $options -WindowStyle Hidden -RedirectStandardError "$folder\run.log" -RedirectStandardOutput "$folder\run.out"
    # Whatever happens to this window, the trial ends.
    $timer = "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" timer -Number $PID -Seconds $Seconds"
    Start-Process powershell.exe $timer -WindowStyle Hidden
    if (-not (Wait-Until 150 { (Mode) -ne 'none' })) {
        Write-Host 'keyrx が始まりません。stop.cmd を開いてください。'
        Get-Content "$folder\run.log" | Out-Host
        return 1
    }
    Write-Host '「Keep it?」と出たら、15 秒のあいだに y と Enter を押すと、試す設定が残ります。押さなければ元に戻ります。'
    while ($true) {
        # It asks "Keep it?" on a line without an end. PowerShell would hold that
        # back until the answer, so the program gets this window itself.
        Start-Process $exe "--profiles `"$folder\profiles`" --state `"$folder\state`" profiles use trial" -NoNewWindow -Wait
        $mode = Mode
        if ($mode -eq 'remapping') { break }
        if ($mode -eq 'standing_by') {
            Write-Host 'キーを変えるほかのソフトが動いているので、keyrx は待っています。それを終えて、もう一度やってください。'
            Keyrx status | Out-Host
        } else { Write-Host '残りませんでした。' }
        if ((Read-Host 'もう一度は Enter、やめるには n と Enter') -eq 'n') { Write-Host 'stop.cmd を開いてください。'; return 1 }
    }
    Write-Host ''
    Write-Host '手順書のとおりにキーを試します。10分たつと、ひとりでに終わります。この窓は閉じてもかまいません。'
    Write-Host '終わったら、stop.cmd で片付けます（ひとりでに終わった時も）。'
    Write-Host '困ったら: 左右の Ctrl と Esc を一緒に、または Esc だけを 5 秒。'
    return 0
}

function Show-Status {
    if (-not (Test-Path $exe)) { Write-Host '試用は始まっていません。'; return 1 }
    $said = @("$(Get-Date)") + (Keyrx status) + (Keyrx devices)
    $said | Out-Host
    $said | Add-Content -Encoding UTF8 "$PSScriptRoot\result.txt"
    return 0
}

function Stop-Trial {
    if (-not (Test-Path $folder)) { Write-Host '試用は残っていません。'; return 0 }
    if (Test-Path $exe) { Keyrx stop | Out-Null }
    if (-not (Wait-Until 50 { -not (Running) })) {
        # The oldest is the one that would start the other again.
        Running | Sort-Object StartTime | Stop-Process -Force -ErrorAction SilentlyContinue
        if (-not (Wait-Until 50 { -not (Running) })) {
            Write-Host 'keyrx が終わりません。何も消していません。Windows を再起動してください。'; return 1
        }
        Write-Host 'keyrx を強く終わらせました。Ctrl、Shift、Alt を1回ずつ押して離してください。'
    }
    # The file of a program is free a moment after its end.
    if (-not (Wait-Until 50 { Remove-Item -Recurse -Force $folder -ErrorAction SilentlyContinue; -not (Test-Path $folder) })) {
        Write-Host "キーボードは元に戻りました。フォルダー $folder は手で消してください。"; return 1
    }
    Write-Host '終わりました。キーボードは元のままです。keyrx と設定を消しました。'
    return 0
}

# Its number is that of the trial it belongs to: a second trial has its own.
function Wait-Timer {
    Start-Sleep $Seconds
    if ((Get-Content $numberFile -ErrorAction SilentlyContinue) -eq $Number) { Keyrx stop | Out-Null }
    return 0
}

exit $(switch ($Do) { 'start' { Start-Trial } 'status' { Show-Status } 'stop' { Stop-Trial } 'timer' { Wait-Timer } })
