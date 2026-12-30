using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using UnityEngine;

/// <summary>Battlefield pictograms indexed by Forge keyword identity.</summary>
public static class KeywordIcons
{
    [Serializable] private sealed class Entry { public string kind; public int x,y,width,height; }
    [Serializable] private sealed class Index { public Entry[] entries; }
    private static readonly Dictionary<string,Sprite> icons=new(StringComparer.OrdinalIgnoreCase);
    private static readonly Dictionary<string,Sprite> grantedIcons=new(StringComparer.OrdinalIgnoreCase);
    private static bool loaded;

    // Forge uses this enum value when an ability has no keyword identity.
    // It is not a visible ability and must not occupy a battlefield badge.
    public static bool IsDisplayable(string kind)
        =>!string.IsNullOrWhiteSpace(kind)&&!kind.Trim().Equals("UNDEFINED",StringComparison.OrdinalIgnoreCase);

    // Filter before layout so casting permissions never count towards "+N".
    // The full keyword list is still used by the inspector and rules engine.
    public static bool IsBattlefieldBadge(string kind,bool creature)
    {
        if(!IsDisplayable(kind))return false;
        string key=kind.Trim();
        return !key.Equals("FLASH",StringComparison.OrdinalIgnoreCase)
            && !key.EndsWith("CYCLING",StringComparison.OrdinalIgnoreCase)
            && !(creature&&key.Equals("CREW",StringComparison.OrdinalIgnoreCase));
    }

    public static bool TryLoad(string kind,out Sprite sprite)
        =>TryLoad(kind,out sprite,false);

    public static bool TryLoad(string kind,out Sprite sprite,bool granted)
    {
        sprite=null;
        if(kind==null)return false;
        var lookup=granted?grantedIcons:icons;
        if(loaded) {
            if(!lookup.TryGetValue(kind,out sprite))return false;
            if(sprite!=null)return true;
            // Unity can destroy runtime sprites on leaving Play Mode while retaining static fields.
            icons.Clear();
            grantedIcons.Clear();
        }
        LoadAtlas("UI/KeywordIcons/ForgeAbilities","UI/KeywordIcons/Index",icons,grantedIcons);
        loaded=icons.Count>0;
        return lookup.TryGetValue(kind,out sprite)&&sprite!=null;
    }

    internal static void LoadAtlas(string texturePath,string indexPath,Dictionary<string,Sprite> destination,Dictionary<string,Sprite> granted=null)
    {
        var texture=Resources.Load<Texture2D>(texturePath);
        var index=Resources.Load<TextAsset>(indexPath);
        if(texture==null||index==null)return;
        foreach(var entry in JsonUtility.FromJson<Index>(index.text).entries) {
            var rect=new Rect(entry.x,texture.height-entry.y-entry.height,entry.width,entry.height);
            var icon=Sprite.Create(texture,rect,new Vector2(.5f,.5f),100,0,SpriteMeshType.FullRect);
            icon.name=entry.kind;
            destination[entry.kind]=icon;
            if(granted!=null){
                rect.x+=texture.width/2;
                var outline=Sprite.Create(texture,rect,new Vector2(.5f,.5f),100,0,SpriteMeshType.FullRect);
                outline.name=entry.kind+" (granted)";
                granted[entry.kind]=outline;
            }
        }
    }

    // Details, rather than keyword presence, carry amounts/costs. Never infer a
    // payment from the name alone; compound/nonmana ward stays in the inspector.
    public static string Parameter(DuelCardView card,string kind,out bool mana)
    {
        mana=false;
        var values=(card.currentKeywordDetails??Array.Empty<string>())
            .Where(d=>d.StartsWith(kind+":",StringComparison.OrdinalIgnoreCase))
            .Select(d=>d.Substring(kind.Length+1).Trim()).Distinct().ToArray();
        if(values.Length==0)return "";
        if(kind=="WARD") {
            if(values.Length!=1)return "…";
            string cost=values[0];
            if(Regex.IsMatch(cost,@"^(?:\{(?:[0-9]+|[WUBRGCXYZSP/]+)\})+$")) {mana=true;return cost;}
            if(Regex.IsMatch(cost,@"^(?:[0-9]+|[WUBRGCXYZSP/]+)(?: (?:[0-9]+|[WUBRGCXYZSP/]+))*$")) {
                mana=true;return string.Concat(cost.Split(' ').Select(t=>"{"+t+"}"));
            }
            return "…";
        }
        if(kind is "ANNIHILATOR" or "TOXIC" or "CREW") {
            var amounts=values.Select(v=>v.Split(':')[0]).ToArray();
            if(amounts.All(a=>int.TryParse(a,out _)))return string.Join("/",amounts);
        }
        return "";
    }
}
