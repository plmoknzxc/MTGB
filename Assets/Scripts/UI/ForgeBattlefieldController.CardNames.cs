using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class ForgeBattlefieldController
{
    private sealed class NameFace { public CardDefinition card; public int face; }
    private sealed class NameEntry { public int index; public string canonical,localized; public NameFace face; }
    private Dictionary<string,NameFace> nameFaces;
    private NameEntry[] nameEntries=Array.Empty<NameEntry>(), filteredNames=Array.Empty<NameEntry>();
    private long nameRequest;
    private int nameLanguageRevision=-1,namePage,nameSelection=-1;
    private string nameQuery="";

    // Build once from exact local face names. The list never loads every card image.
    private void IndexNameFaces()
    {
        if(nameFaces!=null)return;
        nameFaces=new Dictionary<string,NameFace>(StringComparer.Ordinal);
        foreach(var card in catalog.Values) {
            if(!nameFaces.ContainsKey(card.cardName))nameFaces.Add(card.cardName,new NameFace{card=card,face=0});
            if(card.features==null)continue;
            foreach(var feature in card.features)
                if(feature!=null&&!string.IsNullOrEmpty(feature.cardName)&&!nameFaces.ContainsKey(feature.cardName))
                    nameFaces.Add(feature.cardName,new NameFace{card=card,face=feature.faceIndex});
        }
    }

    private void PresentCardNameChoices(long captured)
    {
        IndexNameFaces();
        if(nameRequest!=captured||nameLanguageRevision!=GamePreferences.Revision) {
            bool newRequest=nameRequest!=captured;
            var seen=new HashSet<string>(StringComparer.Ordinal);
            var entries=new List<NameEntry>(view.request.options.Length);
            for(int i=0;i<view.request.options.Length;i++) {
                string name=view.request.options[i].cardName;
                if(string.IsNullOrEmpty(name)||!seen.Add(name))continue;
                nameFaces.TryGetValue(name,out var face);
                entries.Add(new NameEntry{index=i,canonical=name,localized=GamePreferences.CardFaceName(name),face=face});
            }
            nameEntries=entries.ToArray();
            nameRequest=captured;nameLanguageRevision=GamePreferences.Revision;
            if(newRequest){nameQuery="";namePage=0;nameSelection=-1;}
        }
        float width=Mathf.Min(920,surface.rect.width-48),height=Mathf.Min(618,surface.rect.height-48);
        float rightWidth=Mathf.Min(300,width*.38f),rightX=(width-rightWidth)/2-24;
        float listWidth=width-rightWidth-80,leftX=-width/2+24+listWidth/2;
        float listHeight=height-246,listTop=height/2-136;
        int pageSize=Mathf.Clamp(Mathf.FloorToInt(listHeight/43),1,8);
        landChoiceMenu.sizeDelta=new Vector2(width,height);landChoiceMenu.anchoredPosition=Vector2.zero;
        if(HudTheme!=null)StyleZoneSheet(landChoiceMenu);
        else landChoiceMenu.GetComponent<Image>().color=Ink;
        var title=Label(landChoiceMenu,"NameTitle",TapPaymentText("指定牌名","Name a card","カード名を指定"),new Vector2(0,height/2-29),new Vector2(width-48,50),25,HudText);
        MenuTypography.Use(title,MenuTypography.Face.Heading);title.alignment=TextAnchor.MiddleLeft;
        title.raycastTarget=false;
        var inputRoot=Panel(landChoiceMenu,"NameSearch",new Vector2(leftX,height/2-96),new Vector2(listWidth,44),HudRaised);
        var searchText=Label(inputRoot,"Text",nameQuery,Vector2.zero,new Vector2(listWidth-18,36),18,Paper);
        searchText.supportRichText=false;searchText.alignment=TextAnchor.MiddleLeft;
        var placeholder=Label(inputRoot,"Placeholder",TapPaymentText("搜索牌名","Search card names","カード名を検索"),Vector2.zero,new Vector2(listWidth-18,36),18,new Color(.5f,.58f,.65f));
        placeholder.alignment=TextAnchor.MiddleLeft;placeholder.supportRichText=false;
        var input=inputRoot.gameObject.AddComponent<InputField>();input.textComponent=searchText;input.placeholder=placeholder;
        input.lineType=InputField.LineType.SingleLine;input.characterLimit=120;input.SetTextWithoutNotify(nameQuery);input.interactable=canAct&&!submitted;
        if(HudTheme!=null)MenuVisualTheme.StyleSearchInput(input);
        var rows=Rect(landChoiceMenu,"NameRows",new Vector2(leftX,listTop-listHeight/2),new Vector2(listWidth,listHeight));
        var status=Label(landChoiceMenu,"NamePage", "",new Vector2(leftX,-height/2+90),new Vector2(listWidth-114,34),16,HudMuted);
        var divider=Panel(landChoiceMenu,"ColumnRule",new Vector2(rightX-rightWidth/2-16,-3),new Vector2(1,height-154),HudRule);
        divider.GetComponent<Image>().raycastTarget=false;
        float artHeight=Mathf.Min(height-242,rightWidth*1.4f);
        var preview=Panel(landChoiceMenu,"NamePreview",new Vector2(rightX,0),new Vector2(artHeight/1.4f,artHeight),Ink);
        preview.GetComponent<Image>().preserveAspect=true;
        var previewName=Label(landChoiceMenu,"NamePreviewTitle","",new Vector2(rightX,(height/2-58+artHeight/2)/2),new Vector2(rightWidth,height/2-62-artHeight/2),19,HudText);previewName.supportRichText=false;
        NameEntry displayed=null;
        var inspect=Button(landChoiceMenu,"InspectChoice",TapPaymentText("查看详情","View details","詳細を見る"),
            new Vector2(rightX,-height/2+90),new Vector2(Mathf.Min(168,rightWidth),36),()=>{
                var entry=displayed;
                if(entry?.face==null)return;
                var card=entry.face.card;
                var face=card.features?.FirstOrDefault(f=>f.cardName==entry.canonical);
                InspectWindowCard(landChoiceMenu,new ForgeCardView{name=entry.canonical,printingKey=card.PrintingKey,
                    backFace=entry.face.face==1,currentRules=face?.description??card.description,
                    manaCost=face?.manaCost??card.manaCost,creature=((face?.cardTypes??card.cardTypes)&CardType.Creature)!=0,
                    power=face?.attack??card.attack,toughness=face?.defence??card.defence});
            },Ink);
        if(HudTheme!=null)StyleZoneButton(inspect);
        var missing=Label(preview,"MissingArt","",Vector2.zero,new Vector2(230,100),18,Paper);missing.raycastTarget=false;
        var confirm=Button(landChoiceMenu,"NameConfirm",TapPaymentText("确认牌名","Confirm name","名前を確定"),new Vector2(width/2-116,-height/2+34),new Vector2(184,42),()=>Choose(nameSelection,captured),HudSelected);
        if(HudTheme!=null)StyleZoneButton(confirm,true);
        Button previous=null,next=null;
        Action<NameEntry> showPreview=entry=>{
            displayed=entry;
            confirm.interactable=entry!=null&&entry.index==nameSelection&&canAct&&!submitted&&!view.request.options[entry.index].disabled;
            previewName.text=entry?.localized??"";
            inspect.interactable=entry?.face!=null&&canAct&&!submitted;
            Sprite sprite=null;
            if(entry?.face!=null)CardImageLibrary.TryLoadFullCard(entry.face.card,entry.face.face,out sprite);
            preview.GetComponent<Image>().sprite=sprite;preview.GetComponent<Image>().color=sprite==null?Ink:Color.white;
            preview.gameObject.SetActive(entry!=null);
            missing.text=entry!=null&&sprite==null?TapPaymentText("暂无卡图","No card image","カード画像なし"):"";
            inspect.gameObject.SetActive(entry!=null);
        };
        Action render=null;
        render=()=>{
            Clear(rows);
            int pagesCount=Math.Max(1,(filteredNames.Length+pageSize-1)/pageSize);namePage=Mathf.Clamp(namePage,0,pagesCount-1);
            var visible=new ArraySegment<NameEntry>(filteredNames,namePage*pageSize,Math.Min(pageSize,filteredNames.Length-namePage*pageSize));
            for(int row=0;row<visible.Count;row++) {
                var entry=visible[row];
                bool selected=nameSelection==entry.index;
                float rowHeight=listHeight/pageSize;
                var button=Button(rows,"NameOption_"+entry.index,"",new Vector2(0,listHeight/2-(row+.5f)*rowHeight),new Vector2(listWidth,rowHeight-2),()=>{nameSelection=entry.index;render();},
                    selected?HudSelected:Color.Lerp(HudInk,HudRaised,row%2==0?.68f:.38f));
                if(selected)Panel((RectTransform)button.transform,"Selection",new Vector2(-listWidth/2+2,0),new Vector2(4,rowHeight-2),HudAccent).GetComponent<Image>().raycastTarget=false;
                button.interactable=canAct&&!submitted&&!view.request.options[entry.index].disabled;
                var text=button.GetComponentInChildren<Text>();text.text=entry.localized;text.color=HudText;text.rectTransform.sizeDelta=new Vector2(listWidth-28,rowHeight-4);
                PreferenceText.SetSize(text,18);text.resizeTextForBestFit=false;text.supportRichText=false;text.alignment=TextAnchor.MiddleLeft;
            }
            status.text=TapPaymentText($"{filteredNames.Length} 个牌名 · {namePage+1}/{pagesCount}",$"{filteredNames.Length} names · {namePage+1}/{pagesCount}",$"{filteredNames.Length} 件・{namePage+1}/{pagesCount}");
            previous.interactable=canAct&&!submitted&&namePage>0;next.interactable=canAct&&!submitted&&namePage+1<pagesCount;
            if(visible.Count==0)Label(rows,"Empty",TapPaymentText("没有匹配的牌名","No matching card names","該当するカード名はありません"),new Vector2(0,listHeight/2-24),new Vector2(listWidth,42),18,HudMuted);
            var selectedEntry=visible.FirstOrDefault(e=>e.index==nameSelection);
            showPreview(selectedEntry??(visible.Count>0?visible[0]:null));
        };
        Action filter=()=>{
            string term=nameQuery.Trim();
            filteredNames=term.Length==0?nameEntries:nameEntries.Where(e=>e.canonical.IndexOf(term,StringComparison.OrdinalIgnoreCase)>=0||e.localized.IndexOf(term,StringComparison.OrdinalIgnoreCase)>=0)
                .OrderBy(e=>string.Equals(e.canonical,term,StringComparison.OrdinalIgnoreCase)||string.Equals(e.localized,term,StringComparison.OrdinalIgnoreCase)?0:
                    e.canonical.StartsWith(term,StringComparison.OrdinalIgnoreCase)||e.localized.StartsWith(term,StringComparison.OrdinalIgnoreCase)?1:2).ToArray();
            if(nameSelection>=0 && !filteredNames.Any(e=>e.index==nameSelection))nameSelection=-1;
            render();
        };
        previous=Button(landChoiceMenu,"NamePrevious","‹",new Vector2(leftX-listWidth/2+24,-height/2+90),new Vector2(46,34),()=>{nameSelection=-1;namePage--;render();},Ink);
        next=Button(landChoiceMenu,"NameNext","›",new Vector2(leftX+listWidth/2-24,-height/2+90),new Vector2(46,34),()=>{nameSelection=-1;namePage++;render();},Ink);
        input.onValueChanged.AddListener(value=>{nameQuery=value;namePage=0;filter();});
        int cancel=OptionIndex("cancel");
        if(cancel>=0) {
            var cancelButton=Button(landChoiceMenu,"NameCancel",TapPaymentText("取消","Cancel","キャンセル"),new Vector2(-width/2+94,-height/2+34),new Vector2(140,42),()=>Choose(cancel,captured),Ink);
            if(HudTheme!=null)StyleZoneButton(cancelButton);
            cancelButton.interactable=canAct&&!submitted&&!view.request.options[cancel].disabled;
        }
        if(HudTheme!=null){StyleZoneButton(previous);StyleZoneButton(next);}
        filter();landChoiceMenu.gameObject.SetActive(true);landChoiceMenu.SetAsLastSibling();
    }
}
