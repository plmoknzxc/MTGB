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
        ReadReveals();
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
        logNames.Clear();
        logPreview=null;
        logScroll=null;
        logCard=null;
        logPanel=null;
        if (actionLayer!=null) { actionLayer.gameObject.SetActive(false); Destroy(actionLayer.gameObject); }
        actionLayer=null;
        if (showPool || (shown.tradeStage==TradeStage.None && !actionsOpen && (shown.decidingSeat==0 || shown.waiting))) return;
        hovered=null;
        HideDetail();
        actionLayer=ReplayWidgets.Panel(panel,"DraftAbility",0,3,1920,768,MenuVisualTheme.DialogShade);
        if (shown.tradeStage!=TradeStage.None) DrawTrade();
        else if (actionsOpen) DrawDraftLog();
        else DrawDecision();
    }

    private RectTransform ActionPanel(string heading, float width, float height)
    {
        var body = ReplayWidgets.Panel(actionLayer, "Dialog", 0, 0, width, height, MenuVisualTheme.Recess);
        var title = ReplayWidgets.Label(body, LocalizeDraft(heading), 0, 0, width-72, 68, 30);
        MenuVisualTheme.StyleDeckDialogSurface(body, title);
        title.rectTransform.offsetMax = new Vector2(-36, 0);
        title.resizeTextForBestFit = true;
        title.resizeTextMinSize = 17;
        title.resizeTextMaxSize = 30;
        return body;
    }

    private static void Rule(RectTransform body, float y)
    {
        ReplayWidgets.Panel(body, "Divider", 0, y, body.sizeDelta.x-72, 1, MenuVisualTheme.Etching)
            .GetComponent<Image>().raycastTarget = false;
    }

    private static void PreviewCard(RectTransform body, string key, float x, float y, float width)
    {
        var card = DeckRepository.ResolveCard(SealedPool.Entry(key), CardDatabaseRepository.LoadAll());
        var art = ReplayWidgets.Panel(body, "Preview", x, y, width, width*1.4f, MenuVisualTheme.Raised).GetComponent<Image>();
        art.preserveAspect = true;
        if (CardImageLibrary.TryLoadFullCard(card, out var sprite)) { art.sprite = sprite; art.color = Color.white; }
        else MainMenuController.BindTileArt(art, card);
    }

    private void DrawDraftLog()
    {
        int count = shown.notices?.Length ?? 0;
        int controls = shown.waiting ? 0 : (shown.extraPicks>0 ? 1 : 0) + (shown.informants>0 ? 1 : 0) + (shown.agents>0 ? 1 : 0);
        const int rowPitch = 94;
        int rows = Math.Min(count, (490-94*controls)/rowPitch);
        float height = 198 + controls*94 + (count>0 ? (controls>0 ? 52 : 0) + rows*rowPitch : 0);
        var body = ActionPanel(controls>0 ? "轮抓异能" : "轮抓记录", 1040, height);
        var viewer = ReplayWidgets.Label(body, $"你是 {shown.viewerSeat} 号位", 372, height/2-36, 218, 46, 22,
            TextAnchor.MiddleRight);
        viewer.color = MenuVisualTheme.ArchivePaper;
        MenuTypography.OutlineOnArt(viewer);
        float y = height/2 - 132;
        void Ability(string name, string hint, int width=680)
        {
            float x = -483 + width/2f;
            ReplayWidgets.Label(body, name, x, y+17, width, 40, 25).color = MenuVisualTheme.MainAccent;
            var note = ReplayWidgets.Label(body, hint, x, y-20, width, 36, 21);
            note.resizeTextForBestFit=true; note.resizeTextMinSize=16; note.resizeTextMaxSize=26;
        }
        if (shown.agents>0 && !shown.waiting) {
            Ability("征收密探", shown.randomRemaining>0 ? "逐张拿走整包，随机抓满后可选顺序。本轮不再抓牌。" : "按自选顺序拿走这包所有余牌。本轮只传牌，下一轮恢复。");
            ActionButton(body, "翻面并抓整包", 360, y, 246, AcquireBooster, true).interactable = extra==0;
            y -= 94;
        }
        if (shown.extraPicks>0 && !shown.waiting) {
            Ability("齿轮图书管理员", $"每放回一张就多抓一张。本手最多抓 {shown.required+shown.extraPicks} 张。");
            ActionButton(body, "－", 272, y, 70, ()=>{
                extra--;
                if (selected.Count>RequiredCount) {
                    for (int i=RequiredCount;i<selected.Count;i++) markedRemovals.Remove(selected[i]);
                    selected.RemoveRange(RequiredCount,selected.Count-RequiredCount);
                    markedRemovals.Remove(selected[selected.Count-1]);
                    PreviewSelection();
                }
                DrawActionLayer(); Controls();
            }).interactable = extra>0;
            TradeText(body,$"抓 {RequiredCount} 张",360,y,100,24,MenuVisualTheme.Paper);
            ActionButton(body, "＋", 448, y, 70, ()=>{extra++;DrawActionLayer();Controls();}).interactable = extra<shown.extraPicks;
            y -= 94;
        }
        if (shown.informants>0 && !shown.waiting) {
            Ability("虚幻信使", "限一次，私看该席下一抓", 300);
            for (int s=0;s<=shown.draftSeats;s++) {
                int actor=s;
                ActionButton(body,s==0 ? "不用" : $"{s} 号",450-72*(shown.draftSeats-s),y,66,()=>{
                    if (watch==actor) return;
                    watch=actor;
                    PreviewSelection();
                    DrawActionLayer(); Controls();
                },watch==s);
            }
            y -= 94;
        }
        if (count>0) {
            if (controls>0) {
                Rule(body,y+47);
                ReplayWidgets.Label(body,"轮抓记录",-335,y+15,296,42,23).color=MenuVisualTheme.MainAccent;
                y-=64;
            } else y-=10;
            for (int i=0;i<rows;i++) {
                int index=count-1-actionPage*rows-i;
                if (index<0) break;
                var strip=ReplayWidgets.Rect(body,"Record",0,y-rowPitch*i,966,rowPitch-6);
                if (i>0) Rule(body,y-rowPitch*i+rowPitch/2);
                DrawNotice(strip,shown.notices[index]);
            }
        }
        float bottom=56-height/2;
        if (count>0) DrawActionPager(body,count,rows,-274,bottom);
        ActionButton(body,"返回取牌",370,bottom,226,()=>{actionsOpen=false;DrawActionLayer();Controls();},true);
    }

    private bool DrawColorDecision()
    {
        // The wire options contain only remaining colours, in answer order.
        var match = Regex.Match(shown.question ?? "", @"^为 (\d+) 号位的(上城帕兰诺|弑君)选择颜色$");
        if (!match.Success) return false;
        var slots = new int[5];
        int available = 0;
        for (int i=0; i<slots.Length; i++) {
            slots[i] = Array.IndexOf(shown.options, SpiresDialog.ColorLabel(SpiresChoices.Colors[i])+"色");
            if (slots[i]>=0) available++;
        }
        if (available!=shown.options.Length || available<3) return false;
        string name = match.Groups[2].Value;
        var body = ActionPanel(name + " · 轮抓选色", 1000, 406);
        PreviewCard(body, name=="上城帕兰诺" ? "CNS/65" : "CN2/45", -368, -36, 198);
        ReplayWidgets.Label(body, $"为 {match.Groups[1].Value} 号位选择一种颜色", 20, 53, 494, 50, 27)
            .color = MenuVisualTheme.MainAccent;
        string role = available==5 ? "右邻" : available==4 ? "本人" : "左邻";
        ReplayWidgets.Label(body, $"{role}  {6-available} / 3", 358, 53, 186, 50, 22, TextAnchor.MiddleRight)
            .color = MenuVisualTheme.Silver;
        for (int i=0; i<slots.Length; i++) {
            int answer = slots[i];
            var button = SpiresDialog.ColorButton(body, i, 113+(i-2)*138, -62, ()=>SubmitDecision(answer));
            MenuVisualTheme.StyleDeckTool(button);
            if (answer>=0) continue;
            button.interactable = false;
            button.GetComponentInChildren<Text>().text = SpiresDialog.ColorLabel(SpiresChoices.Colors[i])+" · 已选";
            button.gameObject.AddComponent<CanvasGroup>().alpha = .55f;
        }
        return true;
    }

    private void UpdateRemovalButtons()
    {
        bool picking=!showPool && !shown.waiting && !shown.finished && shown.decidingSeat==0 && !IsOpenDraft;
        bool up=picking && shown.canRemoveFaceUp, down=picking && shown.canRemoveFaceDown;
        if (up && removeUp==null)
            removeUp=ActionButton(panel,"正面移出",500,-427,196,()=>RemoveSelected(DraftRemoval.FaceUp));
        if (down && removeDown==null)
            removeDown=ActionButton(panel,"背面移出",500,-427,196,()=>RemoveSelected(DraftRemoval.FaceDown));
        bool enabled=selected.Count>0 && !submitted && !pausedForPartner && !actionsOpen &&
            motion==PackMotion.Still && !markedRemovals.ContainsKey(selected[selected.Count-1]);
        if (removeUp!=null) {
            removeUp.gameObject.SetActive(up);
            removeUp.interactable=enabled;
        }
        if (removeDown!=null) {
            removeDown.gameObject.SetActive(down);
            ((RectTransform)removeDown.transform).anchoredPosition=new Vector2(up ? 282 : 500,-427);
            removeDown.interactable=enabled;
        }
        if (up || down) {
            detailHint.gameObject.SetActive(false);
            if (pager.gameObject.activeSelf) pager.anchoredPosition=new Vector2(-144,-427);
        }
        footerHint.gameObject.SetActive(!((up || down) && pager.gameObject.activeSelf));
    }

    private void RemoveSelected(DraftRemoval mode)
    {
        if (selected.Count==0 || submitted || shown.waiting || actionsOpen || showPool || motion!=PackMotion.Still ||
            partnerConnected?.Invoke()==false || !(mode==DraftRemoval.FaceUp ? shown.canRemoveFaceUp : shown.canRemoveFaceDown)) return;
        int slot=selected[selected.Count-1];
        if (markedRemovals.ContainsKey(slot)) return;
        markedRemovals[slot]=mode;
        if (selected.Count==RequiredCount) Confirm();
        else {
            PreviewSelection();
            Controls();
        }
    }

    // Random or extra picks without a selectable slot still need a decision.
    private bool DrawRemovalDecision()
    {
        var match=Regex.Match(shown.question ?? "",@"^(掠食原心|齿轮碾磨兽|移出轮抓) · 如何处理「([^「」]+/[^「」]+)」？$");
        if (!match.Success || shown.options.Length is <2 or >3) return false;
        string key=match.Groups[2].Value;
        var card=DeckRepository.ResolveCard(SealedPool.Entry(key),CardDatabaseRepository.LoadAll());
        if (card==null) return false;
        var body=ActionPanel(match.Groups[1].Value,976,536);
        PreviewCard(body,key,-305,-34,288);
        TradeText(body,GamePreferences.CardName(card),160,136,578,32,MenuVisualTheme.MainAccent,TextAnchor.MiddleLeft);
        TradeText(body,"移出的牌不会进入你的牌池。",160,82,578,23,MenuVisualTheme.Paper,TextAnchor.MiddleLeft);
        ReplayWidgets.Panel(body,"Divider",160,40,578,1,MenuVisualTheme.Etching).GetComponent<Image>().raycastTarget=false;
        for (int i=1;i<shown.options.Length;i++) {
            int choice=i;
            bool faceUp=shown.options[i].StartsWith("掠食原心");
            bool single=shown.options.Length==2;
            string effect=faceUp ? card.HasType(CardType.Creature) ?
                "获得此牌上符合条件的关键词异能。" :
                "这不是生物牌，无法提供异能。" : "进场时多一个 +1/+1 指示物。";
            float y=single ? -42 : -16-(i-1)*106;
            string source=faceUp ? "掠食原心" : "齿轮碾磨兽";
            TradeText(body,single ? faceUp ? "可继承的异能" : "额外指示物" : source,68,y+30,394,24,MenuVisualTheme.MainAccent,TextAnchor.MiddleLeft);
            var hint=TradeText(body,effect,68,y-18,394,20,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
            hint.rectTransform.sizeDelta=new Vector2(394,68);
            hint.alignment=TextAnchor.UpperLeft;
            ActionButton(body,faceUp ? "正面移出" : "背面移出",362,y,174,()=>SubmitDecision(choice));
        }
        ActionButton(body,"保留在牌池",362,-202,174,()=>SubmitDecision(0),true);
        return true;
    }

    private void DrawBoosterChoice()
    {
        var body=ActionPanel(shown.question,1200,720);
        var search=ReplayWidgets.Input(body,"",-198,237,744);
        search.placeholder=ReplayWidgets.Label(search.transform,"搜索系列名称或代码",0,0,720,46,22);
        search.placeholder.color=MenuVisualTheme.Silver;
        var count=ReplayWidgets.Label(body,"",306,237,190,50,22,TextAnchor.MiddleRight);
        count.color=MenuVisualTheme.Silver;
        var clear=ActionButton(body,"清空",498,237,144,()=>search.text="");
        ActionButton(body,shown.options[0],408,-302,324,()=>SubmitDecision(0));
        const int capacity=14;
        var matches=new System.Collections.Generic.List<int>();
        RectTransform results=null;
        void Refresh()
        {
            if (results!=null) { results.gameObject.SetActive(false); Destroy(results.gameObject); }
            results=ReplayWidgets.Rect(body,"Editions",0,0,1200,720);
            if (matches.Count==0)
                ReplayWidgets.Label(results,"没有匹配的系列",0,-20,1020,58,26,TextAnchor.MiddleCenter);
            int first=actionPage*capacity;
            for (int i=0;i<capacity && first+i<matches.Count;i++) {
                // Answers are indices into the original server options, even on a filtered page.
                int index=matches[first+i];
                ActionButton(results,shown.options[index],i%2==0 ? -290 : 290,164-62*(i/2),560,
                    ()=>SubmitDecision(index));
            }
            DrawActionPager(results,matches.Count,capacity,-361,-302,Refresh);
        }
        void Filter(string value)
        {
            string term=value.Trim();
            actionPage=0;
            matches.Clear();
            for (int i=1;i<shown.options.Length;i++)
                if (shown.options[i].IndexOf(term,StringComparison.OrdinalIgnoreCase)>=0) matches.Add(i);
            count.text=$"{matches.Count} 个系列";
            clear.interactable=value.Length!=0;
            Refresh();
        }
        search.onValueChanged.AddListener(Filter);
        Filter("");
    }

    private void DrawDecision()
    {
        int count=shown.options.Length;
        bool hasArt=shown.optionKeys?.Length>0;
        if (!hasArt && count>1 && shown.options[0]=="不加包") { DrawBoosterChoice(); return; }
        if (!hasArt && (DrawColorDecision() || DrawRemovalDecision())) return;
        if (!hasArt && count<=3) {
            string question = LocalizeDraft(shown.question);
            int separator = question.IndexOf(" · ", StringComparison.Ordinal);
            string title = separator>0 ? question.Substring(0,separator) : "轮抓异能";
            string prompt = separator>0 ? question.Substring(separator+3) : question;
            float width = count==3 ? 994 : 832;
            var sheet = ActionPanel(title, width, 274);
            var text = ReplayWidgets.Label(sheet,prompt,0,7,width-76,94,26,TextAnchor.MiddleCenter);
            text.resizeTextForBestFit=true; text.resizeTextMinSize=18; text.resizeTextMaxSize=26;
            float step = (width-56)/count;
            for (int i=0;i<count;i++) {
                int index=i;
                ActionButton(sheet,LocalizeDraft(shown.options[i]),(i-(count-1)*.5f)*step,-75,
                    count==1 ? 256 : step-18,()=>SubmitDecision(index),count==1 || count==2 && i==1);
            }
            return;
        }
        bool longList=!hasArt && count>OptionRows;
        var body=ActionPanel(shown.question,hasArt ? shown.optionKeys.Length==1 ? 720 : 1060 : longList ? 1200 : 820,
            hasArt || longList ? 720 : 122+64*count);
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
                ActionButton(body,LocalizeDraft(shown.options[i]),0,32*(count-1)-36-64*i,746,()=>SubmitDecision(index));
            }
            return;
        }
        // A read-only booster has many faces but only one legal answer. A
        // mandatory card choice (Agent) starts at slot zero, unlike a trade.
        int faces=shown.optionKeys.Length;
        bool readOnly=count==1;
        bool optional=!readOnly && string.IsNullOrEmpty(shown.optionKeys[0]);
        int start=(optional ? 1 : 0)+actionPage*OptionRows;
        int previewSlot=pendingOption>=start && pendingOption<faces ? pendingOption : start;
        if (previewSlot<faces && !string.IsNullOrEmpty(shown.optionKeys[previewSlot]))
            PreviewCard(body,shown.optionKeys[previewSlot],faces>1 ? 313 : 0,2,350);
        if (faces==1) {
            ActionButton(body,shown.question.StartsWith("高塔幻象") ? "确认猜牌" : LocalizeDraft(shown.options[0]),
                0,-303,252,()=>SubmitDecision(0),true);
            return;
        }
        for (int i=start;i<faces && i<start+OptionRows;i++) {
            int index=i;
            string caption=readOnly ? $"「{shown.optionKeys[i]}」" : shown.options[i];
            bool active = readOnly ? i==previewSlot : i==pendingOption;
            ActionButton(body,(active && !readOnly ? "✓  " : "")+LocalizeDraft(caption),-193,216-61*(i-start),598,()=>{
                pendingOption=index;
                if (!readOnly) PreviewSelection();
                DrawActionLayer();
            },active);
        }
        DrawActionPager(body,faces-(optional ? 1 : 0),OptionRows,-267,-302);
        if (readOnly) ActionButton(body,shown.options[0],301,-302,266,()=>SubmitDecision(0),true);
        else {
            if (optional) ActionButton(body,shown.options[0],180,-302,178,()=>SubmitDecision(0));
            ActionButton(body,"确认选择",optional ? 395 : 301,-302,196,()=>SubmitDecision(pendingOption),true)
                .interactable=pendingOption>=(optional ? 1 : 0);
        }
    }

    private void DrawActionPager(RectTransform parent,int count,int rows,float x,float y,Action refresh=null)
    {
        if (count<=rows) return;
        int pages=(count+rows-1)/rows;
        void ChangePage(int delta)
        {
            actionPage+=delta;
            if (refresh!=null) { refresh(); return; }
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
