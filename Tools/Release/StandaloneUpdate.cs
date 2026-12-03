using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed class StandaloneUpdate : Form
{
    readonly TextBox folder = new TextBox();
    readonly Button browse = new Button { Text = "浏览…" };
    readonly Button start = new Button { Text = "开始更新" };
    readonly Label status = new Label { AutoEllipsis = true };
    readonly CheckBox removeUpdater = new CheckBox {
        Text = "更新成功并关闭窗口后，删除本更新器（保留 ZIP）", Checked = true, AutoSize = true
    };
    readonly ProgressBar progress = new ProgressBar { Visible = false, Style = ProgressBarStyle.Marquee };
    bool running;

    [STAThread]
    static void Main(string[] args)
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        bool first;
        using (var mutex = new Mutex(true, @"Local\MTGBStandaloneUpdate", out first))
        {
            if (first) Application.Run(new StandaloneUpdate(args));
            else MessageBox.Show("更新程序已经打开。", "MTGB 更新");
        }
    }

    StandaloneUpdate(string[] args)
    {
        Text = "MTGB 更新";
        Font = SystemFonts.MessageBoxFont;
        using (var iconData = Assembly.GetExecutingAssembly().GetManifestResourceStream("MTGB.Icon"))
        {
            if (iconData != null)
                using (var icon = new Icon(iconData)) Icon = (Icon)icon.Clone();
        }
        FormBorderStyle = FormBorderStyle.FixedDialog;
        StartPosition = FormStartPosition.CenterScreen;
        MaximizeBox = false;
        MinimizeBox = true;
        AutoScaleMode = AutoScaleMode.Font;
        ClientSize = new Size(522, 353);
        var notes = new GroupBox { Text = "更新说明" };
        notes.SetBounds(16, 12, 490, 126);
        var contents = new TextBox {
            ReadOnly = true, Multiline = true, BorderStyle = BorderStyle.None,
            ScrollBars = ScrollBars.Vertical, TabStop = false, BackColor = SystemColors.Control
        };
        contents.SetBounds(12, 23, 467, 90);
        using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("MTGB.Notes"))
        {
            if (stream == null) contents.Text = "此更新包将更新已有的 MTGB Windows 客户端。";
            else using (var reader = new StreamReader(stream, Encoding.UTF8))
                contents.Lines = reader.ReadToEnd().TrimEnd().Replace("\r\n", "\n").Split('\n');
        }
        notes.Controls.Add(contents);
        var guide = new Label { AutoSize = true, Location = new Point(16, 151),
            Text = "关闭游戏，选择含 MTGB.exe 的原安装目录，然后点「开始更新」。\r\n更新会清理旧程序文件，保留你的卡组、录像和卡图。" };
        var label = new Label { Text = "游戏安装目录", AutoSize = true, Location = new Point(16, 202) };
        folder.SetBounds(16, 226, 398, 24);
        browse.SetBounds(426, 223, 80, 28);
        removeUpdater.Location = new Point(16, 263);
        status.SetBounds(16, 294, 356, 22);
        progress.SetBounds(16, 322, 340, 10);
        start.SetBounds(398, 302, 108, 33);
        Controls.AddRange(new Control[] { notes, guide, label, folder, browse, removeUpdater, status, progress, start });
        folder.Text = args.Length == 1 ? args[0] :
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "MTGB");
        browse.Click += delegate {
            using (var dialog = new FolderBrowserDialog { Description = "选择包含 MTGB.exe 的文件夹", ShowNewFolderButton = false })
            {
                if (Directory.Exists(folder.Text)) dialog.SelectedPath = folder.Text;
                if (dialog.ShowDialog(this) == DialogResult.OK) folder.Text = dialog.SelectedPath;
            }
        };
        start.Click += Install;
        FormClosing += delegate(object sender, FormClosingEventArgs e) { if (running) e.Cancel = true; };
        AcceptButton = start;
    }

    async void Install(object sender, EventArgs e)
    {
        string target = folder.Text.Trim().Trim('"');
        if (!Directory.Exists(target) || !File.Exists(Path.Combine(target, "MTGB.exe")))
        {
            MessageBox.Show(this, "请选择包含 MTGB.exe 的游戏安装目录。", Text);
            return;
        }
        running = true;
        start.Enabled = browse.Enabled = folder.Enabled = removeUpdater.Enabled = false;
        progress.Visible = true;
        status.Text = "正在解包、校验并更新游戏…";
        try
        {
            await Task.Run(() => InstallTo(Path.GetFullPath(target)));
        }
        catch (Exception error)
        {
            status.Text = "更新未完成。";
            MessageBox.Show(this, error.Message, Text, MessageBoxButtons.OK, MessageBoxIcon.Error);
            return;
        }
        finally
        {
            running = false;
            start.Enabled = browse.Enabled = folder.Enabled = removeUpdater.Enabled = true;
            progress.Visible = false;
        }
        status.Text = "更新完成。";
        string result = "MTGB 已更新，可以启动游戏了。";
        if (removeUpdater.Checked) result += "\r\n点击「确定」后将关闭窗口，并删除本次运行的更新器。";
        MessageBox.Show(this, result, Text, MessageBoxButtons.OK, MessageBoxIcon.Information);
        if (removeUpdater.Checked)
        {
            try { ScheduleSelfRemoval(); }
            catch (Exception) { MessageBox.Show(this, "游戏已更新。自动清理未能启动，关闭后可手动删除更新器。", Text); }
        }
        Close();
    }

    // Windows releases the running image on process exit. Delete only this verified copy.
    static void ScheduleSelfRemoval()
    {
        const string cleanup = @"
try {
    $p = [Diagnostics.Process]::GetProcessById([int]$env:MTGB_UPDATER_PID)
    try { if ($p.StartTime.ToFileTimeUtc() -eq [long]$env:MTGB_UPDATER_STARTED) { $p.WaitForExit() } }
    finally { $p.Dispose() }
} catch [ArgumentException] { } catch [InvalidOperationException] { }
$file = $env:MTGB_UPDATER_FILE
for ($i = 0; $i -lt 15; $i++) {
    try {
        if (-not [IO.File]::Exists($file)) { exit 0 }
        $stream = [IO.File]::OpenRead($file)
        try {
            $sha = [Security.Cryptography.SHA256]::Create()
            try { $hash = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','') }
            finally { $sha.Dispose() }
        } finally { $stream.Dispose() }
        if ($hash -ne $env:MTGB_UPDATER_SHA256) { exit 0 }
        [IO.File]::Delete($file)
        exit 0
    } catch { [Threading.Thread]::Sleep(500) }
}
[void][Reflection.Assembly]::Load('System.Windows.Forms, Version=4.0.0.0, Culture=neutral, PublicKeyToken=b77a5c561934e089')
[void][Windows.Forms.MessageBox]::Show('游戏已更新。更新器仍被占用或无法删除，可稍后手动删除。','MTGB 更新')
";
        var options = new ProcessStartInfo {
            FileName = Path.Combine(Environment.SystemDirectory, @"WindowsPowerShell\v1.0\powershell.exe"),
            WorkingDirectory = Path.GetTempPath(), UseShellExecute = false, CreateNoWindow = true,
            Arguments = "-NoProfile -NonInteractive -Command \"" + cleanup + "\""
        };
        string path = Application.ExecutablePath;
        using (var file = File.OpenRead(path))
        using (var sha = SHA256.Create())
            options.EnvironmentVariables["MTGB_UPDATER_SHA256"] = BitConverter.ToString(sha.ComputeHash(file)).Replace("-", "");
        options.EnvironmentVariables["MTGB_UPDATER_FILE"] = path;
        using (var self = Process.GetCurrentProcess())
        {
            options.EnvironmentVariables["MTGB_UPDATER_PID"] = self.Id.ToString();
            options.EnvironmentVariables["MTGB_UPDATER_STARTED"] = self.StartTime.ToFileTimeUtc().ToString();
        }
        using (Process.Start(options)) { }
    }

    static void InstallTo(string target)
    {
        FileStream installLock;
        try
        {
            installLock = new FileStream(Path.Combine(target, ".mtgb-install.lock"), FileMode.OpenOrCreate,
                FileAccess.ReadWrite, FileShare.None, 4096, FileOptions.DeleteOnClose);
        }
        catch (IOException ex)
        {
            throw new IOException("无法锁定安装目录。如果游戏正在安装更新，请等它完成，关闭游戏后再试。", ex);
        }
        using (installLock) InstallLocked(target);
    }

    static void InstallLocked(string target)
    {
        string scratch = Path.Combine(Path.GetTempPath(), "MTGB-update-" + Guid.NewGuid().ToString("N"));
        string root = Path.GetFullPath(scratch) + Path.DirectorySeparatorChar;
        Directory.CreateDirectory(scratch);
        try
        {
            using (var data = Assembly.GetExecutingAssembly().GetManifestResourceStream("MTGB.Update"))
            using (var archive = new ZipArchive(data, ZipArchiveMode.Read))
            {
                foreach (var entry in archive.Entries)
                {
                    string name = entry.FullName;
                    if ((name != "update.ps1" && !name.StartsWith("MTGB/", StringComparison.Ordinal)) || name.EndsWith("/")) continue;
                    string path = Path.GetFullPath(Path.Combine(root, name));
                    if (!path.StartsWith(root, StringComparison.OrdinalIgnoreCase)) throw new InvalidDataException("补丁路径无效。");
                    Directory.CreateDirectory(Path.GetDirectoryName(path));
                    using (var input = entry.Open())
                    using (var output = new FileStream(path, FileMode.CreateNew, FileAccess.Write, FileShare.None))
                        input.CopyTo(output);
                }
            }
            var options = new ProcessStartInfo {
                FileName = Path.Combine(Environment.SystemDirectory, @"WindowsPowerShell\v1.0\powershell.exe"),
                WorkingDirectory = scratch,
                Arguments = "-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \""
                    + "[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); "
                    + "try { & '.\\update.ps1' -InstallDir $env:MTGB_UPDATE_TARGET; exit 0 } "
                    + "catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }\"",
                UseShellExecute = false, CreateNoWindow = true,
                RedirectStandardError = true, StandardErrorEncoding = new UTF8Encoding(false),
                RedirectStandardOutput = true
            };
            options.EnvironmentVariables["MTGB_UPDATE_TARGET"] = target;
            using (var process = Process.Start(options))
            {
                var stdout = process.StandardOutput.ReadToEndAsync();
                string error = process.StandardError.ReadToEnd();
                process.WaitForExit();
                stdout.GetAwaiter().GetResult();
                if (process.ExitCode != 0) throw new IOException(string.IsNullOrWhiteSpace(error) ? "安装脚本未能完成更新。" : error.Trim());
            }
        }
        finally
        {
            if (string.Equals(Path.GetDirectoryName(scratch), Path.GetTempPath().TrimEnd(Path.DirectorySeparatorChar), StringComparison.OrdinalIgnoreCase)
                && (File.GetAttributes(scratch) & FileAttributes.ReparsePoint) == 0)
                Directory.Delete(scratch, true);
        }
    }
}
