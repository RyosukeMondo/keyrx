# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
<#
The driver in the test VM, and only there: see README.md in this folder.

  keyrx-vm.ps1 prepare                      certificate and test signing on; then restart
  keyrx-vm.ps1 status                       what is there; changes nothing
  keyrx-vm.ps1 install -Keyboard ID[,ID]    driver in, chosen keyboards marked
  keyrx-vm.ps1 remove                       names out, then the driver; keyboards work
  keyrx-vm.ps1 unprepare                    test signing off; only after remove
  keyrx-vm.ps1 result -Test 4a -Result pass [-Note TEXT]    one line of vm-tests.md
Each may be run again at any time.
#>
param(
    [Parameter(Mandatory)] [ValidateSet('prepare', 'status', 'install', 'remove', 'unprepare', 'result')] [string] $Command,
    [string[]] $Keyboard = @(),
    [string] $Test, [string] $Result, [string] $Note,
    [string] $Out = 'C:\keyrx-results'
)
Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'windows.ps1')
. (Join-Path $PSScriptRoot 'lib.ps1')

try {
    switch ($Command) {
        'prepare' { Enable-TestMachine $PSScriptRoot }
        'status' { Assert-TestMachine; Get-Status | ConvertTo-Json -Depth 4 }
        'install' { Install-Mark $PSScriptRoot @($Keyboard -split ',' | Where-Object { $_ }) }
        'remove' { Remove-Mark }
        'unprepare' { Disable-TestMachine }
        'result' { Save-Result $PSScriptRoot $Out $Test $Result $Note }
    }
} catch {
    [Console]::Error.WriteLine("keyrx-vm: $($_.Exception.Message)")
    exit 1
}
