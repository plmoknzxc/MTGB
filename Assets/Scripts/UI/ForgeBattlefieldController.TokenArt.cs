using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class ForgeBattlefieldController
{
    private readonly Dictionary<string,CardDefinition> missingPrintingFaces=new(StringComparer.Ordinal);
    private static bool IsSpecializedFace(ForgeCardView card)=>card!=null&&!card.faceDown&&(card.stateName??"").StartsWith("Specialize",StringComparison.Ordinal);
    private static bool HasTokenFrame(ForgeCardView card) => !card.faceDown && (card.token || card.copy);
    private static bool HasTemporaryTokenFrame(ForgeCardView card) => HasTokenFrame(card) && (card.pendingDepartures?.Length??0)>0;
    private static Sprite TokenFrame(ForgeCardView card)=>TokenArch();
    static Sprite tokenArch;
    private static Sprite TokenArch()
    {
        if(tokenArch!=null)return tokenArch;
        const int w=200,h=240;
        var texture=new Texture2D(w,h,TextureFormat.RGBA32,false){hideFlags=HideFlags.HideAndDontSave,filterMode=FilterMode.Bilinear,wrapMode=TextureWrapMode.Clamp};
        var pixels=new Color[w*h];
        for(int y=0;y<h;y++)for(int x=0;x<w;x++) {
            float nx=(x+.5f-w*.5f)/(w*.5f);
            float top=h-3-35*(1-Mathf.Sqrt(Mathf.Max(0,1-nx*nx)));
            float alpha=Mathf.Clamp01(top-y)*Mathf.Clamp01(Mathf.Min(x,w-1-x))*Mathf.Clamp01(y);
            pixels[y*w+x]=new Color(1,1,1,alpha);
        }
        texture.SetPixels(pixels);texture.Apply(false,true);
        tokenArch=Sprite.Create(texture,new Rect(0,0,w,h),new Vector2(.5f,.5f),100);
        tokenArch.hideFlags=HideFlags.HideAndDontSave;return tokenArch;
    }
    private static void PresentSpecialPermanentFace(RectTransform parent,Sprite sprite,Vector2 size,ForgeCardView card)
    {
        var image=parent.GetComponent<Image>();image.sprite=HasTokenFrame(card)?TokenFrame(card):IntegratedUiUtility.RoundedRect(136,190,5);image.color=Ink;
        parent.gameObject.AddComponent<Mask>().showMaskGraphic=true;
        var r=sprite.rect;
        float titleHeight=HasTokenFrame(card)||card.emblem||card.effectMarker?0:Mathf.Min(12,size.x*.08f);
        var art=Rect(parent,"Illustration",new Vector2(0,-titleHeight*.5f+2),new Vector2(size.x-6,size.y-titleHeight-8)).gameObject.AddComponent<RawImage>();
        art.texture=sprite.texture;art.color=card.tapped?new Color(.65f,.68f,.72f):Color.white;art.raycastTarget=false;
        // Use the illustration region, not the printed rules/loyalty box.
        float w=r.width*.86f,h=r.height*(card.planeswalker?.40f:.38f);
        float aspect=art.rectTransform.rect.width/art.rectTransform.rect.height;
        if(w/h>aspect)w=h*aspect;else h=w/aspect;
        art.uvRect=new Rect((r.x+r.width*.5f-w*.5f)/sprite.texture.width,(r.y+r.height*(card.planeswalker?.69f:.62f)-h*.5f)/sprite.texture.height,w/sprite.texture.width,h/sprite.texture.height);
        if(!HasTokenFrame(card) && !card.emblem && !card.effectMarker) {
            var title=Rect(parent,"PrintedName",new Vector2(0,(size.y-titleHeight)*.5f-1),new Vector2(size.x-4,titleHeight)).gameObject.AddComponent<RawImage>();
            title.texture=sprite.texture;title.raycastTarget=false;
            title.uvRect=new Rect((r.x+r.width*.065f)/sprite.texture.width,(r.y+r.height*.895f)/sprite.texture.height,r.width*.87f/sprite.texture.width,r.height*.052f/sprite.texture.height);
        }
    }
    private bool TryBattlefieldArt(ForgeCardView card, out Sprite sprite)
        => ResolveBattlefieldArt(card, out sprite, out _);

    private bool ResolveBattlefieldArt(ForgeCardView card, out Sprite sprite, out bool standaloneIllustration)
    {
        standaloneIllustration = false;
        sprite = null;
        if (card == null) return false;
        if (card.faceDown) return CardImageLibrary.TryLoadCardBack(out sprite);
        if (IsDraftEmblem(card)) {
            sprite = Resources.Load<Sprite>("UI/Battlefield/OmniscienceEmblem");
            standaloneIllustration = true;
            return sprite != null;
        }
        if(IsPlanarDie(card)){
            sprite=Resources.Load<Sprite>("UI/Battlefield/PlanarDie");
            standaloneIllustration=true;
            return sprite!=null;
        }
        if(IsPlaneCard(card)){
            if(catalog.TryGetValue(card.printingKey??"",out var plane) && CardImageLibrary.TryLoadFullCard(plane,out sprite))return true;
            if(CardImageLibrary.TryLoadPlanarArt(card.originalName??card.name,out sprite))return true;
        }
        if (IsCommanderEventMarker(card) || view?.commanderEvent==OnlineRoomConfig.Pizza && card.name=="神秘披萨") {
            string asset = card.name switch {
                "光雷驿悬赏" => "Frontier",
                "英雄任务" => "Heroes",
                "寻找内阳奇密理" => "Ixalan",
                "奇密理祝福 · 塔克尊神" => "IxalanTaq",
                "奇密理祝福 · 阿洛佐兹" => "IxalanAclazotz",
                "奇密理祝福 · 巴帕提尊神" => "IxalanPakpatiq",
                "奇密理祝福 · 安雄理尊神" => "IxalanAxonil",
                "奇密理祝福 · 卡司勒尊神" => "IxalanKaslem",
                "奇密理祝福 · 远古祖神" => "IxalanAncientOne",
                "洛基的诡计" => "Loki",
                "雄伟大洋" => "GrandMarine",
                "山中之心" => "Heart",
                "阿肯宝石" => "Arkenstone",
                "披萨派送" or "神秘披萨" => "MysteryPizza",
                "龙暴 · 铁木尔" => "DragonstormTemur",
                "龙暴 · 玛尔都" => "DragonstormMardu",
                "龙暴 · 苏勒台" => "DragonstormSultai",
                "龙暴 · 洁斯凯" => "DragonstormJeskai",
                "龙暴 · 阿布赞" => "DragonstormAbzan",
                "力量之戒 · 霍比特人" => "RingsHobbits",
                "力量之戒 · 精灵" => "RingsElves",
                "力量之戒 · 矮人" => "RingsDwarves",
                "力量之戒 · 刚铎与洛汗" => "RingsGondor",
                _ => null
            };
            if (asset != null) {
                if (asset.StartsWith("Rings", StringComparison.Ordinal) && card.markerStatus?.StartsWith("已受诱惑", StringComparison.Ordinal)==true)
                    asset += "Tempted";
                sprite = Resources.Load<Sprite>("UI/Battlefield/CommanderEvents/" + asset);
                if (sprite != null) {
                    standaloneIllustration = true;
                    return true;
                }
            }
        }
        if ((card.stateName ?? "").StartsWith("Specialize", StringComparison.Ordinal))
            return SpecializeCardArt.TryGetKey(card, out string specializedKey)
                && CardImageLibrary.TryLoadPrintingKey(specializedKey, out sprite);
        if((card.copy||card.merged) && !string.IsNullOrEmpty(card.currentArtPrintingKey)
            && catalog.TryGetValue(card.currentArtPrintingKey,out var copiedArt))
            return CardImageLibrary.TryLoadFullCard(copiedArt,card.currentArtBackFace?1:0,out sprite);
        if(card.effectMarker && SpecialEffectArt.TryLoad(card.helperArtName,out sprite))return true;
        if(!string.IsNullOrEmpty(card.effectSourcePrintingKey)&&catalog.TryGetValue(card.effectSourcePrintingKey,out var effectSource))
            return CardImageLibrary.TryLoadFullCard(effectSource,card.effectSourceBackFace?1:0,out sprite);
        if(card.emblem) {
            if(CardImageLibrary.TryLoadPrintingKey(card.tokenArtKey,out sprite))return true;
            if(!catalog.TryGetValue(card.tokenSourcePrintingKey??"",out var emblemSource))return false;
            string emblemName=(card.name??"").Replace("Emblem — ","");
            var emblems=DeckRelatedTokenArt.GetReferences(emblemSource).Where(t=>t.name==emblemName || t.name==card.name || t.name==emblemName+" Emblem").ToArray();
            return emblems.Length==1 && CardImageLibrary.TryLoadPrintingKey(emblems[0].key,out sprite);
        }
        if (catalog.TryGetValue(card.printingKey ?? "", out var definition))
            return CardImageLibrary.TryLoadFullCard(definition, card.backFace ? 1 : 0, out sprite);
        if (!card.token) {
            if(card.backFace||card.effectMarker||card.copy||card.merged)return false;
            string front=string.IsNullOrEmpty(card.originalName)?card.name:card.originalName;
            if(string.IsNullOrEmpty(front))return false;
            if(!missingPrintingFaces.TryGetValue(front,out var printed)){
                printed=catalog.Values.FirstOrDefault(c=>!c.customContent && c.cardName==front);
                missingPrintingFaces[front]=printed;
            }
            return printed!=null && CardImageLibrary.TryLoadFullCard(printed,out sprite);
        }
        string name = card.name ?? "";
        if (name.EndsWith(" Token", StringComparison.Ordinal)) name = name.Substring(0, name.Length - 6);
        var related = catalog.TryGetValue(card.tokenSourcePrintingKey ?? "", out var source)
            ? DeckRelatedTokenArt.GetReferences(source).ToArray() : Array.Empty<DeckRelatedTokenArt.Art>();
        var paired = related.Where(t => {
            var faces = (t.name ?? "").Split(new[] { " // " }, StringSplitOptions.None);
            return faces.Length == 2 && string.Equals(faces[card.backFace ? 1 : 0], name, StringComparison.OrdinalIgnoreCase);
        }).ToArray();
        if (paired.Length > 0) {
            // Native token keys may select an unavailable art variant. The source's
            // exact paired link identifies both local faces; never load its front for a back.
            var exact = paired.Where(t => t.key == card.tokenArtKey).ToArray();
            var pair = exact.Length == 1 ? exact[0] : paired.Length == 1 ? paired[0] : null;
            return pair != null && CardImageLibrary.TryLoadPrintingKey(pair.key, card.backFace ? 1 : 0, out sprite);
        }
        if (CardImageLibrary.TryLoadPrintingKey(card.tokenArtKey, out sprite)) return true;
        var matches = related.Where(t => string.Equals(t.name, name, StringComparison.OrdinalIgnoreCase)).ToArray();
        // Never guess between different tokens with the same name.
        return matches.Length == 1 && CardImageLibrary.TryLoadPrintingKey(matches[0].key, out sprite);
    }
}
