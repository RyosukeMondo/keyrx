# Run in a disposable test VM after installing the previous daily build
# with the public sample. The tray must be running. No administrator rights.
param([Parameter(Mandatory=$true)][string]$Setup)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path C:\keyrx-test-vm)) { throw "Disposable keyrx VM only" }
$folder = "$env:LOCALAPPDATA\Programs\keyrx"
$settings = "$env:APPDATA\keyrx-next\profiles\dvorak_jis_layers.toml"
$tray = "$folder\keyrx-tray.exe"
$service = "$folder\keyrx-background.exe"
$cli = "$folder\keyrx.exe"
$files = @($tray, $service, $cli, "$folder\uninstall.exe", $settings)
$before = (Get-FileHash $files).Hash
$expected = $files[0..2] | ForEach-Object {
    (Get-FileHash (Join-Path 'C:\keyrx-tools\expected' (Split-Path $_ -Leaf))).Hash
}
$sample = "59808EFCA33DCCE52B02FC97EBFD1BC66922EB1BB0C4BA2E753E1FAAF5279E09"
if ($before[-1] -ne $sample) { throw "Expected the public JIS example" }
if ((Get-Process keyrx-tray).Path -ne $tray) { throw "Expected a per-user installation" }

function Invoke-TestUpgrade {
    $installer = Start-Process $Setup -ArgumentList /S -PassThru
    if (-not $installer.WaitForExit(90000)) { throw "Installer did not finish" }
    return $installer.ExitCode
}

# Even when a reader cannot exit, the installed programs must stay intact.
$reader = [IO.File]::Open($service, 'Open', 'Read', 'Read')
try {
    if ((Invoke-TestUpgrade) -ne 2) { throw "Setup did not report the busy file" }
} finally {
    $reader.Dispose()
}
if ((Compare-Object $before (Get-FileHash $files).Hash)) { throw "A busy update changed files" }
Write-Output "Busy update left all programs and the profile intact."

# Start another update while the old background process is starting.
Start-Process $tray
Start-Sleep -Milliseconds 300
if ((Invoke-TestUpgrade) -ne 0) { throw "The second update failed" }
if ((Get-FileHash $tray).Hash -eq $before[0]) { throw "The tray was not replaced" }
foreach ($index in 0..2) {
    if ((Get-FileHash $files[$index]).Hash -ne $expected[$index]) { throw "The installed programs do not match this build" }
}
if ((Get-FileHash $settings).Hash -ne $sample) { throw "The profile changed" }
Start-Sleep -Seconds 5
if ((Get-Process keyrx-tray).Path -ne $tray) { throw "Missing tray" }
$status = & $cli status
if ($LASTEXITCODE -ne 0 -or $status[0] -ne "remapping") { throw "Remapping did not resume" }
Write-Output "Upgrade replaced the tray, preserved the profile and resumed remapping."
