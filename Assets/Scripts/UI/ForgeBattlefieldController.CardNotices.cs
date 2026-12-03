using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class ForgeBattlefieldController
{
    private readonly List<ForgeNotice> cardNoticePages=new();
    private RectTransform cardNoticeWindow;
    private int cardNoticePage;
    private string cardNoticeLayout;
    private static bool IsCardNotice(ForgeNotice notice)=>notice.kind=="card-reveal";
    private static bool IsHistoryOnlyNotice(ForgeNotice notice)=>notice.kind is "cast" or "copy" or "card-move";
    private void ResetCardNotices()
    {
        if(cardNoticeWindow!=null){cardNoticeWindow.gameObject.SetActive(false);Destroy(cardNoticeWindow.gameObject);}
        cardNoticeWindow=null;cardNoticePages.Clear();cardNoticePage=0;cardNoticeLayout=null;
    }
    private static string NoticeZone(string zone)=>zone switch {
        "Library"=>TapPaymentText("牌库","library","ライブラリー"),"Hand"=>TapPaymentText("手牌","hand","手札"),
        "Graveyard"=>TapPaymentText("坟墓场","graveyard","墓地"),"Exile"=>TapPaymentText("放逐区","exile","追放領域"),
        "Battlefield"=>TapPaymentText("战场","battlefield","戦場"),"Stack"=>TapPaymentText("堆叠","stack","スタック"),
        "PlanarDeck"=>TapPaymentText("时空套牌","planar deck","次元デッキ"),
        "Command"=>TapPaymentText("统帅区","command zone","統率領域"),"Sideboard"=>TapPaymentText("备牌","sideboard","サイドボード"),
        _=>TapPaymentText("原区域","its previous zone","元の領域")
    };
    private string CardNoticeDescription(ForgeNotice notice)
    {
        string source=notice.sourceCard?.faceDown==false?GamePreferences.CardFaceName(notice.sourceCard.name):null;
        string reason=notice.reason=="cost"?TapPaymentText("支付费用","paying a cost","コストの支払い"):
            notice.reason=="effect"?TapPaymentText("效果结算","an effect resolving","効果の解決"):TapPaymentText("规则处理","a game action","ゲームの処理");
        string cause=string.IsNullOrEmpty(source)?reason:TapPaymentText($"因《{source}》{reason}",$"{source}: {reason}",$"「{source}」：{reason}");
        var zones=(notice.cards??Array.Empty<ForgeCardView>()).Select(c=>c.zone)
            .Where(z=>!string.IsNullOrEmpty(z)).Distinct().Select(NoticeZone).Distinct().ToArray();
        return zones.Length==0?cause:cause+" · "+string.Join("、",zones);
    }

    private void PresentCardNotices(ForgeNotice[] notes)
    {
        foreach(var note in notes.Where(IsCardNotice).OrderBy(n=>n.id)) {
            int index=cardNoticePages.FindIndex(p=>p.id==note.id);
            if(index<0 && note.id<=lastNoticeId)continue;
            if(canAct&&SelectionHand is ForgePlayerView hand&&hand.handCount<=10
                &&note.turn==view.turn&&note.phase==view.phase&&note.sourceCard?.id>0
                &&(view.stackItems??Array.Empty<ForgeStackItem>()).Any(s=>s.source?.id==note.sourceCard.id)
                &&note.cards is {Length:>0}&&note.cards.All(c=>c.zone=="Hand"&&VisibleHand(hand).Any(h=>h.id==c.id))){
                if(index>=0){
                    cardNoticePages.RemoveAt(index);
                    if(index<cardNoticePage || cardNoticePage==cardNoticePages.Count)cardNoticePage=Math.Max(0,cardNoticePage-1);
                }
                continue;
            }
            if(note.cards==null || note.cards.Length==0)continue;
            if(index<0)cardNoticePages.Add(note);
            else cardNoticePages[index]=note;
        }
        if(cardNoticePages.Count>0)RenderCardNotice();
        else if(cardNoticeWindow!=null)ResetCardNotices();
    }

    private static bool IsPlanarReveal(ForgeCardView card)
    {
        if(card.faceDown)return false;
        string type=card.currentType??card.originalType??"";
        return type=="Plane"||type.StartsWith("Plane ",StringComparison.Ordinal)
            ||type=="Phenomenon"||type.StartsWith("Phenomenon ",StringComparison.Ordinal);
    }

    private void RenderCardNotice()
    {
        var note=cardNoticePages[cardNoticePage];
        var cards=note.cards;
        bool paged=cardNoticePages.Count>1;
        string descriptionText=CardNoticeDescription(note);
        string key=$"{GamePreferences.Revision}/{surface.rect.size}/{note.id}/{cardNoticePage}/{cardNoticePages.Count}/{descriptionText}/"+
            string.Join("|",cards.Select(c=>c.id+":"+c.name+":"+c.printingKey+":"+c.faceDown));
        if(key==cardNoticeLayout)return;
        cardNoticeLayout=key;
        if(cardNoticeWindow==null){
            cardNoticeWindow=Panel(surface,"RevealedCards",Vector2.zero,Vector2.zero,Ink);
            SetOverlayLayer(cardNoticeWindow,ReadingLayerOffset,true);
        }else Clear(cardNoticeWindow);
        var window=cardNoticeWindow;
        bool planar=cards.All(IsPlanarReveal);
        int maxColumns=Math.Min(cards.Length,3);
        float preferredCardWidth=planar?208:144;
        float width=Mathf.Min(Mathf.Max(paged?360:285,32+maxColumns*(preferredCardWidth+12)),surface.rect.width-32);
        int columns=Mathf.Clamp(Mathf.FloorToInt((width-24)/(planar?145:110)),1,maxColumns);
        float cell=(width-24)/columns,cardWidth=Mathf.Min(preferredCardWidth,cell-12);
        float cardHeight=planar?cardWidth/1.4f:cardWidth*1.4f;
        var description=Label(window,"Description",descriptionText,Vector2.zero,new Vector2(width-40,72),17,Paper);
        description.supportRichText=false;description.raycastTarget=false;description.resizeTextForBestFit=false;PreferenceText.SetSize(description,17);
        float descriptionHeight=Mathf.Max(32,description.preferredHeight+8);
        float nameHeight=Mathf.Ceil(32*GamePreferences.TextScale),rowHeight=cardHeight+nameHeight+12;
        float gridHeight=Mathf.Ceil(cards.Length/(float)columns)*rowHeight+4;
        float fixedHeight=67+descriptionHeight;
        float height=Mathf.Min(fixedHeight+gridHeight,Mathf.Min(640,surface.rect.height-48));
        window.sizeDelta=new Vector2(width,height);
        var pos=window.anchoredPosition;
        window.anchoredPosition=new Vector2(Mathf.Clamp(pos.x,surface.rect.xMin+width*.5f,surface.rect.xMax-width*.5f),Mathf.Clamp(pos.y,surface.rect.yMin+height*.5f,surface.rect.yMax-height*.5f));
        StyleHudSurface(window,HudInk,HudEdge);
        var header=Panel(window,"Header",new Vector2(0,height*.5f-25),new Vector2(width-8,42),HudRaised);
        if(HudTheme!=null)DuelSurface(header,BattlefieldHudGraphic.Surface.JournalHeader,HudAccent);
        header.GetComponent<Image>().raycastTarget=true;
        header.gameObject.AddComponent<ForgeCardNoticeDrag>().Window=window;
        float titleWidth=width-(paged?207:80);
        var title=Label(header,"Title",TapPaymentText("展示卡牌","Revealed cards","公開されたカード"),new Vector2(-width*.5f+18+titleWidth*.5f,0),new Vector2(titleWidth,40),21,Paper);
        title.alignment=TextAnchor.MiddleLeft;title.raycastTarget=false;
        MenuTypography.Use(title,MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(title);
        float right=width*.5f-11;
        if(paged){
            var pager=Panel(header,"PagerTrack",new Vector2(right-113,0),new Vector2(130,32),HudInk);
            var track=pager.GetComponent<Image>();track.sprite=IntegratedUiUtility.SlicedRoundedRect(6);
            track.type=Image.Type.Sliced;track.raycastTarget=false;
        }
        void Icon(string name,StackControlIcon.Kind kind,float x,Action click,bool enabled){
            var button=Button(header,name,"",new Vector2(x,0),new Vector2(38,34),click,HudRaised);
            var glyph=Rect(button.transform,"Icon",Vector2.zero,new Vector2(24,24)).gameObject.AddComponent<StackControlIcon>();
            glyph.SetKind(kind);glyph.SmoothEdges=true;glyph.raycastTarget=false;
            if(kind==StackControlIcon.Kind.Close && HudTheme!=null)StyleBattleIcon(button);
            else {
                if(button.TryGetComponent<Outline>(out var rim))rim.enabled=false;
                button.image.sprite=IntegratedUiUtility.SlicedRoundedRect(5);
                button.image.type=Image.Type.Sliced;button.image.color=Color.white;
                var tint=ColorBlock.defaultColorBlock;
                tint.normalColor=tint.disabledColor=Color.clear;
                tint.highlightedColor=tint.selectedColor=HudRaised;tint.pressedColor=HudSelected;
                button.targetGraphic=button.image;button.colors=tint;
                button.image.CrossFadeColor(enabled?tint.normalColor:tint.disabledColor,0,true,true);
            }
            button.interactable=enabled;
            glyph.color=enabled?HudText:Color.Lerp(HudRaised,HudText,.4f);
        }
        if(paged){
            Icon("Previous",StackControlIcon.Kind.Left,right-159,()=>{cardNoticePage--;RenderCardNotice();},cardNoticePage>0);
            var page=Label(header,"Page",$"{cardNoticePage+1} / {cardNoticePages.Count}",new Vector2(right-113,0),new Vector2(53,34),15,Paper);
            page.raycastTarget=false;MenuTypography.OutlineOnArt(page);
            Icon("Next",StackControlIcon.Kind.Right,right-67,()=>{cardNoticePage++;RenderCardNotice();},cardNoticePage+1<cardNoticePages.Count);
        }
        Icon("Close",StackControlIcon.Kind.Close,right-19,ResetCardNotices,true);
        description.alignment=TextAnchor.MiddleLeft;
        description.color=HudText;
        description.rectTransform.sizeDelta=new Vector2(width-40,descriptionHeight);
        description.rectTransform.anchoredPosition=new Vector2(0,height*.5f-48-descriptionHeight*.5f);
        float areaHeight=height-fixedHeight;
        var content=Scroll(window,"Cards",new Vector2(0,height*.5f-55-descriptionHeight-areaHeight*.5f),new Vector2(width-24,areaHeight));
        content.sizeDelta=new Vector2(width-24,Mathf.Max(areaHeight,gridHeight));
        for(int i=0;i<cards.Length;i++){
            var card=cards[i];
            float x=(i%columns+.5f-columns*.5f)*cell,top=-(i/columns)*rowHeight-4;
            var art=Panel(content,"Card_"+card.id,new Vector2(x,top-cardHeight*.5f),new Vector2(cardWidth,cardHeight),HudInk);
            art.anchorMin=art.anchorMax=new Vector2(.5f,1);
            TryBattlefieldArt(card,out var sprite);
            var image=art.GetComponent<Image>();image.sprite=sprite;image.preserveAspect=true;image.color=sprite==null?HudRaised:Color.white;
            if(planar&&sprite!=null&&sprite.rect.height>sprite.rect.width){
                art.sizeDelta=new Vector2(cardHeight,cardWidth);art.localRotation=Quaternion.Euler(0,0,-90);
            }
            bool component=!planar&&PresentComponentFace(art,card);
            if(sprite==null&&!component){
                var fallback=Label(art,"MissingArt",TapPaymentText("暂无卡图","Art unavailable","画像なし"),Vector2.zero,art.rect.size,15,Paper);
                fallback.raycastTarget=false;
            }
            var name=Label(content,"Name_"+card.id,card.faceDown?TapPaymentText("面朝下的牌","Face-down card","裏向きのカード"):GamePreferences.CardFaceName(card.name),
                new Vector2(x,top-cardHeight-nameHeight*.5f-3),new Vector2(cell-8,nameHeight),16,Paper);
            name.rectTransform.anchorMin=name.rectTransform.anchorMax=new Vector2(.5f,1);name.alignment=TextAnchor.UpperCenter;name.raycastTarget=false;
            foreach(var graphic in art.GetComponentsInChildren<Graphic>())graphic.raycastTarget=false;
            if(!card.faceDown){
                var hit=Panel(content,"Inspect_"+card.id, new Vector2(x,top-(cardHeight+nameHeight)*.5f),
                    new Vector2(cardWidth,cardHeight+nameHeight),Color.clear);
                hit.anchorMin=hit.anchorMax=new Vector2(.5f,1);
                var inspect=hit.gameObject.AddComponent<Button>();
                inspect.targetGraphic=hit.GetComponent<Image>();inspect.targetGraphic.raycastTarget=true;
                inspect.transition=Selectable.Transition.None;
                inspect.onClick.AddListener(()=>{
                    if(IsPlanarReveal(card)&&Array.IndexOf(PlanarDeckBrowser.Names,card.name)>=0)PlanarDeckBrowser.Show(window,card.name);
                    else InspectIntegratedCore(card,true);
                });
            }
        }
    }
}
