using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

/// Clipboard formats are converted atomically: an invalid line never becomes a partial deck.
public sealed class DeckTextExchange
{
    public enum Format { MO, MTGA, MTGB }
    public sealed class Result
    {
        public DeckDefinition Deck;
        public readonly List<string> Errors=new List<string>();
        public bool Success=>Deck!=null && Errors.Count==0;
    }
    readonly Dictionary<string,List<CardDefinition>> names=new Dictionary<string,List<CardDefinition>>(StringComparer.OrdinalIgnoreCase);
    readonly Dictionary<string,CardDefinition> printings=new Dictionary<string,CardDefinition>(StringComparer.OrdinalIgnoreCase);
    readonly Dictionary<int,List<CardDefinition>> legacy=new Dictionary<int,List<CardDefinition>>();
    // MTGA exports an Alchemy release year (Y22), while Forge identifies each expansion (YMID).
    static readonly Dictionary<string,HashSet<string>> alchemyYearSets=new Dictionary<string,HashSet<string>>(StringComparer.OrdinalIgnoreCase)
    {
        ["Y22"]=new HashSet<string>(StringComparer.OrdinalIgnoreCase){"YMID","YNEO","YSNC"},
        ["Y23"]=new HashSet<string>(StringComparer.OrdinalIgnoreCase){"YDMU","YBRO","YONE"},
        ["Y24"]=new HashSet<string>(StringComparer.OrdinalIgnoreCase){"YWOE","YLCI","YMKM","YOTJ","YBLB"},
        ["Y25"]=new HashSet<string>(StringComparer.OrdinalIgnoreCase){"YDSK","YDFT","YTDM","YEOE"},
        ["Y26"]=new HashSet<string>(StringComparer.OrdinalIgnoreCase){"YECL","YSOS"},
        ["Y27"]=new HashSet<string>(StringComparer.OrdinalIgnoreCase){"YFRA"}
    };
    static string Key(string name)=>Regex.Replace((name??"").Normalize(NormalizationForm.FormKC).Replace('’','\''),@"\s+"," ").Trim();
    CardDefinition NumberedPrinting(string set,string number,List<CardDefinition> candidates)
    {
        if(candidates==null || string.IsNullOrEmpty(number))return null;
        if(printings.TryGetValue(set+"/"+number,out var exact) && candidates.Contains(exact))return exact;

        alchemyYearSets.TryGetValue(set,out var yearSets);
        var inSet=candidates.Where(c=>yearSets!=null ? yearSets.Contains(c.setCode) :
                string.Equals(c.setCode,set,StringComparison.OrdinalIgnoreCase) || string.Equals(c.printingSet,set,StringComparison.OrdinalIgnoreCase))
            .GroupBy(c=>c.PrintingKey,StringComparer.OrdinalIgnoreCase).Select(g=>g.First()).ToList();
        var matches=inSet.Where(c=>string.Equals(c.CollectorNumber,number,StringComparison.OrdinalIgnoreCase)).ToList();
        if(matches.Count>0)return matches.Count==1?matches[0]:null;

        // Arena can export 0 for an alphanumeric collector number. Only recover it
        // when the supplied name and set identify a single printing.
        if(number=="0")
            return inSet.Count==1 && Regex.IsMatch(inSet[0].CollectorNumber,@"[0-9]") &&
                Regex.IsMatch(inSet[0].CollectorNumber,@"[a-zA-Z]") ? inSet[0] : null;
        if(!Regex.IsMatch(number,@"^[0-9]+$"))return null;
        matches=inSet.Where(c=>Regex.Replace(c.CollectorNumber,@"[a-zA-Z]+$","")==number).ToList();
        return matches.Count==1?matches[0]:null;
    }
    readonly IReadOnlyDictionary<string,string> chineseNames;
    string ChineseName(string name)
    {
        if(chineseNames==null)return name;
        if(chineseNames.TryGetValue(name,out var translated))return translated;
        return name.Contains(" // ") ? string.Join(" // ",name.Split(new[]{" // "},StringSplitOptions.None)
            .Select(face=>chineseNames.TryGetValue(face,out var local)?local:face)) : name;
    }
    public DeckTextExchange(IEnumerable<CardDefinition> cards,IReadOnlyDictionary<string,string> chineseNames=null)
    {
        this.chineseNames=chineseNames;
        foreach(var card in cards.Where(c=>c!=null && !c.printingAmbiguous).OrderBy(c=>c.PrintingKey,StringComparer.OrdinalIgnoreCase))
        {
            if(string.IsNullOrEmpty(card.PrintingKey))continue;
            if(!printings.ContainsKey(card.PrintingKey))printings.Add(card.PrintingKey,card);
            AddName(card.cardName,card);
            if(chineseNames!=null)AddName(ChineseName(card.cardName),card);
            if(card.cardName.Contains(" // "))AddName(card.cardName.Split(new[]{" // "},StringSplitOptions.None)[0],card);
            if(!legacy.TryGetValue(card.cardID,out var list))legacy[card.cardID]=list=new List<CardDefinition>();
            list.Add(card);
        }
    }
    void AddName(string name,CardDefinition card)
    {
        string key=Key(name);if(key.Length==0)return;
        if(!names.TryGetValue(key,out var list))names[key]=list=new List<CardDefinition>();
        if(!list.Contains(card))list.Add(card);
    }
    public void AddAlias(string canonical,string translated)
    {
        if(names.TryGetValue(Key(canonical),out var values))foreach(var card in values.ToArray())AddName(translated,card);
    }
    public Result Import(string text)
    {
        var result=new Result();var deck=new DeckDefinition{name="Imported Deck"};
        if(string.IsNullOrWhiteSpace(text)){result.Errors.Add("请粘贴卡组文本。");return result;}
        if(text.Length>200000){result.Errors.Add("牌表过长（最多 200000 字符）。");return result;}
        string[] lines=text.TrimStart('\uFEFF').Replace("\r\n","\n").Replace('\r','\n').Split('\n');
        bool native=lines.Any(l=>Regex.IsMatch(l.Trim(),@"^(#name |#main$|!side$|#commander$)",RegexOptions.IgnoreCase));
        bool explicitSections=lines.Any(l=>Section(l.Trim().TrimEnd(':'),out _));
        int section=0,total=0;bool gap=false;
        for(int i=0;i<lines.Length;i++)
        {
            string line=lines[i].Trim();
            if(line.Length==0){if(total>0 && section==0)gap=true;continue;}
            if(line.StartsWith("#name ",StringComparison.OrdinalIgnoreCase)){deck.name=line.Substring(6).Trim();continue;}
            if(native && DeckRepository.TryReadCover(deck,line))continue;
            if(native && line.StartsWith("#commander-colors ",StringComparison.OrdinalIgnoreCase))
            { deck.commanderColors=line.Substring("#commander-colors ".Length).Trim().ToUpperInvariant();continue; }
            if(native && line.StartsWith("#spires ",StringComparison.OrdinalIgnoreCase))
            { deck.crypticSpiresColors=line.Substring("#spires ".Length).Trim().ToUpperInvariant();continue; }
            if(native && line.StartsWith("#main-order ",StringComparison.OrdinalIgnoreCase))
            {deck.mainOrder=line.Substring(12).Split(',').ToList();continue;}
            if(native && line.StartsWith("#sideboard-order ",StringComparison.OrdinalIgnoreCase))
            {deck.sideboardOrder=line.Substring(17).Split(',').ToList();continue;}
            if(line.StartsWith("#format ",StringComparison.OrdinalIgnoreCase))
            {
                string value=line.Substring(8).Trim().ToLowerInvariant();
                if(!DeckFormatLegality.Keys.Contains(value))result.Errors.Add($"第 {i+1} 行：未知赛制 {value}");
                else deck.format=value;
                continue;
            }
            if(line.StartsWith("#bracket ",StringComparison.OrdinalIgnoreCase))
            {
                if(!int.TryParse(line.Substring(9).Trim(),out int bracket) || bracket<0 || bracket>DeckCommander.MaxBracket)
                    result.Errors.Add($"第 {i+1} 行：指挥官分级须为 0 至 {DeckCommander.MaxBracket}");
                else deck.commanderBracket=bracket;
                continue;
            }
            if(line.StartsWith("#banlist ",StringComparison.OrdinalIgnoreCase))
            {
                string value=line.Substring(9).Trim();
                if(value!="current" && value!="none" && !Regex.IsMatch(value,@"^\d{4}-\d{2}-\d{2}$"))
                    result.Errors.Add($"第 {i+1} 行：禁表日期无效 {value}");
                else deck.banlist=value;
                continue;
            }
            if(line.StartsWith("Name ",StringComparison.OrdinalIgnoreCase)){deck.name=line.Substring(5).Trim();continue;}
            if(line.Equals("About",StringComparison.OrdinalIgnoreCase))continue;
            if(Section(line.TrimEnd(':'),out int next)){section=next;gap=false;continue;}
            if(line.StartsWith("//"))continue;
            if(line.StartsWith("#")){if(native)result.Errors.Add($"第 {i+1} 行：不支持的分区 {line}");continue;}
            bool sb=line.StartsWith("SB:",StringComparison.OrdinalIgnoreCase);if(sb)line=line.Substring(3).Trim();
            if(!explicitSections && !sb && gap){section=1;gap=false;}
            var match=Regex.Match(line,@"^(\d+)(?:[xX])?\s+(.+)$");
            if(!match.Success || !int.TryParse(match.Groups[1].Value,out int count) || count<1 || count>1000)
            {result.Errors.Add($"第 {i+1} 行：需要“数量 卡名”或“数量 系列/编号”。");continue;}
            string token=match.Groups[2].Value.Trim();CardDefinition card=null;
            if(printings.TryGetValue(token,out var exact))card=exact;
            else if(native && int.TryParse(token,out int id))
            {if(legacy.TryGetValue(id,out var versions) && versions.Count==1)card=versions[0];}
            else
            {
                // Deck sites append treatment/finish annotations to both Arena and MO text.
                // These are printing metadata, never part of the canonical card name.
                token=Regex.Replace(token,@"\s*<[^<>\r\n]+>",string.Empty).Trim();
                token=Regex.Replace(token,@"\s*(?:\((?:F|Foil|Nonfoil|Etched|Etched Foil)\)|\*[FE]\*)\s*$",string.Empty,RegexOptions.IgnoreCase).Trim();
                var printing=Regex.Match(token,@"^(.+?)\s+\(([^()]+)\)\s+(\S+)$");
                var bracket=Regex.Match(token,@"^(.+?)\s+\[([^\[\]]+)\](?:\s+#?(\S+))?$");
                string name=printing.Success?printing.Groups[1].Value:bracket.Success?bracket.Groups[1].Value:token;
                names.TryGetValue(Key(name),out var candidates);
                if(printing.Success)
                {
                    string set=printing.Groups[2].Value,number=printing.Groups[3].Value;
                    card=NumberedPrinting(set,number,candidates);
                }
                else if(bracket.Success && candidates!=null)
                {
                    string set=bracket.Groups[2].Value, number=bracket.Groups[3].Value;
                    // Legacy deck-site codes and Forge's Mystery Booster/List representation.
                    switch(set.ToUpperInvariant())
                    {
                        case "UZ":case "US":set="USG";break;
                        case "MI":set="MIR";break;
                    }
                    if(number.Length>0)card=NumberedPrinting(set,number,candidates);
                    else
                    {
                        var matches=candidates.Where(c=>string.Equals(c.setCode,set,StringComparison.OrdinalIgnoreCase)
                            || string.Equals(c.printingSet,set,StringComparison.OrdinalIgnoreCase)).ToList();
                        if(matches.Count==0 && set.Equals("MB1",StringComparison.OrdinalIgnoreCase))
                            matches=candidates.Where(c=>c.printingSet=="PLST").ToList();
                        if(matches.Count>0 && matches.Select(c=>Key(c.cardName)).Distinct(StringComparer.OrdinalIgnoreCase).Count()==1)card=matches[0];
                    }
                }
                else if(candidates!=null)
                {
                    // Different printings are allowed; different identities sharing an alias are not.
                    if(candidates.Select(c=>Key(c.cardName)).Distinct(StringComparer.OrdinalIgnoreCase).Count()==1)card=candidates[0];
                }
            }
            if(card==null){result.Errors.Add($"第 {i+1} 行：找不到或无法唯一识别 {token}");continue;}
            if(section==3){
                if(count!=1||DeckCompanion.Has(deck)||!DeckCompanion.IsCompanion(card))result.Errors.Add($"第 {i+1} 行：行侣分区必须是一张具有行侣异能的牌。");
                else deck.companion=new DeckEntry{setCode=card.setCode,collectorNumber=card.CollectorNumber,cardId=card.cardID,count=1};
                continue;
            }
            total+=count;if(total>1000){result.Errors.Add("卡组总张数超过 1000，未导入。");break;}
            var entries=sb?deck.sideboard:section switch{
                1=>deck.sideboard,2=>deck.commanders,4=>deck.attractions,5=>deck.contraptions,_=>deck.cards};
            var entry=entries.FirstOrDefault(e=>e.PrintingKey.Equals(card.PrintingKey,StringComparison.OrdinalIgnoreCase));
            if(entry==null){entry=new DeckEntry{setCode=card.setCode,collectorNumber=card.CollectorNumber,cardId=card.cardID,count=0};entries.Add(entry);}
            entry.count+=count;
        }
        if(DeckCompanion.Has(deck)&&!deck.sideboard.Any(e=>e.PrintingKey==deck.companion.PrintingKey))deck.sideboard.Add(DeckCompanion.Copy(deck.companion));
        deck.NormalizeCover();
        if(total==0 && result.Errors.Count==0)result.Errors.Add("未找到卡牌条目。");
        if(!DeckCopyOrder.IsValid(deck.cards,deck.mainOrder,1000) || !DeckCopyOrder.IsValid(deck.sideboard,deck.sideboardOrder,1000))
            result.Errors.Add("逐张排列与牌表中的数量不一致。");
        // Check the final format and banlist, which may be declared after the cards.
        foreach(var entry in deck.cards.Concat(deck.sideboard).Concat(deck.commanders))
            if(printings.TryGetValue(entry.PrintingKey,out var imported) && DeckFormatLegality.ExcludesFromPool(imported,deck.format,deck.banlist))
                result.Errors.Add(imported.CasualOrigin != CasualCardOrigin.None
                    ? $"此牌仅限 N/A 卡池：{entry.PrintingKey} {imported.cardName}"
                    : $"指挥官赛制不能使用此数字专属版本：{entry.PrintingKey} {imported.cardName}");
        // Preserve quantities, including draft/casual lists. Full legality belongs to match validation.
        deck.commanderBracket=DeckCommander.EffectiveBracket(deck.format,deck.commanderBracket);
        if(!string.IsNullOrEmpty(deck.commanderColors)&&!DeckCommanderColors.Valid(deck,out string colorError))
            result.Errors.Add(colorError);
        if(!string.IsNullOrEmpty(deck.crypticSpiresColors)&&!SpiresChoices.Valid(deck,out string spiresError))
            result.Errors.Add(spiresError);
        if(result.Errors.Count==0)result.Deck=deck;
        return result;
    }
    static bool Section(string line,out int section)
    {
        switch(line.ToLowerInvariant())
        {
            case "deck":case "main":case "mainboard":case "maindeck":case "#main":case "デッキ":case "牌组":case "套牌":case "主牌":section=0;return true;
            case "sideboard":case "side":case "!side":case "#side":case "备牌":case "サイドボード":section=1;return true;
            case "commander":case "#commander":case "!commander":case "指挥官":case "統率者":section=2;return true;
            case "companion":case "#companion":case "行侣":case "同伴":case "相棒":section=3;return true;
            case "#attractions":section=4;return true;
            case "#contraptions":section=5;return true;
            default:section=0;return false;
        }
    }
    public string Export(DeckDefinition deck,Format format) =>
        ExportText(deck,format,entry=>printings.TryGetValue(entry.PrintingKey,out var card)?card:null);

    public static string ExportText(DeckDefinition deck,Format format,Func<DeckEntry,CardDefinition> resolve)
    {
        if(deck==null)throw new ArgumentException("没有卡组。");
        if(format==Format.MTGB)return DeckRepository.SerializeLineDeck(deck);
        if(format==Format.MO&&DeckCompanion.Has(deck))throw new ArgumentException("MO 纯文本不能保留行侣指定，请使用 MTGA 或 MTGB 格式。");
        if(format==Format.MO && deck.commanders.Count>0)throw new ArgumentException("MO 纯文本不能保留当前卡组的指挥官标记，请使用 MTGA 或 MTGB 格式。");
        var lines=new List<string>();
        void Add(IEnumerable<DeckEntry> entries)
        {
            foreach(var entry in entries)
            {
                var card=resolve(entry);
                if(card==null)throw new ArgumentException("无法导出未识别的卡牌："+entry.PrintingKey);
                if(card.customContent)throw new ArgumentException(format+" 不支持 DIY 卡牌："+card.cardName);
                lines.Add(entry.count+" "+card.cardName+(format==Format.MTGA?" ("+card.setCode+") "+card.CollectorNumber:""));
            }
        }
        if(format==Format.MTGA&&DeckCompanion.Has(deck)){lines.Add("Companion");Add(new[]{deck.companion});lines.Add("");}
        if(format==Format.MTGA && deck.commanders.Count>0){lines.Add("Commander");Add(deck.commanders);lines.Add("");}
        if(format==Format.MTGA)lines.Add("Deck");Add(deck.cards);
        if(deck.sideboard.Count>0){lines.Add("");if(format==Format.MTGA)lines.Add("Sideboard");Add(deck.sideboard);}
        return string.Join("\n",lines)+"\n";
    }
}
