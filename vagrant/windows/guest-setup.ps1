# Runs once inside the VM, at the first sign-in, from the seed disc. The marker file is written last: it says that this
# machine is the throwaway test VM and that everything here worked. Only ASCII in this file.
$ErrorActionPreference = 'Stop'
$seed = $PSScriptRoot
$tools = 'C:\keyrx-tools'
New-Item -ItemType Directory -Force $tools | Out-Null
Start-Transcript "$tools\setup.log" | Out-Null

function Assert-TestVm {
    $maker = (Get-CimInstance Win32_ComputerSystem).Manufacturer
    if ($maker -ne 'QEMU') { throw "this is not the test VM (manufacturer: $maker)" }
}

function Install-Ssh {
    $install = Start-Process msiexec -Wait -PassThru -ArgumentList "/i $seed\openssh.msi /qn /norestart"
    if ($install.ExitCode -notin 0, 3010) { throw "OpenSSH: msiexec ended with $($install.ExitCode)" }
    $keys = "$env:ProgramData\ssh\administrators_authorized_keys"
    New-Item -ItemType Directory -Force (Split-Path $keys) | Out-Null
    Copy-Item "$seed\id_ed25519.pub" $keys -Force
    Set-ItemProperty $keys IsReadOnly $false
    # Administrators and SYSTEM only, or sshd ignores the file.
    icacls $keys /inheritance:r /grant '*S-1-5-32-544:F' '*S-1-5-18:F' | Out-Null
    New-Item -Force HKLM:\SOFTWARE\OpenSSH | Out-Null
    Set-ItemProperty HKLM:\SOFTWARE\OpenSSH DefaultShell "$PSHOME\powershell.exe"
    New-NetFirewallRule -DisplayName 'keyrx test ssh' -Direction Inbound -Protocol TCP -LocalPort 22 -Action Allow |
        Out-Null
    Set-Service sshd -StartupType Automatic
    Restart-Service sshd
}

function Set-AutoLogon {
    $password = (Get-Content "$seed\password.txt" -Raw).Trim()
    $winlogon = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
    Set-ItemProperty $winlogon AutoAdminLogon '1'
    Set-ItemProperty $winlogon DefaultUserName 'tester'
    Set-ItemProperty $winlogon DefaultPassword $password
    Remove-ItemProperty $winlogon AutoLogonCount -ErrorAction SilentlyContinue
    Set-LocalUser tester -PasswordNeverExpires $true
}

function Set-QuietMachine {
    powercfg /change monitor-timeout-ac 0
    powercfg /change standby-timeout-ac 0
    # No fast startup: a shutdown would only put the kernel to sleep, and drivers would live on through it.
    Set-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power' HiberbootEnabled 0
    # The power button of QEMU (windows-vm.sh stop) shuts down.
    powercfg /setacvalueindex SCHEME_CURRENT SUB_BUTTONS PBUTTONACTION 3
    powercfg /setactive SCHEME_CURRENT
}

Assert-TestVm
Set-ExecutionPolicy -Scope LocalMachine RemoteSigned -Force   # Windows runs no script file at all by default
Copy-Item "$seed\desktop.ps1", "$seed\whichkey.ps1" $tools
& "$seed\privacy.ps1"
Set-AutoLogon
Set-QuietMachine
Install-Ssh
"keyrx test VM, made $(Get-Date -Format o). Scripts that install the keyrx driver refuse a machine without this file." |
    Set-Content C:\keyrx-test-vm
Stop-Transcript | Out-Null
