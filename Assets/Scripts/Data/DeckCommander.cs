using System;
using System.Collections.Generic;
using System.Linq;

/// <summary>Editor designation operations; physical copies move between sections.</summary>
public static class DeckCommander
{
    public const int MaxBracket = 5;

    public static int EffectiveBracket(string format, int value) =>
        format == "commander" && value >= 1 && value <= MaxBracket ? value : 0;

    public static string BracketLabel(int value)
    {
        return value switch
        {
            1 => DeckCompanion.Text("1级 · 展示", "1 · Exhibition", "1 · エキシビション"),
            2 => DeckCompanion.Text("2级 · 战列巡洋舰", "2 · Battlecruiser", "2 · バトルクルーザー"),
            3 => DeckCompanion.Text("3级 · 交锋", "3 · Clash", "3 · クラッシュ"),
            4 => DeckCompanion.Text("4级 · 高强度", "4 · High-Power", "4 · ハイパワー"),
            5 => DeckCompanion.Text("5级 · 无限制", "5 · Unlimited", "5 · 無制限"),
            _ => DeckCompanion.Text("不分级", "Unbracketed", "指定なし")
        };
    }

    public static List<string> BracketOptions()
    {
        var options = new List<string>(MaxBracket + 1);
        for (int i = 0; i <= MaxBracket; i++) options.Add(BracketLabel(i));
        return options;
    }

    public static bool IsFormat(string format)=>format=="commander"||format=="duelcommander"||format=="brawl";
    public static bool Has(DeckDefinition deck)=>deck?.commanders?.Any(e=>e!=null&&e.count>0)==true;
    public static bool TryAdapt(DeckDefinition deck,IEnumerable<string> legal)
    {
        if(deck==null||!IsFormat(deck.format)||Has(deck)||deck.sideboard==null||deck.sideboard.Sum(e=>Math.Max(0,e?.count??0))!=1)return false;
        var entry=deck.sideboard.Single(e=>e!=null&&e.count==1);
        if(legal?.Contains(entry.PrintingKey,StringComparer.OrdinalIgnoreCase)!=true)return false;
        deck.commanders??=new List<DeckEntry>();deck.commanders.Add(DeckCompanion.Copy(entry));
        deck.commanderColors="";
        deck.sideboard.Remove(entry);DeckCompanion.ClearMissing(deck);return true;
    }
    public static bool Select(DeckDefinition deck,CardDefinition card,IEnumerable<string> legal,bool partner,IEnumerable<string> partners,bool preferMain=false,char color='-')
    {
        if(deck==null||card==null||!IsFormat(deck.format)||legal?.Contains(card.PrintingKey,StringComparer.OrdinalIgnoreCase)!=true)return false;
        if(DeckFormatLegality.ExcludesFromPool(card,deck.format,deck.banlist))return false;
        deck.commanders??=new List<DeckEntry>();
        if(deck.commanders.Any(e=>e.PrintingKey==card.PrintingKey))return false;
        if(partner && (deck.commanders.Count!=1||partners?.Contains(card.PrintingKey,StringComparer.OrdinalIgnoreCase)!=true))return false;
        var list=preferMain?deck.cards:deck.sideboard;
        var from=list.FirstOrDefault(e=>e.count>0&&e.PrintingKey==card.PrintingKey);
        if(from==null){list=preferMain?deck.sideboard:deck.cards;from=list.FirstOrDefault(e=>e.count>0&&e.PrintingKey==card.PrintingKey);}
        if(!partner)foreach(var old in deck.commanders.ToArray())Remove(deck,old);
        if(from!=null){from.count--;if(from.count<=0)list.Remove(from);}
        deck.commanders.Add(new DeckEntry{setCode=card.setCode,collectorNumber=card.CollectorNumber,cardId=card.cardID,count=1});
        DeckCommanderColors.Set(deck,deck.commanders.Count-1,color);
        DeckCompanion.ClearMissing(deck);return true;
    }
    public static void Remove(DeckDefinition deck,DeckEntry entry)
    {
        if(!DeckCommanderColors.Detach(deck,entry))return;
        var side=deck.sideboard.FirstOrDefault(e=>e.PrintingKey==entry.PrintingKey);
        if(side==null){var copy=DeckCompanion.Copy(entry);copy.count=entry.count;deck.sideboard.Add(copy);}else side.count+=entry.count;
    }
    public static void MoveToMain(DeckDefinition deck,DeckEntry entry)
    {
        if(!DeckCommanderColors.Detach(deck,entry))return;
        MergeIntoMain(deck,entry);
    }
    public static void MergeIntoMain(DeckDefinition deck,DeckEntry entry)
    {
        var main=deck.cards.FirstOrDefault(e=>e.PrintingKey==entry.PrintingKey);
        if(main!=null)main.count+=entry.count;
        else {var copy=DeckCompanion.Copy(entry);copy.count=entry.count;deck.cards.Add(copy);}
    }
}

// Registration order, independent of the visual sort. A regular partner takes
// a '-' slot only when another commander has a color choice.
public static class DeckCommanderColors
{
    public static string Name(string key) => key?.ToUpperInvariant() switch
    {
        "CMR/1" or "CMR/546" or "CMM/1" => "虹彩魔笛手",
        "CLB/1" => "无面者",
        "WHO/9" or "WHO/332" or "WHO/614" or "WHO/923" => "克拉拉·奥斯瓦德",
        _ => null
    };

    public static char Get(DeckDefinition deck,int index)
    {
        string marks=deck?.commanderColors;
        return index>=0 && index<(marks?.Length??0) && SpiresChoices.Colors.IndexOf(marks[index])>=0
            ? marks[index] : '-';
    }

    public static int Mask(DeckDefinition deck)
    {
        int mask=0;
        for(int i=0;i<(deck?.commanders?.Count??0);++i){
            int bit=SpiresChoices.Colors.IndexOf(Get(deck,i));
            if(bit>=0&&Name(deck.commanders[i]?.PrintingKey)!=null)mask|=1<<bit;
        }
        return mask;
    }

    public static int Missing(DeckDefinition deck)
    {
        for(int i=0;i<(deck?.commanders?.Count??0);++i)
            if(Name(deck.commanders[i]?.PrintingKey)!=null && Get(deck,i)=='-')return i;
        return -1;
    }

    public static bool Valid(DeckDefinition deck,out string error)
    {
        error=null;
        if(Missing(deck)>=0){error="请在卡组编辑中为主将选择颜色并保存。";return false;}
        string marks=deck?.commanderColors;
        if(string.IsNullOrEmpty(marks))return true;
        error="主将选色与统帅区不匹配，请重新指定主将。";
        if(marks.Length>2 || marks.Length!=deck.commanders?.Count || Mask(deck)==0)return false;
        for(int i=0;i<marks.Length;++i)
            if(Name(deck.commanders[i]?.PrintingKey)==null && marks[i]!='-')return false;
        error=null;
        return true;
    }

    public static void Set(DeckDefinition deck,int index,char color)
    {
        char[] marks=new char[deck.commanders.Count];
        bool any=false;
        for(int i=0;i<marks.Length;++i){
            char mark=i==index?color:Get(deck,i);
            marks[i]=Name(deck.commanders[i]?.PrintingKey)!=null && SpiresChoices.Colors.IndexOf(mark)>=0 ? mark : '-';
            any|=marks[i]!='-';
        }
        deck.commanderColors=any?new string(marks):"";
    }

    public static bool Detach(DeckDefinition deck,DeckEntry entry)
    {
        int index=deck.commanders.IndexOf(entry);
        if(index<0)return false;
        deck.commanders.RemoveAt(index);
        if(index<(deck.commanderColors?.Length??0))deck.commanderColors=deck.commanderColors.Remove(index,1);
        Set(deck,-1,'-');
        return true;
    }
}
