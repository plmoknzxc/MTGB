using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

internal sealed partial class DraftPodPanel
{
    Action startedLocal,disband;
    bool Practice => startedLocal!=null;
    bool historyOpen, choosingSeat;
    int historyIndex;

    internal void BindPractice(OnlineMatchService source,Action started,Action close)
    {
        service=source;
        startedLocal=started;
        disband=close;
        LocalView();
    }

    void LocalView()
    {
        var pool=service.LocalPracticePool;
        deck=service.PracticeDeck;
        var history=service.PracticeHistory;
        pod=new DraftPodView {
            order=service.PracticeOrder, seat=1, started=true, finished=true, tables=Array.Empty<DraftTableRow>(),
            page=historyIndex, pages=Math.Max(1,(history.Count+2)/3), history=history.Skip(historyIndex*3).Take(3).ToArray(),
            wins=history.Count(r=>r.outcome>0), losses=history.Count(r=>r.outcome<0), draws=history.Count(r=>r.outcome==0)
        };
        state=new OnlineLobbyState { pod=pod, roomId="本地", hostSeat=1, config=new OnlineRoomConfig{
            draftSeats=pool.draftSeats,draftPod=true,formatId=pool.format,sealedBoosters=pool.boosterSets
        }};
        for(int i=1;i<=pool.draftSeats;i++) state.players.Add(new OnlineLobbyPlayer {
            seat=i, isAi=i>1, connected=true, hasDeck=true, displayName=i==1?"你":"AI "+i
        });
        Draw();
    }

    void PageHistory(int index)
    {
        if(!Practice)service.DraftTable("page",index);
        else { historyIndex=index; LocalView(); }
    }

    void DrawGroupedRoom()
    {
        var c=state.config;
        int n=c.PlayerCapacity, split=CommanderDraft.FirstTable(n);
        var order=pod.order;
        if(order==null || order.Length!=n) {
            Label(board,"Update","分桌信息缺失，请确认服务器版本。",250,320,1100,100,28,t.Warning,Center);
            ActionButton(board,"Exit","退出大厅",685,460,230,56,leave);
            return;
        }
        var first=order.Take(split).ToArray();
        var second=order.Skip(split).ToArray();
        bool onFirst=first.Contains(pod.seat);
        var other=onFirst?second:first;
        var me=Player(pod.seat);
        bool busy=pod.tables.Any(x=>x.seats?.Contains(pod.seat)==true);
        int ai=state.players.Count(p=>p.isAi);
        int online=state.players.Count(p=>p.connected && !p.isAi);
        Label(board,"Title","对战准备",74,13,240,94,45,t.ArchivePaper);
        Fill(board,"Line",309,29,2,63,t.Etching);
        Label(board,"Room",state.roomId+"  ·  "+(c.ConspiracyDraft ? "诡局混战 · "+string.Join("/",c.sealedBoosters) : CommanderDraft.SetName(c.sealedBoosters[0])),339,14,680,51,27,t.ArchivePaper);
        Label(board,"Format",$"{n} 人轮抽  ·  {n*LimitedDraft.Rounds} 包  ·  {CommanderDraft.Tables(n)}",340,59,680,40,21,t.Silver);
        Label(board,"Online",(Practice?"本地练习":$"{online} 人在线")+(ai>0?$"  +  {ai} 位 AI":""),1030,27,295,66,23,t.MainAccent,Right);
        ActionButton(board,"Leave",Practice?"离开房间":service.IsHost?"解散大厅":"退出大厅",1364,34,162,53,leave);
        Fill(board,"Rule",74,119,1452,2,t.ControlEdge);
        DrawTable(first,0,onFirst);
        if(second.Length>0) DrawTable(second,1,!onFirst);

        var bar=Fill(board,"MyDeck",74,665,1452,133,t.ArchivePanel).rectTransform;
        Fill(bar,"Edge",0,0,1452,2,t.ControlEdge);
        var art=Box(bar,"Cards",2,3,232,130);
        art.gameObject.AddComponent<RectMask2D>();
        var entries=deck==null?service.LocalSealedPool?.opened.Take(3).Select(k=>SealedPool.Entry(k)):
            deck.commanders.Concat(deck.cards).Take(3);
        int at=0;
        if(entries!=null) foreach(var entry in entries) {
            var card=DeckRepository.ResolveCard(entry,CardDatabaseRepository.LoadAll());
            if(card==null)continue;
            int i=at++;
            var face=Fill(art,"Card",22+i*47,13+Math.Abs(i-1)*10,113,158,t.Recess);
            face.rectTransform.localEulerAngles=new Vector3(0,0,10-i*10);
            if(CardImageLibrary.TryLoadFullCard(card,out var sprite)){face.sprite=sprite;face.color=Color.white;}
            else MainMenuController.BindTileArt(face,card);
        }
        Label(bar,"Deck","我的牌组",255,17,260,52,28,t.ArchivePaper);
        Label(bar,"Count",deck==null?$"已抓 {service.LocalSealedPool?.opened.Length??0} 张":
            c.ConspiracyDraft ? $"主牌 {deck.cards.Sum(e=>e.count)} 张  ·  诡局 {deck.draftSetup?.agendas?.Length??0} 张" :
            $"主将 {deck.commanders.Count} 张  ·  主牌 {deck.cards.Sum(e=>e.count)} 张",255,68,415,44,22,t.Silver);
        ActionButton(bar,"History","对战记录",683,39,156,55,()=>{historyOpen=true;Draw();});
        bool canSwap=other.Length>0 && pod.tables.Length==0 && !me.ready && pod.swapFrom==0 && pod.swapTo==0;
        if(other.Length>0) ActionButton(bar,"Swap","申请换桌",854,39,156,55,()=>{choosingSeat=true;Draw();}).interactable=canSwap;
        else ActionButton(bar,"Rules","玩法规则",854,39,156,55,()=>GiantRulesDialog.Show(transform,c.formatId,false,n,c.sealedBoosters[0]));
        ActionButton(bar,"Edit",deck==null?"开始组牌":"调整牌组",1025,39,156,55,edit).interactable=
            !me.ready && !busy && (Practice || service.LocalSealedPool!=null);
        ActionButton(bar,"Ready",Practice?$"开始 {(onFirst?first:second).Length} 人对战":busy?"等待开局":me.ready?"取消准备":"准备对战",1196,36,229,61,()=>{
            if(!Practice)service.DraftTable(me.ready?"unready":"ready");
            else {
                try {service.StartLocalSealed(service.LocalPracticePool,deck); startedLocal();}
                catch(Exception ex){ notice=ex.Message;Draw(); }
            }
        },!me.ready,25).interactable=me.hasDeck && !busy;
        Fill(board,"HintBar",74,798,1452,62,new Color(.02f,.025f,.055f,.66f));
        string help=Practice?"只进行你所在牌桌的对战，其他席位由 AI 操作。":
            c.requireFullDraft?"本桌所有牌手在线并准备后开局。":"本桌在线牌手全部准备后开局，离线席位由 AI 代打本局。";
        Label(board,"Hint",string.IsNullOrEmpty(notice)?help:notice,97,798,1060,62,21,string.IsNullOrEmpty(notice)?t.Silver:t.Warning);
        if(Practice)ActionButton(board,"Disband","解散房间",1347,808,154,42,disband);
        else Label(board,"Life","起始生命 40   ·   一局胜负",1150,798,351,62,21,t.Silver,Right);

        if(!canSwap)choosingSeat=false;
        if(pod.swapFrom!=0 || pod.swapTo!=0) {
            historyOpen=false;
            bool incoming=pod.swapFrom!=0;
            int id=incoming?pod.swapFrom:pod.swapTo;
            var panel=Modal(700,276,"交换座位");
            Label(panel,"Info",incoming?Player(id).displayName+" 申请与你交换座位":"正在等待 "+Player(id).displayName+" 同意换桌",28,81,644,58,25,t.ArchivePaper,Center);
            Label(panel,"Help","牌池和牌组跟随本人，交换后两桌需要重新准备。",20,139,660,43,20,t.Silver,Center);
            ActionButton(panel,"Decline",incoming?"拒绝":"撤回申请",incoming?119:240,201,220,52,()=>service.DraftTable("decline",id));
            if(incoming)ActionButton(panel,"Accept","同意换桌",361,201,220,52,()=>service.DraftTable("accept",id),true);
        } else if(choosingSeat) {
            var panel=Modal(680,518,"申请换桌");
            ActionButton(panel,"Cancel","取消",539,14,116,44,()=>{choosingSeat=false;Draw();});
            Label(panel,"Info",Practice?"选择要交换座位的 AI。":"对方同意后交换，AI 直接换位。两桌需重新准备。",26,77,638,65,22,t.Silver);
            int j=0;
            foreach(var id in other) {
                var p=Player(id);
                float y=145+j++*89;
                Fill(panel,"Row",24,y,632,80,t.Recess);
                Label(panel,"Seat",id.ToString("00"),29,y,69,80,22,t.Stone,Center);
                Portrait(panel,id,103,y+13,54);
                Label(panel,"Name",p.displayName,175,y,215,80,24,t.ArchivePaper);
                Label(panel,"Status",Status(p),392,y,90,80,19,t.Silver,Right);
                ActionButton(panel,"Seat"+id,p.isAi?"直接交换":"申请交换",494,y+18,144,44,()=>{
                    choosingSeat=false;
                    if(Practice){service.ChangePracticeTable(id);LocalView();}
                    else {service.DraftTable("swap",id);Draw();}
                },false,20).interactable=p.connected && !p.ready;
            }
        } else if(historyOpen) {
            var panel=Modal(642,388,"对战记录");
            ActionButton(panel,"Close","关闭",499,14,116,44,()=>{historyOpen=false;Draw();});
            History(Box(panel,"HistoryBox",25,90,592,274));
        }
        foreach(var button in board.GetComponentsInChildren<Button>())
            if(!button.interactable)button.gameObject.AddComponent<CanvasGroup>().alpha=.46f;

        RectTransform Modal(float width,float height,string title) {
            var mask=Fill(board,"Shade",0,0,1600,900,new Color(.01f,.014f,.04f,.7f));
            mask.raycastTarget=true;
            var panel=Panel(mask.transform,"Sheet",(1600-width)/2,(900-height)/2,width,height);
            Label(panel,"Title",title,26,0,310,72,31,t.ArchivePaper);
            return panel;
        }
        string Status(OnlineLobbyPlayer p)=>p.isAi?"AI 补位":!p.connected?"离线":p.ready?"已准备":p.hasDeck?"未准备":"组牌中";
        void DrawTable(int[] members,int index,bool mine) {
            bool single=second.Length==0;
            float w=single?1452:712;
            var panel=Panel(board,"Table"+index,74+740*index,146,w,492);
            var table=pod.tables.FirstOrDefault(row=>row.seats?.Contains(members[0])==true);
            Fill(panel,"Top",0,0,w,3,mine?t.MainAccent:t.ControlEdge);
            Label(panel,"Number",$"第 {index+1} 桌",26,0,134,72,31,mine?t.MainAccent:t.ArchivePaper);
            if(mine)Label(panel,"Mine","我的牌桌",151,0,211,72,22,t.MainAccent);
            int ready=members.Select(Player).Count(p=>p.ready || p.isAi);
            Label(panel,"Status",table!=null?GroupStatus(table):$"{members.Length} 人桌   ·   已准备 {ready} / {members.Length}",w-362,0,337,72,22,t.Silver,Right);
            float step=392f/members.Length;
            for(int j=0;j<members.Length;j++) {
                int id=members[j];
                var p=Player(id);
                bool own=id==pod.seat;
                float y=90+step*(j+.5f);
                Fill(panel,"Row",22,y-(step-9)/2,w-44,step-9,own?Color.Lerp(t.Recess,t.MainAccent,.14f):t.Recess);
                if(own)Fill(panel,"Active",22,y-(step-9)/2,4,step-9,t.MainAccent);
                Label(panel,"Seat",id.ToString("00"),30,y-27,66,54,23,own?t.MainAccent:t.Stone,Center);
                Portrait(panel,id,105,y-31,62);
                Label(panel,"Name",(own&&!Practice?"你  ·  ":"")+p.displayName,192,y-30,w-435,60,26,own?t.MainAccent:t.ArchivePaper);
                Label(panel,"Status",table!=null?GroupStatus(table):Status(p),w-266,y-30,214,60,22,p.ready||p.isAi?Mint:!p.hasDeck?t.SideAccent:t.Silver,Right);
            }
        }
    }
}
