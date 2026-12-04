using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

internal sealed partial class RogueCampaignPanel
{
    private RectTransform management;
    private string managementKey;
    private bool landTab;
    private bool StartingDeck => page?.layout=="startingDeck";
    private bool DeckManagement => page?.layout=="deckEdit" || StartingDeck;
    private bool ManagementPage => DeckManagement || page?.layout=="workshop";

    private void ClearManagement()
    {
        if(management==null)return;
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
        // The worker's leave action returns to the route or roster without closing the campaign.
        ((RectTransform)guideButton.transform).anchoredPosition=new Vector2(panel.rect.width/2-90,panel.rect.height/2-38);
        search.gameObject.SetActive(DeckManagement);
        inset.gameObject.SetActive(DeckManagement);
        string kind=DeckManagement?(landTab?(StartingDeck?"commander":"land"):"main"):"device";
        int capacity=DeckManagement?8:4;
        string query=DeckManagement?search.text.Trim():"";
        var filtered=page.rows.Where(r=>r.control?.kind==kind && (query.Length==0 ||
            r.title.IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0 ||
            (r.cardName??"").IndexOf(query,StringComparison.OrdinalIgnoreCase)>=0)).ToArray();
        offset=Mathf.Clamp(offset,0,Math.Max(0,(filtered.Length-1)/capacity*capacity));
        var shown=filtered.Skip(offset).Take(capacity).ToArray();
        var leave=page.rows.First(r=>r.control.kind=="leave");
        if(DeckManagement){
            DrawDeckManagement(shown,leave);
        }else{
            DrawWorkshop(shown,leave);
        }
        float x=DeckManagement?90:435,y=DeckManagement?282:221;
        var prev=ManagementButton(management,"‹",x-66,y,46,()=>{offset-=capacity;DrawRows();});
        var forward=ManagementButton(management,"›",x+66,y,46,()=>{offset+=capacity;DrawRows();});
        SetActionAvailable(prev,offset>0);
        SetActionAvailable(forward,offset+capacity<filtered.Length);
        ReplayWidgets.Label(management,$"{offset/capacity+1} / {Math.Max(1,(filtered.Length+capacity-1)/capacity)}",x,y,81,44,19,TextAnchor.MiddleCenter);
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

    private void DrawDeckManagement(RogueRow[] shown,RogueRow leave)
    {
        ((RectTransform)search.transform).anchoredPosition=new Vector2(-203,282);
        ((RectTransform)search.transform).sizeDelta=new Vector2(334,50);
        search.textComponent.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,312);
        search.placeholder.rectTransform.SetSizeWithCurrentAnchors(RectTransform.Axis.Horizontal,310);
        ManagementButton(management,"主牌",-603,282,128,()=>SetLandTab(false),!landTab);
        ManagementButton(management,StartingDeck?"主将":"基本地",-461,282,136,()=>SetLandTab(true),landTab);
        inset.anchoredPosition=new Vector2(462,-8);
        inset.sizeDelta=new Vector2(432,544);
        var inspected=shown.FirstOrDefault(r=>r.control.key==managementKey);
        var preview=inspected??shown.FirstOrDefault();
        ShowDetail(preview);
        for(int i=0;i<shown.Length;i++){
            var row=shown[i];
            bool picked=row==inspected;
            float x=-564+i%4*224, y=98-i/4*254;
            var tile=ReplayWidgets.Panel(management,"DeckCard",x,y,212,242,picked?Color.Lerp(MenuVisualTheme.Recess,MenuVisualTheme.MainAccent,.16f):MenuVisualTheme.Recess);
            var button=tile.gameObject.AddComponent<Button>();
            button.targetGraphic=tile.GetComponent<Image>();
            button.onClick.AddListener(()=>{managementKey=row.control.key;DrawRows();});
            var card=FindPreview(row);
            if(CardImageLibrary.TryLoadThumbnail(card,out var art)){
                var image=ReplayWidgets.Rect(tile,"Card",0,15,148,199).gameObject.AddComponent<Image>();
                image.sprite=art;image.preserveAspect=true;image.raycastTarget=false;
                var caption=ReplayWidgets.Label(tile,row.title,0,-99,181,35,18,TextAnchor.MiddleCenter);
                caption.resizeTextForBestFit=true;caption.resizeTextMinSize=14;caption.resizeTextMaxSize=18;
            }else DrawCardSummary(tile,row,188);
            if(row.control.count>1 || (landTab && !StartingDeck && row.control.count>0)){
                var badge=ReplayWidgets.Panel(tile,"Count",-78,101,50,28,MenuVisualTheme.Ink);
                ReplayWidgets.Label(badge,"×"+row.control.count,0,0,50,28,16,TextAnchor.MiddleCenter);
            }
            if(picked)MenuVisualTheme.DialogRim(tile,"Selection",0,3,MenuVisualTheme.MainAccent);
        }
        if(shown.Length==0)ReplayWidgets.Label(management,"没有符合条件的牌",-268,0,540,60,23,TextAnchor.MiddleCenter);
        ReplayWidgets.Panel(management,"FooterRule",0,-303,1340,2,MenuVisualTheme.Etching);
        var balance=ReplayWidgets.Label(management,page.body,-430,-351,478,46,20);
        balance.color=MenuVisualTheme.MainAccent;
        if(StartingDeck){
            CommandButton(management,leave,leave.title,559,-345,156);
            return;
        }
        CommandButton(management,page.rows.First(r=>r.control.kind=="undo"),"撤销调整",-51,-351,158);
        CommandButton(management,leave,leave.title,552,-351,186);
        if(inspected==null)return;
        string label=landTab?"添加一张基本地":preview?.control.cost==0?"移除一张 · 免费":$"移除一张 · {preview?.control.cost} 点";
        if(inspected.disabled)label="移除点数不足";
        CommandButton(management,inspected,label,310,-351,246,true);
    }

    private void SetLandTab(bool lands)
    {
        if(landTab==lands)return;
        landTab=lands;offset=0;managementKey=null;
        search.SetTextWithoutNotify("");DrawRows();
    }

    private void DrawWorkshop(RogueRow[] shown,RogueRow leave)
    {
        ReplayWidgets.Label(management,page.body,-168,221,754,48,23).color=MenuVisualTheme.MainAccent;
        for(int i=0;i<shown.Length;i++){
            var device=shown[i];var state=device.control;
            var tile=ReplayWidgets.Panel(management,"Device",i%2==0?-282:282,i<2?82:-120,542,184,MenuVisualTheme.Recess);
            MenuVisualTheme.DialogRim(tile,"DeviceFrame",0,state.active?3:2,state.active?MenuVisualTheme.MainAccent:MenuVisualTheme.Silver);
            var name=ReplayWidgets.Label(tile,device.title,-63,58,372,42,24);
            MenuTypography.Use(name,MenuTypography.Face.Heading);
            var rank=ReplayWidgets.Label(tile,state.count+" / "+state.limit,193,59,104,36,18,TextAnchor.MiddleRight);
            rank.color=MenuVisualTheme.MainAccent;
            var description=RulesLabel(tile,device.detail,0,9,494,60,19);
            description.alignment=TMPro.TextAlignmentOptions.MidlineLeft;
            description.enableAutoSizing=true;description.fontSizeMin=14;description.fontSizeMax=description.fontSize;
            var equip=page.rows.First(r=>r.control.kind=="equip" && r.control.key==state.key);
            CommandButton(tile,equip,equip.title,-168,-54,138);
            string cost=state.limit==0?"需扩建工坊":state.cost<0?"已达等级上限":(device.disabled?"需要 ":"升级 · ")+state.cost+" 回响";
            CommandButton(tile,device,cost,134,-54,220,true);
        }
        var expand=page.rows.First(r=>r.control.kind=="expand");
        CommandButton(management,expand,expand.title,-455,-287,185);
        var hint=ReplayWidgets.Label(management,expand.detail,-147,-287,400,62,17);
        hint.color=MenuVisualTheme.Silver;
        CommandButton(management,page.rows.First(r=>r.control.kind=="reset"),"重置装置",218,-287,155);
        CommandButton(management,leave,"返回选将",449,-287,205);
    }
}
