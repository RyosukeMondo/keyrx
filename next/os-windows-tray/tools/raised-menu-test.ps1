# In a disposable VM, run as the ordinary desktop user while the previous
# administrator tray's menu is open. Setup must leave remapping in place.
param([Parameter(Mandatory=$true)][string]$Setup)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path C:\keyrx-test-vm)) { throw "Disposable keyrx VM only" }
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
if ([Security.Principal.WindowsPrincipal]::new($identity).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "Run from the ordinary desktop"
}
$settings = "$env:APPDATA\keyrx-next\profiles\dvorak_jis_layers.toml"
$changed = "D10E15B2EF8773465F631889C9F15D650953705AC5F35DE25218FC5F12B0667B"
if ((Get-FileHash $settings).Hash -ne $changed) { throw "Expected D = Right in the public JIS example" }
$local = "$env:LOCALAPPDATA\Programs\keyrx"
$files = @($settings, "$local\uninstall.exe")
foreach ($dir in $local, "$env:ProgramFiles\keyrx") {
    $files += @("$dir\keyrx-tray.exe", "$dir\keyrx-background.exe", "$dir\keyrx.exe")
}
$before = (Get-FileHash $files).Hash
$running = (Get-Process keyrx-tray, keyrx-background).Id
$installer = Start-Process $Setup -ArgumentList /S -PassThru
if (-not $installer.WaitForExit(30000)) { throw "Installer did not finish" }
if ($installer.ExitCode -ne 2) { throw "Expected a busy menu" }
if (Compare-Object $before (Get-FileHash $files).Hash) { throw "A file changed" }
if (Compare-Object $running (Get-Process keyrx-tray, keyrx-background).Id) {
    throw "The running programs changed"
}
Write-Output "Busy menu left the programs, profile and running processes intact."
