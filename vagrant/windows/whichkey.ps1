# whichkey.ps1 [-Seconds 20]: says for each key from which keyboard Raw Input has it. For --desktop. Test keys only: it
# prints every key pressed in the VM.
param([int]$Seconds = 20)
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Windows.Forms -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Windows.Forms;
public struct Key { public string Device; public int Code, Flags, VKey; }
public class RawKeys : NativeWindow {
    [StructLayout(LayoutKind.Sequential)] struct Wanted { public ushort Page, Usage; public uint Flags; public IntPtr Window; }
    [DllImport("user32.dll", SetLastError = true)] static extern bool RegisterRawInputDevices(Wanted[] w, uint n, uint size);
    [DllImport("user32.dll")] static extern uint GetRawInputData(IntPtr h, uint what, byte[] data, ref uint size, uint head);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern uint GetRawInputDeviceInfo(IntPtr device, uint what, char[] name, ref uint size);
    public List<Key> Keys = new List<Key>();
    public RawKeys() {
        CreateHandle(new CreateParams());
        var w = new[] { new Wanted { Page = 1, Usage = 6, Flags = 0x100, Window = Handle } };
        if (!RegisterRawInputDevices(w, 1, (uint)Marshal.SizeOf(typeof(Wanted)))) throw new Exception("no Raw Input");
    }
    static string Name(IntPtr device) {
        uint size = 512; var name = new char[512];
        if (device == IntPtr.Zero) return "(none: injected)";
        GetRawInputDeviceInfo(device, 0x20000007, name, ref size);
        return new string(name).TrimEnd('\0').Split('\0')[0];
    }
    protected override void WndProc(ref Message m) {
        if (m.Msg == 0xFF) {
            uint head = (uint)(8 + 2 * IntPtr.Size), size = 256; var data = new byte[256];
            GetRawInputData(m.LParam, 0x10000003, data, ref size, head);
            int at = (int)head;
            Keys.Add(new Key { Device = Name(new IntPtr(BitConverter.ToInt64(data, 8))), Code = BitConverter.ToUInt16(data, at),
                Flags = BitConverter.ToUInt16(data, at + 2), VKey = BitConverter.ToUInt16(data, at + 6) });
        }
        base.WndProc(ref m);
    }
}
'@

function Get-KeyboardName([string]$path) {
    # \\?\HID#VID_0627&PID_0001#7&1&0&0000#{class} -> HID\VID_...; its parent carries the serial number of the USB device.
    $id = ($path -replace '^\\\\\?\\', '' -replace '#\{[^#]*$', '') -replace '#', '\'
    if ($id -notlike 'HID\*') { return $id }
    (Get-PnpDeviceProperty -InstanceId $id -KeyName DEVPKEY_Device_Parent).Data
}

$raw = New-Object RawKeys
Set-Content C:\keyrx-tools\whichkey.ready ready
$end = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $end) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 }
Remove-Item C:\keyrx-tools\whichkey.ready
$names = @{}
foreach ($key in $raw.Keys) {
    if (-not $names.ContainsKey($key.Device)) {
        $names[$key.Device] = if ($key.Device -like '\\*') { Get-KeyboardName $key.Device } else { $key.Device }
    }
    $way = if ($key.Flags -band 1) { 'up' } else { 'down' }
    '{0,-44} {1,-5} code {2:X2} flags {3} vk {4:X2} {5}' -f $names[$key.Device], $way, $key.Code, $key.Flags, $key.VKey,
        [Windows.Forms.Keys]$key.VKey
}
"$($raw.Keys.Count) events"
