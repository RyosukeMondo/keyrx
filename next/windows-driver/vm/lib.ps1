# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# What the test VM needs to do with the driver. Decides; windows.ps1 acts.
#
# The rule behind the order of everything here: the name of the driver may stand
# at a keyboard only while the driver can load. So the name comes last when
# installing and goes first when removing.

$DriverName = 'keyrxmark'
$TestSubject = 'CN=keyrx test signature'

# --- Is this the test machine? ---

# A Hyper-V *host* also says that a hypervisor is present, so only the names count.
function Test-VirtualHardware([string] $Manufacturer, [string] $Model) {
    ($Manufacturer -eq 'QEMU') -or
    ($Manufacturer -eq 'innotek GmbH' -and $Model -eq 'VirtualBox') -or
    ($Manufacturer -match '^VMware' -and $Model -match '^VMware') -or
    ($Manufacturer -eq 'Microsoft Corporation' -and $Model -eq 'Virtual Machine')
}

# Both are needed. The marker holds the UUID of the machine it was made for, so
# a copied file opens no other machine. No script here makes the marker.
function Assert-TestMachine {
    $facts = Get-MachineFacts
    if (-not (Test-VirtualHardware $facts.Manufacturer $facts.Model)) {
        throw "Refused: '$($facts.Manufacturer) $($facts.Model)' is not a virtual machine. Nothing was changed."
    }
    if (-not $facts.Uuid -or "$($facts.Marker)".Trim() -ne $facts.Uuid) {
        throw 'Refused: C:\keyrx-test-vm.txt does not name this machine. Nothing was changed. See vm\README.md.'
    }
    if (-not $facts.Elevated) { throw 'Refused: start PowerShell as administrator. Nothing was changed.' }
}

# --- Names of filters ---

function Add-Name([string[]] $Names) {
    @(@($Names) | Where-Object { $_ -and $_ -ne $DriverName }) + $DriverName
}

function Remove-Name([string[]] $Names) {
    @(@($Names) | Where-Object { $_ -and $_ -ne $DriverName })
}

# REG_MULTI_SZ: each name ends with a zero, the list with one more. No names, no
# bytes: an empty list that arrives here as $null must not become one empty name.
function ConvertTo-MultiString([string[]] $Names) {
    $real = @($Names | Where-Object { $_ })
    if ($real.Count -eq 0) { return , [byte[]]@() }
    , [Text.Encoding]::Unicode.GetBytes(($real -join "`0") + "`0`0")
}

function Get-MarkedDevices {
    @(Get-FilteredDevices | Where-Object { $_.Filters -contains $DriverName })
}

# Our name twice at one keyboard: two copies of the driver in one stack.
function Get-DoubledDevices {
    @(Get-FilteredDevices | Where-Object { @($_.Filters | Where-Object { $_ -eq $DriverName }).Count -gt 1 })
}

function Write-Names([string] $Id, [string[]] $Names) {
    Set-DeviceFilters $Id (ConvertTo-MultiString $Names)
    $now = @(Get-FilteredDevices | Where-Object { $_.Id -eq $Id } | ForEach-Object { $_.Filters })
    if (($now -join '|') -ne (@($Names) -join '|')) { throw "$Id has the filters '$now' instead of '$Names'." }
}

# --- The commands ---

function Enable-TestMachine([string] $Folder) {
    Assert-TestMachine
    if (Test-SecureBoot) { throw 'Secure Boot is on. Switch it off in the settings of the VM first. Nothing was changed.' }
    $certificate = Join-Path $Folder 'keyrx-test.cer'
    if (-not (Test-Path -LiteralPath $certificate)) { throw "$certificate is missing. Nothing was changed." }
    Remove-TestCertificates $TestSubject # one from an earlier build is of no use
    Add-TestCertificate $certificate
    Invoke-Tool 'bcdedit.exe' @('/set', 'testsigning', 'on') | Out-Null
    if (Test-TestSigning) { 'Ready.' } else { 'Restart the VM, then run: install' }
}

function Assert-Chosen([string[]] $Ids) {
    $keyboards = @(Get-Keyboards)
    $marked = @(Get-MarkedDevices | ForEach-Object { $_.Id })
    $chosen = @()
    foreach ($id in $Ids) {
        $keyboard = $keyboards | Where-Object { $_.Id -eq $id }
        if (-not $keyboard) { throw "'$id' is not a keyboard that is plugged in. See: status" }
        if ($keyboard.BuiltIn) { throw "'$id' is the built-in keyboard. It stays without the driver." }
        $chosen += $keyboard
    }
    $containers = @($chosen | ForEach-Object { $_.Container })
    $taken = @($keyboards | Where-Object { $marked -contains $_.Id } | ForEach-Object { $_.Container }) + $containers
    $spare = @($keyboards | Where-Object { $_.Problem -eq 0 -and $taken -notcontains $_.Container })
    if ($spare.Count -eq 0) { throw 'No keyboard would be left without the driver. Nothing was changed.' }
}

function Install-Mark([string] $Folder, [string[]] $Ids) {
    Assert-TestMachine
    if (-not (Test-TestSigning)) { throw 'Windows was not started with test signing. Run: prepare, then restart.' }
    if (@(Get-ClassFilters) -contains $DriverName) {
        throw 'The driver is named for all keyboards at once. Take it out of the UpperFilters of the class first. Nothing was changed.'
    }
    if (Test-ServiceLeaving) {
        throw 'The driver was removed and Windows deletes it at the next start. Restart the VM, then install. Nothing was changed.'
    }
    if (@($Ids).Count -eq 0) { throw 'Name at least one keyboard with -Keyboard. See: status' }
    Assert-Chosen $Ids
    $signer = Get-FileThumbprint (Join-Path $Folder 'keyrx-test.cer')
    foreach ($file in "$DriverName.sys", "$DriverName.cat") {
        $signature = Get-FileSignature (Join-Path $Folder $file)
        if (-not $signature.Valid -or $signature.Signer -ne $signer) {
            throw "$file has no valid test signature. Nothing was changed."
        }
    }
    # 259: this version is there already. 3010: done, wants a restart.
    Invoke-Tool 'pnputil.exe' @('/add-driver', (Join-Path $Folder "$DriverName.inf"), '/install') @(0, 259, 3010) | Out-Null
    if (-not (Test-Service) -or (Test-ServiceLeaving)) {
        throw 'Windows has no working service for the driver. Restart the VM and try again. No keyboard was changed.'
    }
    Enable-FrameworkVerifier # before the first name, so before the driver is ever loaded
    foreach ($device in Get-DoubledDevices) {
        Write-Names $device.Id (Add-Name $device.Filters)
        "name stood twice, now once: $($device.Id)"
    }
    foreach ($id in $Ids) {
        $present = @(Get-FilteredDevices | Where-Object { $_.Id -eq $id } | ForEach-Object { $_.Filters })
        Write-Names $id (Add-Name $present)
        "marked: $id"
    }
    'Unplug these keyboards and plug them in again, or restart the VM.'
}

function Remove-Mark {
    Assert-TestMachine
    foreach ($device in Get-MarkedDevices) {
        Write-Names $device.Id (Remove-Name $device.Filters)
        "name removed: $($device.Id)"
    }
    # Deleting the driver while a name is left makes dead keyboards.
    if (@(Get-MarkedDevices).Count -gt 0 -or @(Get-ClassFilters) -contains $DriverName) {
        throw 'The name of the driver is still somewhere. The driver stays, so that every keyboard works.'
    }
    foreach ($package in Get-InstalledPackages) {
        Invoke-Tool 'pnputil.exe' @('/delete-driver', $package, '/uninstall') @(0, 3010) | Out-Null
        "package removed: $package"
    }
    'Removed. Keyboards that are plugged in now keep the old driver in memory until a restart; they work.'
    if (Test-ServiceLeaving) { 'Restart the VM before the next install.' }
}

function Disable-TestMachine {
    Assert-TestMachine
    if (@(Get-MarkedDevices).Count -gt 0 -or @(Get-ClassFilters) -contains $DriverName -or @(Get-InstalledPackages).Count -gt 0) {
        throw 'The driver is still installed. Run: remove. Without test signing its keyboards would be dead.'
    }
    if (Test-TestSigningValue) { Invoke-Tool 'bcdedit.exe' @('/deletevalue', 'testsigning') | Out-Null }
    if (Test-TestSigningValue) { throw 'Test signing is still set for the next start.' }
    Remove-TestCertificates $TestSubject
    'Test signing is off after a restart.'
}

# Silent: the name is there and the keyboard is plugged in, but the driver tells
# no number. Not plugged in again since install, or the driver could not do it.
function Get-Status {
    $facts = Get-WindowsFacts
    $marked = @(Get-MarkedDevices | ForEach-Object { $_.Id })
    $told = @(Get-ToldNumbers)
    $numbered = @($told | Where-Object { $_.Number -gt 0 } | ForEach-Object { $_.Id })
    $keyboards = @(Get-Keyboards)
    [pscustomobject]@{
        Windows         = $facts.Windows
        CrashesIn14Days = $facts.CrashesIn14Days
        TestSigning     = Test-TestSigning
        Service         = Test-Service
        ServiceLeaving  = Test-ServiceLeaving
        Packages        = @(Get-InstalledPackages)
        Marked          = $marked
        Doubled         = @(Get-DoubledDevices | ForEach-Object { $_.Id })
        Silent          = @($keyboards | Where-Object { $marked -contains $_.Id -and $numbered -notcontains $_.Id } | ForEach-Object { $_.Id })
        Numbers         = $told
        Keyboards       = @($keyboards | Select-Object Id, Name, BuiltIn, Problem,
            @{ Name = 'Marked'; Expression = { $marked -contains $_.Id } })
    }
}

# --- Results of vm-tests.md ---

function Get-TestNumbers([string] $Folder) {
    @(Get-Content -LiteralPath (Join-Path $Folder 'vm-tests.md') -Encoding UTF8 |
            ForEach-Object { if ($_ -match '^\| (\d+[a-z]?) \|') { $Matches[1] } })
}

function Read-Results([string] $File) {
    $results = @{}
    if (Test-Path -LiteralPath $File) {
        foreach ($entry in @(Get-Content -LiteralPath $File -Raw -Encoding UTF8 | ConvertFrom-Json)) {
            foreach ($row in $entry) { $results[$row.Test] = $row }
        }
    }
    $results
}

# One entry for each test; the last word counts. Files hold no name of a user or machine.
function Save-Result([string] $Folder, [string] $Out, [string] $Test, [string] $Result, [string] $Note) {
    Assert-TestMachine
    $numbers = Get-TestNumbers $Folder
    if ($numbers -notcontains $Test) { throw "vm-tests.md has no test '$Test'. It has: $($numbers -join ' ')" }
    if (@('pass', 'fail', 'skipped') -notcontains $Result) { throw 'A result is pass, fail or skipped.' }
    New-Item -ItemType Directory -Force -Path $Out | Out-Null
    $file = Join-Path $Out 'results.json'
    $results = Read-Results $file
    $status = Get-Status
    $results[$Test] = [pscustomobject]@{
        Test = $Test; Result = $Result; Note = $Note
        When = (Get-Date).ToString('yyyy-MM-dd HH:mm'); Windows = $status.Windows; Crashes = $status.CrashesIn14Days
        Silent = @($status.Silent).Count; Doubled = @($status.Doubled).Count; Numbers = @($status.Numbers | ForEach-Object { $_.Number }) -join ' '
        Driver = (Get-FileHash -LiteralPath (Join-Path $Folder "$DriverName.sys") -Algorithm SHA256).Hash
    }
    ConvertTo-Json @($numbers | Where-Object { $results[$_] } | ForEach-Object { $results[$_] }) |
        Set-Content -LiteralPath $file -Encoding UTF8
    Write-Report $Folder $Out
}

# Every test of the plan has a line, also those nobody ran.
function Write-Report([string] $Folder, [string] $Out) {
    $results = Read-Results (Join-Path $Out 'results.json')
    $lines = @('| # | Result | When | Windows | Crashes in 14 days | Numbers | Silent | Name twice | Driver (SHA-256) | Note |',
        '|---|---|---|---|---|---|---|---|---|---|')
    foreach ($number in Get-TestNumbers $Folder) {
        $row = $results[$number]
        if ($row) {
            $note = "$($row.Note)" -replace '[\r\n|]+', ' '
            $lines += "| $number | $($row.Result) | $($row.When) | $($row.Windows) | $($row.Crashes) | $($row.Numbers) | $($row.Silent) | $($row.Doubled) | $($row.Driver.Substring(0, 12)) | $note |"
        } else {
            $lines += "| $number | not run | | | | | | | | |"
        }
    }
    $file = Join-Path $Out 'results.md'
    $lines | Set-Content -LiteralPath $file -Encoding UTF8
    "written: $file"
}
