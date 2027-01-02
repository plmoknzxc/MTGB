using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed class OnlineUpdater : Form
{
    static readonly string Root = Path.GetDirectoryName(Application.ExecutablePath);
    readonly Label title = new Label { Text = "正在检查更新…", AutoEllipsis = true };
    readonly Label detail = new Label { AutoEllipsis = true, Text = "正在连接 MTGB 下载服务器…" };
    readonly Button button = new Button { Text = "取消" };
    readonly ProgressBar bar = new ProgressBar { Style = ProgressBarStyle.Marquee };
    readonly CancellationTokenSource cancel = new CancellationTokenSource();
    bool running, handedOff;

    static Stream Resource(string id) => typeof(OnlineUpdater).Assembly.GetManifestResourceStream(id);

    [STAThread]
    static int Main(string[] args)
    {
        System.Net.ServicePointManager.SecurityProtocol = System.Net.SecurityProtocolType.Tls12;
        AppDomain.CurrentDomain.AssemblyResolve += (sender, e) => {
            if (new AssemblyName(e.Name).Name != "Newtonsoft.Json") return null;
            using var input = Resource("Json");
            using var output = new MemoryStream();
            input.CopyTo(output);
            return Assembly.Load(output.ToArray());
        };
        return Start(args);
    }

    // Resolve embedded dependencies before the JIT examines any update code.
    [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
    static int Start(string[] args)
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        using var mutex = new Mutex(true, @"Local\MTGBStandaloneUpdate", out bool first);
        if (!first) { MessageBox.Show("更新器已在运行。", "MTGB 更新"); return 1; }
        if (args.Length == 1 && args[0] == "--check") {
            try {
                var plan = ClientReleaseUpdate.CheckAsync(Installed(), CancellationToken.None).GetAwaiter().GetResult();
                return plan == null ? 0 : plan.HasPackage ? 2 : 1;
            } catch (Exception e) {
                Console.Error.WriteLine(e.GetBaseException().GetType().Name + " " + e.GetBaseException().Message);
                return 1;
            }
        }
        using var window = new OnlineUpdater();
        Application.Run(window);
        return Environment.ExitCode;
    }

    static string Data(string file) => Path.Combine(Root, "MTGB_Data", file);
    static string[] Entries() {
        using var reader = new StreamReader(Resource("Entries"));
        var entries = reader.ReadToEnd().Split(new[] {'\r','\n'}, StringSplitOptions.RemoveEmptyEntries);
        var installed = File.ReadAllLines(Data("StreamingAssets/ClientProgramFiles.txt"));
        // The 2.0.5 installer owns one additional top-level program directory.
        // It is retired by the installer's existing backup/rollback transaction.
        var expected = installed.Contains("ForgeRuntime") && Installed() <= new Version(2,0,5)
            ? entries.Concat(new[] {"ForgeRuntime"}) : entries;
        if (!expected.OrderBy(x=>x).SequenceEqual(installed.OrderBy(x=>x)))
            throw new InvalidDataException("当前安装的程序目录清单与更新器不匹配，请检查安装版本。");
        return entries;
    }

    static Version Installed()
    {
        if (!File.Exists(Path.Combine(Root, "MTGB.exe")) || !File.Exists(Data("mtgb-version.txt")))
            throw new InvalidDataException("请把 MTGBUpdater.exe 放在与 MTGB.exe 同一目录，再双击运行。");
        var version = Version.Parse(File.ReadAllText(Data("mtgb-version.txt")).Trim());
        if (version.Build < 0 || version.Revision >= 0) throw new InvalidDataException("客户端版本号无效。");
        return version;
    }

    static void CheckGame()
    {
        foreach (var process in Process.GetProcessesByName("MTGB")) {
            using (process) {
                try {
                    if (string.Equals(process.MainModule.FileName, Path.Combine(Root, "MTGB.exe"), StringComparison.OrdinalIgnoreCase))
                        throw new IOException("请先关闭此目录中的 MTGB，再运行更新器。");
                } catch (InvalidOperationException) { } // Already exited.
            }
        }
    }

    OnlineUpdater()
    {
        Text = "MTGB 在线更新";
        Font = SystemFonts.MessageBoxFont;
        AutoScaleMode = AutoScaleMode.Font;
        ClientSize = new Size(500, 190);
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        title.Font = new Font(Font.FontFamily, 12, FontStyle.Bold);
        title.SetBounds(20, 18, 460, 32);
        detail.SetBounds(20, 56, 460, 52);
        bar.SetBounds(20, 112, 460, 10);
        button.SetBounds(378, 138, 102, 33);
        var notices = new LinkLabel { Text = "第三方许可", AutoSize = true, Location = new Point(20,146) };
        notices.LinkClicked += (s,e) => {
            using var reader = new StreamReader(Resource("Notices"));
            MessageBox.Show(this, reader.ReadToEnd(), "Newtonsoft.Json");
        };
        Controls.AddRange(new Control[]{title, detail, bar, button, notices});
        button.Click += (s,e) => Close();
        FormClosing += (s,e) => {
            if (!running) return;
            e.Cancel = true;
            button.Enabled = false;
            cancel.Cancel();
            detail.Text = "正在取消，原程序将保留…";
        };
        Shown += async (s,e) => await Run();
    }

    async Task Run()
    {
        string stage = null;
        running = true;
        try {
            var token = cancel.Token;
            var version = Installed();
            CheckGame();
            var entries = Entries();
            title.Text = "MTGB " + version + "  ·  正在检查更新";
            var plan = await ClientReleaseUpdate.CheckAsync(version, token);
            if (plan == null) {
                title.Text = "MTGB " + version;
                detail.Text = "当前已是最新版本。";
                return;
            }
            if (!plan.HasPackage) throw new InvalidDataException("没有适用于此版本的更新包。");
            title.Text = "MTGB " + version + "  →  " + plan.Version;
            detail.Text = "正在准备下载 " + (plan.DownloadBytes / 1048576.0).ToString("0.0") + " MiB…";
            stage = Path.Combine(Root, ".mtgb-update-" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(stage);
            var progress = new Progress<string>(s => { if (running && !token.IsCancellationRequested) detail.Text = s; });
            await plan.PrepareAsync(stage, entries, progress, token);
            token.ThrowIfCancellationRequested();
            CheckGame();
            Entries();
            if (Installed() != version) throw new IOException("本地版本已变化，请重新运行更新器。");
            detail.Text = "已完成校验，即将安装并启动游戏…";
            var helper = Path.Combine(stage, "InstallClientUpdate.ps1");
            using (var script = Resource("Installer"))
            using (var output = File.Open(helper, FileMode.CreateNew)) script.CopyTo(output);
            var info = new ProcessStartInfo {
                FileName = Path.Combine(Environment.SystemDirectory, @"WindowsPowerShell\v1.0\powershell.exe"),
                Arguments = "-NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File \"" + helper + "\"",
                WorkingDirectory = Root, UseShellExecute = false, CreateNoWindow = true, WindowStyle = ProcessWindowStyle.Hidden
            };
            using var self = Process.GetCurrentProcess();
            info.EnvironmentVariables["MTGB_UPDATE_PID"] = self.Id.ToString();
            using var worker = Process.Start(info);
            var timer = Stopwatch.StartNew();
            while (!File.Exists(Path.Combine(stage, "ready"))) {
                if (worker.HasExited || timer.Elapsed.TotalSeconds > 30)
                    throw new IOException("安装助手未就绪。请检查目录写入权限，并关闭其他更新程序。");
                await Task.Delay(100, token);
            }
            token.ThrowIfCancellationRequested();
            File.WriteAllText(Path.Combine(stage, "commit"), "");
            handedOff = true;
        } catch (Exception e) {
            Environment.ExitCode = 1;
            title.Text = cancel.IsCancellationRequested ? "已取消更新" : "更新未完成";
            detail.Text = e is IOException || e is InvalidDataException ? e.Message :
                "请检查网络和目录权限后重试。错误类型 " + e.GetType().Name;
        } finally {
            running = false;
            if (!handedOff && stage != null && Directory.Exists(stage)) {
                try { Directory.Delete(stage, true); } catch (IOException) { } catch (UnauthorizedAccessException) { }
            }
            if (handedOff || cancel.IsCancellationRequested) Close();
            else { bar.Visible = false; button.Text = "关闭"; }
        }
    }
}
