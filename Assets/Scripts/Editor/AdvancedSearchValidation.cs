using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using UnityEditor;

public static class AdvancedSearchValidation
{
    [MenuItem("MTGB/验证/卡牌/高级搜索")]
    public static async void Run()
    {
        SessionState.SetString("AdvancedSearch.Validation", "running");
        try
        {
            await CardSearchMetadata.LoadAsync();
            var cards = CardDatabaseRepository.LoadAll();
            var results = new List<string>();
            void Check(bool ok, string name) { if (!ok) throw new Exception(name); results.Add("PASS " + name); }
            CardDefinition Find(string name) => cards.First(c => c.cardName == name && CardSearchMetadata.Get(c) is CardSearchMetadata.Entry m && (m.games&1)!=0 && (m.legalityMask&1)!=0);
            bool Match(AdvancedCardSearch query, CardDefinition card) => query.Compile(cards)(card);
            var counter = Find("Counterspell");
            foreach (var comparison in new[] { (">", "4"), (">=", "34"), ("<", "2"), ("<=", "23"), ("=", "3"), ("!=", "24") })
            {
                var matchesValue = AdvancedCardSearch.Number(comparison.Item1 + "3");
                Check(string.Concat(new[] { 2, 3, 4 }.Where(n => matchesValue(n))) == comparison.Item2,
                    "Numeric comparison boundaries " + comparison.Item1);
            }
            var range = AdvancedCardSearch.Number(">=3&<5");
            Check(!range(2) && range(3) && range(4) && !range(5), "AND includes only the half-open interval");
            var unionNumbers = AdvancedCardSearch.Number("<=2|>=5&!=6");
            Check(unionNumbers(2) && !unionNumbers(3) && unionNumbers(5) && !unionNumbers(6) && unionNumbers(7),
                "AND binds more tightly than OR");
            bool malformed = false;
            try { AdvancedCardSearch.Number(">=3&"); } catch (FormatException) { malformed = true; }
            Check(malformed, "A dangling connector must not match the entire pool");
            Check(AdvancedSearchPanel.InsertComparison(">=3", 3, "&", out int pos)==">=3&" && pos==4
                && AdvancedSearchPanel.InsertComparison(">=3&5", 5, "<", out pos)==">=3&<5" && pos==6
                && AdvancedSearchPanel.InsertComparison(">=3&<5", 3, "|", out pos)==">=3|<5" && pos==4,
                "Insert or change a connector without overwriting a neighboring condition");
            Check(new AdvancedCardSearch().Games==1,"Default platform is paper");
            Check(!new AdvancedCardSearch { Sort=2, Unique=true, Source=1 }.HasPrintingFilters,
                "Ordering, merging or selecting a source does not implicitly filter by platform");
            Check(!new AdvancedCardSearch { Query="Elf", ColorMode=2, Sets=" , ； " }.HasSearchOptions
                && new AdvancedCardSearch { Sets="ONE" }.HasSearchOptions,"Only effective advanced options mark the toolbar active");
            var defaults = new AdvancedCardSearch();
            Check(defaults.Unique && !defaults.HasSearchOptions && new AdvancedCardSearch { Unique=false }.HasSearchOptions,
                "Merged reprints are the collection default, all printings is an explicit option");
            var catacombs = cards.Where(c => c.cardName == "Onakke Catacomb").ToList();
            var catacombKeys = catacombs.Select(c => c.PrintingKey).ToArray();
            Check(catacombKeys.Contains("PC2/OPC228") && catacombKeys.Contains("PCA/OPCA58"), "Planechase reprints available");
            var collapsed = catacombs.ToList();
            defaults.Order(collapsed, "欧纳克墓穴");
            Check(collapsed.Count == 1 && AdvancedCardSearch.CountCards(catacombs) == 1, "One result per rules name");
            var byKey = catacombs.ToList();
            defaults.Order(byKey, "pca/opca58");
            Check(byKey.Single().PrintingKey == "PCA/OPCA58", "A printing-key search keeps the requested printing");
            new AdvancedCardSearch { Unique=false }.Order(catacombs, "Onakke Catacomb");
            Check(catacombs.Select(c => c.PrintingKey).OrderBy(k=>k).SequenceEqual(catacombKeys.OrderBy(k=>k)),
                "Explicit all-printings mode retains each original printing");
            var rank = new List<CardDefinition> {
                new() { cardName="Anything", description="Onakke Catacomb" },
                new() { cardName="Other Onakke Catacomb" },
                new() { cardName="Onakke Catacomb Test" }, catacombs[0],catacombs[1] };
            defaults.Order(rank, "Onakke Catacomb");
            Check(rank.Select(c=>c.cardName).SequenceEqual(new[]{"Onakke Catacomb","Onakke Catacomb Test","Other Onakke Catacomb","Anything"}),
                "Quick search orders exact name, prefix, substring, then rules-only hits");
            var reverse=Find("Sink into Stupor");
            var reverseMatches=new List<CardDefinition>{counter,reverse};
            defaults.Order(reverseMatches, "Soporific Springs");
            Check(reverseMatches.First()==reverse,"Reverse face exact name ranks before rules text");
            var custom = new CardDefinition { customContent=true,cardName=counter.cardName };
            var mixed = new List<CardDefinition> {counter,custom,counter};
            defaults.Order(mixed);
            Check(mixed.Count==2 && mixed.Contains(custom) && mixed.Contains(counter), "Same-name DIY remains separate");
            var eligible = cards.Where(new AdvancedCardSearch().Compile(cards)).ToList();
            var fetches = new[] {
                ("白蓝", "Flooded Strand"), ("蓝黑", "Polluted Delta"), ("黑红", "Bloodstained Mire"),
                ("红绿", "Wooded Foothills"), ("白绿", "Windswept Heath"), ("白黑", "Marsh Flats"),
                ("蓝红", "Scalding Tarn"), ("黑绿", "Verdant Catacombs"), ("白红", "Arid Mesa"),
                ("蓝绿", "Misty Rainforest")
            };
            var samples = fetches.Select(f => Find(f.Item2)).Append(counter).ToArray();
            foreach (var (pair, name) in fetches)
            {
                var byName = new AdvancedCardSearch { Name = pair + "找" }.Compile(cards);
                string reversed = string.Concat(pair[1], pair[0]) + "找地";
                Check(samples.All(c => byName(c) == (c.cardName == name)
                    && MainMenuController.MatchesCollectionFilter(c, reversed, 0) == (c.cardName == name)),
                    "Fetch land nickname in both orders: " + pair);
            }
            var foothills = Find("Wooded Foothills");
            Check(Match(new AdvancedCardSearch { Name = "rg找", Sets = foothills.setCode }, foothills)
                && !Match(new AdvancedCardSearch { Name = "红绿找", Sets = "ONE" }, foothills)
                && !Match(new AdvancedCardSearch { Rules = "红绿找" }, foothills),
                "Nicknames respect set filters and do not change rules text");
            var names = eligible.GroupBy(c => c.cardName).Select(g => g.First()).ToArray();
            void CheckGroup(string term, int count, params string[] examples)
            {
                var found = names.Where(new AdvancedCardSearch { Name = term }.Compile(cards))
                    .Select(c => c.cardName).ToHashSet();
                Check(found.Count == count && examples.All(found.Contains), "Card group: " + term);
            }
            foreach (string term in new[] { "老圈", "电震地", "刺探圈", "快地", "慢地", "痛地", "检查地", "占卜地",
                "展示地", "通路", "串地", "三色圈", "公会印记", "饰符" })
                CheckGroup(term, 10);
            CheckGroup("林冠地", 6, "Horizon Canopy");
            CheckGroup("印记", 11, "Arcane Signet", "Azorius Signet");
            CheckGroup("红绿圈", 7, "Taiga", "Stomping Ground", "Commercial District");
            CheckGroup("GR地", 21, "Wooded Foothills", "Cragcrown Pathway", "Karplusan Forest");
            CheckGroup("白蓝饰符", 1, "Talisman of Progress");
            CheckGroup("uw印记", 1, "Azorius Signet");
            CheckGroup("红绿电震", 1, "Stomping Ground");
            CheckGroup("藍綠紅圈", 1, "Ketria Triome");
            CheckGroup("rUg圈", 1, "Ketria Triome");
            CheckGroup("fow", 1, "Force of Will");
            CheckGroup("Bolt", 1, "Lightning Bolt");
            Check(Match(new AdvancedCardSearch { Name = "Forked Bolt" }, Find("Forked Bolt"))
                && MainMenuController.MatchesCollectionFilter(Find("Shock"), "Shock", 0)
                && !MainMenuController.MatchesCollectionFilter(Find("Forked Bolt"), "Bolt", 0)
                && !MainMenuController.MatchesCollectionFilter(new CardDefinition { customContent = true, cardName = "Taiga" }, "老圈", 2),
                "Exact nicknames do not claim longer names, real card names or custom cards");
            void CheckSets(string input, params string[] codes)
            {
                var expected = eligible.Where(c => codes.Contains(c.setCode, StringComparer.OrdinalIgnoreCase));
                var actual = cards.Where(new AdvancedCardSearch { Sets=input }.Compile(cards));
                Check(expected.Any() && actual.SequenceEqual(expected), "Exact printing set selection: " + input);
            }
            CheckSets("one", "ONE");
            CheckSets("ONE；ELD", "ONE", "ELD");
            CheckSets("Phyrexia: All Will Be One", "ONE");
            var official=cards.Where(c=>!c.customContent&&CardSearchMetadata.Get(c)!=null).ToArray();
            for (int mask = 0; mask <= 7; mask++)
            {
                var predicate=new AdvancedCardSearch{Games=mask}.Compile(cards);
                Check(official.All(c=>predicate(c)==((CardSearchMetadata.Get(c).games&mask)!=0&&(CardSearchMetadata.Get(c).legalityMask&3)!=0)),"Platform union "+mask);
            }
            foreach(int state in new[]{0,1,2})
            {
                var predicate=new AdvancedCardSearch{Games=7,Status=state}.Compile(cards);
                int allowed=state==0?3:1<<state;
                Check(official.All(c=>predicate(c)==(CardSearchMetadata.Get(c).games!=0&&(CardSearchMetadata.Get(c).legalityMask&allowed)!=0)),"Legality without format "+state);
            }
            var lotus=official.First(c=>c.PrintingKey=="2ED/233");
            var deckFilter=new AdvancedCardSearch();
            deckFilter.UseDeckFormat("commander",DeckFormatLegality.Current);
            var inCommander=deckFilter.Compile(cards);
            Check(deckFilter.Format==Array.IndexOf(DeckFormatLegality.Keys,"commander")+1 && inCommander(counter)
                && !inCommander(lotus) && !official.Where(c=>CardSearchMetadata.Get(c).layout is "scheme" or "planar" or "vanguard").Any(inCommander),
                "Deck format applies the Commander ban list and excludes variant decks");
            deckFilter.UseDeckFormat("none",DeckFormatLegality.Current);
            Check(!deckFilter.HasPrintingFilters,"No format clears the automatic format filter");
            var byValue=new List<CardDefinition>{Find("Forest"),counter,Find("Lightning Bolt")};
            defaults.Order(byValue,"unmatched rules query");
            Check(byValue.Select(c=>c.cardName).SequenceEqual(new[]{"Counterspell","Lightning Bolt","Forest"}),
                "Equal relevance orders blue before red, with lands last");
            var dragon = official.Single(c=>c.PrintingKey=="TDM/377");
            var regent = official.Single(c=>c.PrintingKey=="TDM/378");
            var blackRegent = official.Single(c=>c.PrintingKey=="TDM/379");
            Check(CardSearchMetadata.Get(dragon).manaValue==3 && CardSearchMetadata.Get(blackRegent).manaValue==4
                && CardSearchMetadata.Get(regent).manaValue==6 && Match(new AdvancedCardSearch{Value="3"},dragon)
                && !Match(new AdvancedCardSearch{Value="0"},dragon), "Reversible dragons use the matching face mana value for filtering");
            var island = Find("Island");
            var sample = new List<CardDefinition>{island,regent,counter,blackRegent,dragon};
            defaults.Order(sample);
            Check(sample.SequenceEqual(new[]{dragon,regent,counter,blackRegent,island}),"Default groups by color, creatures first even above cheaper instants");
            var green = Find("Llanowar Elves");
            var gold = Find("Lightning Helix");
            var blue = Find("Snapcaster Mage");
            var clear = Find("Sol Ring");
            var red = Find("Lightning Bolt");
            var grouped = new List<CardDefinition>{island,clear,green,red,dragon,gold,counter,blackRegent,regent,blue};
            defaults.Order(grouped);
            Check(grouped.SequenceEqual(new[]{dragon,blue,regent,counter,blackRegent,red,green,gold,clear,island}),
                "WUBRG, multicolor, colorless, lands and mana value inside a color and type");
            defaults.Order(sample,"Island");
            Check(sample.First()==island,"Exact land name outranks other types in default search");
            new AdvancedCardSearch{Sort=2}.Order(sample,"Marang River Regent");
            Check(sample.SequenceEqual(new[]{island,counter,dragon,blackRegent,regent}),"Manual mana sort overrides relevance and type");
            new AdvancedCardSearch{Sort=1}.Order(sample,"Marang River Regent");
            Check(sample.SequenceEqual(sample.OrderBy(GamePreferences.CardName,StringComparer.CurrentCulture)),"Manual name sort overrides default groups");
            new AdvancedCardSearch{Sort=3}.Order(sample,"Island");
            Check(sample.SequenceEqual(sample.OrderByDescending(c=>CardSearchMetadata.Get(c).released)),"Manual date sort overrides relevance");
            var both = Find("Ornithopter");
            var artifact = Find("Sol Ring");
            var anyTypes = new AdvancedCardSearch{Type="Creature Artifact",AnyType=true}.Compile(cards);
            var allTypes = new AdvancedCardSearch{Type="Artifact Creature"}.Compile(cards);
            Check(anyTypes(dragon)&&anyTypes(artifact)&&anyTypes(both)&&!anyTypes(counter)
                && allTypes(both)&&!allTypes(artifact)&&!allTypes(dragon),"Type union and intersection differ for artifact creatures");
            if(GamePreferences.Language=="zh-CN")
            {
                var union = new AdvancedCardSearch{Type="生物、神器",AnyType=true}.Compile(cards);
                var intersection = new AdvancedCardSearch{Type="神器 生物"}.Compile(cards);
                Check(union(artifact)&&union(dragon)&&!union(island)&&intersection(both)&&!intersection(dragon),
                    "Chinese picker labels support both match modes");
                Check(Match(new AdvancedCardSearch{Type="生物 龙"},dragon)&&Match(new AdvancedCardSearch{Type="地 海岛"},island)
                    && !Match(new AdvancedCardSearch{Type="法术"},Find("Snapcaster Mage")),"Localized subtypes match and Wizard is not Sorcery");
            }
            int vintage=Array.IndexOf(DeckFormatLegality.Keys,"vintage")+1;
            Check(Match(new AdvancedCardSearch{Format=vintage},lotus) && Match(new AdvancedCardSearch{Format=vintage,Status=1},lotus)
                && !Match(new AdvancedCardSearch{Format=vintage,Status=2},lotus),"Restricted cards are playable in Vintage");
            var paper=Find("History of Benalia");
            var digital=official.Single(c=>c.PrintingKey=="YBRO/31");
            var duel=new AdvancedCardSearch{Format=Array.IndexOf(DeckFormatLegality.Keys,"duelcommander")+1,Games=7};
            var paperFirst=duel.Compile(cards); var digitalFirst=duel.Compile(cards);
            Check(paperFirst(paper)&&!paperFirst(digital)&&!digitalFirst(digital)&&digitalFirst(paper),"Duel Commander checks each printing regardless of scan order");
            Check(Match(new AdvancedCardSearch{Sets="神河"},Find("Fable of the Mirror-Breaker")),"Localized set name search");
            Check(SearchInsertionMenu.InsertText("{2}{U}", 3, 3, "{B/P}", false, out int caret) == "{2}{B/P}{U}" && caret == 8, "Insert mana at caret");
            Check(SearchInsertionMenu.InsertText("{2}{U}", 6, 3, "{Z}", false, out caret) == "{2}{Z}" && caret == 6, "Replace reverse selection");
            Check(SearchInsertionMenu.InsertText("Legendary Elf", 10, 10, "Creature", true, out caret) == "Legendary Creature Elf", "Type insertion adds word separators");
            foreach (var symbol in SearchInsertionMenu.ManaGroups().SelectMany(g => g.Values))
                new AdvancedCardSearch { Mana = symbol }.Compile(cards);
            Check(true, "Every offered mana symbol accepted by search parser");
            Check(Match(new AdvancedCardSearch { Name = "Counterspell", Colors = 2, ColorMode = 2, Value = "<=2", Mana = "{U}{U}", Type = "Instant" }, counter), "Combined name/color/value/mana/type");
            Check(!Match(new AdvancedCardSearch { Mana = "{U}{U}{U}" }, counter), "Repeated mana symbols counted");
            Check(!Match(new AdvancedCardSearch { Power = "=0" }, counter), "Noncreatures have no power");
            Check(Match(new AdvancedCardSearch { Name = "対抗呪文" }, counter)==(GamePreferences.Language=="ja-JP"), "Japanese name follows current locale");
            Check(Match(new AdvancedCardSearch { Name = "反击咒语" }, counter)==(GamePreferences.Language=="zh-CN"), "Chinese name follows current locale");
            Check(!Match(new AdvancedCardSearch { Name = "Instant" }, counter), "Name search cannot match type");
            Check(Match(new AdvancedCardSearch { Name = "Soporific Springs" }, Find("Sink into Stupor")), "Reverse face name");
            Check(Match(new AdvancedCardSearch { Colors = 32, Identity = 8 }, Find("Kozilek's Return")), "Devoid is colorless with colored identity");
            Check(AdvancedCardSearch.ColorMatches(3, 2, 0) && !AdvancedCardSearch.ColorMatches(3, 2, 2), "Any vs exact colors");
            Check(AdvancedCardSearch.ColorMatches(0, 2, 3) && !AdvancedCardSearch.ColorMatches(3, 2, 3), "Identity subset includes colorless");
            var fake = new CardDefinition { cardName = "test", customContent = true, features = new List<CardFeatureDefinition> {
                new CardFeatureDefinition {cardTypes=CardType.Creature,powerExpression="5",toughnessExpression="1"},
                new CardFeatureDefinition {cardTypes=CardType.Creature,powerExpression="1",toughnessExpression="5"} } };
            Check(!Match(new AdvancedCardSearch { Power = ">=5", Toughness = ">=5" }, fake), "Stats must belong to same face");
            fake.features[0].powerExpression = "*";
            Check(!Match(new AdvancedCardSearch { Power = "=0" }, fake), "Variable power is not numeric zero");
            Check(!Match(new AdvancedCardSearch{Status=1},fake)&&!Match(new AdvancedCardSearch{Status=2},fake),"Unclassified custom content does not match official restrictions");
            var zero=new AdvancedCardSearch{Loyalty="=0"}.Compile(cards);
            Check(!zero(Find("Nissa, Steward of Elements"))&&zero(Find("Jeska, Thrice Reborn")),"Printed X loyalty differs from printed zero");
            Check(!zero(Find("Garruk Relentless")) && !zero(Find("Arlinn Kord"))
                && !zero(Find("Oko, Lorwyn Liege")) && zero(Find("Dakkon, Shadow Slayer")),
                "Absent or nonzero reverse-face loyalty is not zero");
            foreach (var invalid in new[] { new AdvancedCardSearch { Value = "banana" }, new AdvancedCardSearch { Value = new string('9',110) }, new AdvancedCardSearch { From = "2024-02-31" }, new AdvancedCardSearch { From = "2025-01-01", To = "2024-01-01" }, new AdvancedCardSearch { Mana = "UU" }, new AdvancedCardSearch { Mana = "{W/W}" } })
            {
                bool rejected = false; try { invalid.Compile(cards); } catch (FormatException) { rejected = true; }
                Check(rejected, "Invalid input rejected before changing results");
            }
            var bolt = Find("Lightning Bolt"); var meta = CardSearchMetadata.Get(bolt);
            var prepared = cards.First(c => c.PrintingKey == "SOS/113");
            var spellMatches = new List<CardDefinition> { prepared, counter, bolt };
            defaults.Order(spellMatches, "Lightning Bolt");
            Check(spellMatches.SequenceEqual(new[] { bolt, prepared, counter }),
                "An exact card name ranks above the same name on a prepared spell, then rules text");
            Check(Match(new AdvancedCardSearch { Rarity = Array.IndexOf(AdvancedCardSearch.Rarities, meta.rarity), Artist = meta.artist, Sets = meta.setName }, bolt), "Exact printing metadata");
            Check(!Match(new AdvancedCardSearch { From = "2100-01-01" }, bolt), "Release date filter");
            var onRelease = new AdvancedCardSearch { From="2023-02-10", To="2023-02-10", Sets="ONE", Rarity=3, Layout=1, Value="<=3" };
            var releaseMatches = eligible.Where(c => {
                var info = CardSearchMetadata.Get(c);
                return c.setCode=="ONE" && info != null && info.released==20230210 && info.rarity=="rare" && info.layout=="normal" && info.manaValue<=3;
            }).ToList();
            Check(releaseMatches.Count>0 && cards.Where(onRelease.Compile(cards)).SequenceEqual(releaseMatches),
                "Same-day inclusive release, set, layout, rarity and mana value");
            for (int mode=0;mode<4;mode++)
            {
                bool Expected(int mask) => mode==0 ? (mask&3)!=0 : mode==1 ? (mask&3)==3 : mode==2 ? mask==3 : (mask&~3)==0;
                var color=new AdvancedCardSearch {Colors=3,ColorMode=mode}.Compile(cards);
                var identity=new AdvancedCardSearch {Identity=3,IdentityMode=mode}.Compile(cards);
                Check(eligible.All(c => {var info=CardSearchMetadata.Get(c);return color(c)==(info!=null && Expected(info.colors)) && identity(c)==(info!=null && Expected(info.identity));}),
                    "White/blue colors and color identity mode "+mode);
            }
            var versions = official.Where(c=>c.setCode=="OM1"||c.setCode=="SPM").ToList();
            new AdvancedCardSearch{Sort=2,Unique=true}.Order(versions);
            var ordered=versions.OrderBy(c=>CardSearchMetadata.Get(c).manaValue).ThenBy(c=>c.PrintingKey,StringComparer.Ordinal);
            Check(versions.SequenceEqual(ordered)&&versions.All(c=>c.setCode=="SPM"),"Final representatives follow mana-value and printing-key order");
            foreach (var query in new[] { new AdvancedCardSearch(), new AdvancedCardSearch { Mana = "{U}" }, new AdvancedCardSearch { Power = ">=2", Toughness = ">=3" }, new AdvancedCardSearch { Format = 3, Colors = 2, Type = "Instant", Value = "<=2" } })
            {
                var timer = Stopwatch.StartNew(); var predicate = query.Compile(cards);
                var matches = cards.Where(predicate).ToList();
                Check(matches.Count > 0, "Whole catalog scan");
                results.Add(matches.Count + " matches / " + timer.ElapsedMilliseconds + " ms");
                query.Unique = true; query.Sort = 2; query.Order(matches);
                Check(matches.Select(c => c.cardName).Distinct(StringComparer.OrdinalIgnoreCase).Count() == matches.Count, "Unique printings after sorting");
            }
            results.Add("Search metadata: " + cards.Count(c => CardSearchMetadata.Get(c) != null) + " / " + cards.Count);
            SessionState.SetString("AdvancedSearch.Validation", string.Join("\n", results));
        }
        catch (Exception ex) { SessionState.SetString("AdvancedSearch.Validation", "FAILED " + ex); UnityEngine.Debug.LogException(ex); }
    }
}
