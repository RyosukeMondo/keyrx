// SPDX-License-Identifier: MIT OR AGPL-3.0-or-later
// watch.exe hook|raw|window FILE SECONDS [--stop all | --stop NUMBER]
// What the low-level hook, Raw Input or a window in front gets for each key: only for the test VM, it writes keys down.
// Three processes: Windows calls no hook of a process that has Raw Input and the window in front (document 24).
//   hook TIME CODE FLAGS MARK STOPPED     raw TIME CODE FLAGS MARK DEVICE     window TIME CODE UP TIMES
// TIMES: Windows makes one message of presses of one key that wait together, and says how many.
// TIME in microseconds, CODE as in the hook, FLAGS and MARK in hexadecimal; DEVICE 0: injected.
// --stop: the hook stops the keys of all real keyboards, or of the one with this number, as keyrx does.
// Built in the VM by the compiler that every Windows has: csc.exe of .NET Framework 4.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

static class Watch {
    delegate IntPtr Hook(int code, IntPtr message, IntPtr data);
    [StructLayout(LayoutKind.Sequential)] struct Key { public uint VKey, Code, Flags, Time; public UIntPtr Mark; }
    [StructLayout(LayoutKind.Sequential)] struct Wanted { public ushort Page, Usage; public uint Flags; public IntPtr Window; }
    [DllImport("user32.dll", SetLastError = true)] static extern IntPtr SetWindowsHookExW(int kind, Hook hook, IntPtr module, uint thread);
    [DllImport("user32.dll")] static extern IntPtr CallNextHookEx(IntPtr hook, int code, IntPtr message, IntPtr data);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr GetModuleHandleW(string name);
    [DllImport("user32.dll", SetLastError = true)] static extern bool RegisterRawInputDevices(Wanted[] list, uint count, uint size);
    [DllImport("user32.dll")] static extern uint GetRawInputData(IntPtr input, uint what, byte[] data, ref uint size, uint head);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern uint GetRawInputDeviceInfoW(IntPtr device, uint what, char[] name, ref uint size);

    static readonly List<string> hooked = new List<string>(1 << 17), told = new List<string>(1 << 17);
    static readonly Hook keep = OnKey; // the collector must not take it
    static string stop = "", role;

    static long Now() { return Stopwatch.GetTimestamp() / (Stopwatch.Frequency / 1000000); }

    static IntPtr OnKey(int code, IntPtr message, IntPtr data) {
        if (code != 0) return CallNextHookEx(IntPtr.Zero, code, message, data);
        Key key = (Key)Marshal.PtrToStructure(data, typeof(Key));
        ulong mark = key.Mark.ToUInt64();
        bool real = (key.Flags & 0x10) == 0;
        bool stopped = real && (stop == "all" || (stop != "" && mark == (0x4B580000UL | uint.Parse(stop))));
        hooked.Add(string.Format("hook {0} {1:X2} {2:X} {3:X} {4}", Now(), key.Code, key.Flags, mark, stopped));
        return stopped ? (IntPtr)1 : CallNextHookEx(IntPtr.Zero, code, message, data);
    }

    static void SetHook() {
        if (SetWindowsHookExW(13, keep, GetModuleHandleW(null), 0) == IntPtr.Zero) Environment.Exit(3);
    }

    class Front : Form {
        public Front() { Text = "keyrx watch"; Left = Top = 100; Width = 600; Height = 300; TopMost = true; ImeMode = ImeMode.Disable; }
        protected override void SetVisibleCore(bool value) { base.SetVisibleCore(value && role == "window"); }
        protected override void WndProc(ref Message m) {
            if (m.Msg == 0xFF) Raw(m.LParam);
            if (m.Msg >= 0x100 && m.Msg <= 0x105 && m.Msg != 0x102)
                told.Add(string.Format("window {0} {1:X2} {2} {3}", Now(), ((long)m.LParam >> 16) & 0xFF, m.Msg % 2, (long)m.LParam & 0xFFFF));
            if (m.Msg != 0x112) base.WndProc(ref m); // no menu, whatever is typed
        }
        static void Raw(IntPtr input) {
            byte[] data = new byte[256]; uint size = 256;
            GetRawInputData(input, 0x10000003, data, ref size, 24);
            told.Add(string.Format("raw {0} {1:X2} {2:X} {3:X} {4:X}", Now(), BitConverter.ToUInt16(data, 24), BitConverter.ToUInt16(data, 26),
                BitConverter.ToUInt32(data, 36), BitConverter.ToInt64(data, 8)));
            devices.Add(BitConverter.ToInt64(data, 8));
        }
    }
    static readonly HashSet<long> devices = new HashSet<long>();

    static string Name(long device) {
        char[] name = new char[512]; uint size = 512;
        if (device == 0) return "(injected)";
        GetRawInputDeviceInfoW((IntPtr)device, 0x20000007, name, ref size);
        return new string(name).Split('\0')[0];
    }

    [STAThread] static void Main(string[] words) {
        role = words[0];
        if (words.Length == 5) stop = words[4];
        Front window = new Front();
        Wanted[] list = { new Wanted { Page = 1, Usage = 6, Flags = 0x100, Window = window.Handle } };
        if (role == "hook") SetHook();
        if (role == "raw" && !RegisterRawInputDevices(list, 1, 16)) Environment.Exit(4);
        System.Windows.Forms.Timer end = new System.Windows.Forms.Timer(); end.Interval = int.Parse(words[2]) * 1000;
        end.Tick += delegate { Application.Exit(); };
        end.Start();
        File.WriteAllText(words[1] + ".ready", "ready");
        Application.Run(window);
        using (StreamWriter to = new StreamWriter(words[1])) {
            foreach (long device in devices) to.WriteLine("device {0:X} {1}", device, Name(device));
            foreach (string line in hooked) to.WriteLine(line);
            foreach (string line in told) to.WriteLine(line);
        }
        File.Delete(words[1] + ".ready");
    }
}
