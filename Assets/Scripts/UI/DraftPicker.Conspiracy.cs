using System;
using System.Text.RegularExpressions;
using UnityEngine;
using UnityEngine.UI;

internal sealed partial class DraftPicker
{
    private int extra, watch, actionPage, pendingOption=-1;
    private int RequiredCount => shown.required+extra;
    private bool actionsOpen;
    private RectTransform actionLayer;
    private Button draftActions;
    private const int OptionRows=8;

    private static string LocalizeDraft(string message)
    {
        return Regex.Replace(message,@"「([^「」]+/[^「」]+)」", match=>{
            var card=DeckRepository.ResolveCard(SealedPool.Entry(match.Groups[1].Value),CardDatabaseRepository.LoadAll());
            return card==null ? match.Value : "「"+GamePreferences.CardName(card)+"」";
        });
    }

    private void DrawActions()
    {
        if (draftActions!=null) { draftActions.gameObject.SetActive(false); Destroy(draftActions.gameObject); draftActions=null; }
        if (!showPool && !shown.finished && shown.decidingSeat==0 &&
            (shown.notices?.Length>0 || shown.extraPicks>0 || shown.informants>0 || shown.agents>0)) {
            bool ability=!shown.waiting && (shown.extraPicks>0 || shown.informants>0 || shown.agents>0);
            var label=ability ? "轮抓异能" : "轮抓记录";
            if (IsOpenDraft) detailHint.gameObject.SetActive(false);
            draftActions=ActionButton(panel,label,IsOpenDraft ? 396 : 318,IsOpenDraft ? -427 : 441,190,
                ()=>{actionsOpen=!actionsOpen; actionPage=0; DrawActionLayer(); Controls();},ability);
        }
        if (showPool) actionsOpen=false;
        DrawActionLayer();
    }

    private static Button ActionButton(RectTransform parent,string label,float x,float y,float width,Action click,bool primary=false)
    {
        var button=ReplayWidgets.Button(parent,label,x,y,width,()=>{
            if (parent!=null && parent.gameObject.activeInHierarchy) click();
        },primary);
        MenuVisualTheme.StyleDeckTool(button,primary);
        var caption=button.GetComponentInChildren<Text>(true);
        caption.horizontalOverflow=HorizontalWrapMode.Wrap;
        caption.resizeTextForBestFit=true;
        caption.resizeTextMinSize=15;
        caption.resizeTextMaxSize=22;
        return button;
    }

    private void DrawActionLayer()
    {
        if (actionLayer!=null) { actionLayer.gameObject.SetActive(false); Destroy(actionLayer.gameObject); }
        if (showPool || (!actionsOpen && (shown.decidingSeat==0 || shown.waiting))) return;
        hovered=null;
        HideDetail();
        actionLayer=ReplayWidgets.Panel(panel,"DraftAbility",0,0,1920,774,new Color(0,0,0,.64f));
        if (actionsOpen) DrawDraftLog();
        else DrawDecision();
    }

    private RectTransform ActionPanel(string heading,float width,float height)
    {
        var frame=ReplayWidgets.Panel(actionLayer,"Frame",0,0,width+4,height+4,MenuVisualTheme.Etching);
        var body=ReplayWidgets.Panel(frame,"Dialog",0,0,width,height,MenuVisualTheme.Ink);
        var headingText=ReplayWidgets.Label(body,LocalizeDraft(heading),0,height/2-56,width-68,92,29,TextAnchor.MiddleCenter);
        headingText.resizeTextForBestFit=true; headingText.resizeTextMinSize=19; headingText.resizeTextMaxSize=29;
        ReplayWidgets.Panel(body,"Rule",0,height/2-108,width-68,2,MenuVisualTheme.Etching);
        return body;
    }

    private void DrawDraftLog()
    {
        int count=shown.notices?.Length ?? 0;
        int controls=shown.waiting ? 0 : (shown.extraPicks>0 ? 1 : 0) + (shown.informants>0 ? 1 : 0) + (shown.agents>0 ? 1 : 0);
        int rows=Math.Max(1,Math.Min(count,(484-74*controls)/51));
        float height=264+rows*51+controls*74;
        var body=ActionPanel($"轮抓异能与记录　·　你是 {shown.viewerSeat} 号位",1120,height);
        float y=height/2-157;
        if (shown.agents>0 && !shown.waiting) {
            ReplayWidgets.Label(body,"征收密探　·　改抓整包，自定顺序，本轮余下时间不能再抓牌",-134,y,784,56,23);
            ActionButton(body,"翻面并抓整包",395,y,250,AcquireBooster,true).interactable=extra==0;
            y-=74;
        }
        if (shown.extraPicks>0 && !shown.waiting) {
            ReplayWidgets.Label(body,"齿轮图书管理员　·　每放回一张，本次多取一张",-168,y,710,50,24);
            ActionButton(body,"－",245,y,72,()=>{
                extra--;
                if (selected.Count>RequiredCount) {
                    selected.RemoveRange(RequiredCount,selected.Count-RequiredCount);
                    PreviewSelection();
                }
                DrawActionLayer(); Controls();
            }).interactable=extra>0;
            ReplayWidgets.Label(body,$"{extra} / {shown.extraPicks}",345,y,120,50,24,TextAnchor.MiddleCenter);
            ActionButton(body,"＋",444,y,72,()=>{extra++;DrawActionLayer();Controls();}).interactable=extra<shown.extraPicks;
            y-=74;
        }
        if (shown.informants>0 && !shown.waiting) {
            ReplayWidgets.Label(body,"虚幻信使　·　查看下一张牌",-335,y,384,56,23);
            for (int s=0;s<=shown.draftSeats;s++) {
                int actor=s;
                ActionButton(body,s==0 ? "不用" : $"{s} 号",-100+76*s,y,70,()=>{
                    if (watch==actor) return;
                    watch=actor;
                    PreviewSelection();
                    DrawActionLayer(); Controls();
                },watch==s);
            }
            y-=74;
        }
        for (int i=0;i<rows;i++) {
            int index=count-1-actionPage*rows-i;
            if (index<0) break;
            var row=ReplayWidgets.Label(body,LocalizeDraft(shown.notices[index]),0,y-51*i,1042,48,22);
            row.resizeTextForBestFit=true;row.resizeTextMinSize=16;row.resizeTextMaxSize=22;
        }
        float bottom=56-height/2;
        DrawActionPager(body,count,rows,-295,bottom);
        ActionButton(body,"返回取牌",388,bottom,248,()=>{actionsOpen=false;DrawActionLayer();Controls();},true);
    }

    private void DrawDecision()
    {
        int count=shown.options.Length;
        bool hasArt=shown.optionKeys?.Length>0;
        bool longList=!hasArt && count>OptionRows;
        var body=ActionPanel(shown.question,hasArt ? 1060 : longList ? 1200 : 880,
            hasArt || longList ? 720 : 188+64*count);
        if (longList) {
            const int capacity=OptionRows*2;
            int first=1+actionPage*capacity;
            for (int i=first;i<count && i<first+capacity;i++) {
                int index=i;
                ActionButton(body,shown.options[i],(i-first)%2==0 ? -290 : 290,202-61*((i-first)/2),560,
                    ()=>SubmitDecision(index));
            }
            DrawActionPager(body,count-1,capacity,-260,-302);
            ActionButton(body,shown.options[0],296,-302,314,()=>SubmitDecision(0));
            return;
        }
        if (!hasArt) {
            for (int i=0;i<count;i++) {
                int index=i;
                ActionButton(body,shown.options[i],0,32*(count-1)-52-64*i,602,()=>SubmitDecision(index));
            }
            return;
        }
        // A read-only booster has many faces but only one legal answer. A
        // mandatory card choice (Agent) starts at slot zero, unlike a trade.
        int faces=shown.optionKeys.Length;
        bool readOnly=count==1;
        bool optional=!readOnly && string.IsNullOrEmpty(shown.optionKeys[0]);
        int previewSlot=readOnly && pendingOption<0 ? actionPage*OptionRows : pendingOption;
        if (previewSlot>=0 && !string.IsNullOrEmpty(shown.optionKeys[previewSlot])) {
            var card=DeckRepository.ResolveCard(SealedPool.Entry(shown.optionKeys[previewSlot]),CardDatabaseRepository.LoadAll());
            var art=ReplayWidgets.Panel(body,"Preview",faces>1 ? 313 : 0,-13,330,462,MenuVisualTheme.Raised).GetComponent<Image>();
            art.preserveAspect=true;
            if (CardImageLibrary.TryLoadFullCard(card,out var sprite)) { art.sprite=sprite;art.color=Color.white; }
            else MainMenuController.BindTileArt(art,card);
        }
        if (faces==1) {
            ActionButton(body,shown.options[0],0,-303,252,()=>SubmitDecision(0),true);
            return;
        }
        int start=(optional ? 1 : 0)+actionPage*OptionRows;
        for (int i=start;i<faces && i<start+OptionRows;i++) {
            int index=i;
            string caption=readOnly ? $"「{shown.optionKeys[i]}」" : shown.options[i];
            ActionButton(body,LocalizeDraft(caption),-193,202-61*(i-start),598,()=>{
                pendingOption=index;
                if (!readOnly) PreviewSelection();
                DrawActionLayer();
            },i==previewSlot);
        }
        if (previewSlot<0) ReplayWidgets.Label(body,"点选一张牌查看卡面",306,0,410,54,23,TextAnchor.MiddleCenter);
        DrawActionPager(body,faces-(optional ? 1 : 0),OptionRows,-267,-302);
        if (readOnly) ActionButton(body,shown.options[0],301,-302,266,()=>SubmitDecision(0),true);
        else {
            if (optional) ActionButton(body,shown.options[0],180,-302,178,()=>SubmitDecision(0));
            ActionButton(body,"确认选择",optional ? 395 : 301,-302,196,()=>SubmitDecision(pendingOption),true)
                .interactable=pendingOption>=(optional ? 1 : 0);
        }
    }

    private void DrawActionPager(RectTransform parent,int count,int rows,float x,float y)
    {
        if (count<=rows) return;
        int pages=(count+rows-1)/rows;
        void ChangePage(int delta)
        {
            actionPage+=delta;
            if (pendingOption>=0) {
                pendingOption=-1;
                if (shown.options?.Length>1) PreviewSelection();
            }
            DrawActionLayer();
        }
        ActionButton(parent,"上一页",x-146,y,126,()=>ChangePage(-1)).interactable=actionPage>0;
        ReplayWidgets.Label(parent,$"{actionPage+1} / {pages}",x,y,146,50,22,TextAnchor.MiddleCenter);
        ActionButton(parent,"下一页",x+146,y,126,()=>ChangePage(1)).interactable=actionPage+1<pages;
    }

    private void AcquireBooster()
    {
        if (submitted || shown.waiting || !actionsOpen || shown.agents==0 || shown.decidingSeat!=0 ||
            motion!=PackMotion.Still || extra!=0 || partnerConnected?.Invoke()==false) return;
        submitted=true;
        actionsOpen=false;
        DrawActionLayer();
        BeginPackMotion(PackMotion.Outgoing);
        submit(new DraftChoice { id=shown.id,revision=shown.revision,acquire=true,watchSeat=watch,slots=Array.Empty<int>() });
    }

    private void SubmitDecision(int option)
    {
        if (submitted || shown.waiting || shown.decidingSeat!=shown.viewerSeat ||
            option<0 || option>=shown.options.Length || partnerConnected?.Invoke()==false) return;
        submitted=true;
        Controls();
        submit(new DraftChoice { id=shown.id,revision=shown.revision,answer=option+1,slots=Array.Empty<int>() });
    }
}
