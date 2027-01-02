using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MainMenuController
{
    const int PosterMargin=30, PosterCellWidth=164, PosterCardWidth=150, PosterCardHeight=204;
    const int PosterGutter=36, RegularHeaderHeight=156, SectionHeaderHeight=56;
    const int CaptionTop=PosterCardHeight+3, SingleLineHeight=24, CaptionHeight=40, RowGap=10;
    const int RegularRowHeight=CaptionTop+SingleLineHeight+RowGap;
    static Texture2D posterPaper;
    static readonly Color32 PosterGold=new Color32(230,198,142,255);

    static int PosterColumns(int entries, int headerCards)
    {
        // Aim for a portrait sheet. Drop unused columns if the row count stays the same.
        int minimum=headerCards==0?3:headerCards+3;
        int columns=Mathf.Clamp(Mathf.CeilToInt(Mathf.Sqrt(entries*1.2f)),minimum,18);
        int rows=Mathf.Max(1,(entries+columns-1)/columns);
        return Mathf.Max(minimum,(entries+rows-1)/rows);
    }

    static int PosterRows(int entries,int columns)=>(entries+columns-1)/columns;

    static (int columns,int sideColumns) PosterSplit(int main,int side,int columns)
    {
        if(columns<5 || side<2 || side>main)return (columns,0);
        // Keep the two sections within a row of each other. Only widen to save a row.
        int best=PosterRows(main,columns)+PosterRows(side,columns);
        var layout=(columns,0);
        for(int total=columns;total<=Math.Min(18,columns+1);total++)
        {
            int right=Mathf.Clamp(Mathf.RoundToInt((float)total*side/(main+side)),2,total/2);
            int leftRows=PosterRows(main,total-right),rightRows=PosterRows(side,right);
            int rows=Math.Max(leftRows,rightRows);
            if(Math.Abs(leftRows-rightRows)>1 || rows>best || (total>columns && rows==best))continue;
            int width=2*PosterMargin+total*PosterCellWidth-14+PosterGutter;
            if(width>RegularHeaderHeight+SectionHeaderHeight+rows*RegularRowHeight-RowGap+PosterMargin)continue;
            best=rows;
            layout=(total,right);
        }
        return layout;
    }

    RectTransform CreateDeckPosterPreview(RectTransform panel,DeckDefinition deck)
    {
        var root=PosterRect(panel,"MtgbImagePreview",0,0,0,0);
        Stretch(root,0,0,0,0);
        var viewport=PosterRect(root,"PosterViewport",0,0,840,392);
        Place(viewport,new Vector2(0,-10),viewport.sizeDelta);
        viewport.gameObject.AddComponent<Image>().color=MenuVisualTheme.Ink;
        viewport.gameObject.AddComponent<RectMask2D>();
        var scroll=viewport.gameObject.AddComponent<ScrollRect>();
        scroll.viewport=viewport;scroll.horizontal=false;scroll.movementType=ScrollRect.MovementType.Clamped;scroll.scrollSensitivity=48;
        var content=PosterRect(viewport,"PosterContent",0,0,840,392);
        var sheet=PosterRect(content,"DeckSheet",0,0,840,392);
        scroll.content=content;
        var deckTitle=AddText(root,"PosterDeckName",deck.name,20,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
        deckTitle.supportRichText=false;
        deckTitle.resizeTextForBestFit=true;deckTitle.resizeTextMinSize=12;deckTitle.resizeTextMaxSize=20;
        Place(deckTitle.rectTransform,new Vector2(-250,-244),new Vector2(340,56));
        var status=AddText(root,"PosterStatus",AiText("正在生成图片…","Preparing image…","画像を生成中…"),17,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
        status.alignment=TextAnchor.MiddleRight;
        Place(status.rectTransform,new Vector2(180,-244),new Vector2(480,60));
        sheet.gameObject.SetActive(false);
        var preview=PosterRect(content,"PrintedDeck",0,0,0,0).gameObject.AddComponent<DeckPosterPreview>();
        preview.enabled=false;
        var copy=ExchangeButton(root,"CopyDeckImage",AiText("复制图片","Copy image","画像をコピー"),new Vector2(160,-293),()=>{
            try
            {
                DeckImageClipboard.Copy(preview.Encode(),(Texture2D)preview.texture);
                status.text=AiText("图片已复制到剪贴板。","Image copied to clipboard.","画像をコピーしました。");
            }
            catch(Exception e){status.text=e.Message;}
        });
        var save=ExchangeButton(root,"SaveDeckImage",AiText("另存为…","Save as…","名前を付けて保存…"),new Vector2(346,-293),()=>{
            string name=string.Join("_",(deck.name??"MTGB").Split(Path.GetInvalidFileNameChars())).Trim();
            if(name.Length>64)name=name.Substring(0,64);
            string folder=lastDeckPosterDirectory;
            if(!Directory.Exists(folder))folder=Environment.GetFolderPath(Environment.SpecialFolder.MyPictures);
            OpenTransferFile((RectTransform)exchangeDialog.transform,"SaveDeckPng",AiText("另存卡组图片","Save deck image as","デッキ画像を保存"),
                ".png",folder,(name.Length>0?name:"MTGB")+".png",(path,overwrite)=>{
                    if(!string.Equals(Path.GetExtension(path),".png",StringComparison.OrdinalIgnoreCase))
                        throw new IOException(AiText("请使用 .png 扩展名。","Use a .png filename.","拡張子を .png にしてください。"));
                    WriteDeckImage(path,preview.Encode(),overwrite);
                    lastDeckPosterDirectory=Path.GetDirectoryName(path);
                    status.text=path;
                });
        },primary:true);
        save.interactable=copy.interactable=false;
        StartCoroutine(FillDeckPoster(deck,sheet,content,preview,save,copy,status));
        return root;
    }

    IEnumerator FillDeckPoster(DeckDefinition deck,RectTransform sheet,RectTransform content,DeckPosterPreview preview,Button save,Button copy,Text status)
    {
        // Don't capture untranslated names while the localized card index is loading.
        while(sheet!=null && !GamePreferences.Ready)yield return null;
        if(sheet==null)yield break;
        string commanderLabel=AiText("指挥官","Commander","統率者");
        int headerCards=deck.commanders?.Count??0;
        if(headerCards>2 || headerCards>0 && deck.commanders.Any(e=>e.count!=1))headerCards=0;
        var groups=new[]{
            (commanderLabel,headerCards>0?null:deck.commanders),
            (AiText("主牌","Main deck","メインデッキ"),deck.cards),
            (AiText("备牌","Sideboard","サイドボード"),deck.sideboard),
            (AiText("游乐设施","Attractions","アトラクション"),deck.attractions),
            (AiText("装置","Contraptions","からくり"),deck.contraptions)
        };
        int entries=groups.Sum(g=>g.Item2?.Count??0);
        if(entries+headerCards==0){status.text=AiText("卡组为空","Deck is empty","デッキは空です");yield break;}
        int columns=PosterColumns(entries,headerCards);
        bool ordinary=(deck.commanders?.Count??0)==0 && !DeckCommander.IsFormat(deck.format);
        int sideColumns=0;
        if(ordinary)(columns,sideColumns)=PosterSplit(deck.cards?.Count??0,deck.sideboard?.Count??0,columns);
        int gutter=sideColumns>0?PosterGutter:0;
        int width=PosterMargin*2+columns*PosterCellWidth-14+gutter;
        int masthead=headerCards>0?244:ordinary?RegularHeaderHeight:132;
        if(posterPaper==null)
            posterPaper=IntegratedUiUtility.VerticalGradientTexture(1,64,new (float,Color)[]{
                (0,new Color32(13,16,24,255)),(1,new Color32(25,32,45,255))});
        sheet.gameObject.AddComponent<RawImage>().texture=posterPaper;
        Color ink=new Color32(228,231,238,255);
        PosterHeader(sheet,deck,width,masthead,headerCards,commanderLabel,ordinary);
        // Main deck and sideboard share row heights when printed side by side.
        var sections=new List<(RectTransform panel,RectTransform[] rows,int[] heights,bool right)>();
        int[] paired=sideColumns>0?new int[Math.Max(PosterRows(deck.cards.Count,columns-sideColumns),
            PosterRows(deck.sideboard.Count,sideColumns))]:null;
        int built=0;
        foreach(var (section,list) in groups)
        {
            if(list==null || list.Count==0)continue;
            if(sheet==null)yield break;
            bool right=sideColumns>0 && list==deck.sideboard;
            int span=right?sideColumns:list==deck.cards?columns-sideColumns:columns;
            int sectionWidth=span*PosterCellWidth-14;
            var panel=PosterRect(sheet,"Section",right?width-PosterMargin-sectionWidth:PosterMargin,0,sectionWidth,0);
            var rows=new RectTransform[PosterRows(list.Count,span)];
            var heights=paired!=null && (right || list==deck.cards)?paired:new int[rows.Length];
            sections.Add((panel,rows,heights,right));
            var themeAccent=list==deck.sideboard?MenuVisualTheme.SideAccent:MenuVisualTheme.MainAccent;
            Color accent=Color.Lerp(ink,themeAccent,.35f);
            Color heading=ordinary && list==deck.sideboard?new Color32(169,209,229,255):PosterGold;
            var sectionTitle=PosterText(panel,section+"  "+list.Sum(e=>e.count),0,10,168,39,25,heading);
            sectionTitle.font=MenuTypography.Native(MenuTypography.Face.Heading);
            int ruleX=Mathf.Min(168,Mathf.CeilToInt(sectionTitle.preferredWidth))+22;
            var mark=PosterRect(panel,"SectionMark",ruleX,24,8,8);
            mark.localRotation=Quaternion.Euler(0,0,-45);
            mark.gameObject.AddComponent<Image>().color=heading;
            PosterRect(panel,"SectionRule",ruleX+11,29,sectionWidth-ruleX-11,1)
                .gameObject.AddComponent<Image>().color=new Color(heading.r,heading.g,heading.b,100/255f);
            for(int i=0;i<list.Count;i++)
            {
                if(sheet==null)yield break;
                var entry=list[i];
                int row=i/span,x=i%span*PosterCellWidth;
                if(i%span==0)rows[row]=PosterRect(panel,"CardRow",0,0,sectionWidth,0);
                string name=PosterCard(rows[row],entry,x,0);
                if(list==deck.sideboard && DeckCompanion.IsSelected(deck,entry))name=AiText("行侣","Companion","相棒")+" · "+name;
                if(entry.count>1)
                {
                    // Tuck the count against the upper right edge, below the printed mana cost.
                    const int badgeHeight=26,edge=1;
                    string count="×"+entry.count;
                    int badgeWidth=Mathf.Min(90,12+count.Length*13);
                    var badge=PosterRect(rows[row],"CopyCount",x+PosterCardWidth-badgeWidth,22,badgeWidth,badgeHeight);
                    badge.gameObject.AddComponent<Image>().color=ordinary?Color.Lerp(heading,ink,.48f):accent;
                    PosterRect(badge,"Fill",edge,edge,badgeWidth-edge*2,badgeHeight-edge*2).gameObject.AddComponent<Image>().color=new Color32(14,25,36,255);
                    var quantity=PosterText(badge,count,edge,0,badgeWidth-edge*2,badgeHeight,20,Color.white);
                    quantity.alignment=TextAnchor.MiddleCenter;
                    quantity.fontStyle=FontStyle.Bold;
                }
                int caption=PosterCardCaption(rows[row],name,x,CaptionTop,ink);
                heights[row]=Math.Max(heights[row],CaptionTop+caption);
                if(++built%6==0)yield return null;
            }
        }
        if(sheet==null)yield break;
        int height=masthead,sideBottom=0;
        foreach(var (panel,rows,heights,right) in sections)
        {
            int top=right?masthead:height;
            panel.anchoredPosition=new Vector2(panel.anchoredPosition.x,-top);
            int next=SectionHeaderHeight;
            for(int i=0;i<rows.Length;i++)
            {
                rows[i].anchoredPosition=new Vector2(0,-next);
                next+=heights[i]+RowGap;
            }
            height=Math.Max(height,top+next-RowGap);
            if(right)sideBottom=height;
        }
        height+=PosterMargin;
        sheet.sizeDelta=new Vector2(width,height);
        float previewWidth=content.sizeDelta.x;
        float scale=Mathf.Min(1f,previewWidth/width);
        preview.rectTransform.sizeDelta=new Vector2(width,height)*scale;
        preview.rectTransform.anchoredPosition=new Vector2((previewWidth-width*scale)*.5f,0);
        content.sizeDelta=new Vector2(previewWidth,height*scale);
        if(sideColumns>0)
        {
            if(sideBottom==height-PosterMargin)sideBottom=height;
            int divide=width-PosterMargin-sideColumns*PosterCellWidth+7-gutter/2;
            var tint=PosterRect(sheet,"SideboardTint",divide,masthead,width-divide,sideBottom-masthead);
            tint.SetAsFirstSibling();
            tint.gameObject.AddComponent<Image>().color=new Color32(143,180,215,12);
            PosterRect(sheet,"SideboardRule",divide,masthead,1,sideBottom-masthead)
                .gameObject.AddComponent<Image>().color=new Color32(159,183,209,100);
        }
        try
        {
            preview.Display(RenderDeckPoster(sheet),DeckRepository.SerializeLineDeck(deck));
            content.anchoredPosition=Vector2.zero;
        }
        catch(Exception error)
        {
            status.text=error.Message;
        }
        finally {if(sheet!=null && sheet.parent==content)Destroy(sheet.gameObject);}
        if(!preview.enabled)yield break;
        save.interactable=copy.interactable=true;
        status.text=AiText("将 PNG 原图拖入导入框即可读取牌表。","Drop the original PNG into the import field to read its deck list.","書き出した PNG 原本をインポート欄にドロップできます。");
    }

    static int PosterCardCaption(RectTransform sheet,string name,int x,int top,Color ink)
    {
        const int size=17;
        var caption=PosterText(sheet,name,x,top,PosterCardWidth,CaptionHeight,size,ink);
        caption.alignment=TextAnchor.UpperCenter;
        caption.horizontalOverflow=HorizontalWrapMode.Wrap;
        caption.lineSpacing=.8f;

        // Unity can shrink an unspaced CJK name as a single word. Give it a
        // breakpoint only if it would drop below 15 px. Keep the PNG deck text intact.
        if(string.IsNullOrEmpty(name) || caption.preferredWidth<=PosterCardWidth)return SingleLineHeight;
        if(!name.Contains(" ") && caption.preferredWidth>PosterCardWidth*size/15f)
            caption.text=BreakPosterName(name);
        var generator=caption.cachedTextGenerator;
        generator.Populate(caption.text,caption.GetGenerationSettings(caption.rectTransform.rect.size));
        return generator.lineCount>1?CaptionHeight:SingleLineHeight;
    }

    static string BreakPosterName(string name)
    {
        int middle=name.Length/2,cut=0;
        for(int i=Math.Max(1,middle-2);i<=Math.Min(name.Length-1,middle+2);i++)
        {
            char before=name[i-1],after=name[i];
            if(after<'\u3040' || after>'\u9fff')continue;
            if(before=='的' || before=='，' || before=='、'){cut=i;break;}
            if(before>='\u3040' && before<='\u9fff' && (cut==0 || Math.Abs(i-middle)<Math.Abs(cut-middle)))cut=i;
        }
        return cut>0?name.Insert(cut,"\n"):name;
    }

    void PosterHeader(RectTransform sheet,DeckDefinition deck,int width,int height,int count,string commanderLabel,bool ordinary)
    {
        var band=PosterRect(sheet,"TitleBand",0,0,width,height);
        var cover=CreateCoverBanner(band);
        ShowCoverArt(cover,DeckCoverCard(deck),true);
        int titleX=PosterMargin+count*PosterCellWidth+(count>0?20:0);
        PosterRect(band,"HeaderRule",0,height-2,width,2).gameObject.AddComponent<Image>().color=PosterGold;
        int titleWidth=Math.Min(width-titleX-PosterMargin,Math.Max(400,width*2/3-titleX));
        var title=PosterText(band,deck.name,titleX,count>0?23:ordinary?14:8,titleWidth,76,54,new Color32(255,249,235,255));
        title.font=MenuTypography.Native(MenuTypography.Face.Heading);
        int labelWidth=commanderLabel.Length<=3?86:130;
        if(count>0)
        {
            var names=new string[count];
            for(int i=0;i<count;i++)
                names[i]=PosterCard(band,deck.commanders[i],PosterMargin+i*PosterCellWidth,20);
            PosterText(band,commanderLabel,titleX,110,labelWidth-12,44,22,PosterGold);
            PosterText(band,string.Join("  /  ",names),titleX+labelWidth,105,titleWidth-labelWidth,54,26,Color.white);
        }
        var player=OnlineClientProfileStore.Load(OnlineClientProfileStore.ResolveCurrentProfileId()).displayName;
        int byline=count>0?162:79;
        if(ordinary)
        {
            byline=95;
            string format=CommanderFormatMenu.FamilyLabel(deck.format);
            if(!string.IsNullOrWhiteSpace(format) && format!="N/A")
            {
                int limit=Mathf.Min(240,titleWidth/3);
                var label=PosterText(band,format,titleX,byline,limit,38,22,PosterGold);
                int offset=Mathf.Min(limit,Mathf.CeilToInt(label.preferredWidth))+36;
                PosterRect(band,"FormatRule",titleX+offset-18,byline+8,1,22).gameObject.AddComponent<Image>().color=MenuVisualTheme.Stone;
                titleX+=offset;
                titleWidth-=offset;
            }
            labelWidth=GamePreferences.Language=="zh-CN"?58:112;
        }
        PosterText(band,AiText("牌手","Player","プレイヤー"),titleX,byline,labelWidth-12,38,22,PosterGold);
        PosterText(band,player,titleX+labelWidth,byline,titleWidth-labelWidth,38,23,new Color32(223,228,238,255));
    }

    string PosterCard(RectTransform sheet,DeckEntry entry,int x,int top)
    {
        var card=DeckRepository.ResolveCard(entry,cards);
        string name=card!=null?GamePreferences.CardName(card):DeckCopyOrder.Key(entry);
        var frame=PosterRect(sheet,"Card",x,top,PosterCardWidth,PosterCardHeight);
        var art=frame.gameObject.AddComponent<Image>();
        if(card!=null && CardImageLibrary.TryLoadThumbnail(card,out var sprite)){
            art.sprite=sprite;art.preserveAspect=true;
        } else {
            art.color=MenuVisualTheme.Raised;
            PosterText(frame,name,8,16,134,168,19,MenuVisualTheme.ArchivePaper).alignment=TextAnchor.MiddleCenter;
        }
        return name;
    }

    static RectTransform PosterRect(Transform parent,string name,float x,float top,float w,float h)
    {
        var rect=(RectTransform)new GameObject(name,typeof(RectTransform)).transform;
        rect.SetParent(parent,false);rect.anchorMin=rect.anchorMax=rect.pivot=Vector2.up;
        rect.anchoredPosition=new Vector2(x,-top);rect.sizeDelta=new Vector2(w,h);return rect;
    }

    static Text PosterText(RectTransform parent,string value,int x,int top,int width,int height,int size,Color color)
    {
        var text=PosterRect(parent,"Caption",x,top,width,height).gameObject.AddComponent<Text>();
        text.font=GamePreferences.Font??Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf");
        text.text=value;text.supportRichText=false;text.fontSize=size;text.color=color;text.raycastTarget=false;
        text.alignment=TextAnchor.MiddleLeft;text.resizeTextForBestFit=true;text.resizeTextMinSize=9;text.resizeTextMaxSize=size;
        return text;
    }

    string lastDeckPosterDirectory;

    static void WriteDeckImage(string path,byte[] png,bool overwrite)
    {
        string temp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
        try
        {
            File.WriteAllBytes(temp,png);
            if(overwrite && File.Exists(path))File.Replace(temp,path,null);
            else File.Move(temp,path);
        }
        finally {if(File.Exists(temp))File.Delete(temp);}
    }

    static Texture2D RenderDeckPoster(RectTransform sheet)
    {
        var size=sheet.rect.size;
        int limit=Mathf.Min(8192,SystemInfo.maxTextureSize);
        float scale=Mathf.Min(1,limit/Mathf.Max(size.x,size.y),Mathf.Sqrt(16000000f/(size.x*size.y)));
        int w=Mathf.Max(1,Mathf.RoundToInt(size.x*scale)),h=Mathf.Max(1,Mathf.RoundToInt(size.y*scale));
        var cameraObject=new GameObject("DeckPosterCamera",typeof(Camera));
        var stage=new GameObject("DeckPosterCanvas",typeof(RectTransform),typeof(Canvas));
        var previous=RenderTexture.active;
        RenderTexture target=null;Texture2D pixels=null;
        try
        {
            // Render a full-size copy independent of the preview's scroll mask and zoom.
            var cam=cameraObject.GetComponent<Camera>();cam.enabled=false;cam.orthographic=true;cam.orthographicSize=size.y*.5f;
            cam.transform.position=new Vector3(0,0,-20000);cam.nearClipPlane=.1f;cam.farClipPlane=10;
            cam.clearFlags=CameraClearFlags.SolidColor;cam.backgroundColor=MenuVisualTheme.ArchivePanel;cam.cullingMask=1<<5;
            var canvas=stage.GetComponent<Canvas>();canvas.renderMode=RenderMode.WorldSpace;canvas.worldCamera=cam;
            var root=(RectTransform)stage.transform;root.sizeDelta=size;root.position=cam.transform.position+Vector3.forward*5;
            sheet.SetParent(root,false);
            sheet.anchoredPosition=Vector2.zero;
            sheet.localScale=Vector3.one;
            sheet.gameObject.SetActive(true);
            foreach(var child in stage.GetComponentsInChildren<Transform>())child.gameObject.layer=5;
            target=RenderTexture.GetTemporary(w,h,24,RenderTextureFormat.ARGB32);
            cam.targetTexture=target;cam.aspect=size.x/size.y;Canvas.ForceUpdateCanvases();cam.Render();
            RenderTexture.active=target;pixels=new Texture2D(w,h,TextureFormat.RGB24,false);
            pixels.ReadPixels(new Rect(0,0,w,h),0,0);pixels.Apply();
            pixels.wrapMode=TextureWrapMode.Clamp;
            var result=pixels;
            pixels=null;
            return result;
        }
        finally
        {
            RenderTexture.active=previous;cameraObject.GetComponent<Camera>().targetTexture=null;
            if(target!=null)RenderTexture.ReleaseTemporary(target);
            if(pixels!=null)Destroy(pixels);Destroy(stage);Destroy(cameraObject);
        }
    }
}
