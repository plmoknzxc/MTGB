#if UNITY_EDITOR_WIN || (UNITY_STANDALONE_WIN && !UNITY_EDITOR)
using System;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;

internal static class WindowsFileDialog
{
    // The Shell dialog needs an STA with a message pump. Show supplies the pump,
    // while Unity's main thread remains available to dispatch owner-window messages.
    public static Task<string> Choose(string title, string directory, string suggestedName, params string[] extensions)
    {
        IntPtr owner = GetActiveWindow();
        if (owner == IntPtr.Zero)
        {
            using var process = System.Diagnostics.Process.GetCurrentProcess();
            owner = process.MainWindowHandle;
        }
        var result = new TaskCompletionSource<string>(TaskCreationOptions.RunContinuationsAsynchronously);
        var thread = new Thread(() =>
        {
            try { result.SetResult(Show(owner, title, directory, suggestedName, extensions)); }
            catch (Exception error) { result.SetException(error); }
        }) { IsBackground = true, Name = "MTGB file picker" };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        return result.Task;
    }

    private static string Show(IntPtr owner, string title, string directory, string suggestedName, string[] extensions)
    {
        bool save = suggestedName != null;
        Guid cls = new Guid(save ? "C0B4E2F3-BA21-4773-8DBA-335EC946EB8B" : "DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7");
        Guid iid = typeof(IFileDialog).GUID;
        Marshal.ThrowExceptionForHR(CoInitializeEx(IntPtr.Zero, 2));
        try
        {
            Marshal.ThrowExceptionForHR(CoCreateInstance(ref cls, IntPtr.Zero, 1, ref iid, out IFileDialog dialog));
            try
            {
                dialog.GetOptions(out uint options);
                const uint fileSystem = 0x40, pathExists = 0x800, fileExists = 0x1000, overwritePrompt = 2, noChangeDir = 8;
                dialog.SetOptions(options | fileSystem | pathExists | noChangeDir | (save ? overwritePrompt : fileExists));
                dialog.SetTitle(title);
                string pattern = string.Join(";", extensions.Select(ext => "*" + ext));
                var filter = new Filter { Name = pattern, Pattern = pattern };
                dialog.SetFileTypes(1, ref filter);
                dialog.SetDefaultExtension(extensions[0].TrimStart('.'));
                if (save) dialog.SetFileName(suggestedName);
                Guid shellItem = typeof(IShellItem).GUID;
                if (Directory.Exists(directory) && SHCreateItemFromParsingName(directory, IntPtr.Zero, ref shellItem, out IShellItem folder) >= 0)
                {
                    try { dialog.SetFolder(folder); }
                    finally { Marshal.ReleaseComObject(folder); }
                }
                int hr = dialog.Show(owner);
                if (hr == unchecked((int)0x800704C7)) return null; // ERROR_CANCELLED
                Marshal.ThrowExceptionForHR(hr);
                dialog.GetResult(out IShellItem item);
                try { item.GetDisplayName(0x80058000, out string path); return path; } // SIGDN_FILESYSPATH
                finally { Marshal.ReleaseComObject(item); }
            }
            finally { Marshal.ReleaseComObject(dialog); }
        }
        finally { CoUninitialize(); }
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct Filter
    {
        public string Name;
        public string Pattern;
    }

    // IModalWindow and IFileDialog share this vtable. Keep unused slots in SDK order.
    [ComImport, Guid("42F85136-DB7E-439C-85F1-E4075D135FC8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IFileDialog
    {
        [PreserveSig] int Show(IntPtr owner);
        void SetFileTypes(uint count, [In] ref Filter filter);
        void SetFileTypeIndex(uint index);
        void GetFileTypeIndex(out uint index);
        void Advise(IntPtr events, out uint cookie);
        void Unadvise(uint cookie);
        void SetOptions(uint options);
        void GetOptions(out uint options);
        void SetDefaultFolder(IShellItem item);
        void SetFolder(IShellItem item);
        void GetFolder(out IShellItem item);
        void GetCurrentSelection(out IShellItem item);
        void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string name);
        void GetFileName([MarshalAs(UnmanagedType.LPWStr)] out string name);
        void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string title);
        void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string label);
        void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string label);
        void GetResult(out IShellItem item);
        void AddPlace(IShellItem item, int placement);
        void SetDefaultExtension([MarshalAs(UnmanagedType.LPWStr)] string extension);
    }

    [ComImport, Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IShellItem
    {
        void BindToHandler(IntPtr context, ref Guid handler, ref Guid iid, out IntPtr result);
        void GetParent(out IShellItem parent);
        void GetDisplayName(uint type, [MarshalAs(UnmanagedType.LPWStr)] out string name);
    }

    [DllImport("user32.dll")] private static extern IntPtr GetActiveWindow();
    [DllImport("ole32.dll")] private static extern int CoInitializeEx(IntPtr reserved, uint mode);
    [DllImport("ole32.dll")] private static extern void CoUninitialize();
    [DllImport("ole32.dll")] private static extern int CoCreateInstance(ref Guid cls, IntPtr outer, uint context, ref Guid iid, out IFileDialog dialog);
    [DllImport("shell32.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern int SHCreateItemFromParsingName(string path, IntPtr context, ref Guid iid, out IShellItem item);
}
#endif
