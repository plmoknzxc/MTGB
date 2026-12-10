internal static partial class NativeGeneratedText
{
    private static string ForLocale(string zh,string en,string ja) => GamePreferences.Language switch { "zh-CN"=>zh, "ja-JP"=>ja, _=>en };
    internal static string SearchRule(string rule,System.Func<int,string> playerName) {
        if(rule!=null&&rule.StartsWith("Player ",System.StringComparison.Ordinal)) {
            var freeCast=System.Text.RegularExpressions.Regex.Match(rule,@"^Player (\d+) may cast (.+) without paying its mana cost\.\z");
            if(freeCast.Success&&int.TryParse(freeCast.Groups[1].Value,out int seat)&&GamePreferences.IsCardIdentity(freeCast.Groups[2].Value)) {
                string who=playerName(seat);
                string card=GamePreferences.CardFaceName(freeCast.Groups[2].Value);
                return ForLocale($"{who}可以施放{card}，且无需支付其法术力费用。",rule,$"{who}はマナ・コストを支払わずに{card}を唱えてもよい。");
            }
            var look=System.Text.RegularExpressions.Regex.Match(rule,@"^Player (\d+) looks at Face-down card \(([A-Z]?\d+)\)\.\z");
            if(look.Success&&int.TryParse(look.Groups[1].Value,out int observer)) {
                string who=playerName(observer),id=look.Groups[2].Value;
                return ForLocale($"{who}检视盖牌（{id}）。",rule,$"{who}は裏向きのカード（{id}）を見る。");
            }
        }
        var dividedSearch=System.Text.RegularExpressions.Regex.Match(rule??"",@"^Player (?<owner>\d+) searches their library for up to four cards with different names and reveals them\. Player (?<chooser>\d+) chooses two of those cards\. Player \k<owner> puts the chosen cards into their graveyard and the rest into their hand\. Then Player \k<owner> shuffles\.\s*$");
        if(dividedSearch.Success) {
            string Name(string group)=>playerName(int.Parse(dividedSearch.Groups[group].Value));
            string owner=Name("owner"),chooser=Name("chooser");
            return ForLocale(owner+"从自己的牌库中搜寻至多四张不同名的牌并展示。\n"+chooser+"选择其中两张。\n"+owner+"将所选牌置入自己的坟墓场，其余牌置于手上，然后洗牌。",rule,
                owner+"は自分のライブラリーから名前の異なるカードを最大４枚探し、公開する。\n"+chooser+"はそのうち２枚を選ぶ。\n"+owner+"は選ばれたカードを自分の墓地に、残りを手札に加える。その後ライブラリーを切り直す。");
        }
        const string typePattern="Plains|Island|Swamp|Mountain|Forest|basic land|land|creature|artifact|enchantment|instant|sorcery";
        var search=System.Text.RegularExpressions.Regex.Match(rule??"",@"^Player \d+ searches their library for an? (?<type>"+typePattern+@")(?: or (?<other>"+typePattern+@"))? card, (?<reveal>reveals it, )?puts it (?<destination>into their hand|onto the battlefield(?<tapped> tapped)?), then shuffles\.$");
        if(search.Success){
            string Type(string type)=>type switch{"Plains"=>ForLocale("平原","Plains","平地"),"Island"=>ForLocale("海岛","Island","島"),"Swamp"=>ForLocale("沼泽","Swamp","沼"),"Mountain"=>ForLocale("山脉","Mountain","山"),"Forest"=>ForLocale("树林","Forest","森"),"basic land"=>ForLocale("基本地","basic land","基本土地"),_=>GamePreferences.T(char.ToUpperInvariant(type[0])+type.Substring(1))};
            string type=search.Groups["type"].Value,other=search.Groups["other"].Value;
            string local=Type(type)+(other.Length>0?ForLocale("或"," or ","か")+Type(other):"");
            bool hand=search.Groups["destination"].Value=="into their hand",reveal=search.Groups["reveal"].Success,tapped=search.Groups["tapped"].Success;
            return ForLocale("从你的牌库中搜寻一张"+local+"牌，"+(reveal?"展示该牌，":"")+(hand?"将它置于手上":tapped?"将它横置放进战场":"将它放进战场")+"，然后洗牌。",
                "Search your library for a "+type+(other.Length>0?" or "+other:"")+" card, "+(reveal?"reveal it, ":"")+(hand?"put it into your hand":"put it onto the battlefield"+(tapped?" tapped":""))+", then shuffle.",
                "あなたのライブラリーから"+local+"カード１枚を探し、"+(reveal?"公開して":"")+(hand?"手札に加える":(tapped?"タップ状態で":"")+"戦場に出す")+"。その後ライブラリーを切り直す。");
        }
        return rule;
    }
    internal static string PublicRule(string rule) {
        if (rule?.StartsWith("• ",System.StringComparison.Ordinal) == true) {
            string mode = rule.Substring(2);
            if (!mode.StartsWith("• ",System.StringComparison.Ordinal))
                return "• " + GamePreferences.NativeText(mode);
        }
        int reminder=rule?.IndexOf(" (",System.StringComparison.Ordinal)??-1;
        string keywordName=reminder>=0?rule.Substring(0,reminder):rule;
        if(!string.IsNullOrEmpty(keywordName)&&keywordName.Length<=40)foreach(var entry in DeckKeywordGlossary.All) {
            if(keywordName!=entry.English)continue;
            if(reminder<0)return entry.Name;
            if(rule==entry.English+" ("+entry.EnglishHelp+")")return entry.Name+"（"+entry.Help+"）";
            break;
        }
        var explore=System.Text.RegularExpressions.Regex.Match(rule??"",@"^(?<name>.+?)(?: \(\d+\))? explores\.\s*$");
        if(explore.Success) {
            string name=GamePreferences.CardFaceName(explore.Groups["name"].Value);
            return ForLocale(name+"勘察。",rule,name+"は探検を行う。");
        }
        var munitions=System.Text.RegularExpressions.Regex.Match(rule??"",@"^When this token leaves the battlefield, it deals (?<damage>\d+) damage to any target\.$");
        if(munitions.Success)return ForLocale("当此衍生物离开战场时，它对任意一个目标造成 "+munitions.Groups["damage"].Value+" 点伤害。",rule,
            "このトークンが戦場を離れたとき、１つを対象とする。これはそれに"+munitions.Groups["damage"].Value+"点のダメージを与える。");
        var keyword=System.Text.RegularExpressions.Regex.Match(rule??"",@"^(Cascade|Storm|Suspend|Rebound|Replicate|Conspire|Demonstrate) - (.+)$");
        if(keyword.Success) {
            string name=keyword.Groups[1].Value;
            string translated=name;
            foreach(var entry in DeckKeywordGlossary.All)if(entry.English==name){translated=entry.Name;break;}
            return translated+" — "+GamePreferences.CardFaceName(keyword.Groups[2].Value);
        }
        return rule switch {
        "Surveil 1. (Look at the top card of your library. You may put it into your graveyard.)" or
        "Surveil 1. (Look at the top card of your library. You may put that card into your graveyard.)" =>
            ForLocale("刺探1。（检视你的牌库顶牌。你可以将该牌置入你的坟墓场。）",rule,"諜報１を行う。（あなたのライブラリーの一番上にあるカード１枚を見る。それをあなたの墓地に置いてもよい。）"),
        "Draw a card." => ForLocale("抓一张牌。",rule,"カード１枚を引く。"),
        "You may sacrifice a creature. If you do, create a 4/4 green Beast creature token with trample." =>
            ForLocale("你可以牺牲一个生物。若你如此作，则派出一个4/4绿色、具践踏异能的野兽衍生生物。",rule,"クリーチャー１体を生け贄に捧げてもよい。そうしたなら、トランプルを持つ緑の４/４のビースト・クリーチャー・トークン１体を生成する。"),
        "Whenever a creature you control dies, put a loyalty counter on each planeswalker you control." =>
            ForLocale("每当一个由你操控的生物死去时，在每个由你操控的鹏洛客上各放置一个忠诚指示物。",rule,"あなたがコントロールしているクリーチャー１体が死亡するたび、あなたがコントロールしている各プレインズウォーカーの上にそれぞれ忠誠カウンター１個を置く。"),
        "Target creature you control deals damage equal to its power to target creature or planeswalker an opponent controls." =>
            ForLocale("目标由你操控的生物对目标由对手操控的生物或鹏洛客造成等同于其力量的伤害。",rule,"あなたがコントロールしているクリーチャー１体と対戦相手がコントロールしているクリーチャーやプレインズウォーカー１体を対象とする。前者は後者に自身のパワーに等しい点数のダメージを与える。"),
        "Target planeswalker you control deals damage equal to its loyalty to target creature or planeswalker an opponent controls." =>
            ForLocale("目标由你操控的鹏洛客对目标由对手操控的生物或鹏洛客造成等同于其忠诚的伤害。",rule,"あなたがコントロールしているプレインズウォーカー１体と対戦相手がコントロールしているクリーチャーやプレインズウォーカー１体を対象とする。前者は後者に自身の忠誠度に等しい点数のダメージを与える。"),
        "This token can block only creatures with flying." =>
            ForLocale("此衍生物只能阻挡具有飞行异能的生物。",rule,"このトークンは飛行を持つクリーチャーしかブロックできない。"),
        "{1}, {T}, Sacrifice this token: Target creature you control explores. Activate only as a sorcery. (Reveal the top card of your library. Put that card into your hand if it's a land. Otherwise, put a +1/+1 counter on that creature, then put the card back or put it into your graveyard.)" =>
            ForLocale("{1}，{T}，牺牲此衍生物：目标由你操控的生物勘察。只能于法术时机起动。（展示你的牌库顶牌。若是地，将它置于手上。否则，在该生物上放置一个+1/+1指示物，然后将该牌放回牌库顶或置入你的坟墓场。）",rule,
                "{1}、{T}、このトークンを生け贄に捧げる：あなたがコントロールするクリーチャー１体を対象とする。それは探検を行う。起動はソーサリーとしてのみ行う。（あなたのライブラリーの一番上のカードを公開する。それが土地なら手札に加える。そうでないなら、そのクリーチャーに+1/+1カウンター１個を置き、そのカードを戻すかあなたの墓地に置く。）"),
        "{T}, Sacrifice CARDNAME: Look at the top card of target player's library." =>
            ForLocale("{T}，牺牲此牌：检视目标牌手的牌库顶牌。",rule,"{T}、このカードを生け贄に捧げる：プレイヤー１人を対象とする。そのプレイヤーのライブラリーの一番上のカードを見る。"),
        "Evoke (You may cast this spell for its evoke cost. If you do, it's sacrificed when it enters.)" =>
            ForLocale("呼魂（你可以支付此咒语的呼魂费用来施放它。若如此，当它进战场时，牺牲它。）",rule,"想起（あなたはこの呪文を想起コストで唱えてもよい。そうしたなら、戦場に出たときそれを生け贄に捧げる。）"),
        "Draw a card at the beginning of the next turn's upkeep." =>
            ForLocale("在下个回合的维持开始时，抓一张牌。",rule,"次のターンのアップキープの開始時に、カード１枚を引く。"),
        "Draw a card at the beginning of the next upkeep." =>
            ForLocale("在下个维持开始时，抓一张牌。",rule,"次のアップキープの開始時に、カード１枚を引く。"),
        "Until the end of your next turn, you may play that card." =>
            ForLocale("直到你的下个回合结束，你可以使用该牌。",rule,"あなたの次のターンの終了時まで、あなたはそのカードをプレイしてもよい。"),
        "You may play that card this turn." =>
            ForLocale("本回合中，你可以使用该牌。",rule,"このターン、あなたはそのカードをプレイしてもよい。"),
        _ => rule
        };
    }
}
