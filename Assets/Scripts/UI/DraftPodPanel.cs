using System;
using System.Linq;
using TMPro;
using UnityEngine;
using UnityEngine.UI;
using Button = UnityEngine.UI.Button;

public abstract class DraftLobbyWidgets : MonoBehaviour
{
    protected const TextAlignmentOptions Left = TextAlignmentOptions.MidlineLeft;
    protected const TextAlignmentOptions Center = TextAlignmentOptions.Midline;
    protected const TextAlignmentOptions Right = TextAlignmentOptions.MidlineRight;
    internal MenuThemeStyle t;
    protected TMP_FontAsset font;
    protected Sprite shape;
    protected static readonly Color Mint = new Color32(130, 229, 194, 255);

    protected static RectTransform Box(Transform parent, string id, float x, float y, float w, float h)
    {
        var rect = new GameObject(id, typeof(RectTransform)).GetComponent<RectTransform>();
        rect.SetParent(parent, false);
        rect.anchorMin = rect.anchorMax = new Vector2(0, 1);
        rect.sizeDelta = new Vector2(w, h);
        rect.anchoredPosition = new Vector2(x + w/2, -y - h/2);
        return rect;
    }

    protected static Image Fill(Transform parent, string id, float x, float y, float w, float h, Color color)
    {
        var img = Box(parent, id, x, y, w, h).gameObject.AddComponent<Image>();
        img.raycastTarget = false;
        img.color = color;
        return img;
    }

    protected TMP_Text Label(Transform parent, string id, string value, float x, float y, float w, float h,
        int size, Color color, TextAlignmentOptions align = Left, bool bold = false)
    {
        var text = Box(parent, id, x, y, w, h).gameObject.AddComponent<TextMeshProUGUI>();
        text.font = font;
        text.fontSize = Mathf.Round(size * .89f);
        text.fontStyle = bold ? FontStyles.Bold : FontStyles.Normal;
        text.color = color;
        text.alignment = align;
        text.textWrappingMode = TextWrappingModes.NoWrap;
        text.raycastTarget = false;
        text.richText = false;
        text.overflowMode = TextOverflowModes.Ellipsis;
        text.text = value;
        return text;
    }

    protected Button ActionButton(Transform parent, string id, string text, float x, float y, float w, float h,
        Action click, bool primary = false, int size = 21)
    {
        var edge = Fill(parent, id, x, y, w, h, primary ? t.ActionEdge : t.ControlEdge);
        var bg = Fill(edge.transform, "Fill", 2, 2, w-4, h-4, Color.white);
        if (shape)
        {
            edge.sprite = bg.sprite = shape;
            edge.type = bg.type = Image.Type.Sliced;
        }
        edge.raycastTarget = true;
        var button = edge.gameObject.AddComponent<Button>();
        button.targetGraphic = bg;
        ObsidianArenaTheme.StyleButton(button, primary ? t.ActionFill : t.ControlFill, false);
        var colors = button.colors;
        colors.highlightedColor = new Color(1.35f,1.35f,1.35f);
        colors.disabledColor = new Color(.45f,.45f,.45f,1);
        button.colors = colors;
        button.onClick.AddListener(() => click());
        Label(edge.transform, "Caption", text, 0, 0, w, h, size, t.ActionText, Center, primary);
        return button;
    }

    protected RectTransform Panel(Transform parent, string id, float x, float y, float w, float h)
    {
        var panel = Fill(parent, id, x, y, w, h, t.ArchivePanel).rectTransform;
        ObsidianArenaTheme.EnsureOutline(panel.GetComponent<Image>(), t.ControlEdge, new Vector2(1,-1));
        Fill(panel,"Rim",0,0,w,3,t.NavigationEdge);
        Fill(panel,"Divider",24,71,w-48,2,t.Etching);
        return panel;
    }
}

internal sealed partial class DraftPodPanel : DraftLobbyWidgets
{
    OnlineMatchService service;
    OnlineLobbyState state;
    DraftPodView pod;
    DeckDefinition deck;
    Action edit,leave;
    string notice;
    bool handAvailable;
    RectTransform board;
    int page;
    bool owner => state.hostSeat==pod.seat;
    bool Commander => state.config.formatId==LimitedDraft.Commander;
    static string GroupStatus(DraftTableRow table) => table==null?"未开局":table.playing?"对战中":"等待开局";
    OnlineLobbyPlayer Player(int seat)=>state.players.Find(p=>p.seat==seat);

    internal static DraftPodPanel Create(Transform parent,Action edit,Action leave)
    {
        var bg=Fill(parent,"DraftPod",0,0,0,0,Color.white);
        bg.raycastTarget=true;
        var root=bg.rectTransform;
        root.anchorMin=Vector2.zero;
        root.anchorMax=Vector2.one;
        root.offsetMin=root.offsetMax=Vector2.zero;
        var panel=root.gameObject.AddComponent<DraftPodPanel>();
        panel.t=MenuThemeCatalog.Current;
        panel.font=GamePreferences.TmpFont;
        panel.shape=panel.t.Load<Sprite>(panel.t.ButtonSprite);
        panel.edit=edit;
        panel.leave=leave;
        bg.color=panel.t.Recess;
        var backdrop=Box(root,"Artwork",0,0,0,0).gameObject.AddComponent<RawImage>();
        backdrop.rectTransform.anchorMin=Vector2.zero;
        backdrop.rectTransform.anchorMax=Vector2.one;
        backdrop.rectTransform.anchoredPosition=Vector2.zero;
        MenuThemeArtwork.Bind(backdrop,MenuThemeArtwork.Role.Deck);
        backdrop.color=backdrop.texture ? new Color(.58f,.55f,.61f) : panel.t.Recess;
        return panel;
    }

    void OnRectTransformDimensionsChange()
    {
        if(!board)return;
        var area=((RectTransform)transform).rect;
        board.localScale=Vector3.one*Mathf.Min(area.width/1600,area.height/900);
    }

    internal void Bind(OnlineMatchService source, DeckDefinition registered, string message)
    {
        string error=source.StatusCode is "draft-table" or "invalid-deck" or "match-capacity" ? message : "";
        bool hand=source.LocalDraftHand!=null;
        if(state==source.LobbyState && deck==registered && notice==error && board!=null && handAvailable==hand)return;
        handAvailable=hand;
        if(state?.roomId!=source.LobbyState.roomId)page=0;
        service=source;state=source.LobbyState;pod=state.pod;deck=registered;notice=error;
        Draw();
    }

    void Draw()
    {
        if(board) {board.gameObject.SetActive(false);Destroy(board.gameObject);}
        board=Box(transform,"Board",0,0,1600,900);
        board.anchorMin=board.anchorMax=new Vector2(.5f,.5f);
        board.anchoredPosition=Vector2.zero;
        OnRectTransformDimensionsChange();
        var c=state.config;
        if(c.GroupedDraft && pod.finished) {
            DrawGroupedRoom();
            return;
        }
        int online=state.players.Count(x=>!x.isAi && x.connected);
        Label(board,"Title",pod.finished?"自由对战":"轮抓大厅",72,15,228,91,47,t.ArchivePaper);
        Fill(board,"Line",294,29,2,66,t.Etching);
        string seats=Commander ? $"{c.PlayerCapacity} 个轮抽席位" : $"{c.PlayerCapacity} 人桌";
        string format=Commander ? CommanderDraft.SetName(c.sealedBoosters[0])+" · "+c.sealedBoosters[0]
            : SealedPool.Title(c.formatId,c.sealedBoosters,c.draftDoublePick);
        Label(board,"Room",state.roomId+" · "+seats,324,13,710,54,26,t.ArchivePaper);
        Label(board,"Format",format+(c.bestOf switch { 5 => " · 五局三胜", 3 => " · 三局两胜", _ => " · 一局胜负" }),325,57,710,45,20,t.Silver);
        Label(board,"Online",$"真人在线  {online} / {c.PlayerCapacity}",1040,32,285,58,22,t.MistBlue,Right);
        ActionButton(board,"Leave",service.IsHost?"解散大厅":"退出大厅",1360,36,166,52,leave);
        Fill(board,"Rule",74,122,1452,2,t.ControlEdge);
        if(pod.finished) { Rooms(); Deck(); History(); }
        else Seating();
        foreach(var button in board.GetComponentsInChildren<Button>())
            if(!button.interactable)button.gameObject.AddComponent<CanvasGroup>().alpha=.46f;
        Label(board,"Hint",string.IsNullOrEmpty(notice)?
            (c.GroupedDraft && c.requireFullDraft?"仅限真人入座。断线期间由 AI 暂时代抓，回到本桌后再准备对战。":
             pod.finished?"自动匹配优先选择未交手的对手，无人等待时会为你开桌。":
             pod.started && service.LocalDraftHand?.timed==true ? "返回大厅仍会计时。时间到后优先抓取已选牌，未选满的由 AI 补齐。" :
             "开始时空位由 AI 补齐。断线超过 30 秒由 AI 暂时代抓，回来后可继续。"):notice,
            74,841,1450,56,20,string.IsNullOrEmpty(notice)?t.Silver:t.Warning);
    }

    void Portrait(Transform parent,int seat,float x,float y,float size)
    {
        var avatar=Box(parent,"Avatar",x,y,size,size).gameObject.AddComponent<PlayerAvatarGraphic>();
        var p=Player(seat);
        avatar.SetAvatar(p.isAi?PlayerAvatarGraphic.RivalId:p.avatarId);
        avatar.raycastTarget=false;
    }

    void Seating()
    {
        var c=state.config;
        var seats=Panel(board,"Seats",74,150,832,686);
        Label(seats,"Heading","抓牌席位",25,0,300,72,30,t.MainAccent);
        if(!pod.started && owner && (Commander || !c.draftDoublePick)){
            var last=Player(c.draftSeats);
            bool reserved=last!=null && !last.connected && !last.isAi;
            ActionButton(seats,"Less",reserved?"释放并减席":"减少席位",486,13,150,46,()=>{
                if(reserved) ConfirmRelease(last.seat,true);
                else service.AdjustDraftSeats(-1);
            }).interactable=c.draftSeats>(LimitedDraft.IsRochester(c.formatId)||c.ConspiracyDraft?LimitedDraft.MinSeats:4) && (last==null || reserved);
            ActionButton(seats,"More","增加席位",650,13,150,46,()=>service.AdjustDraftSeats(1)).interactable=c.draftSeats<8;
        }
        for(int seat=1;seat<=c.PlayerCapacity;seat++){
            var p=Player(seat);
            int y=88+72*(seat-1);
            Fill(seats,"Row",24,y,784,64,t.Recess);
            Label(seats,"Seat",seat.ToString("00"),40,y,66,64,22,t.Stone,Center);
            if(p!=null)Portrait(seats,seat,118,y+7,50);
            if(owner && !pod.started && p!=null && !p.connected && !p.isAi) {
                Label(seats,"Player",p.displayName,190,y,278,64,24,t.Stone);
                Label(seats,"Offline","离线 · 已保留",474,y,152,64,21,t.Stone,Right);
                ActionButton(seats,"Release"+seat,"释放席位",642,y+10,147,44,()=>ConfirmRelease(p.seat,false));
                continue;
            }
            Label(seats,"Player",p?.displayName??"等待加入",190,y,370,64,24,p==null?t.Stone:t.ArchivePaper);
            string role=p==null?"":p.isAi?"AI":!p.connected?"离线 · 已保留":seat==state.hostSeat?"房主":"已入座";
            Label(seats,"Role",(pod.seat==seat?"你 · ":"")+role,552,y,228,64,21,p?.connected==true?Mint:t.Stone,Right);
        }
        var box=Panel(board,"Recipe",934,150,592,686);
        Label(box,"Heading","本次牌池",25,0,460,72,30,t.SideAccent);
        ActionButton(box,"Rules","玩法规则",418,13,146,46,()=>{
            if(c.ConspiracyDraft)GiantRulesDialog.ShowConspiracy(transform,c.draftSeats,c.requireFullDraft);
            else if(Commander)GiantRulesDialog.Show(transform,c.formatId,false,c.draftSeats,c.sealedBoosters[0]);
            else if(c.formatId==LimitedDraft.Omniscience || LimitedDraft.IsRochester(c.formatId))
                GiantRulesDialog.Show(transform,c.formatId,false,c.draftSeats);
            else GiantRulesDialog.ShowDraft(transform,SealedPool.Title(c.formatId,c.sealedBoosters,c.draftDoublePick),
                c.draftDoublePick?"四人同桌，空位由 AI 补齐。":$"{c.draftSeats} 人同桌，空位由 AI 补齐。",
                LimitedDraft.IsCube(c.formatId)?$"从所选牌池随机取 {c.draftSeats*45} 张，分成 {c.draftSeats*3} 包，每人三包。":"每人共三包，按所选系列的顺序逐包打开。",
                c.draftDoublePick?"每手取两张，剩一张时取一张。":c.sealedBoosters.Any(s=>s is "2XM" or "2X2")?"双星大师系列每包第一手取两张，之后每手取一张。":"每手取一张。");
        });
        var sets=Label(box,"Products",SealedPool.PackSummary(c.sealedBoosters,c.formatId,c.draftSeats),26,98,536,250,24,t.ArchivePaper,TextAlignmentOptions.TopLeft);
        sets.textWrappingMode=TextWrappingModes.Normal;
        bool missing=!pod.started && c.GroupedDraft && c.requireFullDraft && state.players.Count(p=>p.connected && !p.isAi)<c.PlayerCapacity;
        if(c.GroupedDraft) {
            Label(box,"Plan",$"共 {c.PlayerCapacity*LimitedDraft.Rounds} 包  ·  {CommanderDraft.Tables(c.PlayerCapacity)}",26,c.ConspiracyDraft?256:167,542,60,23,t.MistBlue);
            if(owner && !pod.started)
                ActionButton(box,"Fill",c.requireFullDraft?"AI 补位：关":"AI 补位：开",26,c.ConspiracyDraft?330:252,220,52,()=>service.DraftTable("fill",c.requireFullDraft?1:0),!c.requireFullDraft);
        }
        Label(box,"State",missing?"请等待真人坐满，或减少席位":pod.started?"轮抓进行中":owner?c.requireFullDraft?"真人已坐满，可以开始":"人未坐满也可以开始":"等待房主开始",25,470,542,68,23,t.Silver,Center);
        ActionButton(box,"Begin",pod.started?"进入轮抓":"开始轮抓",25,577,542,68,
            ()=>{if(pod.started)edit();else service.DraftTable("begin");},true,25).interactable=
            pod.started ? service.LocalDraftHand!=null : owner && !missing;
    }

    void ConfirmRelease(int seat,bool shrink)
    {
        int revision=pod.revision;
        var shade=Fill(board,"ConfirmRelease",0,0,1600,900,new Color(.01f,.014f,.04f,.7f));
        shade.raycastTarget=true;
        var sheet=Panel(shade.transform,"Sheet",460,320,680,260);
        Label(sheet,"Title",$"释放 {seat} 号离线席位",26,0,628,72,30,t.ArchivePaper);
        Label(sheet,"Warning","此玩家将失去原席位的重连资格。",20,79,640,48,24,t.ArchivePaper,Center);
        Label(sheet,"Effect",shrink?"同时减少一个抓牌席位。":"新玩家可以加入此空位，抓牌人数不变。",20,122,640,42,21,t.Silver,Center);
        ActionButton(sheet,"Cancel","取消",110,184,220,52,Draw);
        ActionButton(sheet,"Confirm",shrink?"释放并减席":"确认释放",350,184,220,52,()=>{
            service.ReleaseDraftSeat(seat,shrink,revision);
            Draw();
        },true);
    }

    DraftTableRow Own => pod.tables.FirstOrDefault(x=>x.host==pod.seat);
    bool Ready => Player(pod.seat).hasDeck && Own==null;

    void Rooms()
    {
        var box=Panel(board,"Tables",74,150,832,686);
        Label(box,"Heading","房间列表",25,0,236,72,30,t.MainAccent);
        int pages=Math.Max(1,(pod.tables.Length+3)/4);
        page=Math.Min(page,pages-1);
        if(pages>1) {
            ActionButton(box,"Prev","上一页",480,13,112,46,()=>{page--;Draw();}).interactable=page>0;
            Label(box,"Page",$"{page+1} / {pages}",595,0,96,72,21,t.Silver,Center);
            ActionButton(box,"Next","下一页",695,13,112,46,()=>{page++;Draw();}).interactable=page+1<pages;
        } else Label(box,"Summary",pod.tables.Count(x=>x.guest==0)+" 桌等待加入",388,0,414,72,22,t.Silver,Right);
        Label(box,"No","桌号",24,74,72,56,20,t.Stone,Center);
        Label(box,"Players","对战双方",110,74,350,56,20,t.Stone);
        Label(box,"Status","状态",531,74,128,56,20,t.Stone,Center);
        Label(box,"Action","操作",672,74,128,56,20,t.Stone,Center);
        if(pod.tables.Length==0)Label(box,"Empty","暂无房间",24,310,784,70,24,t.Stone,Center);
        int row=0;
        foreach(var entry in pod.tables.Skip(4*page).Take(4)) {
            var line=Box(box,"Table",0,130+109*row++,832,100);
            Fill(line,"Surface",24,0,784,100,t.Recess);
            Label(line,"Index",entry.id.ToString("00"),24,0,72,100,23,t.Stone,Center);
            Portrait(line,entry.host,109,21,58);
            Label(line,"Host",Player(entry.host).displayName,181,0,130,100,22,t.ArchivePaper);
            bool own=entry.host==pod.seat, open=entry.guest==0;
            if(!open){
                Label(line,"VS","VS",305,0,51,100,19,t.MainAccent,Center);
                Portrait(line,entry.guest,359,21,58);
                Label(line,"Guest",Player(entry.guest).displayName,425,0,112,100,22,t.ArchivePaper);
            }
            Label(line,"State",open?"等待加入":entry.playing?"对战中":"准备中",531,0,128,100,21,open?Mint:t.Silver,Center);
            ActionButton(line,"Join",own?"撤桌":open?"加入":"观战",672,25,128,50,
                ()=>service.DraftTable(own?"cancel":open?"join":"watch",entry.id),open&&!own).interactable=
                own || (open?Ready:Own==null && entry.playing);
        }
        Fill(box,"Line",24,577,784,2,t.Etching);
        Label(box,"Idle","大厅玩家",26,591,146,78,21,t.Stone);
        var idle=state.players.Where(p=>!p.isAi && p.connected && !pod.tables.Any(x=>x.host==p.seat || x.guest==p.seat));
        Label(box,"Names",string.Join("　",idle.Select(p=>p.displayName)),150,586,658,92,20,t.ArchivePaper,Right).textWrappingMode=TextWrappingModes.Normal;
    }

    void Deck()
    {
        var box=Panel(board,"Deck",934,150,592,390);
        Label(box,"Heading","我的牌组",25,0,228,72,30,t.SideAccent);
        if(pod.bots>0 && Own==null)ActionButton(box,"Bot","挑战 AI",270,14,142,45,()=>service.DraftTable("ai")).interactable=Ready;
        ActionButton(box,"Edit",deck==null?"开始组牌":"调整牌组",425,14,142,45,edit).interactable=Own==null && service.LocalSealedPool!=null;
        Label(box,"Count",deck==null?"已抓 "+(service.LocalSealedPool?.opened?.Length??0)+" 张":
            Commander?$"主将 {deck.commanders.Count} 张 · 主牌 {deck.cards.Sum(e=>e.count)} 张":
            $"主牌 {deck.cards.Sum(e=>e.count)} 张 · 备牌 {deck.sideboard.Sum(e=>e.count)} 张",25,73,340,65,22,t.ArchivePaper);
        Label(box,"State",Own!=null?"等待对手":Ready?"可以对战":"请先组牌",360,73,205,65,20,Ready?Mint:t.Silver,Right);
        var view=Box(box,"Cards",2,138,588,147);
        view.gameObject.AddComponent<RectMask2D>();
        var entries=deck?.cards.Take(5) ?? service.LocalSealedPool?.opened.Take(5).Select(key=>SealedPool.Entry(key));
        int i=0;
        if(entries!=null)foreach(var entry in entries){
            var card=DeckRepository.ResolveCard(entry,CardDatabaseRepository.LoadAll());
            if(card==null)continue;
            int offset=i++-2;
            var face=Fill(view,"Card",206+offset*83,5+Math.Abs(offset)*11,176,246,t.Recess);
            face.rectTransform.localEulerAngles=new Vector3(0,0,-offset*9);
            if(CardImageLibrary.TryLoadFullCard(card,out var sprite)){face.sprite=sprite;face.color=Color.white;}
            else MainMenuController.BindTileArt(face,card);
        }
        Fill(box,"Edge",0,285,592,2,t.Etching);
        if(Own!=null) {
            Label(box,"Waiting","已开桌，等待其他玩家加入",25,305,540,62,22,t.MainAccent,Center);
            return;
        }
        ActionButton(box,"Create","建立房间",25,309,260,56,()=>service.DraftTable("create")).interactable=Ready;
        ActionButton(box,"Match","自动匹配",300,309,267,56,()=>service.DraftTable("auto"),true,23).interactable=Ready;
    }

    void History(Transform parent=null)
    {
        var box=Panel(parent??board,"History",parent?0:934,parent?0:562,592,274);
        Label(box,"Heading","我的对战记录",25,0,214,72,27,t.MainAccent);
        if(pod.pages>1) {
            ActionButton(box,"Prev","‹",242,15,42,42,()=>PageHistory(pod.page-1)).interactable=pod.page>0;
            Label(box,"Page",$"{pod.page+1}/{pod.pages}",286,0,70,72,18,t.Silver,Center);
            ActionButton(box,"Next","›",358,15,42,42,()=>PageHistory(pod.page+1)).interactable=pod.page+1<pod.pages;
        }
        Label(box,"Score",$"{pod.wins} 胜 {pod.losses} 负"+(pod.draws>0?$" {pod.draws} 平":""),401,0,168,72,20,t.MainAccent,Right);
        if(pod.history.Length==0)Label(box,"Empty","暂无对战记录",25,90,542,156,22,t.Stone,Center);
        for(int i=0;i<pod.history.Length;i++){
            var result=pod.history[i];
            var line=Box(box,"Record",0,74+i*65,592,65);
            if(i>0)Fill(line,"Line",24,0,544,1,t.Etching);
            if(Commander)
                Label(line,"Opponents","对手  "+string.Join("、",result.opponents)+" 号位",25,0,296,65,20,t.ArchivePaper);
            else {
                Portrait(line,result.opponent,26,11,43);
                Label(line,"Opponent",Player(result.opponent).displayName,85,0,240,65,22,t.ArchivePaper);
            }
            Label(line,"Result",result.outcome>0?"胜利":result.outcome<0?"失败":"平局",333,0,100,65,21,result.outcome>0?Mint:t.Warning,Center);
            Label(line,"Time",new DateTime(result.utc,DateTimeKind.Utc).ToLocalTime().ToString("HH:mm"),444,0,120,65,20,t.Stone,Right);
        }
    }
}
