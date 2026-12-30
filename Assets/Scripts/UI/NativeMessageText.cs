using System;
using System.Linq;
using System.Text.RegularExpressions;

// Small grammars for engine result messages, with typed numbers and identities.
// Printed effects continue to use their exact source paragraph.
internal static class NativeMessageText
{
    private const string ManaSymbols=@"(?:\{[0-9WUBRGCSPXYZ/]+\})+";
    // Old command recordings may contain a negative waterbend count.
    internal static bool TryRemainingMana(string line,out string cost,out int additional)
    {
        var match=Regex.Match(line,@"^Remaining mana cost is ("+ManaSymbols+@"|0)(?:\. You may select up to (-?\d+) more artifact or creature\(s\))?\.?\z");
        cost=match.Groups[1].Value;
        additional=int.TryParse(match.Groups[2].Value,out int n) && n>=0?n:-1;
        return match.Success;
    }
    static string L(string zh, string ja) => GamePreferences.Language == "ja-JP" ? ja : zh;
    internal static bool UnsafeArguments(Match match)
    {
        // Typed result grammars own these fields; unknown identities, amounts
        // and clauses must not be swallowed by the generic damage format.
        if (Regex.IsMatch(match.Value, @"^.+ deals .+ damage to .+\.$")) return true;
        foreach (string name in new[] { "p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7" })
        {
            var group = match.Groups[name];
            if (!group.Success || GamePreferences.IsCardIdentity(group.Value)) continue;
            if (Regex.IsMatch(group.Value, @"[.!?]\s+[A-Z]|[\r\n]")) return true;
        }
        return false;
    }
    static string Entity(string source)
    {
        source = source.Trim();
        var player = Regex.Match(source, @"^Player ([0-9]+)$");
        if (player.Success) return L("玩家 " + player.Groups[1].Value, "プレイヤー" + player.Groups[1].Value);
        if (GamePreferences.TryObjectName(source,out var objectName)) return objectName;
        var members=Regex.Split(source,@", | and ");
        if(members.Length>1) {
            var names=members.Select(Entity).ToArray();
            if(names.All(n=>n!=null))return string.Join(L("、","、"),names);
        }
        return source switch
        {
            "any target" => L("任意一个目标", "対象１つ"),
            "target creature" => L("目标生物", "対象のクリーチャー"),
            "target opponent or planeswalker" => L("目标对手或鹏洛客", "対象の対戦相手やプレインズウォーカー"),
            "each creature" => L("每个生物", "各クリーチャー"),
            "each creature you don't control" => L("每个不由你操控的生物", "あなたがコントロールしていない各クリーチャー"),
            "this creature" or "This creature" => L("此生物", "このクリーチャー"),
            "this permanent" or "This permanent" => L("此永久物", "このパーマネント"),
            _ => null
        };
    }
    internal static bool TryTranslate(string source, out string translated)
    {
        translated = source;
        if (GamePreferences.Language == "en-US" || string.IsNullOrEmpty(source)) return false;
        bool latin=false;
        foreach(char c in source)if(c>='A'&&c<='Z'||c>='a'&&c<='z'){latin=true;break;}
        if(!latin)return false;
        // Only split before a new explicit engine clause. Card names containing
        // periods are validated as identities by the single-sentence grammars.
        var clauses = Regex.Split(source, @"(?<=\.)\s+(?=Player [0-9]+ (?:draws|scries|gains|loses|perpetually)\b)");
        if (clauses.Length > 1)
        {
            var parts = clauses.Select(c => TrySingle(c, out var text) ? text : GamePreferences.NativeText(c)).ToArray();
            if (parts.Where((p, i) => p != clauses[i]).Any()) { translated = string.Join("\n", parts); return true; }
            return false;
        }
        return TrySingle(source, out translated);
    }
    // A stack description can contain rules, an engine attribution and a target
    // in one string. Accept a reconstruction only when all fragments resolve.
    internal static string RenderDecorated(string source, string fallback)
    {
        if (string.IsNullOrWhiteSpace(source)) return fallback;
        string normalized=source.Replace("\r","").Replace("\\n","\n");
        // Older exports of Quintorius put the newline inside the loyalty bracket.
        if(normalized.Contains("\\[n"))
            normalized=Regex.Replace(normalized,@"\\\[n(?=[−+-]\d+\]:)","\n[");
        string[] lines = normalized.Split('\n');
        for (int i = 0; i < lines.Length; i++) {
            if (lines[i].Length == 0) continue;
            string rendered = Fragment(lines[i].Trim(), 0);
            if (rendered == null) return fallback;
            lines[i] = rendered;
        }
        return string.Join("\n", lines);
    }

    static string PublicObject(string text)
    {
        if (GamePreferences.TryObjectName(text, out string name)) return name;
        var player = Regex.Match(text, @"^Player (\d+)$");
        if (player.Success) return "玩家 " + player.Groups[1].Value;
        if (Regex.IsMatch(text, @"^[\u3400-\u9fff·，、]+(?: \(\d+\))?$"))
            return Regex.Replace(text, @" \(\d+\)$", "");
        return null;
    }

    static string Fragment(string line, int depth)
    {
        if (depth > 10 || line.Length == 0) return null;
        string Part(string s) => Fragment(s.Trim(), depth + 1);
        string Join(string left, string separator, string right) =>
            left != null && right != null ? left + separator + right : null;
        if (!Regex.IsMatch(line, @"[a-zA-Z]{2,}")) return GamePreferences.DisplayCardIdentities(line);
        if (NativeSelectionText.TryScriptPrompt(line,null,out string exact)) return exact;
        // Old replays can already contain the previous locale's partially filled template.
        if(line.StartsWith("最多选择",StringComparison.Ordinal)) {
            var old=Regex.Match(line,@"^最多选择(.+)张牌来自(your|a)的(坟墓场|graveyad|single graveyard)$");
            if(old.Success) {
                string zone=old.Groups[3].Value=="single graveyard" ? "a single graveyard" : "your graveyard";
                string prompt="Select up to "+old.Groups[1].Value+" cards from "+zone;
                if(NativeSelectionText.TryScriptPrompt(prompt,null,out string choice) ||
                    NativeSelectionText.TryTranslate(prompt,out choice))return choice;
            }
        }
        string name = PublicObject(line);
        if (name != null) return name;
        string simple = GamePreferences.NativeFragment(line);
        if (simple != line && !BattleTextDiagnostics.HasEnglishProse(simple) &&
            !Regex.IsMatch(Regex.Replace(simple,@"\{[^{}]*\}",""),@"[A-Za-z]{3,}")) return simple;

        // Remove only structural delimiters supplied by the engine. A bare number,
        // an unknown hidden identity, or an unrecognised clause stays intact.
        var suffix = Regex.Match(line, @"^(.*) \[(Zone Changer|Phase|Attacker|Number Attackers): (.+)\]$");
        if (suffix.Success) {
            string actor=PublicObject(suffix.Groups[3].Value.Trim('[',']'));
            string label=suffix.Groups[2].Value switch {
                "Phase"=>"当前回合牌手", "Attacker"=>"攻击者", "Number Attackers"=>"攻击生物", _=>"变更区域的牌"
            };
            return Join(Part(suffix.Groups[1].Value), "\n"+label+"：",actor);
        }
        var target=Regex.Match(line,@"^(.+) \(Targeting: (.+)\)(?: (Separate all +cards Player (\d+) controls into two piles\.))?$");
        if(target.Success) {
            string result=Join(Part(target.Groups[1].Value),"\n目标：", Part(target.Groups[2].Value));
            return result!=null && target.Groups[3].Success ? result+"\n将玩家 "+target.Groups[4].Value+" 操控的所有牌分为两堆。" : result;
        }
        var attached=Regex.Match(line,@"^(.*) \(\[(.+)\]\)$");
        if(attached.Success) return Join(Part(attached.Groups[1].Value),"\n关联牌：",PublicObject(attached.Groups[2].Value));
        var parent=Regex.Match(line,@"^Parent Targeted:\s*\[(.+)\]$");
        if(parent.Success && PublicObject(parent.Groups[1].Value) is string obj)return "先前选择的目标："+obj;
        var free=Regex.Match(line,@"^(.+?)\s+by (.+?)(?: \(without paying its mana cost\)| \(may spend mana as though it were mana of any color to cast it\))?(?: \(Additional cost: Sacrifice an artifact or creature\))?(?: (Player \d+ draws a card\.))?$");
        if(free.Success && PublicObject(free.Groups[2].Value) is string origin) {
            string result=Join(Part(free.Groups[1].Value),"\n施放来源：",origin);
            if(result==null)return null;
            if(line.Contains("(without paying its mana cost)")) result+="\n无需支付法术力费用。";
            if(line.Contains("(may spend mana as though")) result+="\n施放时可将法术力视同任意颜色的法术力来支付。";
            if(line.Contains("(Additional cost:")) result+="\n额外费用：牺牲一个神器或生物。";
            return free.Groups[3].Success?Join(result,"\n",Part(free.Groups[3].Value)):result;
        }
        var crew=Regex.Match(line,@"^Crew (\d+) \(Tap any number of creatures you control with total power \1 or more: (.+) becomes an artifact creature until end of turn\.\)$");
        if(crew.Success && PublicObject(crew.Groups[2].Value) is string vehicle)
            return "搭载"+crew.Groups[1].Value+"（横置任意数量由你操控且力量总和至少为"+crew.Groups[1].Value+"的生物："+vehicle+"成为神器生物直到回合结束。）";
        var stat=Regex.Match(line,@"^(.+) - Creature (\d+) / (\d+)$");
        if(stat.Success && PublicObject(stat.Groups[1].Value) is string creature)return creature+"～生物 "+stat.Groups[2].Value+"/"+stat.Groups[3].Value;
        if(line.StartsWith("- ",StringComparison.Ordinal))return Part(line.Substring(2));
        int divider=line.IndexOf(" — ",StringComparison.Ordinal);
        if(divider>0 && RoomName(line.Substring(0,divider)) is string lastRoom && !line.Contains("(Leads to:"))
            return Join(lastRoom,"～",Part(line.Substring(divider+3)));
        var head=Regex.Match(line,@"^(.+?) (?:— |-\s*)(.*)$|^(.+? \(\d+\)): (.+)$");
        if(head.Success) {
            bool colon=head.Groups[3].Success;
            string title=PublicObject(head.Groups[colon?3:1].Value);
            string body=head.Groups[colon?4:2].Value;
            if(title!=null)return body.Length==0?title:Join(title," — ",Part(body));
        }
        var playerText=Regex.Match(line,@"^Player (\d+) (.+)$");
        if(playerText.Success && NativeSelectionText.TryScriptPrompt("Player N "+playerText.Groups[2].Value,null,out string playerLine))
            return playerLine.Replace("{牌手}","玩家 "+playerText.Groups[1].Value);
        var tap=Regex.Match(line,@"^Tap (.+)\.$");
        if(tap.Success && PublicObject(tap.Groups[1].Value) is string tapped)return "横置"+tapped+"。";
        var shuffle=Regex.Match(line,@"^Shuffle (.+) into its owner's library\.$");
        if(shuffle.Success && PublicObject(shuffle.Groups[1].Value) is string shuffled)return "将"+shuffled+"洗入其拥有者的牌库。";
        var quantity=Regex.Match(line,@"^(\d+) \(Contains (\d+) Contraption\(s\)\) \(Cranked next turn\)$");
        if(quantity.Success)return quantity.Groups[1].Value+"（含"+quantity.Groups[2].Value+"个机巧，下回合扳动）";
        var mana=Regex.Match(line,@"^If you tap a land you control for mana, it produces ([WUBRGC]) instead of any other type\.$");
        if(mana.Success)return "如果你横置由你操控的地以产生法术力，它改为产生{"+mana.Groups[1].Value+"}，而非其他类别。";
        var x=Regex.Match(line,@"^(.+) \(X=(\d+)\)$");
        if(x.Success)return Join(Part(x.Groups[1].Value)," ", "（X="+x.Groups[2].Value+"）");
        var rooms=Regex.Match(line,@"^(.+?) — (.+?)\s+\(Leads to: (.+)\)$");
        if(rooms.Success) {
            var exits=rooms.Groups[3].Value.Split(new[]{", "},StringSplitOptions.None).Select(s=>RoomName(s)).ToArray();
            string title=RoomName(rooms.Groups[1].Value);
            string body=Part(rooms.Groups[2].Value);
            if(title!=null && body!=null && exits.All(e=>e!=null))return title+"～"+body+"（通往："+string.Join("、",exits)+"）";
        }
        if(line.StartsWith("(OPTIONAL) ",StringComparison.Ordinal))
            return Join("可选","：",Part(line.Substring(11)));
        if(line.StartsWith("目标：",StringComparison.Ordinal))
            return Join("目标","：",Part(line.Substring(3)));
        if(line.Contains("E (energy counters)")) {
            string withSymbols=Regex.Replace(line,@"\bE\b","{E}");
            if(NativeSelectionText.TryScriptPrompt(withSymbols,null,out string energy))return energy;
        }
        var sentences=Regex.Split(line,@"(?<=\.)\s+(?=[A-Z(])|(?<=\."")\s+(?=[A-Z])");
        if(sentences.Length>1) {
            var translated=sentences.Select(Part).ToArray();
            if(translated.All(s=>s!=null))return string.Join("\n",translated);
        }
        return null;
    }

    static string RoomName(string room)
    {
        string name=BattlefieldController.SidebarDungeonRoomFallback(room);
        return name!=room ? name : null;
    }

    static bool TryKeywordCost(string source,out string translated)
    {
        translated=source;
        var parts=Regex.Match(source,@"^(?:Pay for (?<keyword>[^?\n]+)\?\s*|Choose [Aa]mount for (?<repeat>[^:\n]+):\s*)(?<cost>.+?)\s*\z");
        if(!parts.Success)return false;
        bool repeated=parts.Groups["repeat"].Success;
        string key=parts.Groups[repeated?"repeat":"keyword"].Value;
        var entry=DeckKeywordGlossary.All.FirstOrDefault(e=>string.Equals(e.English,key,StringComparison.OrdinalIgnoreCase));
        string name=entry?.Name;
        if(name==null && (!repeated || !GamePreferences.TryObjectName(key,out name)))return false;
        string cost=parts.Groups["cost"].Value;
        if(!Regex.IsMatch(cost,@"^(?:\{[^{}\r\n]+\}\s*)+\z")) {
            var casualty=Regex.Match(cost,@"^Sacrifice a creature with power (\d+) or greater\z");
            var conspire=Regex.Match(cost,@"^Tap two untapped creatures? that shares? a color with (.+) you control\z");
            if(key=="Casualty" && casualty.Success)
                cost="牺牲一个力量不小于"+casualty.Groups[1].Value+"的生物";
            else if(key=="Conspire" && conspire.Success)
                // CostTapType pluralizes the last word of the spell name.
                // The cost refers to the spell whose conspire cost is displayed.
                cost="横置两个由你操控、未横置且与此咒语有共同颜色的生物";
            else return false;
        }
        translated=repeated?$"选择支付{name}费用的次数（每次 {cost}）":$"是否支付{name}费用？{cost}";
        return true;
    }

    static bool TrySingle(string source, out string translated)
    {
        translated = source;
        if(GamePreferences.Language=="zh-CN") {
            if(source.StartsWith("Scry ",StringComparison.Ordinal) || source.Contains("Empower Jace ")) {
                var keyword=Regex.Match(source,@"^(?<chapter>[IVX]+ — )?(?<action>Scry|Empower Jace) (?<count>\d+)\.?\z");
                if(keyword.Success) {
                    translated=keyword.Groups["chapter"].Value+(keyword.Groups["action"].Value=="Scry"?"占卜":"聚能杰斯")+keyword.Groups["count"].Value+"。";
                    return true;
                }
            }
            if(source.Contains("Sacrifice ") && source.EndsWith(": Draw a card.",StringComparison.Ordinal)) {
                var cost=Regex.Match(source,@"^((?:\{[^{}\r\n]+\}, )+)Sacrifice (.+): Draw a card\.\z");
                if(cost.Success && Entity(cost.Groups[2].Value) is string sacrificed) {
                    translated=cost.Groups[1].Value.Replace(", ","，")+"牺牲"+sacrificed+"：抓一张牌。";return true;
                }
            }
            if(source.StartsWith("Crewing: ",StringComparison.Ordinal)) {
                var crew=Regex.Match(source,@"^Crewing: (\d+) / (\d+)\z");
                if(crew.Success){translated="搭载力量："+crew.Groups[1].Value+" / "+crew.Groups[2].Value;return true;}
            }
            if(source.StartsWith("Pay Mana Cost:",StringComparison.Ordinal)) {
                var cost=Regex.Match(source,@"^Pay Mana Cost:\s*((?:\{[^{}\r\n]+\}\s*)+)\z");
                if(cost.Success){translated="支付法术力费用："+cost.Groups[1].Value.Trim();return true;}
            }
            if(source.StartsWith("Recall ",StringComparison.Ordinal)) {
                if(source=="Recall all attackers"){translated="撤回所有攻击者";return true;}
                if(GamePreferences.TryObjectName(source.Substring(7),out var recalled)){translated="撤回"+recalled;return true;}
            }
            if(source.StartsWith("You may cast ",StringComparison.Ordinal) && source.EndsWith(".",StringComparison.Ordinal)
                && GamePreferences.TryObjectName(source.Substring(13,source.Length-14),out var castName)){
                translated="你可以施放"+castName+"。";return true;
            }
            int arrow=source.IndexOf(" → ",StringComparison.Ordinal);
            if(arrow>0 && Entity(source.Substring(0,arrow)) is string from && Entity(source.Substring(arrow+3)) is string to) {
                translated=from+" → "+to;return true;
            }
            if(source.StartsWith("Select ",StringComparison.Ordinal) && source.EndsWith(" left)",StringComparison.Ordinal)) {
                var progress=Regex.Match(source,@"^(Select .+) \((\d+) left\)\z");
                if(progress.Success && NativeSelectionText.TryTranslate(progress.Groups[1].Value.Replace(" a(n) "," "),out var choice)) {
                    translated=choice.TrimEnd('。')+"（还剩"+progress.Groups[2].Value+"）";return true;
                }
            }
            if(source.StartsWith("Choose cards:",StringComparison.Ordinal)) {
                var chosenPlayer=Regex.Match(source,@"^Choose cards:\s*Player (\d+)\z");
                if(chosenPlayer.Success){translated="选择牌（玩家 "+chosenPlayer.Groups[1].Value+"）。";return true;}
            }
            if(source.EndsWith("?",StringComparison.Ordinal)) {
                var optional=Regex.Match(source,@"^(?:Use triggered ability of (.+)\?|Would you like to proceed with the optional ability for (.+)\?)\z");
                if(optional.Success && GamePreferences.TryObjectName(optional.Groups[optional.Groups[1].Success?1:2].Value,out var origin)) {
                    translated="是否使用"+origin+"的"+(optional.Groups[1].Success?"触发式异能":"可选异能")+"？";return true;
                }
            }
            if(source.StartsWith("Attacker: ",StringComparison.Ordinal) && GamePreferences.TryObjectName(source.Substring(10),out var attacker)) {
                translated="攻击者："+attacker;return true;
            }
            if(source.StartsWith("Player ",StringComparison.Ordinal)) {
                var exile=Regex.Match(source,@"^Player (\d+) exiles +from their hand\.\z");
                if(exile.Success){translated="玩家 "+exile.Groups[1].Value+" 从手牌中放逐牌。";return true;}
                var assign=Regex.Match(source,@"^Player (\d+) assigns:\z");
                if(assign.Success){translated="玩家 "+assign.Groups[1].Value+" 的分配如下：";return true;}
            }
            if(source.EndsWith("a",StringComparison.Ordinal)) {
                var sector=Regex.Match(source,@"^(.+ \(\d+\)) (Alpha|Beta|Gamma)\z");
                if(sector.Success && GamePreferences.TryObjectName(sector.Groups[1].Value,out var creature)){
                    translated=creature+" → "+(sector.Groups[2].Value switch {"Alpha"=>"阿尔法","Beta"=>"贝塔",_=>"伽马"})+"战区";return true;
                }
            }
        }
        if(GamePreferences.Language=="zh-CN" &&
            (source.StartsWith("Pay for ",StringComparison.Ordinal) || source.StartsWith("Choose amount for ",StringComparison.OrdinalIgnoreCase))
            && TryKeywordCost(source,out translated))return true;
        if(NativeGeneratedText.TryTranslate(source,out translated))return true;
        translated=NativeGeneratedText.PublicRule(source);
        if(translated!=source)return true;
        if(source.StartsWith("Player ",StringComparison.Ordinal)) {
            translated=NativeGeneratedText.SearchRule(source,seat=>L("玩家 "+seat,"プレイヤー"+seat));
            if(translated!=source)return true;
        }
        if (source.StartsWith("At the beginning of your next upkeep, pay ", StringComparison.Ordinal))
        {
            var pact = Regex.Match(source, @"^At the beginning of your next upkeep, pay ((?:\{[0-9WUBRG]+\})+)\. If you don['’]t, you lose the game\.\z");
            if (pact.Success)
            {
                string cost = pact.Groups[1].Value;
                translated = L($"在你的下一个维持开始时，支付{cost}。若你未如此作，则你输掉这盘游戏。",
                    $"あなたの次のアップキープの開始時に{cost}を支払う。そうしない場合、あなたはこのゲームに敗北する。");
                return true;
            }
        }
        if(source.StartsWith("Select ",StringComparison.Ordinal)) {
            var reveal=Regex.Match(source,@"^Select (\d+) more Card\.(White|Blue|Black|Red|Green) card\(s\) to reveal\.\z");
            if(reveal.Success) {
                string n=reveal.Groups[1].Value,color=NativeGeneratedText.ColorName(reveal.Groups[2].Value);
                translated=L($"再选择 {n} 张{color}牌展示。",$"公開する{color}のカードをあと{n}枚選ぶ。");
                return true;
            }
        }
        if(source.StartsWith("Seek failed: ",StringComparison.Ordinal)) {
            var filter=Regex.Match(source,@"^Seek failed: (Artifact|Creature|Enchantment|Instant|Land|Planeswalker|Sorcery)\.cmcLE(\d+)\z");
            if(filter.Success) {
                string type=GamePreferences.T(filter.Groups[1].Value),n=filter.Groups[2].Value;
                translated=L($"未能取出法术力值不大于 {n} 的{type}牌。",$"マナ総量が{n}以下の{type}・カードを抽出できなかった。");
                return true;
            }
        }
        if(source.Contains(" must still block ")) {
            var block=Regex.Match(source,@"^(.+) must still block (.+)\.\z");
            if(block.Success&&Entity(block.Groups[1].Value) is string blocker&&Entity(block.Groups[2].Value) is string attacker) {
                translated=L($"{blocker}仍须阻挡{attacker}。",$"{blocker}は引き続き{attacker}をブロックしなければならない。");
                return true;
            }
        }
        if(source.StartsWith("A spell or permanent chosen at random becomes ",StringComparison.Ordinal)) {
            var colorChange=Regex.Match(source,@"^A spell or permanent chosen at random becomes (white|blue|black|red|green)\. \(Mana symbols on that permanent remain unchanged\.\)\z");
            if(colorChange.Success) {
                string color=NativeGeneratedText.ColorName(colorChange.Groups[1].Value);
                translated=L($"随机选择一个咒语或永久物，它成为{color}。（该永久物上的法术力符号维持原样。）",$"無作為に選んだ呪文かパーマネント１つは{color}になる。（そのパーマネントのマナ・シンボルは変化しない。）");
                return true;
            }
        }
        if(source.StartsWith("Whenever ",StringComparison.Ordinal)&&source.Contains(" perpetually loses this ability.")) {
            var granted=Regex.Match(source,@"^Whenever (.+) deals combat damage to a player, you may cast target card named (.+) from your graveyard without paying its mana cost\. If you do, this creature perpetually loses this ability\.\z");
            if(granted.Success&&Entity(granted.Groups[1].Value) is string creature&&Entity(granted.Groups[2].Value) is string spell) {
                translated=L($"每当{creature}对牌手造成战斗伤害时，你可以从你的坟墓场施放目标名称为「{spell}」的牌，且无需支付其法术力费用。若如此作，此生物永久失去此异能。",
                    $"{creature}がプレイヤー１人に戦闘ダメージを与えるたび、あなたの墓地にあり「{spell}」という名前のカード１枚を対象とする。あなたはマナ・コストを支払わずにそれを唱えてもよい。そうしたなら、このクリーチャーは永久にこの能力を失う。");
                return true;
            }
        }
        if (source.StartsWith("When ", StringComparison.Ordinal)) {
            var modular = Regex.Match(source, @"^When (?<card>[^\r\n]+?) dies, you may put a \+1/\+1 counter on target artifact creature for each \+1/\+1 counter on \k<card>\.?\z");
            if (modular.Success && Entity(modular.Groups["card"].Value) is string card) {
                translated = L($"当{card}死去时，你可以在目标神器生物上放置等同于{card}死去时其上 +1/+1 指示物数量的 +1/+1 指示物。",
                    $"{card}が死亡したとき、アーティファクト・クリーチャー１体を対象とする。あなたはそれの上に、{card}の上に置かれていた＋1/＋1カウンターの数に等しい個数の＋1/＋1カウンターを置いてもよい。");
                return true;
            }
        }
        const string attach = "Attach to ";
        string action = source.Trim();
        if (action.StartsWith(attach, StringComparison.Ordinal) && Entity(action.Substring(attach.Length)) is string recipient) {
            translated = L("贴附于" + recipient, recipient + "につける");
            return true;
        }
        var perPermanent=Regex.Match(source,@"^This creature gets ([+-][0-9]+)/([+-][0-9]+) for each (artifact|creature|enchantment|land|permanent) you control\.$");
        if(perPermanent.Success) {
            string kind=perPermanent.Groups[3].Value;
            string type=GamePreferences.T(char.ToUpperInvariant(kind[0])+kind.Substring(1));
            string stats=perPermanent.Groups[1].Value+"/"+perPermanent.Groups[2].Value;
            translated=L("你每操控一个"+type+"，此生物便得"+stats+"。","あなたがコントロールしている"+type+"１つにつき、このクリーチャーは"+stats+"の修整を受ける。");return true;
        }
        if(TryRemainingMana(source,out string remaining,out int additional)) {
            translated=L("剩余法术力费用：","残りのマナ・コスト：")+remaining;
            // Old recordings did not include the available permanents in this number.
            if(additional>=0)
                translated+=L($"。还可横置至多 {additional} 个神器或生物。",$"。アーティファクトやクリーチャーをあと最大{additional}個タップできます。");
            return true;
        }
        if(source=="Choose artifact or creature to tap for Waterbend.") {
            translated=L("选择要为截水横置的神器或生物。","水の技でタップするアーティファクトやクリーチャーを選択。");return true;
        }
        if(source=="Choose artifact to tap for Improvise.") {
            translated=L("选择一个神器横置以支付拼造费用。","即席でタップするアーティファクト１つを選択。");return true;
        }
        if(source=="Choose creature to tap for Convoke.") {
            translated=L("选择一个生物横置以支付召集费用。","召集でタップするクリーチャー１体を選択。");return true;
        }
        var rejectedMana=Regex.Match(source,@"^The colors provided by (.+) you've chosen cannot be used to pay the manacost of ("+ManaSymbols+@")\.?$");
        if(rejectedMana.Success) {
            string name=Entity(rejectedMana.Groups[1].Value);
            if(name!=null){translated=L("所选的"+name+"产生的颜色不能支付法术力费用 ","選択した"+name+"が生み出す色では、マナ・コスト ")+rejectedMana.Groups[2].Value+L("。","を支払えません。");return true;}
        }
        var objectLine=Regex.Match(source.Trim(),@"^(?:- )?(.+) - ((?:Artifact|Creature|Enchantment|Planeswalker|Battle|Land|Instant|Sorcery)(?: (?:Artifact|Creature|Enchantment|Planeswalker|Battle|Land|Instant|Sorcery))*) (-?[0-9]+|\*) / (-?[0-9]+|\*)(?: by (.+))?\z");
        if(objectLine.Success) {
            string name=Entity(objectLine.Groups[1].Value);
            string origin=objectLine.Groups[5].Success?Entity(objectLine.Groups[5].Value):"";
            if(name!=null && origin!=null){
                translated=name+" - "+string.Join(" ",objectLine.Groups[2].Value.Split(' ').Select(GamePreferences.T))+" "+objectLine.Groups[3].Value+" / "+objectLine.Groups[4].Value;
                if(origin.Length!=0)translated+=L("（来源："+origin+"）","（発生源："+origin+"）");
                return true;
            }
        }
        var targetPrompt=Regex.Match(source,@"^Select target (artifact|creature|enchantment|instant|land|planeswalker|sorcery) card in your (graveyard|hand|library|exile)\.?$");
        if(targetPrompt.Success) {
            string type=GamePreferences.T(char.ToUpperInvariant(targetPrompt.Groups[1].Value[0])+targetPrompt.Groups[1].Value.Substring(1));
            string zone=GamePreferences.T(char.ToUpperInvariant(targetPrompt.Groups[2].Value[0])+targetPrompt.Groups[2].Value.Substring(1));
            translated=L("选择目标在你的"+zone+"中的"+type+"牌。","あなたの"+zone+"にある"+type+"・カード１枚を対象として選択。");return true;
        }
        var damage = Regex.Match(source, @"^(?<actor>.+?) deals (?<amount>[0-9]+) damage to (?<target>.+)\.$");
        if (damage.Success)
        {
            string actor = Entity(damage.Groups["actor"].Value), target = Entity(damage.Groups["target"].Value), amount = damage.Groups["amount"].Value;
            if (actor != null && target != null)
            {
                translated = L(actor + "对" + target + "造成 " + amount + " 点伤害。", actor + "は" + target + "に" + amount + "点のダメージを与える。");
                return true;
            }
        }
        var intensity = Regex.Match(source, @"^Player ([0-9]+) perpetually increases the intensity of all cards they own named (.+) by ([0-9]+)\.$");
        if (intensity.Success && GamePreferences.IsCardIdentity(intensity.Groups[2].Value))
        {
            string actor = Entity("Player " + intensity.Groups[1].Value), name = GamePreferences.CardFaceName(intensity.Groups[2].Value), amount = intensity.Groups[3].Value;
            translated = L(actor + "使所有由其拥有且名称为“" + name + "”的牌永久增加 " + amount + " 点强度。", actor + "は自分がオーナーであり「" + name + "」という名前のすべてのカードの強度を永久に" + amount + "増やす。");
            return true;
        }
        var resource = Regex.Match(source, @"^Player ([0-9]+) (draws (a|one|two|three|four|five|[0-9]+) cards?|scries ([0-9]+)|(gains|loses) ([0-9]+) life)\.$");
        if (resource.Success)
        {
            string actor = Entity("Player " + resource.Groups[1].Value);
            if (resource.Groups[3].Success)
            {
                string number = resource.Groups[3].Value switch { "a" or "one" => "1", "two" => "2", "three" => "3", "four" => "4", "five" => "5", _ => resource.Groups[3].Value };
                translated = L(actor + "抓 " + number + " 张牌。", actor + "はカードを" + number + "枚引く。");
            }
            else if (resource.Groups[4].Success) translated = L(actor + "占卜 " + resource.Groups[4].Value + "。", actor + "は占術" + resource.Groups[4].Value + "を行う。");
            else
            {
                string amount = resource.Groups[6].Value; bool gain = resource.Groups[5].Value == "gains";
                translated = L(actor + (gain ? "获得 " : "失去 ") + amount + " 点生命。", actor + "は" + amount + "点のライフを" + (gain ? "得る。" : "失う。"));
            }
            return true;
        }
        if(source=="At the beginning of the next end step, destroy that creature if it attacked this turn.") {
            translated=L("在下一个结束步骤开始时，若该生物本回合攻击过，消灭它。","次の終了ステップの開始時に、そのクリーチャーがこのターンに攻撃していたなら、それを破壊する。");
            return true;
        }
        var departure = Regex.Match(source, @"^(Sacrifice|Exile) (.+) at the beginning of the next end step\.$");
        var end = Regex.Match(source, @"^At the beginning of the (next )?end step, (sacrifice|exile) (.+)\.$");
        if (departure.Success || end.Success)
        {
            string name = Entity(departure.Success ? departure.Groups[2].Value : end.Groups[3].Value);
            if (name == null) return false;
            bool sacrifice = (departure.Success ? departure.Groups[1].Value : end.Groups[2].Value).Equals("sacrifice", StringComparison.OrdinalIgnoreCase);
            bool next = departure.Success || end.Groups[1].Success;
            translated = L("在" + (next ? "下一个" : "") + "结束步骤开始时，" + (sacrifice ? "牺牲" : "放逐") + name + "。",
                (next ? "次の" : "") + "終了ステップの開始時に、" + name + (sacrifice ? "を生け贄に捧げる。" : "を追放する。"));
            return true;
        }
        const string echo = "At the beginning of your upkeep, if this permanent came under your control since the beginning of your last upkeep, sacrifice it unless you pay its echo cost.";
        if (source == echo)
        {
            translated = L("在你的维持开始时，若此永久物是在你上个维持开始后才受你操控，则除非你支付其返响费用，否则牺牲它。", "あなたのアップキープの開始時に、このパーマネントがあなたの前のアップキープの開始時以降にあなたのコントロール下になった場合、エコー・コストを支払わないかぎり、これを生け贄に捧げる。");
            return true;
        }
        return false;
    }
}
