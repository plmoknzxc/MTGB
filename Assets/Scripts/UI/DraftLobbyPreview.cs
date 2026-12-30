#if UNITY_EDITOR
using System;
using System.Collections.Generic;
using System.IO;
using TMPro;
using UnityEditor;
using UnityEngine;
using UnityEngine.UI;
using Button = UnityEngine.UI.Button;

// Play-mode only. Nothing is saved to Main, and player builds omit the preview.
public sealed class DraftLobbyPreview : DraftLobbyWidgets
{
    const string LaunchKey = "MTGB.DraftLobbyPreview.Launch";
    const string MenuPath = "MTGB/预览/轮抓自由对战";

    [MenuItem(MenuPath)]
    static void Launch()
    {
        if (Application.isPlaying) Show();
        else
        {
            SessionState.SetBool(LaunchKey, true);
            EditorApplication.isPlaying = true;
        }
    }

    [MenuItem(MenuPath, true)]
    static bool Available() => UnityEngine.SceneManagement.SceneManager.GetActiveScene().name == "Main"
        && (Application.isPlaying || !EditorApplication.isPlayingOrWillChangePlaymode);

    [InitializeOnLoadMethod]
    static void Register()
    {
        EditorApplication.playModeStateChanged -= PlayState;
        EditorApplication.playModeStateChanged += PlayState;
    }

    static void PlayState(PlayModeStateChange state)
    {
        if (!SessionState.GetBool(LaunchKey, false)) return;
        if (state == PlayModeStateChange.EnteredEditMode) SessionState.EraseBool(LaunchKey);
        if (state != PlayModeStateChange.EnteredPlayMode) return;
        SessionState.EraseBool(LaunchKey);
        Show();
    }

    static void Show()
    {
        var existing = FindFirstObjectByType<DraftLobbyPreview>();
        if (existing) return;
        if (!Application.isPlaying || !UnityEngine.EventSystems.EventSystem.current) return;
        var canvas = new GameObject("DraftLobbyPreview", typeof(RectTransform), typeof(Canvas),
            typeof(CanvasScaler), typeof(GraphicRaycaster)).GetComponent<Canvas>();
        canvas.renderMode = RenderMode.ScreenSpaceOverlay;
        canvas.sortingOrder = 31000;
        var scaler = canvas.GetComponent<CanvasScaler>();
        scaler.uiScaleMode = CanvasScaler.ScaleMode.ScaleWithScreenSize;
        scaler.referenceResolution = new Vector2(1600, 900);
        scaler.screenMatchMode = CanvasScaler.ScreenMatchMode.Expand;
        canvas.gameObject.AddComponent<DraftLobbyPreview>();
    }

    readonly DraftLobbySimulation room = new();
    readonly List<Texture2D> owned = new();
    readonly Texture2D[] avatars = new Texture2D[8];
    readonly Texture2D[] cards = new Texture2D[6];
    readonly TableRow[] rows = new TableRow[4];
    readonly RawImage[] fan = new RawImage[5];
    readonly TMP_Text[] opponents = new TMP_Text[3], results = new TMP_Text[3], times = new TMP_Text[3];
    readonly RawImage[] historyFaces = new RawImage[3];
    RectTransform board, popup;
    Button edit, create, search, race, reset;
    TMP_Text myState, hint, score, summary, idleNames;
    int waitingId;
    double joinAt;
    static double Now => Time.unscaledTimeAsDouble;

    Texture2D Read(string path)
    {
        if (!File.Exists(path)) return null;
        var texture = new Texture2D(2,2,TextureFormat.RGB24,false);
        owned.Add(texture);
        return texture.LoadImage(File.ReadAllBytes(path),true) ? texture : null;
    }

    RawImage Face(Transform parent, int seat, float x, float y, float size)
    {
        var edge = Fill(parent, "Portrait", x,y,size,size,t.ControlEdge);
        var raw = Box(edge.transform,"Art",1,1,size-2,size-2).gameObject.AddComponent<RawImage>();
        raw.raycastTarget = false;
        raw.texture = avatars[seat];
        raw.uvRect = new Rect(.265f,.546f,.47f,.337f);
        if (!raw.texture) raw.color = t.Slate;
        return raw;
    }

    void OnDestroy()
    {
        foreach (var texture in owned) if (texture) Destroy(texture);
    }

    void Start()
    {
        t = MenuThemeCatalog.Current;
        shape = t.Load<Sprite>(t.ButtonSprite);
        font = GamePreferences.TmpFont ?? AssetDatabase.LoadAssetAtPath<TMP_FontAsset>("Assets/Fonts/NotoSansCJKsc-SDF.asset");
        string[] names = { "Kaalia of the Vast", "Aragorn, the Uniter", "Y'shtola, Night's Blessed",
            "Queen Marchesa", "Omo, Queen of Vesuva", "Atraxa, Praetors' Voice", "Merieke Ri Berit",
            "Satya, Aetherflux Genius" };
        for (int i = 0; i < names.Length; i++)
            avatars[i] = Read(Path.Combine(Application.streamingAssetsPath, "ExpeditionPortraits", names[i]+".jpg"));
        int[] ids = { 58,126,71,131,45,73 };
        for (int i = 0; i < cards.Length; i++)
            cards[i] = Read(Path.Combine(Application.dataPath,"..","CardImages","zh-CN","M12",ids[i]+".jpg"));

        var back = Box(transform,"Backdrop",0,0,0,0).gameObject.AddComponent<RawImage>();
        back.rectTransform.anchorMax = Vector2.one;
        back.rectTransform.anchorMin = Vector2.zero;
        back.rectTransform.anchoredPosition = Vector2.zero;
        MenuThemeArtwork.Bind(back, MenuThemeArtwork.Role.Deck);
        back.color = back.texture ? new Color(.58f,.55f,.61f) : t.Recess;
        board = Box(transform,"FreePlay",0,0,1600,900);
        board.anchorMin = board.anchorMax = new Vector2(.5f,.5f);
        board.anchoredPosition = Vector2.zero;
        Label(board,"Title","自由对战",72,15,228,91,47,t.ArchivePaper);
        Fill(board,"Line",294,29,2,66,t.Etching);
        Label(board,"Room","周末轮抓 · 8 人桌",324,13,690,54,26,t.ArchivePaper);
        Label(board,"Format","核心系列 2012 · 轮抓 · 一局胜负",325,57,690,45,20,t.Silver);
        Label(board,"Demo","模拟房间",1080,32,252,58,22,t.MistBlue,Right);
        ActionButton(board,"Leave","退出预览",1360,36,166,52,() => Destroy(gameObject));
        Fill(board,"Rule",74,122,1452,2,t.ControlEdge);
        BuildRooms();
        BuildDeck();
        BuildHistory();
        hint = Label(board,"Hint","",74,841,1040,56,20,t.Silver);
        race = ActionButton(board,"Race","模拟抢位",1200,850,154,42,SimulateRace,false,19);
        reset = ActionButton(board,"Reset","重置房间",1372,850,154,42,()=>{room.ResetTables();Refresh();},false,19);
        Refresh();
    }

    sealed class TableRow
    {
        public int Id;
        public RectTransform line;
        public Image background;
        public RawImage host, guest;
        public TMP_Text hostName, guestName, versus, status;
        public Button button;
    }

    TMP_Text emptyList;
    const float RowTop=130, RowPitch=109;

    void BuildRooms()
    {
        var p = Panel(board,"Rooms",74,150,832,686);
        Label(p,"Heading","房间列表",25,0,360,72,30,t.MainAccent);
        summary = Label(p,"Summary","",368,0,438,72,21,t.Silver,Right);
        Label(p,"Number","桌号",24,74,72,56,20,t.Stone,Center);
        Label(p,"Players","对战双方",110,74,350,56,20,t.Stone);
        Label(p,"Status","状态",531,74,128,56,20,t.Stone,Center);
        Label(p,"Action","操作",672,74,128,56,20,t.Stone,Center);
        emptyList=Label(p,"EmptyList","暂无房间",24,310,784,70,24,t.Stone,Center);
        for (int i=0; i<rows.Length; i++)
        {
            var r=rows[i]=new TableRow();
            var line=Box(p,"Table"+(i+1),0,RowTop,832,100);
            r.line=line;
            r.background=Fill(line,"Surface",24,0,784,100,t.Recess);
            Label(line,"Index","0"+(i+1),24,0,72,100,23,t.Stone,Center);
            r.host=Face(line,0,109,21,58);
            r.hostName=Label(line,"Host","",181,0,130,100,22,t.ArchivePaper);
            r.versus=Label(line,"Versus","VS",298,0,51,100,19,t.MainAccent,Center);
            r.guest=Face(line,0,359,21,58);
            r.guestName=Label(line,"Guest","",430,0,120,100,22,t.ArchivePaper);
            r.status=Label(line,"State","",531,0,128,100,21,t.Silver,Center);
            int slot=i;
            r.button=ActionButton(line,"TableAction"+(i+1),"加入",672,25,128,50,()=>Act(slot));
        }
        Fill(p,"End",24,577,784,2,t.Etching);
        Label(p,"Idle","大厅玩家",26,591,146,78,21,t.Stone);
        idleNames=Label(p,"Names","",150,586,658,92,20,t.ArchivePaper,Right);
        idleNames.textWrappingMode=TextWrappingModes.Normal;
    }

    void BuildDeck()
    {
        var p = Panel(board,"Deck",934,150,592,390);
        Label(p,"Header","我的牌组",25,0,260,72,30,t.SideAccent);
        edit=ActionButton(p,"Edit","调整牌组",425,14,142,45,Edit);
        Label(p,"Count","主牌 40 张 · 备牌 22 张",25,73,338,65,22,t.ArchivePaper);
        myState=Label(p,"MyState","",360,73,205,65,20,t.Silver,Right);
        var view = Box(p,"Cards",2,138,588,147);
        view.gameObject.AddComponent<RectMask2D>();
        for(int i=0;i<5;i++)
        {
            int offset=i-2;
            var rect=Box(view,"Card"+i,206+offset*83,5+Math.Abs(offset)*11,176,246);
            rect.localEulerAngles=new Vector3(0,0,-offset*9);
            fan[i]=rect.gameObject.AddComponent<RawImage>();
            fan[i].raycastTarget=false;
            fan[i].texture=cards[i];
            fan[i].enabled=cards[i];
        }
        Fill(p,"Edge",0,285,592,2,t.Etching);
        create=ActionButton(p,"Create","建立房间",25,309,260,56,Create,false,23);
        search=ActionButton(p,"Match","自动匹配",300,309,267,56,Match,true,23);
    }

    void BuildHistory()
    {
        var p=Panel(board,"History",934,562,592,274);
        Label(p,"Heading","我的对战记录",25,0,328,72,28,t.MainAccent);
        score=Label(p,"Total","",359,0,206,72,23,t.MainAccent,Right);
        for(int i=0;i<3;i++)
        {
            var h=Box(p,"Record"+i,0,74+i*65,592,65);
            if(i>0)Fill(h,"Line",24,0,544,1,t.Etching);
            historyFaces[i]=Face(h,i,26,11,43);
            opponents[i]=Label(h,"Opponent","",85,0,240,65,22,t.ArchivePaper);
            results[i]=Label(h,"Result","",333,0,100,65,21,Mint,Center);
            times[i]=Label(h,"Time","",444,0,120,65,20,t.Stone,Right);
        }
    }

    static TMP_Text Caption(Button button) => button.GetComponentInChildren<TMP_Text>(true);

    static void SetAvailable(Button button, bool available)
    {
        button.interactable=available;
        if (!button.TryGetComponent<CanvasGroup>(out var group))
            group=button.gameObject.AddComponent<CanvasGroup>();
        group.alpha=available?1:.42f;
    }

    void Create()
    {
        if (waitingId!=0)
        {
            room.Cancel(0,waitingId);
            Refresh();
        }
        else if (room.Create(0)) Refresh("房间已建立，其他玩家可以直接加入。");
        else Refresh("当前没有空桌，请加入已有房间。");
    }

    void Match()
    {
        if (!room.Match(0)) { Refresh(); return; }
        int slot=room.SeatOf(0);
        Refresh(room[slot].Open?"暂无可加入的房间，已自动建房。":"已匹配到 "+room.Names[room[slot].Host]+"，可以进入对战。");
    }

    void Act(int slot)
    {
        var table=room[slot];
        int id=rows[slot].Id;
        if(table.Id!=id || table.Empty){ Refresh("房间已更新，请重新选择。");return; }
        if(table.Open)
        {
            if(!room.Join(0,id)){Refresh("这个空位已被占用，请选择其他房间。");return;}
            Refresh("已加入 "+room.Names[table.Host]+" 的房间。");
            return;
        }
        if(table.Contains(0))
        {
            int opponent=table.Host==0?table.Guest:table.Host;
            Dialog("模拟对战",opponent,"选择一个结果，预览返回大厅后的战绩。","模拟获胜",
                ()=>Finish(id,true),"模拟落败",()=>Finish(id,false));
        }
        else Dialog("观战预览",table.Guest,"仅展示公开信息，实际对局尚未接入。","返回大厅",Close,first:table.Host);
    }

    void SimulateRace()
    {
        // Replay two requests in a fixed order so the losing manual request and
        // the automatic fallback can both be inspected without a second client.
        room.ResetTables();
        int staleId=room[0].Id;
        room.Match(3);
        bool taken=!room.Join(0,staleId);
        room.Join(6,room[1].Id);
        Refresh(taken?"第 1 桌已被抢先加入。现在点击「自动匹配」可体验自动建房。":"你已加入第 1 桌。");
    }

    void Update()
    {
        if(waitingId==0 || Now<joinAt)return;
        // An idle peer joins the local player's new room in the offline preview.
        for(int peer=1;peer<room.Names.Length;peer++)
        {
            if(!room.Join(peer,waitingId))continue;
            Refresh(room.Names[peer]+" 已加入，可以进入对战。");
            return;
        }
        Refresh();
    }

    void Refresh(string message=null)
    {
        int mine=room.SeatOf(0);
        bool idle=mine<0;
        bool waiting=!idle && room[mine].Open;
        waitingId=waiting?room[mine].Id:0;
        if(waiting)joinAt=Now+6;
        int open=0, full=0, visible=0;
        for(int i=0;i<rows.Length;i++)
        {
            var table=room[i];
            var r=rows[i];
            r.Id=table.Id;
            r.line.gameObject.SetActive(!table.Empty);
            if(table.Empty) continue;
            // Keep the original table number and click target when a preceding room closes.
            r.line.SetInsetAndSizeFromParentEdge(RectTransform.Edge.Top,RowTop+visible*RowPitch,100);
            if(table.Open) open++;
            else full++;
            bool own=i==mine;
            r.background.color=own?Color.Lerp(t.ArchivePanel,t.Selection,.28f):visible%2==0?t.Recess:t.SectionFill;
            visible++;
            r.guest.transform.parent.gameObject.SetActive(table.Full);
            r.versus.gameObject.SetActive(table.Full);
            r.host.texture=avatars[table.Host];
            if(table.Full)r.guest.texture=avatars[table.Guest];
            r.hostName.text=room.Names[table.Host];
            r.hostName.color=table.Host==0?t.MainAccent:t.ArchivePaper;
            r.guestName.text=table.Full?room.Names[table.Guest]:"空位";
            r.guestName.color=!table.Full?t.Stone:table.Guest==0?t.MainAccent:t.ArchivePaper;
            r.status.text=table.Open?(own?"等待加入":"可加入"):own?"已配对":"对战中";
            r.status.color=own?t.MainAccent:table.Open?Mint:t.Stone;
            r.button.gameObject.SetActive(!(own&&waiting));
            SetAvailable(r.button,idle || own);
            Caption(r.button).text=own?"进入对战":table.Open?"加入":"观战";
            r.button.targetGraphic.color=own||table.Open?t.ActionFill:t.ControlFill;
            r.button.GetComponent<Image>().color=own||table.Open?t.ActionEdge:t.ControlEdge;
        }
        emptyList.gameObject.SetActive(visible==0);
        summary.text=visible==0?"":$"{open} 桌等候 · {full} 桌已配对";
        var free=new List<string>();
        for(int i=0;i<room.Names.Length;i++)
            if(room.SeatOf(i)<0)free.Add(i==0?"青岚（你）":room.Names[i]);
        idleNames.text=free.Count==0?"全部入座":string.Join("    ",free);
        myState.text=idle?"可随时对战":("第 "+(mine+1)+" 桌 · "+(waiting?"等待中":"已配对"));
        SetAvailable(edit,idle);
        SetAvailable(search,idle);
        SetAvailable(race,idle);
        SetAvailable(reset,idle);
        SetAvailable(create,waiting || idle && visible<rows.Length);
        Caption(create).text=waiting?"取消等候":"建立房间";
        score.text=room.Wins+" 胜　"+room.Losses+" 负";
        for(int i=0;i<3;i++)
        {
            var item=room.History[i];
            historyFaces[i].texture=avatars[item.seat];
            opponents[i].text=room.Names[item.seat];
            results[i].text=item.won?"胜利":"落败";
            results[i].color=item.won?Mint:t.Warning;
            times[i].text=item.time;
        }
        hint.text=message??(idle?"自动匹配优先加入未交手玩家的房间，没有空位时自动建房。":
            waiting?"正在等其他玩家加入。":"配对成功，请从自己的桌位进入对战。");
    }

    void Close()
    {
        if(!popup)return;
        popup.gameObject.SetActive(false);
        Destroy(popup.gameObject);
        popup=null;
    }

    RectTransform Open(string title)
    {
        Close();
        var shade=Fill(board,"Modal",0,0,1600,900,t.DialogShade);
        shade.raycastTarget=true;
        popup=shade.rectTransform;
        var p=Panel(popup,"Dialog",450,245,700,410);
        Label(p,"Title",title,26,0,635,72,30,t.ArchivePaper);
        return p;
    }

    void Dialog(string title,int opponent,string message,string label,Action onClick,
        string other=null,Action alternative=null,int first=0)
    {
        var p=Open(title);
        Face(p,first,134,97,110);
        Face(p,opponent,456,97,110);
        Label(p,"Player",room.Names[first],54,211,270,46,24,t.ArchivePaper,Center);
        Label(p,"Opponent",room.Names[opponent],376,211,270,46,24,t.ArchivePaper,Center);
        Label(p,"VS","VS",295,112,110,80,33,t.MainAccent,Center,true);
        Label(p,"Message",message,15,258,670,54,21,t.Silver,Center);
        if(other!=null) ActionButton(p,"Secondary",other,132,328,206,54,alternative);
        ActionButton(p,"Continue",label,other==null?247:362,328,206,54,onClick,true);
    }

    void Finish(int id, bool won)
    {
        room.Finish(id,won);
        Close();
        Refresh();
    }

    void Edit()
    {
        var p=Open("调整牌组");
        Label(p,"Swap","预览一次主备牌交换",24,80,652,42,21,t.Silver,Center);
        var main=Box(p,"Main",164,128,126,176).gameObject.AddComponent<RawImage>();
        var side=Box(p,"Side",410,128,126,176).gameObject.AddComponent<RawImage>();
        main.texture=cards[2];
        side.texture=cards[5];
        Label(p,"Arrow","主 / 备",291,157,118,100,21,t.MainAccent,Center);
        ActionButton(p,"CancelEdit","取消",132,328,206,54,Close);
        ActionButton(p,"Swap","交换并保存",362,328,206,54,()=>
        {
            (cards[2],cards[5])=(cards[5],cards[2]);
            fan[2].texture=cards[2];
            Close();
        },true);
    }
}
#endif
