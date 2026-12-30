using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

internal sealed partial class RogueCampaignPanel
{
    private RectTransform management;
    private ScrollRect deckListScroll, toolListScroll;
    private float deckListOffset, toolScrollOffset;
    private string managementKey;
    private Button deckAction;
    private readonly Dictionary<string,(Image background,RectTransform rim)> deckHighlights=new(StringComparer.Ordinal);
    private bool landTab;
    private static readonly string[] CodexTabs={"守卫","首领","时空","特质"};
    private string codexTab=CodexTabs[0];
    private bool StartingDeck => page?.layout=="startingDeck";
    private const float DeckFooterY=-351, DeckButtonGap=16, DeckBackWidth=186, DeckUndoWidth=158, DeckEditWidth=246;
    private float DeckFooterRight => panel.rect.width/2-ToolMargin;
    private bool DeckManagement => page?.layout=="deckEdit" || StartingDeck;
    private bool CommanderRewardsPage => page?.layout=="commanderRewards";
    private bool CardArchivePage => page?.layout=="codex" || CommanderRewardsPage;
    private bool RecordsPage => page?.layout=="records";
    private bool ToolsPage => CardArchivePage || RecordsPage || page?.layout=="workshop";
    private bool ManagementPage => DeckManagement || ToolsPage;
    private const float ToolWidth=1240, ToolHeight=752, ToolMargin=34;
    private const float ArchiveWidth=1340;
    private const float ToolBodyWidth=ToolWidth-2*ToolMargin;
    private const float ToolToolbarOffset=112, ToolBodyOffset=150, ToolBottom=30;
    private RectTransform traitArtRim;
    private const int RecordHeadingFont=23, RecordBodyFont=26;
    private const float RecordHeadingHeight=56, RecordRowHeight=82, RecordRowStep=90;
    private const float RecordNameWidth=288, RecordResultWidth=116, RecordWinsWidth=90, RecordDateWidth=178;
    private const float RecordScrollbar=20, RecordPadding=20, RecordResumeWidth=108;
    private float RecordsWidth() => ToolWidth+(page.rows.Any(row=>row.control.kind=="resume")?RecordResumeWidth:0);
    private static Color ToolRowColor => Color.Lerp(MenuVisualTheme.Recess,MenuVisualTheme.ArchivePanel,.4f);

    private float ToolPageHeight => RecordsPage
        ? Mathf.Clamp(ToolBodyOffset+RecordHeadingHeight+ToolBottom+2*CardGridPadding+
            Mathf.Max(0,page.rows.Length-2)*RecordRowStep+RecordRowHeight,390,ToolHeight+64)
        : ToolHeight;

    private void ClearManagement()
    {
        if(management==null)return;
        deckHighlights.Clear();deckAction=null;
        if(deckListScroll!=null){
            pendingGridArt.Clear();
            deckListOffset=deckListScroll.content.anchoredPosition.y;
            deckListScroll=null;
        }
        if(toolListScroll!=null){
            toolScrollOffset=toolListScroll.content.anchoredPosition.y;
            toolListScroll=null;
        }
        management.gameObject.SetActive(false);
        Destroy(management.gameObject);
        management=null;
    }

    private void DrawManagement()
    {
        ClearManagement();
        management=ReplayWidgets.Rect(panel,"Management",0,0,panel.rect.width,panel.rect.height);
        management.gameObject.AddComponent<CanvasGroup>().interactable=!waitingForPage;
        foreach(var item in new Component[]{storyScroll,previous,next,pageNumber,list,confirm,footer,back,reroll})
            item.gameObject.SetActive(false);
        search.gameObject.SetActive(DeckManagement || CardArchivePage);
        inset.gameObject.SetActive(DeckManagement || CardArchivePage);
        var leave=page.rows.First(r=>r.control.kind=="leave");
        if(ToolsPage){
            guideButton.gameObject.SetActive(false);
            CommandButton(management,leave,leave.title,panel.sizeDelta.x/2-ToolMargin-82,panel.sizeDelta.y/2-38,164);
            if(CardArchivePage)DrawCardArchive();
            else if(RecordsPage)DrawRecords();
            else DrawWorkshop(page.rows.Where(r=>r.control?.kind=="device").ToArray());
            return;
        }
        ((RectTransform)guideButton.transform).anchoredPosition=new Vector2(panel.rect.width/2-90,panel.rect.height/2-38);
        string kind=landTab && !StartingDeck?"land":"main";
        string query=search.text.Trim();
        var filtered=page.rows.Where(r=>r.control?.kind==kind && (query.Length==0 ||
            r.title.IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0 ||
            (r.cardName??"").IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0)).ToArray();
        DrawDeckManagement(filtered,leave);
    }

    private Button ManagementButton(Transform parent,string title,float x,float y,float width,Action click,bool primary=false)
    {
        var button=ReplayWidgets.Button(parent,title,x,y,width,click,primary);
        MenuVisualTheme.StyleDeckTool(button,primary);
        return button;
    }

    private Button CommandButton(Transform parent,RogueRow row,string label,float x,float y,float width,bool primary=false)
    {
        var button=ManagementButton(parent,label,x,y,width,()=>{
            if(waitingForPage || row==null || row.disabled)return;
            int index=Array.IndexOf(page.rows,row);
            if(index<0)return;
            selected.Clear();selected.Add(index);Submit(false);
            if(waitingForPage)management.GetComponent<CanvasGroup>().interactable=false;
        },primary);
        SetActionAvailable(button,row!=null && !row.disabled);
        return button;
    }

    private void DrawDeckManagement(RogueRow[] cards,RogueRow leave)
    {
        ((RectTransform)search.transform).anchoredPosition=new Vector2(StartingDeck?-503:-203,282);
        ((RectTransform)search.transform).sizeDelta=new Vector2(334,50);
        search.textComponent.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,312);
        search.placeholder.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,310);
        if(!StartingDeck){
            ManagementButton(management,"主牌",-603,282,128,()=>SetLandTab(false),!landTab);
            ManagementButton(management,"基本地",-461,282,136,()=>SetLandTab(true),landTab);
        }
        inset.anchoredPosition=new Vector2(462,-8);
        inset.sizeDelta=new Vector2(432,544);
        var inspected=cards.FirstOrDefault(r=>r.control.key==managementKey);
        var preview=inspected??cards.FirstOrDefault();
        ShowDetail(preview);
        deckListScroll=ReplayWidgets.VerticalScroll(management,"DeckCardList",-218,-27,920,542,out var content);
        deckListScroll.viewport.GetComponent<Image>().color=Color.clear;
        deckListScroll.scrollSensitivity=72;
        const int columns=4;
        const float tileHeight=242, rowHeight=254;
        SizeCardGrid(deckListScroll,(cards.Length+columns-1)/columns,tileHeight,rowHeight,deckListOffset);
        float firstRow=content.rect.height/2-CardGridPadding-tileHeight/2;
        for(int i=0;i<cards.Length;i++){
            var row=cards[i];
            bool picked=row==inspected;
            float x=(i%columns-1.5f)*224, y=firstRow-i/columns*rowHeight;
            var tile=ReplayWidgets.Panel(content,"DeckCard",x,y,212,tileHeight,picked?Color.Lerp(MenuVisualTheme.Recess,MenuVisualTheme.MainAccent,.16f):MenuVisualTheme.Recess);
            var button=tile.gameObject.AddComponent<Button>();
            button.targetGraphic=tile.GetComponent<Image>();
            button.onClick.AddListener(()=>SelectDeckCard(row));
            var face=ReplayWidgets.Rect(tile,"Face",0,0,212,tileHeight);
            var fallback=ReplayWidgets.Rect(face,"CardSummary",0,0,200,236);
            DrawCardSummary(fallback,row,188);
            pendingGridArt.Add((tile,()=>{
                if(!CardImageLibrary.TryLoadThumbnail(FindPreview(row),out var art))return;
                fallback.gameObject.SetActive(false);
                var image=ReplayWidgets.Rect(face,"Card",0,15,148,199).gameObject.AddComponent<Image>();
                image.sprite=art;image.preserveAspect=true;image.raycastTarget=false;
                var caption=ReplayWidgets.Label(face,row.title,0,-99,181,35,18,TextAnchor.MiddleCenter);
                caption.resizeTextForBestFit=true;caption.resizeTextMinSize=14;caption.resizeTextMaxSize=18;
            }));
            if(row.control.count>1 || (landTab && !StartingDeck && row.control.count>0)){
                var badge=ReplayWidgets.Panel(tile,"Count",-78,101,50,28,MenuVisualTheme.Ink);
                ReplayWidgets.Label(badge,"×"+row.control.count,0,0,50,28,16,TextAnchor.MiddleCenter);
            }
            var rim=MenuVisualTheme.DialogRim(tile,"Selection",0,3,MenuVisualTheme.MainAccent);
            rim.gameObject.SetActive(picked);
            deckHighlights[row.control.key]=(tile.GetComponent<Image>(),rim);
        }
        if(cards.Length==0)ReplayWidgets.Label(content,"没有符合条件的牌",0,0,540,60,23,TextAnchor.MiddleCenter);
        ReplayWidgets.Panel(management,"FooterRule",0,-303,1340,2,MenuVisualTheme.Etching);
        var balance=ReplayWidgets.Label(management,page.body,-430,StartingDeck?DeckFooterY:DeckFooterY+15,478,36,22);
        balance.color=MenuVisualTheme.MainAccent;
        if(StartingDeck){
            CommandButton(management,leave,leave.title,DeckFooterRight-78,DeckFooterY,156);
            return;
        }
        ReplayWidgets.Label(management,"牌组改动自动保存",-430,DeckFooterY-18,478,29,18).color=MenuVisualTheme.Silver;
        float undoRight=DeckFooterRight-DeckBackWidth-DeckButtonGap;
        CommandButton(management,page.rows.First(r=>r.control.kind=="undo"),"撤销调整",undoRight-DeckUndoWidth/2,DeckFooterY,DeckUndoWidth);
        CommandButton(management,leave,leave.title,DeckFooterRight-DeckBackWidth/2,DeckFooterY,DeckBackWidth);
        DrawDeckAction(inspected);
    }

    private void SelectDeckCard(RogueRow card)
    {
        if(waitingForPage)return;
        if(managementKey!=null && deckHighlights.TryGetValue(managementKey,out var previous))
        {
            previous.background.color=MenuVisualTheme.Recess;
            previous.rim.gameObject.SetActive(false);
        }
        managementKey=card.control.key;
        if(deckHighlights.TryGetValue(managementKey,out var next))
        {
            next.background.color=Color.Lerp(MenuVisualTheme.Recess,MenuVisualTheme.MainAccent,.16f);
            next.rim.gameObject.SetActive(true);
        }
        ShowDetail(card);
        if(!StartingDeck)DrawDeckAction(card);
    }

    private void DrawDeckAction(RogueRow row)
    {
        if(deckAction!=null){deckAction.gameObject.SetActive(false);Destroy(deckAction.gameObject);}
        if(row==null)return;
        string label=landTab?"添加一张基本地":row.control.cost==0?"移除一张 · 免费":$"移除一张 · {row.control.cost} 点";
        if(row.disabled)label="暂时无法移出";
        float editRight=DeckFooterRight-DeckBackWidth-DeckUndoWidth-2*DeckButtonGap;
        deckAction=CommandButton(management,row,label,editRight-DeckEditWidth/2,DeckFooterY,DeckEditWidth,true);
    }

    private void SetLandTab(bool lands)
    {
        if(landTab==lands)return;
        landTab=lands;offset=0;managementKey=null;
        ResetCardListScroll();
        search.SetTextWithoutNotify("");DrawRows();
    }

    private ScrollRect ToolList(string name,float x,float top,float width,float height,out RectTransform content)
    {
        var scroll=ReplayWidgets.VerticalScroll(management,name,x,top-height/2,width,height,out content);
        scroll.scrollSensitivity=60;
        scroll.verticalScrollbarVisibility=ScrollRect.ScrollbarVisibility.AutoHide;
        MenuVisualTheme.DialogRim(scroll.transform,"ListFrame",0,1.5f,MenuVisualTheme.Etching);
        return scroll;
    }

    private void DrawWorkshop(RogueRow[] devices)
    {
        float top=panel.sizeDelta.y/2;
        float toolbarY=top-ToolToolbarOffset;
        var expand=page.rows.First(r=>r.control.kind=="expand");
        var balance=ReplayWidgets.Label(management,page.body,-407,toolbarY,358,44,23);
        balance.color=MenuVisualTheme.MainAccent;
        var level=ReplayWidgets.Label(management,expand.detail,12,toolbarY,396,40,18,TextAnchor.MiddleRight);
        level.color=MenuVisualTheme.Silver;
        CommandButton(management,expand,expand.title,313,toolbarY,178);
        CommandButton(management,page.rows.First(r=>r.control.kind=="reset"),"重置装置",501,toolbarY,170);

        float listHeight=panel.sizeDelta.y-ToolBodyOffset-ToolBottom;
        toolListScroll=ToolList("WorkshopDevices",0,top-ToolBodyOffset,ToolBodyWidth,listHeight,out var content);
        const float height=176, step=190, tileWidth=(ToolBodyWidth-52)/2;
        SizeCardGrid(toolListScroll,(devices.Length+1)/2,height,step,toolScrollOffset);
        float first=content.rect.height/2-CardGridPadding-height/2;
        for(int i=0;i<devices.Length;i++){
            var device=devices[i];var state=device.control;
            float x=-8+(i%2==0?-1:1)*(tileWidth+12)/2;
            var tile=ReplayWidgets.Panel(content,"Device",x,first-i/2*step,tileWidth,height,ToolRowColor);
            MenuVisualTheme.DialogRim(tile,"DeviceFrame",0,state.active?2.5f:1.5f,state.active?MenuVisualTheme.MainAccent:MenuVisualTheme.Etching);
            AddToolIcon(tile,StackControlIcon.Kind.Cog,-246,55,24);
            var name=ReplayWidgets.Label(tile,device.title,-65,55,310,42,23);
            MenuTypography.Use(name,MenuTypography.Face.Heading);
            name.resizeTextForBestFit=true;name.resizeTextMinSize=16;name.resizeTextMaxSize=25;
            var rank=ReplayWidgets.Label(tile,$"{(state.active?"已装备　":"")}{state.count} / {state.limit}",169,55,162,36,17,TextAnchor.MiddleRight);
            rank.color=state.active?MenuVisualTheme.MainAccent:MenuVisualTheme.Silver;
            var description=RulesLabel(tile,device.detail,0,8,tileWidth-52,54,19);
            description.alignment=TMPro.TextAlignmentOptions.MidlineLeft;
            description.enableAutoSizing=true;description.fontSizeMin=15;description.fontSizeMax=description.fontSize;
            var equip=page.rows.First(r=>r.control.kind=="equip" && r.control.key==state.key);
            CommandButton(tile,equip,equip.title,-181,-53,146);
            string cost=state.actionLabel??(state.cost<0?"已达等级上限":(device.disabled?"需要 ":"升级 · ")+state.cost+" 回响");
            CommandButton(tile,device,cost,144,-53,220,!device.disabled);
        }
    }

    private void DrawCardArchive()
    {
        const float leftWidth=476, gap=20, bodyWidth=ArchiveWidth-2*ToolMargin, rightWidth=bodyWidth-leftWidth-gap;
        const float leftX=-bodyWidth/2+leftWidth/2, rightX=bodyWidth/2-rightWidth/2;
        const float rowHeight=52, rowStep=62;
        float top=panel.sizeDelta.y/2;
        float listTop=top-ToolBodyOffset;
        float listHeight=panel.sizeDelta.y-ToolBodyOffset-ToolBottom;
        var searchRect=(RectTransform)search.transform;
        searchRect.anchoredPosition=new Vector2(leftX,top-ToolToolbarOffset);
        searchRect.sizeDelta=new Vector2(leftWidth,48);
        search.textComponent.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,leftWidth-24);
        search.placeholder.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,leftWidth-24);
        bool codex=page.layout=="codex";
        if(codex){
            const float tabGap=8;
            float width=(rightWidth-tabGap*(CodexTabs.Length-1))/CodexTabs.Length;
            for(int i=0;i<CodexTabs.Length;i++){
                string kind=CodexTabs[i];
                int total=page.rows.Count(r=>r.control.kind==kind);
                int found=page.rows.Count(r=>r.control.kind==kind && r.discovered);
                float x=rightX-rightWidth/2+width/2+i*(width+tabGap);
                ManagementButton(management,$"{kind} {found}/{total}",x,top-ToolToolbarOffset,width,()=>{
                    if(codexTab==kind)return;
                    codexTab=kind;
                    managementKey=null;
                    toolListScroll.StopMovement();
                    toolListScroll.content.anchoredPosition=Vector2.zero;
                    DrawRows();
                },codexTab==kind);
            }
        }else{
            var summary=ReplayWidgets.Label(management,page.body,rightX,top-ToolToolbarOffset,rightWidth,44,20);
            summary.color=MenuVisualTheme.MainAccent;
            summary.resizeTextForBestFit=true;summary.resizeTextMinSize=16;summary.resizeTextMaxSize=22;
        }

        string query=search.text.Trim();
        var rows=page.rows.Where(r=>r.control.kind!="leave" && (!codex || r.control.kind==codexTab) && (query.Length==0 ||
            r.title.IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0 ||
            r.control.kind.IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0 ||
            (r.cardName??"").IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0)).ToArray();
        inset.anchoredPosition=new Vector2(rightX,listTop-listHeight/2);
        inset.sizeDelta=new Vector2(rightWidth,listHeight);
        inset.gameObject.SetActive(rows.Length>0);
        toolListScroll=ToolList("ExpeditionArchiveList",leftX,listTop,leftWidth,listHeight,out var content);
        var inspected=rows.FirstOrDefault(r=>r.control.key==managementKey)??rows.FirstOrDefault();
        float scroll=toolScrollOffset;
        if(inspected!=null){
            float rowTop=CardGridPadding+Array.IndexOf(rows,inspected)*rowStep;
            float minScroll=rowTop+rowHeight-listHeight;
            if(scroll<minScroll)scroll=Mathf.Min(rowTop,Mathf.Ceil(minScroll/rowStep)*rowStep);
            if(scroll>rowTop)scroll=Mathf.Max(0,rowTop-CardGridPadding);
            managementKey=inspected.control.key;
            ShowDetail(inspected);
        }
        SizeCardGrid(toolListScroll,rows.Length,rowHeight,rowStep,scroll);
        float first=content.rect.height/2-CardGridPadding-rowHeight/2;
        RectTransform activeFrame=null;
        for(int i=0;i<rows.Length;i++){
            var row=rows[i];
            var fill=codex && row.discovered?Color.Lerp(ToolRowColor,MenuVisualTheme.MainAccent,.13f):ToolRowColor;
            var tile=ReplayWidgets.Panel(content,"ArchiveEntry",-7,first-i*rowStep,leftWidth-36,rowHeight,fill);
            if(codex && row.discovered)
                ReplayWidgets.Panel(tile,"DiscoveryMark",-(leftWidth-36)/2+3,0,4,rowHeight-12,MenuVisualTheme.MainAccent);
            var title=ReplayWidgets.Label(tile,row.title,-49,0,leftWidth-156,43,20);
            title.resizeTextForBestFit=true;title.resizeTextMinSize=15;title.resizeTextMaxSize=22;
            if(codex && !row.discovered)title.color=MenuVisualTheme.Silver;
            string status=codex?(row.discovered?"已发现":"未发现"):row.control.kind;
            var category=ReplayWidgets.Label(tile,status,leftWidth/2-78,0,92,40,16,TextAnchor.MiddleRight);
            category.color=status=="已发现"?MenuVisualTheme.MainAccent:MenuVisualTheme.Silver;
            var frame=MenuVisualTheme.DialogRim(tile,"Selection",0,2,MenuVisualTheme.MainAccent);
            frame.gameObject.SetActive(row==inspected);
            if(row==inspected)activeFrame=frame;
            var button=tile.gameObject.AddComponent<Button>();
            button.targetGraphic=tile.GetComponent<Image>();
            button.onClick.AddListener(()=>{
                if(activeFrame!=null)activeFrame.gameObject.SetActive(false);
                activeFrame=frame;activeFrame.gameObject.SetActive(true);
                managementKey=row.control.key;
                ShowDetail(row);
            });
        }
        if(rows.Length==0){
            string message=query.Length>0?"没有匹配的条目。":CommanderRewardsPage?"这位主将没有独立奖励牌。":"还没有发现条目。";
            ReplayWidgets.Label(content,message,0,listHeight/2-78,leftWidth-64,56,21,TextAnchor.MiddleCenter).color=MenuVisualTheme.Silver;
            var hint=ReplayWidgets.Panel(management,"CodexEmptyDetail",rightX,listTop-listHeight/2,rightWidth,listHeight,MenuVisualTheme.Recess);
            MenuVisualTheme.DialogRim(hint,"DetailFrame",0,1.5f,MenuVisualTheme.Etching);
            AddToolIcon(hint,StackControlIcon.Kind.Book,0,32,40);
            ReplayWidgets.Label(hint,"选中条目后可查看详情",0,-24,rightWidth-64,48,20,TextAnchor.MiddleCenter).color=MenuVisualTheme.Silver;
        }
    }

    private void DrawRecords()
    {
        float top=panel.sizeDelta.y/2;
        float listTop=top-ToolBodyOffset;
        float bodyWidth=panel.sizeDelta.x-2*ToolMargin;
        var summary=ReplayWidgets.Label(management,page.body,0,top-ToolToolbarOffset,bodyWidth,48,26);
        summary.color=MenuVisualTheme.MainAccent;
        var rows=page.rows.Where(r=>r.control.kind!="leave").ToArray();
        float header=rows.Length>0?RecordHeadingHeight:0;
        bool canResume=rows.Any(row=>row.control.kind=="resume");
        float tableWidth=bodyWidth-RecordScrollbar;
        float progressWidth=tableWidth-2*RecordPadding-RecordNameWidth-RecordResultWidth-RecordWinsWidth-RecordDateWidth-(canResume?RecordResumeWidth:0);
        if(rows.Length>0){
            var columns=ReplayWidgets.Rect(management,"RecordColumns",-RecordScrollbar/2,listTop-header/2,tableWidth,header);
            DrawCells(columns,null);
        }
        float listHeight=panel.sizeDelta.y-ToolBodyOffset-ToolBottom-header;
        toolListScroll=ToolList("ExpeditionArchiveList",0,listTop-header,bodyWidth,listHeight,out var content);
        SizeCardGrid(toolListScroll,rows.Length,RecordRowHeight,RecordRowStep,toolScrollOffset);
        float first=content.rect.height/2-CardGridPadding-RecordRowHeight/2;
        for(int i=0;i<rows.Length;i++){
            var row=rows[i];
            var tile=ReplayWidgets.Panel(content,"ArchiveEntry",0,first-i*RecordRowStep,tableWidth,RecordRowHeight,
                i%2==0?ToolRowColor:MenuVisualTheme.Recess);
            DrawCells(tile,row);
            if(row.control.kind=="resume"){
                var resume=CommandButton(tile,row,"继续",tableWidth/2-RecordPadding-44,0,88,true);
                ((RectTransform)resume.transform).sizeDelta=new Vector2(88,42);
            }
        }
        void DrawCells(RectTransform parent,RogueRow row){
            float left=-tableWidth/2+RecordPadding;
            bool heading=row==null;
            Cell(heading?"主将":row.title,RecordNameWidth);
            var result=Cell(heading?"结果":row.detail,RecordResultWidth);
            if(!heading && (row.detail=="完成" || row.control.kind=="resume"))result.color=MenuVisualTheme.MainAccent;
            Cell(heading?"进度":row.recordProgress??"—",progressWidth);
            Cell(heading?"胜场":row.recordWins??"—",RecordWinsWidth,TextAnchor.MiddleCenter);
            Cell(heading?"日期":row.recordDate??"—",RecordDateWidth,TextAnchor.MiddleRight);

            Text Cell(string value,float width,TextAnchor align=TextAnchor.MiddleLeft){
                int fontSize=heading?RecordHeadingFont:RecordBodyFont;
                var text=ReplayWidgets.Label(parent,value,left+(width-12)/2,0,width-12,heading?RecordHeadingHeight:RecordRowHeight-4,fontSize,align);
                left+=width;
                text.resizeTextForBestFit=true;
                text.resizeTextMaxSize=fontSize;text.resizeTextMinSize=22;
                if(heading)text.color=MenuVisualTheme.Silver;
                return text;
            }
        }
        if(rows.Length==0)
            ReplayWidgets.Label(content,"还没有远征记录。",0,0,bodyWidth-60,48,21,TextAnchor.MiddleCenter).color=MenuVisualTheme.Silver;
    }

    private void LayoutCodexDetail(RogueRow row,Sprite sprite,string body)
    {
        var size=inset.sizeDelta;
        float left=-size.x/2+24, top=size.y/2-22, bottom=-size.y/2+22;
        bool plane=row.control.kind=="时空";
        bool landscape=plane && sprite!=null;
        bool beside=sprite!=null && !landscape;
        float artWidth=landscape?size.x*.56f:size.x*.46f;
        float artHeight=artWidth*(landscape?.70f:string.IsNullOrEmpty(row.traitId)?1.40f:1f);
        bool rotate=landscape && sprite.rect.height>sprite.rect.width;
        artwork.rectTransform.sizeDelta=rotate?new Vector2(artHeight,artWidth):new Vector2(artWidth,artHeight);
        artwork.rectTransform.localRotation=Quaternion.Euler(0,0,rotate?-90:0);
        artwork.rectTransform.anchoredPosition=new Vector2(left+artWidth/2,landscape || !string.IsNullOrEmpty(row.traitId)?top-artHeight/2:0);
        float textLeft=sprite!=null?left+artWidth+24:left;
        float textWidth=size.x/2-24-textLeft;
        float textX=textLeft+textWidth/2;
        float titleTop=landscape?top-artHeight/2+54:top;
        detailTitle.alignment=TextAnchor.MiddleLeft;
        detailTitle.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,textWidth);
        float titleHeight=Mathf.Clamp(Mathf.Ceil(detailTitle.preferredHeight)+8,44,96);
        detailTitle.rectTransform.sizeDelta=new Vector2(textWidth,titleHeight);
        detailTitle.rectTransform.anchoredPosition=new Vector2(textX,titleTop-titleHeight/2);
        float typeTop=titleTop-titleHeight-4;
        float typeHeight=PlaceDetailType(textX,typeTop,textWidth);
        float dividerY=landscape?top-artHeight-15:typeTop-typeHeight-22;
        float rulesWidth=beside?textWidth:size.x-48;
        float rulesX=beside?textX:0;
        commanderDivider.gameObject.SetActive(true);
        commanderDivider.anchoredPosition=new Vector2(rulesX,dividerY);
        commanderDivider.sizeDelta=new Vector2(rulesWidth,2);
        rulesCaption.gameObject.SetActive(true);
        rulesCaption.text=plane?"时空异能":row.control.kind=="特质"?"特质效果":"卡牌异能";
        rulesCaption.rectTransform.anchoredPosition=new Vector2(rulesX,dividerY-24);
        rulesCaption.rectTransform.sizeDelta=new Vector2(rulesWidth,32);
        float rulesTop=dividerY-48;
        float height=rulesTop-bottom;
        var rulesRect=(RectTransform)detailScroll.transform;
        rulesRect.anchoredPosition=new Vector2(rulesX,(rulesTop+bottom)/2);
        rulesRect.sizeDelta=new Vector2(rulesWidth,height);
        detail.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,rulesWidth-24);
        Fit(detail,string.IsNullOrWhiteSpace(body)?"暂无说明。":body,Mathf.CeilToInt(height));
        detailScroll.StopMovement();
        detailScroll.verticalNormalizedPosition=1;
    }
}
