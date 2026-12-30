using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using UnityEngine;

public static class DeckCommanderInspector
{
    [Serializable] public sealed class Result { public string[] legal,partners;public string problem,error;public int identity; [NonSerialized] internal bool native; }
    [Serializable] sealed class Config { public string format,commanderColors,companionKey;public List<DeckEntry> cards,sideboard,commanders,candidates; }
    static readonly Dictionary<string,Task<Result>> cache=new();
    public static Task<Result> Inspect(DeckDefinition deck,CardDefinition candidate=null)
    {
        var config=new Config{format=deck.format,commanderColors=deck.commanderColors,companionKey=DeckCompanion.Has(deck)?deck.companion.PrintingKey:"",cards=deck.cards,sideboard=deck.sideboard,commanders=deck.commanders,candidates=new()};
        if(candidate!=null&&!candidate.customContent&&!candidate.printingAmbiguous)config.candidates.Add(new DeckEntry{setCode=candidate.setCode,collectorNumber=candidate.CollectorNumber,count=1});
        string json=JsonUtility.ToJson(config);
        if(cache.TryGetValue(json,out var existing)&&(!existing.IsCompleted||existing.Status==TaskStatus.RanToCompletion&&existing.Result.error==null))return existing;
        var task = InspectSnapshot(json);
        if(cache.Count>32)cache.Clear();
        cache[json]=task;
        return task;
    }

    static async Task<Result> InspectSnapshot(string json)
    {
        // Use the same immutable request as the cache key, even if the editor
        // changes the selected commander while the rules index is loading.
        try
        {
            await DeckEditorRules.LoadAsync();
            return InspectRegistered(JsonUtility.FromJson<Config>(json)) ?? new Result { error="engine" };
        }
        catch (Exception) { return new Result { error="engine" }; }
    }

    // Resolve the same exact printings as the room. Preview candidates contribute
    // to eligibility only, never to deck size, identity or the copy limit.
    static Result InspectRegistered(Config request)
    {
        if (!DeckCommander.IsFormat(request.format)) return null;
        var leaders = request.commanders ?? new List<DeckEntry>();
        var main = request.cards ?? new List<DeckEntry>();
        var side = request.sideboard ?? new List<DeckEntry>();
        bool brawl = request.format == "brawl";
        var cards = CardDatabaseRepository.LoadAll();
        var leadersResolved = new List<CardDefinition>();
        var legal = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var partners = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var counts = new Dictionary<string,long>(StringComparer.Ordinal);
        var choice = new DeckDefinition { commanders=leaders, commanderColors=request.commanderColors };
        int identity = DeckCommanderColors.Mask(choice), required = 0, basicColors = 0;
        HashSet<string> exemptions = null;
        bool copies = false, loneBackground = false;
        bool sideValid = side.Count == (string.IsNullOrEmpty(request.companionKey) ? 0 : 1);
        long size = leaders.Count;

        bool InspectSection(List<DeckEntry> section, bool leader=false, bool reserve=false, bool preview=false)
        {
            if (section == null) return true;
            foreach (var entry in section)
            {
                if (entry == null || entry.count <= 0) return false;
                var card = DeckRepository.ResolveCard(entry,cards);
                var rule = DeckEditorRules.Get(card);
                if (rule == null || !string.Equals(card.PrintingKey,entry.PrintingKey,StringComparison.OrdinalIgnoreCase))
                    return false;
                bool eligible = brawl ? rule.brawl : rule.commander;
                if (eligible) legal.Add(card.PrintingKey);
                if (leader)
                {
                    // Faceless One is also a creature and can lead without a partner.
                    loneBackground = leaders.Count == 1 && !card.HasType(CardType.Creature) &&
                        card.subtypes?.Split(' ').Contains("Background") == true;
                    if (rule.exemptions?.Length > 0)
                    {
                        exemptions ??= new HashSet<string>(StringComparer.Ordinal);
                        exemptions.UnionWith(rule.exemptions);
                    }
                    leadersResolved.Add(card);
                    identity |= rule.identity;
                }
                else
                {
                    if (!brawl && leaders.Count == 1 && eligible && card.cardName != leadersResolved[0].cardName &&
                        DeckEditorRules.CanPartner(leadersResolved[0],card))
                        partners.Add(card.PrintingKey);
                    if (preview) continue;
                    if (reserve)
                        sideValid &= entry.count == 1 && DeckEditorRules.CompanionIndex(card) >= 0 &&
                            string.Equals(card.PrintingKey,request.companionKey,StringComparison.OrdinalIgnoreCase);
                    else size += entry.count;

                    if (!reserve && brawl && identity == 0 && rule.land && card.HasSupertype(CardSupertype.Basic))
                        basicColors |= rule.identity;
                    else if (exemptions?.Contains(card.cardName) != true)
                        required |= rule.identity;
                }
                string name = DeckRepository.GetCopyLimitKey(entry,card);
                counts.TryGetValue(name,out long n);
                counts[name] = n + entry.count;
                copies |= counts[name] > DeckRepository.CopyLimit(card,request.format);
            }
            return true;
        }

        if (!InspectSection(leaders,leader:true) || !InspectSection(main) ||
            !InspectSection(side,reserve:true) || !InspectSection(request.candidates,preview:true)) return null;
        bool illegalIdentity = (required & ~identity) != 0 || (basicColors & (basicColors - 1)) != 0;
        string problem = leaders.Count == 0 ? "missing" :
            leaders.Count > (brawl ? 1 : 2) || leaders.Any(e=>e.count != 1) ? "invalid" :
            !DeckCommanderColors.Valid(choice,out _) ? "commander-color" :
            loneBackground || leadersResolved.Any(c=>!legal.Contains(c.PrintingKey)) ? "commander" :
            leaders.Count==2 && !DeckEditorRules.CanPartner(leadersResolved[0],leadersResolved[1]) ? "partners" :
            illegalIdentity ? "identity" : size != 100 ? "size" : copies ? "copies" : !sideValid ? "sideboard" : "";
        return new Result { legal=legal.ToArray(), partners=partners.ToArray(), identity=identity, problem=problem, native=true };
    }

    public static string Status(Result result)
    {
        string T(string zh,string en,string ja)=>DeckCompanion.Text(zh,en,ja);
        if(result==null)return T("正在检查主将与构筑条件…","Checking commanders and construction…","統率者と構築条件を確認中…");
        if(result.error!=null)return T("暂时无法检查主将，请重试。","Commander check unavailable; retry.","統率者を確認できません。再試行してください。");
        return result.problem switch {
            ""=>T("符合主将构筑条件；禁牌表另行标示。","Meets commander construction rules; bans are marked separately.","統率者の構築条件を満たしています。禁止カードは別途表示します。"),
            "missing"=>T("尚未指定主将。","No commander designated.","統率者が未指定です。"),
            "commander-color"=>T("请在卡组编辑中为主将选择颜色并保存。","Choose a commander color in the deck editor and save.","デッキ編集で統率者の色を選択して保存してください。"),
            "identity"=>T("牌组包含不符合主将标识色的牌。","The deck contains cards outside its commanders' color identity.","統率者の固有色に合わないカードがあります。"),
            "partners"=>T("这两张牌不能共同担任主将。","These cards cannot be partner commanders.","この２枚を共に統率者にはできません。"),
            "commander"=>T("当前主将不符合资格。","The commander is not eligible.","統率者の資格を満たしていません。"),
            "copies"=>T("同名牌数量超过构筑上限。","A card exceeds its copy limit.","同名カードが枚数制限を超えています。"),
            "sideboard"=>T("备牌数量不符合构筑条件。","Sideboard size does not meet construction rules.","サイドボードの枚数が構築条件を満たしていません。"),
            "size"=>T("牌组必须包含主将在内共 100 张牌。","The deck must contain 100 cards including commanders.","統率者を含め100枚のデッキが必要です。"),
            _=>T("牌组尚不符合主将构筑条件。","The deck does not meet commander construction rules.","統率者の構築条件を満たしていません。")
        };
    }
}
