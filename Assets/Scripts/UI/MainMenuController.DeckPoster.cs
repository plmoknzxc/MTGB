using System;
using System.Collections;
using System.IO;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MainMenuController
{
    const int PosterMargin=30, PosterCellWidth=164, PosterCellHeight=253;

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
        var status=AddText(root,"PosterStatus",AiText("正在生成图片…","Preparing image…","画像を生成中…"),17,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
        Place(status.rectTransform,new Vector2(0,-244),new Vector2(840,60));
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
        var groups=new[]{
            (AiText("指挥官","Commander","統率者"),deck.commanders),
            (AiText("主牌","Main deck","メインデッキ"),deck.cards),
            (AiText("备牌","Sideboard","サイドボード"),deck.sideboard),
            (AiText("游乐设施","Attractions","アトラクション"),deck.attractions),
            (AiText("装置","Contraptions","からくり"),deck.contraptions)
        };
        int entries=groups.Sum(g=>g.Item2?.Count??0);
        if(entries==0){status.text=AiText("卡组为空","Deck is empty","デッキは空です");yield break;}
        int columns=Mathf.Clamp(Mathf.CeilToInt(Mathf.Sqrt(entries*1.5f)),3,10);
        int width=PosterMargin*2+columns*PosterCellWidth;
        const int masthead=132;
        int height=masthead+PosterMargin;
        foreach(var (_,list) in groups)
            if(list!=null && list.Count>0)height+=50+((list.Count+columns-1)/columns)*PosterCellHeight;
        sheet.sizeDelta=new Vector2(width,height);
        float previewWidth=content.sizeDelta.x;
        float scale=Mathf.Min(1f,previewWidth/width);
        preview.rectTransform.sizeDelta=new Vector2(width,height)*scale;
        preview.rectTransform.anchoredPosition=new Vector2((previewWidth-width*scale)*.5f,0);
        content.sizeDelta=new Vector2(previewWidth,height*scale);
        var ground=sheet.gameObject.AddComponent<Image>();
        Color paper=new Color32(58,70,81,255);
        Color ink=new Color32(225,225,218,255);
        ground.color=paper;
        PosterRect(sheet,"TitleBand",0,0,width,masthead).gameObject.AddComponent<Image>().color=new Color32(51,63,74,255);
        var title=PosterText(sheet,deck.name,PosterMargin,14,width-2*PosterMargin,62,39,ink);
        title.font=MenuTypography.Native(MenuTypography.Face.Heading) ?? title.font;
        var player=OnlineClientProfileStore.Load(OnlineClientProfileStore.ResolveCurrentProfileId()).displayName;
        PosterText(sheet,player,PosterMargin,77,width-2*PosterMargin,31,20,new Color32(197,201,200,255));
        int y=masthead+10,built=0;
        foreach(var (section,list) in groups)
        {
            if(sheet==null)yield break;
            if(list==null || list.Count==0)continue;
            var themeAccent=list==deck.sideboard?MenuVisualTheme.SideAccent:MenuVisualTheme.MainAccent;
            Color accent=Color.Lerp(ink,themeAccent,.35f);
            PosterRect(sheet,"SectionMark",PosterMargin,y+8,4,23).gameObject.AddComponent<Image>().color=accent;
            var line=PosterRect(sheet,"SectionRule",PosterMargin+144,y+19,width-2*PosterMargin-144,1);
            line.gameObject.AddComponent<Image>().color=Color.Lerp(paper,accent,.32f);
            PosterText(sheet,section+"  "+list.Sum(e=>e.count),PosterMargin+13,y,129,39,22,accent);
            y+=46;
            for(int i=0;i<list.Count;i++)
            {
                if(sheet==null)yield break;
                var entry=list[i];var card=DeckRepository.ResolveCard(entry,cards);
                string name=card!=null?GamePreferences.CardName(card):DeckCopyOrder.Key(entry);
                int x=PosterMargin+i%columns*PosterCellWidth, top=y+i/columns*PosterCellHeight;
                var frame=PosterRect(sheet,"Card",x,top,150,204);
                var art=frame.gameObject.AddComponent<Image>();
                if(card!=null && CardImageLibrary.TryLoadThumbnail(card,out var sprite)){
                    art.sprite=sprite;art.preserveAspect=true;
                } else {
                    art.color=MenuVisualTheme.Raised;
                    PosterText(frame,name,8,16,134,168,19,MenuVisualTheme.ArchivePaper).alignment=TextAnchor.MiddleCenter;
                }
                if(list==deck.sideboard && DeckCompanion.IsSelected(deck,entry))name=AiText("行侣","Companion","相棒")+" · "+name;
                var badge=PosterRect(frame,"Quantity",0,0,58,27);
                badge.gameObject.AddComponent<Image>().color=MenuVisualTheme.Ink;
                PosterText(badge,"×"+entry.count,0,0,58,27,18,Color.white).alignment=TextAnchor.MiddleCenter;
                PosterText(sheet,name,x,top+206,155,42,16,ink);
                if(++built%6==0)yield return null;
            }
            y+=((list.Count+columns-1)/columns)*PosterCellHeight+4;
        }
        if(sheet==null)yield break;
        try
        {
            preview.Display(RenderDeckPoster(sheet),DeckRepository.SerializeLineDeck(deck));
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
