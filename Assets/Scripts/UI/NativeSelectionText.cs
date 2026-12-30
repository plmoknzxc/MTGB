using System;
using System.Collections.Generic;
using System.Text.RegularExpressions;

// The engine scripts combine the choice, count, object, restrictions and purpose.
// Only emit a translation when the complete instruction can be accounted for.
internal static class NativeSelectionText
{
    static Dictionary<string,string> scriptPrompts;
    static readonly List<(string before,string after,string text)> targetQuestions=new();

    // Unusual script instructions can describe several different targets or
    // a particular result. Keep their full wording together.
    internal static bool TryScriptPrompt(string source, DuelCardView card, out string localized)
    {
        localized=null;
        if(GamePreferences.Language!="zh-CN" || string.IsNullOrEmpty(source))return false;
        if(scriptPrompts==null) {
            var index=new Dictionary<string,string>(StringComparer.Ordinal);
            var asset=UnityEngine.Resources.Load<UnityEngine.TextAsset>("NativeChoicePromptsZh");
            if(asset!=null) {
                foreach(var row in asset.text.Split('\n')) {
                    int tab=row.IndexOf('\t');
                    if(tab<=0)continue;
                    string prompt=row.Substring(0,tab).TrimEnd('.');
                    string text=row.Substring(tab+1).TrimEnd('\r');
                    int marker=prompt.IndexOf("TARGETS",StringComparison.Ordinal);
                    if(marker>=0)targetQuestions.Add((prompt.Substring(0,marker),prompt.Substring(marker+7),text));
                    index[prompt]=text.Replace("{目标}","所选目标");
                }
                UnityEngine.Resources.UnloadAsset(asset);
            }
            scriptPrompts=index;
        }
        string key=source.Trim().TrimEnd('.');
        if(scriptPrompts.TryGetValue(key,out localized))return true;
        foreach(var question in targetQuestions) {
            int length=key.Length-question.before.Length-question.after.Length;
            if(length<=0 || !key.StartsWith(question.before,StringComparison.Ordinal) || !key.EndsWith(question.after,StringComparison.Ordinal))continue;
            string names=key.Substring(question.before.Length,length);
            if(!GamePreferences.TryObjectName(names,out var targets)) {
                // A comma may be part of a legendary card's name. Split only
                // at unambiguous object-number or final conjunction boundaries.
                var parts=Regex.Split(names,@"(?<=\d\))(?:, (?:and )?| and )");
                if(parts.Length==1)parts=Regex.Split(names,@",? and ");
                var local=new List<string>();
                foreach(var part in parts) {
                    if(!GamePreferences.TryObjectName(part,out var name)){local.Clear();break;}
                    local.Add(name);
                }
                if(local.Count==0)continue;
                targets=string.Join("、",local);
            }
            localized=question.text.Replace("{目标}",targets);
            return true;
        }
        if(card==null || card.faceDown || string.IsNullOrEmpty(card.name) || !key.Contains(card.name))return false;
        return scriptPrompts.TryGetValue(key.Replace(card.name,"CARDNAME"),out localized)
            || scriptPrompts.TryGetValue(key.Replace(card.name,"NICKNAME"),out localized);
    }

    static readonly Regex Choice = new Regex(
        @"^(?:Select|Choose) (?:(?<count>any number of|up to (?:one|two|three|four|five|six|seven|ten|X|\d+)|one|two|three|four|five|six|seven|ten|X|\d+) )?(?:(?<other>another|other) |(?:a|an) )?(?:(?<target>target) )?(?<body>.+?)\.?\z",
        RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
    static readonly Regex Stat = new Regex(
        @" with (?<total>total )?(?<stat>mana value|power|toughness|converted mana cost) (?:(?<pre>less than or equal to|greater than or equal to|less than|greater than|equal to) )?(?<n>\d+|X)(?<post> or less| or greater)?\z",
        RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
    static readonly Dictionary<string,string> Terms = new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase) {
        {"a",""},{"an",""},{"card","牌"},{"permanent","永久物"},{"player","牌手"},{"opponent","对手"},{"spell","咒语"},{"ability","异能"},
        {"other","其他"},{"another","另一个"},{"target","目标"},{"any target","任意一个目标"},{"any targets","任意目标"},
        {"attacking","进行攻击的"},{"blocking","进行阻挡的"},{"unblocked","未受阻挡的"},{"blocked","被阻挡的"},
        {"tapped","已横置的"},{"untapped","未横置的"},{"enchanted","已结附的"},{"equipped","已佩带的"},
        {"white","白色"},{"blue","蓝色"},{"black","黑色"},{"red","红色"},{"green","绿色"},{"colorless","无色"},{"multicolored","多色"},
        {"activated","起动式"},{"triggered","触发式"},{"mana","法术力"},{"counter","指示物"},{"counterspell","反击咒语"},
        {"graveyard","坟墓场"},{"hand","手牌"},{"library","牌库"},{"elves","妖精"},{"allies","伙伴"},{"dwarves","矮人"},
        {"or","或"},{"and","和"},{"and/or","和／或"},{",","、"}
    };
    static readonly Dictionary<string,string> Conditions = new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase) {
        {"you control","由你操控"},{"you own","由你拥有"},{"you don't control","不由你操控"},{"you do not control","不由你操控"},
        {"an opponent controls","由对手操控"},{"your opponent controls","由对手操控"},{"your opponents control","由对手操控"},
        {"that player controls","由该牌手操控"},{"defending player controls","由防御牌手操控"},{"damaged player controls","由受到伤害的牌手操控"},
        {"in your graveyard","在你的坟墓场中"},{"from your graveyard","在你的坟墓场中"},{"in a graveyard","在坟墓场中"},
        {"from a graveyard","在坟墓场中"},{"in graveyards","在坟墓场中"},{"from graveyards","在坟墓场中"},
        {"in an opponent's graveyard","在对手的坟墓场中"},{"from an opponent's graveyard","在对手的坟墓场中"},
        {"in your hand","在你的手牌中"},{"from your hand","在你的手牌中"},{"from your library","在你的牌库中"},
        {"in exile","在放逐区中"},{"on the battlefield","在战场上"},{"on the stack","在堆叠上"},
        {"attacking you","正在攻击你"},
        {"that entered this turn","于本回合进场"},{"that attacked this turn","于本回合攻击过"},
        {"that attacked you this turn","于本回合攻击过你"},{"that was dealt damage this turn","本回合受过伤害"},
        {"with a +1/+1 counter on it","上面有+1/+1指示物"},{"with a counter on it","上面有指示物"}
    };
    static readonly Dictionary<string,string> Purposes = new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase) {
        {"to destroy","消灭所选目标"},{"to exile","放逐所选目标"},{"to tap","横置所选目标"},{"to untap","重置所选目标"},
        {"to tap or untap","横置或重置所选目标"},{"to bounce","将所选目标移回其拥有者手上"},
        {"to return to your hand","将所选牌移回你手上"},{"to gain control of","获得所选目标的操控权"},
        {"to sacrifice","牺牲所选对象"},{"to distribute damage to","向所选目标分配伤害"},{"to distribute counters to","向所选目标分配指示物"},
        {"to fight","与所选目标互斗"},{"to deal damage to","对所选目标造成伤害"}
    };

    internal static bool TryTranslate(string source,out string translated)
    {
        translated=source;
        if(GamePreferences.Language!="zh-CN" || string.IsNullOrEmpty(source) || source.IndexOf('\n')>=0) return false;
        if(!source.StartsWith("Select ",StringComparison.OrdinalIgnoreCase) && !source.StartsWith("Choose ",StringComparison.OrdinalIgnoreCase))return false;
        var match=Choice.Match(source.TrimEnd());
        if(!match.Success)return false;
        string body=match.Groups["body"].Value;
        var details=new List<string>();
        string purpose=TakeSuffix(ref body,Purposes);
        var damage=Regex.Match(body,@" to deal (\d+) damage(?: to)?\z");
        if(damage.Success){purpose="对所选目标造成"+damage.Groups[1].Value+"点伤害";body=body.Substring(0,damage.Index);}
        while(body.Length>0) {
            var stat=Stat.Match(body);
            if(stat.Success) {
                string before=stat.Groups["pre"].Value.ToLowerInvariant(),after=stat.Groups["post"].Value.ToLowerInvariant();
                if(before.Length>0&&after.Length>0)return false;
                string relation=(before+after) switch {"less than or equal to" or " or less"=>"不大于","greater than or equal to" or " or greater"=>"不小于",
                    "less than"=>"小于","greater than"=>"大于",_=>"等于"};
                string property=stat.Groups["stat"].Value.ToLowerInvariant() switch {"power"=>"力量","toughness"=>"防御力",_=>"法术力值"};
                details.Insert(0,property+(stat.Groups["total"].Success?"总和":"")+relation+stat.Groups["n"].Value);
                body=body.Substring(0,stat.Index);continue;
            }
            string condition=TakeSuffix(ref body,Conditions);
            if(condition==null)break;
            details.Insert(0,condition);
        }
        var words=Regex.Split(body.Replace(", or "," or ").Replace(", and/or "," and/or ").Replace(", and "," and ").Replace(", ", " , "),@"\s+");
        var noun=new System.Text.StringBuilder();
        foreach(var word in words) {
            string local=Word(word);
            if(local==null)return false;
            noun.Append(local);
        }
        if(noun.Length==0)return false;
        string count=match.Groups["count"].Value.ToLowerInvariant();
        bool optional=count.StartsWith("up to ",StringComparison.OrdinalIgnoreCase);
        if(optional)count=count.Substring(6);
        string quantity=count switch {"one"=>"1","two"=>"2","three"=>"3","four"=>"4","five"=>"5","six"=>"6","seven"=>"7","ten"=>"10","x"=>"X",_=>count};
        string objectName=noun.ToString().Replace("非衍生物生物","非衍生的生物");
        string measure=objectName.EndsWith("牌",StringComparison.Ordinal)?"张":objectName is "对手" or "牌手"?"位":"个";
        string countText=count=="any number of"?"任意数量的":quantity.Length==0?"":(optional?"至多":"")+quantity+measure;
        translated="选择"+countText+(match.Groups["other"].Success?"其他":"")+(match.Groups["target"].Success?"目标":"")+objectName
            +(details.Count>0?"（"+string.Join("，",details)+"）":"")+(purpose==null?"。":"。"+purpose+"。");
        return true;
    }

    static string TakeSuffix(ref string body,Dictionary<string,string> forms)
    {
        // Match from a word boundary and prefer the longest complete clause.
        for(int space=body.IndexOf(' ');space>=0;space=body.IndexOf(' ',space+1)) {
            if(!forms.TryGetValue(body.Substring(space+1),out var translated))continue;
            body=body.Substring(0,space);
            if(body.EndsWith(" that",StringComparison.OrdinalIgnoreCase))body=body.Substring(0,body.Length-5);
            return translated;
        }
        return null;
    }
    static string Word(string word)
    {
        if(Terms.TryGetValue(word,out var translated))return translated;
        var type=CardTypeText.Term(word);
        if(!string.Equals(type,word,StringComparison.OrdinalIgnoreCase) && Regex.IsMatch(type,@"[\u3400-\u9fff]"))return type;
        if(word.StartsWith("non",StringComparison.OrdinalIgnoreCase)&&word.Length>3) {
            var positive=Word(word.Substring(3).TrimStart('-'));
            if(positive!=null && positive.Length>0)return "非"+positive;
        }
        if(word.EndsWith("s",StringComparison.OrdinalIgnoreCase)&&word.Length>1)return Word(word.Substring(0,word.Length-1));
        return null;
    }
}
