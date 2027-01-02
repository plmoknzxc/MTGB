using System;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

public sealed class ClientUpdateDialog : MonoBehaviour
{
    readonly CancellationTokenSource lifetime=new CancellationTokenSource();
    Text message;
    Button primary,secondary;
    Button baseArt,fullArt;
    int page;
    CardArtPackages packages;
    bool hasBase,hasFull;
    CanvasGroup menu;
    bool menuWasInteractive,handedOff;
    GameObject returnFocus;

    public static void Show(Transform parent)
    {
        if(parent.GetComponentInChildren<ClientUpdateDialog>(true)!=null)return;
        var overlay=IntegratedUiUtility.Panel(parent,"ClientUpdateDialog",new Color(.025f,.035f,.055f,.72f),true);
        IntegratedUiUtility.Stretch(overlay.rectTransform,0,0,0,0);
        overlay.transform.SetAsLastSibling();
        var dialog=overlay.gameObject.AddComponent<ClientUpdateDialog>();
        dialog.menu=parent.Find("StartMenuContent").GetComponent<CanvasGroup>();
        dialog.menuWasInteractive=dialog.menu.interactable;
        dialog.returnFocus=EventSystem.current?.currentSelectedGameObject;
        dialog.menu.interactable=false;
        var panel=ReplayWidgets.Panel(overlay.transform,"Panel",0,0,650,356,MenuVisualTheme.Panel);
        var heading=ReplayWidgets.Label(panel,"检查更新",0,0,580,68,32);
        MenuVisualTheme.StyleDeckDialogSurface(panel,heading,68);
        dialog.message=ReplayWidgets.Label(panel,"",0,32,580,112,22,TextAnchor.MiddleCenter);
        dialog.message.horizontalOverflow=HorizontalWrapMode.Wrap;
        dialog.primary=ReplayWidgets.Button(panel,"确定",0,-106,232,()=>{});
        dialog.secondary=ReplayWidgets.Button(panel,"稍后再说",0,-106,232,()=>{});
        dialog.baseArt=ReplayWidgets.Button(panel,"基础卡图包",-125,-51,232,()=>dialog.Art(false));
        dialog.fullArt=ReplayWidgets.Button(panel,"完整卡图包",125,-51,232,()=>dialog.Art(true));
        MenuVisualTheme.StyleDeckTool(dialog.baseArt,false);
        MenuVisualTheme.StyleDeckTool(dialog.fullArt,false);
        dialog.packages=new CardArtPackages(CardImageLibrary.OfficialPackRoot,CardImageLibrary.ImageRoots(),
            null,ClientReleaseUpdate.FetchArtworkIndex,
            Path.Combine(Application.streamingAssetsPath,"CardArtIndexes"),
            (id,stream,size,report,token)=>ClientReleaseUpdate.DownloadArtwork(id,stream,size,report,token));
        dialog.Check(true);
    }

    void Buttons(string first,Action action,string second=null,Action other=null)
    {
        void Bind(Button button,string label,Action click,float x,bool accent){
            button.gameObject.SetActive(label!=null);
            button.onClick.RemoveAllListeners();
            if(label==null)return;
            button.GetComponentInChildren<Text>().text=label;
            ((RectTransform)button.transform).anchoredPosition=new Vector2(x,-124);
            MenuVisualTheme.StyleDeckTool(button,accent);
            button.onClick.AddListener(()=>click());
        }
        Bind(primary,first,action,second==null?0:125,true);
        Bind(secondary,second,other,-125,false);
        if(first!=null)EventSystem.current?.SetSelectedGameObject(primary.gameObject);
    }

    void Close()=>Destroy(gameObject);

    void ArtChoices(bool show)
    {
        baseArt.gameObject.SetActive(show);
        fullArt.gameObject.SetActive(show);
    }

    async void RefreshPackLabels()
    {
        var token=lifetime.Token;
        string list=Path.Combine(Application.streamingAssetsPath,"CardArtPresence.gz");
        try {
            var presence=await Task.Run(()=>packages.InstalledTiers(list,token),token);
            if(!this || token.IsCancellationRequested)return;
            hasBase=presence.basic;
            hasFull=presence.full;
            baseArt.GetComponentInChildren<Text>(true).text=(hasBase?"校验":"下载")+"基础卡图包";
            fullArt.GetComponentInChildren<Text>(true).text=(hasFull?"校验":"下载")+"完整卡图包";
        } catch(OperationCanceledException) { }
        catch(Exception e) { if(this)UnityEngine.Debug.LogWarning("识别本地卡图包失败："+e.Message); }
    }

    void Art(bool full) => VerifyArt(full,false);

    async void VerifyArt(bool full,bool deep)
    {
        int current=++page;
        var token=lifetime.Token;
        string label=full?"完整卡图包":"基础卡图包";
        var service=packages;
        ArtChoices(false);
        message.text="正在确认"+label+"清单版本…";
        Buttons("取消",Close);
        var progress=new Progress<string>(value=>{if(this && current==page && !token.IsCancellationRequested)message.text=value;});
        try {
            var plan=await service.Prepare(full,progress,token,deep);
            if(!this || token.IsCancellationRequested)return;
            ++page;
            if(plan.Shards.Count==0 && plan.LocalCopies.Count==0) {
                message.text=deep ? label+"已逐张核对，文件完整。" : label+"已完整安装。\n如怀疑卡图损坏，可逐张复检文件内容。";
                if(deep) Buttons("返回",Check);
                else Buttons("返回",Check,"逐张复检",()=>VerifyArt(full,true));
                return;
            }
            string scope=full?"含基础卡图、其他印刷版本及语言版本。":"收录各牌面和辅助卡图，中文优先。";
            message.text=label+"\n"+scope+"\n"+(plan.Shards.Count==0?"可直接使用本机卡图完成安装。":
                "需下载 "+CardArtPackages.Size(plan.DownloadBytes)+"，共 "+plan.Shards.Count+" 包。");
            Buttons(plan.Shards.Count==0?"安装":(full?hasFull:hasBase)?"修复缺失卡图":"下载",()=>InstallArt(service,plan,label),"返回",Check);
        } catch(Exception ex) {
            if(!this || token.IsCancellationRequested)return;
            ++page;
            UnityEngine.Debug.LogWarning("Card artwork check: "+ex.Message);
            message.text="暂时无法核对卡图。请检查网络连接后重试。";
            Buttons("重试",()=>Art(full),"返回",Check);
        }
    }

    async void InstallArt(CardArtPackages service, CardArtPackages.Plan plan, string label)
    {
        int current=++page;
        var token=lifetime.Token;
        message.text="正在下载"+label+"…";
        Buttons("取消下载",Close);
        var progress=new Progress<string>(value=>{if(this && current==page && !token.IsCancellationRequested)message.text=value;});
        try {
            await service.Install(plan,progress,token);
            if(!this || token.IsCancellationRequested)return;
            message.text=label+"已安装，可以在游戏中查看。";
        } catch(Exception ex) {
            if(!this || token.IsCancellationRequested)return;
            UnityEngine.Debug.LogWarning("Card artwork install: "+ex.Message);
            message.text=ex is IOException && ex.Message.StartsWith("磁盘空间不足")?ex.Message:
                "下载未完成。已安装的卡图会保留，再次选择卡图包即可继续。";
        } finally {
            CardImageLibrary.InvalidateDisplayedArtwork();
            ++page;
        }
        Buttons("返回",Check);
    }

    void Check() => Check(false);

    async void Check(bool opened)
    {
        int current=++page;
        ArtChoices(true);
        RefreshPackLabels();
        var token=lifetime.Token;
        message.text="正在检查更新…";
        Buttons("取消",Close);
        try{
            var notice=menu.GetComponentInChildren<ClientUpdateNotice>(true);
            var release=await (notice!=null ? notice.Check(opened && !notice.HasNotice) : ClientReleaseUpdate.CheckAsync(Version.Parse(Application.version),token));
            if(token.IsCancellationRequested || current!=page)return;
            if(release==null){
                message.text="当前已是最新版本  "+Application.version;
                Buttons("确定",Close);
            }else if(!release.HasPackage){
                message.text="发现版本 "+release.Version+"，Windows 更新包尚未就绪。";
                Buttons("关闭",Close);
            }else{
                ShowAvailable(release,Application.version,Application.platform==RuntimePlatform.WindowsPlayer);
            }
        }catch(Exception ex){
            if(token.IsCancellationRequested || current!=page)return;
            UnityEngine.Debug.LogWarning("Client update check: "+ex.Message);
            message.text="无法获取版本信息。请检查网络连接，稍后再试。";
            Buttons("重试",Check,"关闭",Close);
        }
    }

    void ShowAvailable(ClientReleaseUpdate release,string installedVersion,bool canInstall)
    {
        message.text="发现新版本  "+installedVersion+"  →  "+release.Version+"\n"+(release.IsPatch?"增量更新包 ":"更新包 ")+Math.Ceiling(release.DownloadBytes/1048576d)+" MiB"+
            (release.StepCount>1?"，将自动完成 "+release.StepCount+" 步更新。":"，是否更新？");
        if(canInstall)
            Buttons("更新并重启",()=>Install(release),"稍后再说",Close);
        else{
            message.text="发现新版本 "+release.Version+"。请在 Windows 独立客户端中安装更新。";
            Buttons("确定",Close);
        }
    }

    async void Install(ClientReleaseUpdate release)
    {
        ++page;
        ArtChoices(false);
        var token=lifetime.Token;
        string stage=null;
        try{
            string root=Path.GetDirectoryName(Application.dataPath);
            stage=Path.Combine(root,".mtgb-update-"+Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(stage);
            message.text="正在连接下载服务器…";
            Buttons("取消更新",Close);
            var progress=new Progress<string>(text=>{if(this && !token.IsCancellationRequested && !handedOff)message.text=text;});
            string[] programEntries=File.ReadAllLines(Path.Combine(Application.streamingAssetsPath,ClientReleaseUpdate.FileList));
            await release.PrepareAsync(stage,programEntries,progress,token);
            token.ThrowIfCancellationRequested();
            string helper=Path.Combine(stage,"InstallClientUpdate.ps1");
            File.Copy(Path.Combine(Application.streamingAssetsPath,"InstallClientUpdate.ps1"),helper);
            var start=new ProcessStartInfo{
                FileName=Path.Combine(Environment.SystemDirectory,@"WindowsPowerShell\v1.0\powershell.exe"),
                Arguments="-NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File \""+helper+"\"",
                WorkingDirectory=root,UseShellExecute=false,CreateNoWindow=true,WindowStyle=ProcessWindowStyle.Hidden
            };
            using var self=Process.GetCurrentProcess();
            start.EnvironmentVariables["MTGB_UPDATE_PID"]=self.Id.ToString();
            using var installer=Process.Start(start);
            var elapsed=Stopwatch.StartNew();
            while(!File.Exists(Path.Combine(stage,"ready"))){
                if(installer.HasExited||elapsed.Elapsed>TotalStartupTime)
                    throw new IOException("无法启动安装程序，请确认游戏目录可写。");
                await Task.Delay(150,token);
            }
            token.ThrowIfCancellationRequested();
            File.WriteAllText(Path.Combine(stage,"commit"),"");
            handedOff=true;
            Buttons(null,null);
            message.text="正在重启并应用更新…";
            Application.Quit();
        }catch(Exception ex){
            if(token.IsCancellationRequested)return;
            UnityEngine.Debug.LogWarning("Client update install: "+ex);
            message.text=ex is InvalidDataException?ex.Message:"更新未完成。请检查网络、磁盘空间和游戏目录的写入权限后重试。";
            Buttons("重试",Check,"关闭",Close);
        }finally{
            if(!handedOff && stage!=null && Directory.Exists(stage)){
                try{await Task.Run(()=>Directory.Delete(stage,true));}catch(IOException ex){UnityEngine.Debug.LogWarning(ex.Message);}
                catch(UnauthorizedAccessException ex){UnityEngine.Debug.LogWarning(ex.Message);}
            }
        }
    }

    static readonly TimeSpan TotalStartupTime=TimeSpan.FromSeconds(25);

    void OnDestroy()
    {
        lifetime.Cancel();
        if(menu!=null)menu.interactable=menuWasInteractive;
        if(returnFocus!=null && returnFocus.activeInHierarchy)EventSystem.current?.SetSelectedGameObject(returnFocus);
    }
}
