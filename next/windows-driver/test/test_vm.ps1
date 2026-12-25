# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# Runs vm/lib.ps1 on any PowerShell against a pretend Windows. It shows the
# order and the refusals, not that Windows does what windows.ps1 asks.
Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'
$vm = Join-Path $PSScriptRoot '../vm'
. (Join-Path $vm 'windows.ps1')
$real = @(Get-ChildItem Function: | Where-Object { $_.ScriptBlock.File -like '*windows.ps1' } | ForEach-Object { $_.Name })
. (Join-Path $vm 'lib.ps1')

function New-World {
    $script:W = @{
        Maker = 'QEMU'; Model = 'Standard PC'; Marker = 'U-1'; Elevated = $true; SecureBoot = $false
        TestSigningNow = $true; TestSigningNext = $true; Certificates = 1; Signed = $true
        Packages = @(); Service = $false; ServiceBreaks = $false; Leaving = $false; LeavesOnAdd = $false; BootFails = $false; WriteFails = $false; Told = @(); Verifier = $false; Class = @('kbdclass'); Log = @()
        Filters = [ordered]@{ 'HID\OLD\1' = @('other') }
        Keyboards = @(
            [pscustomobject]@{ Id = 'ACPI\PNP0303\0'; Name = 'ps2'; Container = 'PC'; BuiltIn = $true; Problem = 0 }
            [pscustomobject]@{ Id = 'HID\K1\1'; Name = 'k1'; Container = 'A'; BuiltIn = $false; Problem = 0 }
            [pscustomobject]@{ Id = 'HID\K1\2'; Name = 'k1 second'; Container = 'A'; BuiltIn = $false; Problem = 0 }
            [pscustomobject]@{ Id = 'HID\K2\1'; Name = 'k2'; Container = 'B'; BuiltIn = $false; Problem = 0 })
    }
}
# After every step that changes something: no name without a driver that loads.
function Step([string] $What) {
    $script:W.Log += $What
    $named = @($W.Filters.Keys | Where-Object { $W.Filters[$_] -contains 'keyrxmark' })
    if ($named.Count -gt 0 -and -not ($W.Service -and -not $W.Leaving -and $W.TestSigningNext -and $W.Certificates)) {
        throw "DEAD KEYBOARD after '$What': $named"
    }
}
function Get-MachineFacts { [pscustomobject]@{ Manufacturer = $W.Maker; Model = $W.Model; Uuid = 'U-1'; Marker = $W.Marker; Elevated = $W.Elevated } }
function Test-SecureBoot { $W.SecureBoot }
function Test-TestSigning { $W.TestSigningNow }
function Get-FilteredDevices { foreach ($id in @($W.Filters.Keys)) { if ($W.Filters[$id].Count) { [pscustomobject]@{ Id = $id; Filters = [string[]]$W.Filters[$id] } } } }
function Get-ClassFilters { $W.Class }
function Import-NativeCode { throw 'the pretend Windows has no native code' }
function Get-ToldNumbers { $W.Told }
function Enable-FrameworkVerifier {
    Check ($W.Service) 'the service is there before its settings'
    Check (-not $W.Log -or $W.Log[-1] -like 'pnputil.exe*') 'the verifier is on before a name is written'
    $W.Verifier = $true
}
function Get-Keyboards { $W.Keyboards }
function Get-FileSignature($Path) { [pscustomobject]@{ Valid = $W.Signed; Signer = 'T' } }
function Get-FileThumbprint($Path) { 'T' }
function Add-TestCertificate($Path) { $W.Certificates = 1; Step 'certificate in' }
function Remove-TestCertificates($Subject) { $W.Certificates = 0; $script:W.Log += 'certificate out' }
function Get-InstalledPackages { $W.Packages }
function Test-Service { $W.Service }
function Test-ServiceLeaving { $W.Leaving }
function Test-TestSigningValue { $W.TestSigningNext }
function Get-WindowsFacts { [pscustomobject]@{ Windows = 'pretend 1'; CrashesIn14Days = 0 } }
function Set-DeviceFilters([string] $Id, [byte[]] $Data) {
    if ($W.WriteFails) { throw 'access denied' }
    Check ($null -ne $Data -and ($Data.Length -eq 0 -or $Data.Length -gt 4)) 'no names means no bytes, not an empty list'
    $text = if ($Data) { [Text.Encoding]::Unicode.GetString($Data) } else { "`0" }
    Check ($text.EndsWith("`0")) 'the list of names ends with a zero'
    $W.Filters[$Id] = @($text -split "`0" | Where-Object { $_ })
    Step "write $Id"
}
function Invoke-Tool([string] $Name, [string[]] $Arguments, [int[]] $Good = @(0)) {
    switch -Wildcard ("$Name $Arguments") {
        'bcdedit.exe /set testsigning on' { $W.TestSigningNext = $true }
        'bcdedit.exe /deletevalue testsigning' {
            if ($W.BootFails -or -not $W.TestSigningNext) {
                if ($Good -contains 1) { return 1 }
                throw 'bcdedit.exe ended with 1'
            }
            $W.TestSigningNext = $false
        }
        'pnputil.exe /add-driver *keyrxmark.inf /install' { $W.Packages = @('oem7.inf'); $W.Service = -not $W.ServiceBreaks; $W.Leaving = $W.LeavesOnAdd }
        'pnputil.exe /delete-driver oem7.inf /uninstall' { $W.Packages = @(); $W.Service = $false }
        default { throw "unexpected: $Name $Arguments" }
    }
    Step "$Name $($Arguments[0])"
    0
}
function Check($Good, [string] $What) { if (-not $Good) { throw "FAILED: $What" } }
function Refuses([scriptblock] $Do, [string] $Why) {
    $before = $W | ConvertTo-Json -Depth 5
    try { & $Do | Out-Null } catch {
        Check ("$_" -match $Why) "'$_' should say '$Why'"
        Check (($W | ConvertTo-Json -Depth 5) -eq $before) "nothing changed when refused: $Why"
        $script:refused++
        return
    }
    throw "FAILED: not refused: $Why"
}

$refused = 0
$folder = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory $folder | Out-Null
try {
    Set-Content (Join-Path $folder 'keyrx-test.cer') 'x'
    Set-Content (Join-Path $folder 'keyrxmark.sys') 'x'
    Copy-Item (Join-Path $PSScriptRoot '../vm-tests.md') $folder
    $all = @{
        prepare = { Enable-TestMachine $folder }; install = { Install-Mark $folder @('HID\K1\1') }; remove = { Remove-Mark }
        unprepare = { Disable-TestMachine }; result = { Save-Result $folder (Join-Path $folder 'no') '1' 'pass' '' }
    }

    # Every pretend function stands for a real one, so none of the real ones ran.
    foreach ($name in $real) { Check ((Get-Item "Function:$name").ScriptBlock.File -like '*test_vm.ps1') "$name has a pretend one" }

    # Not the test machine: no command does anything.
    foreach ($name in $all.Keys) {
        New-World; $W.Maker = 'Dell Inc.'; $W.Model = 'XPS 13'; Refuses $all[$name] 'not a virtual machine'
        New-World; $W.Maker = 'Microsoft Corporation'; $W.Model = 'Surface Pro'; Refuses $all[$name] 'not a virtual machine'
        New-World; $W.Marker = $null; Refuses $all[$name] 'does not name this machine'
        New-World; $W.Marker = 'U-2'; Refuses $all[$name] 'does not name this machine'
        New-World; $W.Elevated = $false; Refuses $all[$name] 'administrator'
    }
    foreach ($pair in ('QEMU', 'x'), ('innotek GmbH', 'VirtualBox'), ('VMware, Inc.', 'VMware7,1'), ('Microsoft Corporation', 'Virtual Machine')) {
        Check (Test-VirtualHardware $pair[0] $pair[1]) "$pair is virtual"
    }

    # The bytes for Windows.
    foreach ($none in @(), $null, @('')) { Check ((ConvertTo-MultiString $none).Length -eq 0) 'nothing is no bytes' }
    Check ([Text.Encoding]::Unicode.GetString((ConvertTo-MultiString @('a', 'bc'))) -ceq "a`0bc`0`0") 'two names'

    # The whole way, every step twice.
    New-World; $W.TestSigningNow = $false; $W.TestSigningNext = $false; $W.Certificates = 0
    1..2 | ForEach-Object { Check ((Enable-TestMachine $folder) -match 'Restart') 'asks for a restart' }
    Refuses $all.install 'not started with test signing'
    $W.TestSigningNow = $true
    $W.Filters['HID\K1\1'] = @('foreign')
    1..2 | ForEach-Object { Install-Mark $folder @('HID\K1\1') | Out-Null }
    Check $W.Verifier 'the verifier of the framework is on'
    Check (($W.Filters['HID\K1\1'] -join ' ') -eq 'foreign keyrxmark') 'the foreign name stays, ours stands once'
    Check ($W.Filters.Count -eq 2) 'no other keyboard was touched'
    Refuses $all.unprepare 'still installed'
    $W.Filters['HID\GONE\9'] = @('keyrxmark') # unplugged since
    1..2 | ForEach-Object { Remove-Mark | Out-Null }
    Check ($W.Filters['HID\K1\1'] -join ' ' -eq 'foreign') 'the foreign name survives the removal'
    Check ($W.Filters['HID\GONE\9'].Count -eq 0 -and $W.Packages.Count -eq 0) 'nothing of ours is left'
    1..2 | ForEach-Object { Disable-TestMachine | Out-Null }
    Check (-not $W.TestSigningNext) 'test signing is off'

    # Which keyboards.
    New-World; Refuses { Install-Mark $folder @('ACPI\PNP0303\0') } 'built-in'
    New-World; Refuses { Install-Mark $folder @('HID\K9\1') } 'not a keyboard that is plugged in'
    New-World; Refuses { Install-Mark $folder @() } 'at least one'
    New-World; $W.Keyboards = @($W.Keyboards | Where-Object { $_.Container -eq 'A' })
    Refuses $all.install 'No keyboard would be left' # the second one is the same device
    New-World; $W.Keyboards[0].Problem = 39; $W.Keyboards = @($W.Keyboards | Where-Object { $_.Id -notlike '*K2*' })
    Refuses $all.install 'No keyboard would be left' # a dead spare is none
    New-World; $W.Keyboards = @($W.Keyboards | Where-Object { -not $_.BuiltIn })
    $W.Service = $true; $W.Filters['HID\K2\1'] = @('keyrxmark')
    Refuses $all.install 'No keyboard would be left' # marked earlier is not a spare

    # The name twice, here and at a keyboard nobody asked about.
    New-World; $W.Service = $true
    $W.Filters['HID\K1\1'] = @('keyrxmark', 'foreign', 'KEYRXMARK'); $W.Filters['HID\GONE\9'] = @('keyrxmark', 'keyrxmark')
    Check (((Get-Status).Doubled -join ' ') -eq 'HID\K1\1 HID\GONE\9') 'status names both'
    Install-Mark $folder @('HID\K1\1') | Out-Null
    Check (($W.Filters['HID\K1\1'] -join ' ') -eq 'foreign keyrxmark' -and $W.Filters['HID\GONE\9'].Count -eq 1) 'once at each'
    Check (@((Get-Status).Doubled).Count -eq 0) 'status is quiet'
    $W.Filters['HID\GONE\9'] = @('keyrxmark', 'keyrxmark'); Remove-Mark | Out-Null
    Check ($W.Filters['HID\GONE\9'].Count -eq 0) 'both are removed'
    New-World; $W.Class = @('keyrxmark', 'kbdclass'); Refuses $all.install 'for all keyboards at once'

    # Marked, plugged in, but the driver tells no number.
    New-World; $W.Service = $true; $W.Filters['HID\K1\1'] = @('keyrxmark'); $W.Filters['HID\K2\1'] = @('keyrxmark')
    $W.Told = @([pscustomobject]@{ Id = 'HID\K1\1'; Number = 3 }, [pscustomobject]@{ Id = 'HID\K2\1'; Number = 0 })
    Check (((Get-Status).Silent -join ' ') -eq 'HID\K2\1') 'a number 0 is none'

    # What can go wrong in Windows.
    New-World; $W.SecureBoot = $true; Refuses $all.prepare 'Secure Boot'
    New-World; $W.Signed = $false; Refuses $all.install 'no valid test signature'
    New-World; $W.ServiceBreaks = $true
    try { Install-Mark $folder @('HID\K1\1') | Out-Null; throw 'FAILED: no service' } catch { Check ("$_" -match 'No keyboard was changed') "$_" }
    Check (-not $W.Filters.Contains('HID\K1\1')) 'no name without a service'
    New-World; $W.Leaving = $true; Refuses $all.install 'Restart the VM, then install'
    New-World; $W.LeavesOnAdd = $true
    try { Install-Mark $folder @('HID\K1\1') | Out-Null; throw 'FAILED: leaving service' } catch { Check ("$_" -match 'No keyboard was changed') "$_" }
    Check (-not $W.Filters.Contains('HID\K1\1')) 'no name for a service that goes'
    New-World; $W.BootFails = $true; Refuses $all.unprepare 'ended with 1'
    New-World; $W.Service = $true; $W.Packages = @('oem7.inf'); $W.Filters['HID\K1\1'] = @('keyrxmark'); $W.WriteFails = $true
    Refuses $all.remove 'access denied' # and the package stays
    New-World; $W.Service = $true; $W.Packages = @('oem7.inf'); $W.Class = @('kbdclass', 'keyrxmark')
    Refuses $all.remove 'The driver stays'

    # Results.
    New-World; $out = Join-Path $folder 'results'
    Save-Result $folder $out '4a' 'fail' "a|b`nc" | Out-Null
    $W.Filters['HID\K1\1'] = @('keyrxmark'); $W.Service = $true
    Save-Result $folder $out '1' 'pass' '' | Out-Null
    $W.Filters.Remove('HID\K1\1')
    Save-Result $folder $out '4a' 'pass' 'x|y' | Out-Null
    $report = @(Get-Content (Join-Path $out 'results.md'))
    $count = (Get-TestNumbers $folder).Count
    Check ($count -ge 16 -and $report.Count -eq $count + 2) "a line for each of $count tests, not $($report.Count - 2)"
    Check (@($report | Where-Object { $_ -match '^\| 1 \| pass \|.*\|  \| 1 \| 0 \|' }).Count -eq 1) 'a silent keyboard shows in the result'
    Check (@($report | Where-Object { $_ -match '^\| 4a \| pass \|.*\| x y \|$' }).Count -eq 1) 'the last word counts, once'
    Check (@($report | Where-Object { $_ -match 'not run' }).Count -eq $count - 2) 'what nobody ran is said'
    try { Save-Result $folder $out '99' 'pass' ''; throw 'FAILED: test 99' } catch { Check ("$_" -match "no test '99'") "$_" }

    # The C# of windows.ps1 compiles.
    Add-Type -TypeDefinition $NativeCode
    "vm scripts on a pretend Windows: ok, $refused refusals"
} finally { Remove-Item -Recurse -Force $folder }
