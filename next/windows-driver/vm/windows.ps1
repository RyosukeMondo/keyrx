# SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
# Every touch of Windows, and nothing that decides. test/test_vm.ps1 puts
# pretend functions with the same names in its place. Windows PowerShell 5.1.

$NativeCode = @'
using System;
using System.ComponentModel;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class KeyrxSetup {
    [StructLayout(LayoutKind.Sequential)]
    struct DeviceInfo { public int Size; public Guid Class; public uint Instance; public IntPtr Reserved; }
    [DllImport("setupapi.dll", SetLastError = true)]
    static extern IntPtr SetupDiCreateDeviceInfoList(IntPtr guid, IntPtr parent);
    [DllImport("setupapi.dll", SetLastError = true)]
    static extern bool SetupDiDestroyDeviceInfoList(IntPtr set);
    [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool SetupDiOpenDeviceInfoW(IntPtr set, string id, IntPtr parent, int flags, ref DeviceInfo info);
    [DllImport("setupapi.dll", SetLastError = true)]
    static extern bool SetupDiSetDeviceRegistryPropertyW(IntPtr set, ref DeviceInfo info, int property, byte[] data, int size);
    [StructLayout(LayoutKind.Sequential)]
    struct PropertyKey { public Guid Set; public uint Id; public PropertyKey(string set, uint id) { Set = new Guid(set); Id = id; } }
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
    static extern int CM_Get_Device_Interface_List_SizeW(out uint size, ref Guid kind, string device, uint flags);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
    static extern int CM_Get_Device_Interface_ListW(ref Guid kind, string device, char[] list, uint size, uint flags);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)]
    static extern int CM_Get_Device_Interface_PropertyW(string path, ref PropertyKey key, out uint type, byte[] data, ref uint size, uint flags);
    static byte[] Read(string path, string set, uint id) {
        PropertyKey key = new PropertyKey(set, id);
        byte[] data = new byte[1024]; uint size = 1024, type;
        if (CM_Get_Device_Interface_PropertyW(path, ref key, out type, data, ref size, 0) != 0) return new byte[0];
        Array.Resize(ref data, (int)size);
        return data;
    }
    // What the driver tells programs now: "number device", 0 for an interface without a number.
    // The GUIDs: keyrx_public.h; the last one is DEVPKEY_Device_InstanceId.
    public static string[] Interfaces() {
        Guid kind = new Guid("5d1c6a3e-0c0f-4d0c-9b0e-5f3f7f6b2a41");
        List<string> found = new List<string>();
        uint size;
        if (CM_Get_Device_Interface_List_SizeW(out size, ref kind, null, 0) != 0) throw new Exception("no list of interfaces");
        char[] list = new char[size];
        if (CM_Get_Device_Interface_ListW(ref kind, null, list, size, 0) != 0) throw new Exception("no list of interfaces");
        foreach (string path in new string(list).Split(new char[] { '\0' }, StringSplitOptions.RemoveEmptyEntries)) {
            byte[] number = Read(path, "b2f0e6a7-3c58-4f7e-8a55-1d9f0c7e6b13", 2);
            string id = System.Text.Encoding.Unicode.GetString(Read(path, "78c34fc8-104a-4aca-9ea4-524d52996e57", 256));
            found.Add((number.Length == 4 ? BitConverter.ToUInt32(number, 0) : 0) + " " + id.TrimEnd('\0'));
        }
        return found.ToArray();
    }
    const int UpperFilters = 0x11;
    // data: the names as REG_MULTI_SZ, or null to delete the value.
    public static void SetUpperFilters(string id, byte[] data) {
        IntPtr set = SetupDiCreateDeviceInfoList(IntPtr.Zero, IntPtr.Zero);
        if (set == new IntPtr(-1)) throw new Win32Exception();
        try {
            DeviceInfo info = new DeviceInfo();
            info.Size = Marshal.SizeOf(typeof(DeviceInfo));
            if (!SetupDiOpenDeviceInfoW(set, id, IntPtr.Zero, 0, ref info)) throw new Win32Exception();
            if (!SetupDiSetDeviceRegistryPropertyW(set, ref info, UpperFilters, data, data == null ? 0 : data.Length))
                throw new Win32Exception();
        } finally { SetupDiDestroyDeviceInfoList(set); }
    }
}
'@

function Get-MachineFacts {
    $computer = Get-CimInstance Win32_ComputerSystem
    [pscustomobject]@{
        Manufacturer = $computer.Manufacturer
        Model        = $computer.Model
        Uuid         = (Get-CimInstance Win32_ComputerSystemProduct).UUID
        Marker       = Get-Content -LiteralPath 'C:\keyrx-test-vm.txt' -TotalCount 1 -ErrorAction SilentlyContinue
        Elevated     = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
            [Security.Principal.WindowsBuiltInRole]::Administrator)
    }
}

function Test-SecureBoot {
    # A PC without UEFI throws: it has no Secure Boot.
    try { Confirm-SecureBootUEFI -ErrorAction Stop } catch [System.PlatformNotSupportedException] { $false }
}

# How Windows was started, not what is set for the next start.
function Test-TestSigning {
    $control = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control'
    [bool]($control.SystemStartOptions -match '(^|\s)TESTSIGNING(\s|$)')
}

# What is set for the next start. The name of the value is the same in every language.
function Test-TestSigningValue {
    $ErrorActionPreference = 'Continue'
    $output = & (Join-Path $env:SystemRoot 'System32\bcdedit.exe') '/enum' '{current}' 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) { throw "bcdedit /enum ended with $LASTEXITCODE`: $output" }
    [bool]($output -match '(?mi)^testsigning\s')
}

function Invoke-Tool([string] $Name, [string[]] $Arguments, [int[]] $Good = @(0)) {
    $ErrorActionPreference = 'Continue' # 5.1 takes a line on stderr for an error
    $output = & (Join-Path $env:SystemRoot "System32\$Name") @Arguments 2>&1 | Out-String
    if ($Good -notcontains $LASTEXITCODE) { throw "$Name $Arguments ended with $LASTEXITCODE`: $output" }
    $LASTEXITCODE
}

# Every device that ever had a place in this Windows, with its upper filters.
# From the registry: the same in every language, and unplugged ones too.
function Get-FilteredDevices {
    foreach ($bus in Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum' -ErrorAction SilentlyContinue) {
        foreach ($device in Get-ChildItem -LiteralPath $bus.PSPath -ErrorAction SilentlyContinue) {
            foreach ($instance in Get-ChildItem -LiteralPath $device.PSPath -ErrorAction SilentlyContinue) {
                $names = @($instance.GetValue('UpperFilters'))
                if ($names -and $names[0]) {
                    [pscustomobject]@{
                        Id      = "$($bus.PSChildName)\$($device.PSChildName)\$($instance.PSChildName)"
                        Filters = [string[]]$names
                    }
                }
            }
        }
    }
}

function Get-ClassFilters {
    $class = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e96b-e325-11ce-bfc1-08002be10318}'
    [string[]](Get-Item $class).GetValue('UpperFilters')
}

function Import-NativeCode {
    if (-not ('KeyrxSetup' -as [type])) { Add-Type -TypeDefinition $NativeCode }
}

function Get-ToldNumbers {
    Import-NativeCode
    foreach ($line in [KeyrxSetup]::Interfaces()) {
        $number, $id = $line -split ' ', 2
        [pscustomobject]@{ Id = $id; Number = [int]$number }
    }
}

function Set-DeviceFilters([string] $Id, [byte[]] $Data) {
    Import-NativeCode
    if (-not $Data) { $Data = $null } # no names: delete the value
    [KeyrxSetup]::SetUpperFilters($Id, $Data)
}

# The keyboards plugged in now. BuiltIn: in the same container as the computer.
function Get-Keyboards {
    $key = 'DEVPKEY_Device_ContainerId'
    $computer = "$((Get-PnpDeviceProperty -InstanceId 'HTREE\ROOT\0' -KeyName $key).Data)"
    foreach ($device in Get-PnpDevice -Class Keyboard -PresentOnly -ErrorAction SilentlyContinue) {
        $container = "$((Get-PnpDeviceProperty -InstanceId $device.InstanceId -KeyName $key).Data)"
        [pscustomobject]@{
            Id        = $device.InstanceId
            Name      = $device.FriendlyName
            Container = $container
            BuiltIn   = ($container -eq $computer)
            Problem   = [int]$device.ConfigManagerErrorCode
        }
    }
}

function Get-FileSignature([string] $Path) {
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    [pscustomobject]@{ Valid = ($signature.Status -eq 'Valid'); Signer = $signature.SignerCertificate.Thumbprint }
}

function Get-FileThumbprint([string] $Path) {
    (New-Object Security.Cryptography.X509Certificates.X509Certificate2 $Path).Thumbprint
}

function Add-TestCertificate([string] $Path) {
    foreach ($store in 'Root', 'TrustedPublisher') {
        Import-Certificate -FilePath $Path -CertStoreLocation "Cert:\LocalMachine\$store" | Out-Null
    }
}

function Remove-TestCertificates([string] $Subject) {
    foreach ($store in 'Root', 'TrustedPublisher') {
        Get-ChildItem "Cert:\LocalMachine\$store" | Where-Object { $_.Subject -eq $Subject } | Remove-Item
    }
}

# The names (oem12.inf) under which Windows keeps our package. Several after updates.
function Get-InstalledPackages {
    Get-ChildItem (Join-Path $env:SystemRoot 'INF\oem*.inf') |
        Where-Object { Select-String -LiteralPath $_.FullName -Pattern 'keyrxmark.sys' -SimpleMatch -Quiet } |
        ForEach-Object { $_.Name }
}

# Whether the service exists and its file is there: without them a marked keyboard is dead.
function Test-Service {
    $service = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Services\keyrxmark' -ErrorAction SilentlyContinue
    if (-not $service) { return $false }
    $path = $service.ImagePath -replace '^\\SystemRoot', $env:SystemRoot
    if (-not [IO.Path]::IsPathRooted($path)) { $path = Join-Path $env:SystemRoot $path }
    Test-Path -LiteralPath $path
}

# Removed, but still in use until a restart. Windows then drops the service, and
# with it whatever was written to it since.
function Test-ServiceLeaving {
    $service = Get-Item 'HKLM:\SYSTEM\CurrentControlSet\Services\keyrxmark' -ErrorAction SilentlyContinue
    [bool]($service -and $service.GetValue('DeleteFlag'))
}

# KMDF's own checks, read when the driver is loaded. Only a test machine wants this.
function Enable-FrameworkVerifier {
    $key = 'HKLM:\SYSTEM\CurrentControlSet\Services\keyrxmark\Parameters\Wdf'
    if (-not (Test-Path $key)) { New-Item $key -Force | Out-Null }
    New-ItemProperty $key -Name VerifierOn -Value 1 -PropertyType DWord -Force | Out-Null
}

function Get-WindowsFacts {
    $version = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
    $since = (Get-Date).AddDays(-14)
    $crashes = @(Get-WinEvent -ErrorAction SilentlyContinue -FilterHashtable @{
            LogName = 'System'; ProviderName = 'Microsoft-Windows-WER-SystemErrorReporting'; StartTime = $since })
    [pscustomobject]@{
        Windows         = "$($version.DisplayVersion) $($version.CurrentBuild).$($version.UBR)"
        CrashesIn14Days = $crashes.Count
    }
}
