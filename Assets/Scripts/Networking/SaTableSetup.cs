using System;
using System.Collections.Generic;
using System.Linq;
using Newtonsoft.Json.Linq;

// Only the host builds this overlay. DeckDefinition and online deck registrations stay unchanged.
internal sealed class SaTableSetup
{
    internal enum Section { Planes, Schemes, Vanguards, Conspiracies, Attractions, Contraptions }
    internal sealed class Card
    {
        internal readonly string name, key, zh;
        internal readonly Section section;
        internal readonly bool phenomenon;
        internal readonly int agendas;

        internal Card(string row)
        {
            string[] parts = row.Split('|');
            section = (Section)int.Parse(parts[0]);
            name = parts[1];
            zh = parts[2];
            key = parts[3];
            phenomenon = parts[4] == "P";
            agendas = phenomenon ? 0 : int.Parse(parts[4]);
        }
        internal DeckEntry Entry()
        {
            var keyParts = key.Split('/');
            return new DeckEntry { setCode = keyParts[0], collectorNumber = keyParts[1], count = 1 };
        }
    }

    internal static string Unavailable => DeckCompanion.Text(
        "此设置或运行版本不支持所选变体。请检查赛制、洗牌与卡组，或清空变体后重试。",
        "This setup or runtime cannot play these variants. Check the format, shuffling and decks, or clear the variants.",
        "この設定またはバージョンでは選んだルールを使えません。フォーマット、シャッフル、デッキを確認するか、追加ルールを解除してください。");
    internal static bool IsMarker(DuelCardView card) => card?.markerKind is "scheme" or "vanguard" or "conspiracy";
    internal readonly List<(Card card, string[] names)>[] seats;
    internal SaTableSetup(int count) => seats = Enumerable.Range(0, count)
        .Select(_ => new List<(Card card, string[] names)>()).ToArray();
    internal int Count => seats.Sum(s => s.Count);
    internal int Archenemy => 1 + Array.FindIndex(seats, s => s.Any(p => p.card.section == Section.Schemes));
    internal bool HasPlanes => seats.Any(s => s.Any(p => p.card.section == Section.Planes));
    internal IEnumerable<Card> Cards(int seat, Section section) =>
        seats[seat].Where(p => p.card.section == section).Select(p => p.card);

    // A single planar deck is communal. Otherwise every seat supplies its own.
    internal string Problem()
    {
        int planar = seats.Count(s => s.Any(p => p.card.section == Section.Planes));
        if (planar > 1 && planar != seats.Length)
            return DeckCompanion.Text("只用一副共享时空牌组，或每席一副。","Use one shared planar deck or one per seat.","次元デッキは共用1組か全員分が必要です。");
        if (seats.Count(s => s.Any(p => p.card.section == Section.Schemes)) > 1)
            return DeckCompanion.Text("只有魔王席位可用阴谋牌组。","Only the archenemy may have schemes.","計略デッキは魔王のみ使用できます。");
        for (int seat = 0; seat < seats.Length; seat++)
        {
            string prefix = $"#{seat+1}  ";
            var planes = Cards(seat, Section.Planes).ToArray();
            int min = planar == 1 ? 40 : 10, maxPhenomena = planar == 1 ? seats.Length * 2 : 2;
            if (planes.Length > 0 && (planes.Length < min || planes.Length > 500 ||
                planes.Distinct().Count() != planes.Length || planes.Count(p => p.phenomenon) > maxPhenomena))
                return prefix + DeckCompanion.Text($"至少 {min} 张不同名时空牌，现象至多 {maxPhenomena} 张。",
                    $"At least {min} unique planar cards, up to {maxPhenomena} phenomena.",$"次元カードは異なる名前で{min}枚以上、現象は{maxPhenomena}枚まで。");
            var schemes = Cards(seat, Section.Schemes).ToArray();
            if (schemes.Length > 0 && (schemes.Length < 20 || schemes.Length > 500 || schemes.GroupBy(c => c).Any(g => g.Count() > 2)))
                return prefix + DeckCompanion.Text("阴谋牌至少 20 张，同名至多 2 张。","At least 20 schemes, up to two of each.","計略は20枚以上、同名は2枚まで。");
            if (Cards(seat, Section.Vanguards).Count() > 1 || Cards(seat, Section.Conspiracies).Count() > 500)
                return prefix + DeckCompanion.Text("每席至多 1 张先锋、500 张诡局。","Up to one Vanguard and 500 conspiracies per seat.","各席ヴァンガード1枚、策略500枚まで。");
            foreach (var (card, names) in seats[seat])
                if (names.Length != card.agendas || names.Any(string.IsNullOrWhiteSpace) || names.Distinct().Count() != names.Length)
                    return prefix + DeckCompanion.Text("请为议程指定不同牌名。","Choose distinct card names for the agenda.","秘策には異なるカード名を指定してください。");
        }
        return null;
    }

    internal static bool CanRoute(OnlineRoomConfig config, DeckDefinition[] decks, HashSet<string> worker)
    {
        bool auxiliary = decks.Any(d => d?.attractions?.Count > 0 || d?.contraptions?.Count > 0);
        var table = config.localTable;
        if (!auxiliary && table == null && !config.planechase) return true;
        if (!worker.Contains("UST/1")) return false;
        if (table != null)
        {
            if (config.bestOf != 1 || table.seats.Length != decks.Length ||
                table.HasPlanes && !config.planechase || table.Problem() != null) return false;
            if (table.Archenemy != 0 && config.startingLife != (config.formatId == "commander" ? 40 : 20)) return false;
            for (int seat = 0; seat < decks.Length; seat++)
            {
                if (!table.Cards(seat, Section.Conspiracies).Any(c => c.key == "CN2/10")) continue;
                var cards = CardDatabaseRepository.LoadAll();
                if (decks[seat]?.cards == null || decks[seat].cards.Any(e =>
                    DeckRepository.ResolveCard(e, cards)?.HasSupertype(CardSupertype.Basic) != false)) return false;
            }
        }
        if (!auxiliary) return true;
        // The editor and authority already check legality and registered pools.
        // SA additionally requires exact admitted printing keys, including Attraction light variants.
        bool Valid(List<DeckEntry> entries, Section section, int minimum)
        {
            if (entries == null || entries.Count == 0) return true;
            if (entries.Count < minimum || entries.Count > 500) return false;
            var names = new HashSet<string>(StringComparer.Ordinal);
            foreach (var e in entries)
                if (e?.count != 1 || !ByPrinting.TryGetValue(e.PrintingKey, out var card) ||
                    card.section != section || !names.Add(card.name)) return false;
            return true;
        }
        return decks.All(d => d != null && Valid(d.attractions, Section.Attractions, 10) && Valid(d.contraptions, Section.Contraptions, 15));
    }

    internal static string Opening(string json, OnlineRoomConfig config)
    {
        var document = JObject.Parse(json);
        var decks = (JArray)document["decks"];
        var table = config.localTable;
        if (config.planechase && table?.HasPlanes != true)
            decks[0]["planes"] = new JArray(PlanarDeckBrowser.Names.Select(name => WireEntry(ByName[name])));
        if (table != null)
        {
            for (int seat = 0; seat < decks.Count; seat++)
            {
                var deck = decks[seat];
                foreach (var (field, section) in Fields)
                {
                    var picks = table.seats[seat].Where(p => p.card.section == section).ToArray();
                    if (picks.Length == 0) continue;
                    deck[field] = new JArray(picks.Select(p => WireEntry(p.card)));
                    if (section == Section.Conspiracies)
                        deck["conspiracyNames"] = new JArray(picks.Select(p => new JObject { ["names"] = new JArray(p.names) }));
                }
            }
        }
        return document.ToString(Newtonsoft.Json.Formatting.None);
    }

    private static JObject WireEntry(Card card)
    {
        var entry = card.Entry();
        return new JObject { ["setCode"] = entry.setCode, ["collectorNumber"] = entry.collectorNumber, ["count"] = 1 };
    }

    private static readonly (string field, Section section)[] Fields = {
        ("planes", Section.Planes), ("schemes", Section.Schemes), ("vanguards", Section.Vanguards),
        ("conspiracies", Section.Conspiracies)
    };
    internal static readonly Dictionary<string,Card> ByName = new(StringComparer.Ordinal);
    private static readonly Dictionary<string,Card> ByPrinting = new(StringComparer.Ordinal);
    static SaTableSetup()
    {
        foreach (string row in Rows)
        {
            var card = new Card(row);
            ByName.Add(card.name, card);
            ByPrinting.Add(card.key, card);
            foreach (string key in row.Split('|').Skip(5)) ByPrinting.Add(key, card);
        }
    }

    // Generated from Tools/SaBridge/variants/special.jsonl. The local picker uses one
    // printing per card. Existing auxiliary decks retain every registered printing.
    private static readonly string[] Rows = {
        "0|Academy at Tolaria West|陶拉里亚西境学院|HOP/OHOP1|0|PCA/OPCA9",
        "0|Agyrem|阿吉雷姆|HOP/OHOP3|0|PCA/OPCA11",
        "0|Akoum|阿库姆|PC2/OPC29|0|PCA/OPCA12",
        "0|Amy's Home|艾米的家|WHO/566|0",
        "0|Antarctic Research Base|南极科研基地|WHO/567|0",
        "0|Aplan Mortarium|阿普兰墓地|WHO/568|0",
        "0|Aretopolis|阿雷托波利斯|PC2/OPC210|0|PCA/OPCA13",
        "0|Asmoranomardicadaistinaculdacar's Kitchen|阿司魔拉诺马尔迪卡带斯提纳酷达卡的厨房|PUNK/PLA025|0",
        "0|Astral Arena|星界竞技场|PC2/OPC211|0|PCA/OPCA14",
        "0|Bad Wolf Bay|恶狼湾|WHO/569|0",
        "0|Bant|班特|HOP/OHOP4|0|PCA/OPCA15",
        "0|Besieged Viking Village|遭围维京村|WHO/570|0",
        "0|Bicycle Rack|自行车架|PUNK/PLA011|0",
        "0|Black Lotus Lounge|黑莲花休息室|PUNK/PLA003|0|PUNK/PLA003a",
        "0|Bloodhill Bastion|血丘堡垒|MOC/140|0|PC2/OPC212|PCA/OPCA16",
        "0|Bowie Base One|鲍伊一号基地|WHO/571|0",
        "0|Caught in a Parallel Universe|卷入平行宇宙|WHO/572|P",
        "0|Celestine Reef|天青礁岩|DCI/42|0|PCA/OPCA17|PRM/44348",
        "0|Chaotic Aether|乙太混沦|MOC/141|P|PC2/OPC21|PCA/OPCA1",
        "0|Circus of the Sun|太阳马戏团|PUNK/PLA026|0",
        "0|City Hall|市政厅|PUNK/PLA004|0|PUNK/PLA004a",
        "0|City of the Daleks|戴立克之城|WHO/575|0",
        "0|Cliffside Market|崖边市场|HOP/OHOP5|0|PCA/OPCA18",
        "0|Coal Hill School|煤山中学|WHO/576|0",
        "0|Dalek Intensive Care|戴立克重症监护室|WHO/577|0",
        "0|Edge of Malacol|玛拉科尔边境|PC2/OPC213|0|PCA/OPCA20",
        "0|Eloren Wilds|艾洛伦野地|HOP/OHOP7|0|PCA/OPCA21",
        "0|Elvish Impersonation Contest|妖精模仿赛|PUNK/PLA027|0",
        "0|Enigma Ridges|谜样山脊|MOC/48|0",
        "0|Esper|艾斯波|MOC/49|0",
        "0|Feeding Grounds|饲育地|HOP/OHOP9|0|PCA/OPCA23",
        "0|Fields of Summer|仲夏原野|HOP/OHOP10|0|PCA/OPCA24",
        "0|Fixed Point in Time|时间定点|WHO/582|P",
        "0|Furnace Layer|熔炉狱界|PC2/OPC214|0|PCA/OPCA26",
        "0|Gardens of Tranquil Repose|静眠庭院|WHO/583|0",
        "0|Gavony|加渥尼|MOC/142|0|PC2/OPC215|PCA/OPCA27",
        "0|Ghirapur|吉拉波|MOC/51|0",
        "0|Ghirapur Grand Prix|吉拉波大奖赛|PUNK/PLA040|0",
        "0|Glen Elendra|艾蓝卓幽谷|PC2/OPC216|0|PCA/OPCA28",
        "0|Glimmervoid Basin|烁光荒野盆地|HOP/OHOP12|0|MOC/143|PCA/OPCA29",
        "0|Goldmeadow|金牧地|HOP/OHOP13|0|PCA/OPCA30",
        "0|Grand Ossuary|大埋骨堂|PC2/OPC217|0|PCA/OPCA31",
        "0|Grixis|格利极|HOP/OHOP15|0|PCA/OPCA33",
        "0|Grove of the Dreampods|眠梦荚树丛|MOC/145|0|PC2/OPC218|PCA/OPCA34",
        "0|Hedron Fields of Agadeem|艾格丁晶石原野|MOC/146|0|PC2/OPC219|PCA/OPCA35",
        "0|Horizon Boughs|遍野林枝|DCI/43|0|PCA/OPCA37|PRM/44346",
        "0|Hotel of Fears|恐惧酒店|WHO/584|0",
        "0|Human-Time Lord Meta-Crisis|人类时间领主融合转化|WHO/585|P",
        "0|Immersturm|无尽风暴|HOP/OHOP17|0|PCA/OPCA38",
        "0|Interplanar Tunnel|跨时空通道|PC2/OPC22|P|PCA/OPCA2",
        "0|Inys Haen|河岸海恩|MOC/54|0",
        "0|Isle of Vesuva|维苏瓦岛|HOP/OHOP18|0|MOC/147|PCA/OPCA39",
        "0|Izzet Steam Maze|伊捷蒸汽迷宫|HOP/OHOP19|0|PCA/OPCA40",
        "0|Jalira's Show|贾丽拉的大秀|PUNK/PLA029|0",
        "0|Jund|勇得|MOC/148|0|PC2/OPC220|PCA/OPCA41",
        "0|Kerblam! Warehouse|咔宝！货仓|WHO/586|0",
        "0|Kessig|凯锡革|PC2/OPC221|0|PCA/OPCA42",
        "0|Ketria|克崔亚|MOC/55|0",
        "0|Kharasha Foothills|卡拉沙丘陵|MOC/149|0|PC2/OPC222|PCA/OPCA43",
        "0|Kilnspire District|窑塔区|PC2/OPC223|0|PCA/OPCA44",
        "0|Krosa|克洛萨|HOP/OHOP20|0|MOC/150|PCA/OPCA45",
        "0|Lair of the Ashen Idol|灰烬尸偶巢穴|PC2/OPC224|0|PCA/OPCA46",
        "0|Lake Silencio|沉寂湖|WHO/587|0",
        "0|Lethe Lake|忘川湖|HOP/OHOP21|0|PCA/OPCA47",
        "0|Littjara|利雅拉|MOC/56|0",
        "0|Llanowar|罗堰|HOP/OHOP22|0|PCA/OPCA48",
        "0|Megaflora Jungle|巨植丛林|MOC/57|0",
        "0|Minamo|水面院|HOP/OHOP24|0|PCA/OPCA50",
        "0|Mirrored Depths|镜晶深渊|DCI/44|0|PCA/OPCA51|PRM/44344",
        "0|Mojave Desert|莫哈韦沙漠|PUNK/PLA030|0",
        "0|Mondassian Colony Ship|蒙达斯殖民船|WHO/590|0",
        "0|Morphic Tide|塑形浪潮|PC2/OPC23|P|PCA/OPCA3",
        "0|Mount Keralia|科瑞里亚山|PC2/OPC225|0|PCA/OPCA52",
        "0|Murasa|姆拉撒|HOP/OHOP25|0|PCA/OPCA53",
        "0|Mutual Epiphany|交汇启悟|MOC/151|P|PC2/OPC24|PCA/OPCA4",
        "0|Naar Isle|纳尔岛|HOP/OHOP26|0|PCA/OPCA54",
        "0|Naktamun|拿塔蒙|MOC/58|0",
        "0|Naya|纳雅|HOP/OHOP27|0|PCA/OPCA55",
        "0|Nephalia|涅非利亚|PC2/OPC226|0|PCA/OPCA56",
        "0|New Argive|新阿基夫|MOC/59|0",
        "0|New New York|新纽约|WHO/592|0",
        "0|Norn's Dominion|艾蕾侬领地|PC2/OPC227|0|PCA/OPCA57",
        "0|Norn's Seedcore|艾蕾侬的树种核心|MOC/60|0",
        "0|North Pole Research Base|北极科研基地|WHO/593|0",
        "0|Nyx|尼兹|MOC/61|0",
        "0|Omenpath Instability|预兆路失稳|PUNK/PLA032|P",
        "0|Onakke Catacomb|欧纳克墓穴|PC2/OPC228|0|PCA/OPCA58",
        "0|Ood Sphere|渥德星球|WHO/594|0",
        "0|Orochi Colony|蛇人群落|MOC/152|0|PC2/OPC229|PCA/OPCA59",
        "0|Orzhova|欧佐瓦|PC2/OPC230|0|PCA/OPCA60",
        "0|Otaria|欧塔利亚|HOP/OHOP28|0|PCA/OPCA61",
        "0|Oteclán|欧特克兰|PUNK/PLA018|0",
        "0|P-No Way Out|无路可逃|PUNK/PLA031|0",
        "0|Paliano|帕兰诺|MOC/62|0",
        "0|Panopticon|万象殿|HOP/OHOP29|0|MOC/153|PCA/OPCA62",
        "0|Planewide Disaster|时空灾难|MOC/154|P|PC2/OPC25|PCA/OPCA5",
        "0|Pompeii|庞贝|WHO/595|0",
        "0|Pools of Becoming|悟道池|HOP/OHOP30|0|PCA/OPCA63",
        "0|Prahv|布拉夫|PC2/OPC231|0|PCA/OPCA64",
        "0|Preston's Stage|摩技的舞台|PUNK/PLA033|0",
        "0|Prime Minister's Cabinet Room|首相内阁会议室|WHO/596|0",
        "0|Pursued by Something|遭物追猎|PUNK/PLA034|0",
        "0|Quicksilver Sea|水银海|PC2/OPC232|0|PCA/OPCA65",
        "0|Raiders' Allegiance|突袭者的效忠|PUNK/PLA035|0",
        "0|Raven's Run|黑鸦地|HOP/OHOP31|0|PCA/OPCA66",
        "0|Reality Shaping|凭空塑形|MOC/155|P|PC2/OPC26|PCA/OPCA6",
        "0|Riptide Island|激流岛|MOC/64|0",
        "0|Sanctum of Serra|撒拉圣所|HOP/OHOP32|0|PCA/OPCA67",
        "0|Sea of Sand|沙海|HOP/OHOP33|0|PCA/OPCA68",
        "0|Selesnya Loft Gardens|瑟雷尼亚空中花园|MOC/156|0|PC2/OPC233|PCA/OPCA69",
        "0|Shiv|西瓦|HOP/OHOP34|0|PCA/OPCA70",
        "0|Shy Town|胆怯镇|PUNK/PLA007|0",
        "0|Singing Towers of Darillium|达勒里恩的歌唱塔|WHO/598|0",
        "0|Sky Deck|摩天台|PUNK/PLA008|0",
        "0|Skybreen|凛空冰川|HOP/OHOP35|0|PCA/OPCA71",
        "0|Sokenzan|霜剑山|HOP/OHOP36|0|MOC/157|PCA/OPCA72",
        "0|Spatial Merging|境界交融|MOC/158|P|PC2/OPC27|PCA/OPCA7",
        "0|Spectrox Mines|斯派妥思矿山|WHO/599|0",
        "0|Stairs to Infinity|无垠旋阶|PCA/OPCA73|0|PRM/44350",
        "0|Stensia|史顿襄|MOC/159|0|PC2/OPC234|PCA/OPCA74",
        "0|Stormcage Containment Facility|风暴之笼监狱|WHO/600|0",
        "0|Strixhaven|斯翠海文|MOC/65|0",
        "0|Stronghold Furnace|城塞大熔炉|HOP/OHOP37|0|MOC/160|PCA/OPCA75",
        "0|TARDIS Bay|塔迪斯港|WHO/601|0",
        "0|Takenuma|竹沼|PC2/OPC235|0|PCA/OPCA76",
        "0|Talon Gates|利爪门|PC2/OPC236|0|PCA/OPCA77",
        "0|Tarnation|恶狱镇|PUNK/PLA023|0",
        "0|Tazeem|塔晋|DCI/41|0|PCA/OPCA78|PRM/44340",
        "0|Tember City|坦博尔城|DCI/45|0|PCA/OPCA79|PRM/44342",
        "0|Temple of Atropos|阿特洛波斯神庙|WHO/602|0",
        "0|Ten Wizards Mountain|十巫山|MOC/66|0",
        "0|That's Enough Slices|片得够多了|PUNK/PLA043|P",
        "0|The Aether Flues|乙太喷口|HOP/OHOP2|0|MOC/139|PCA/OPCA10",
        "0|The Bean|云门豆|PUNK/PLA002|0|PUNK/PLA002a",
        "0|The Caldaia|柯达亚|MOC/47|0",
        "0|The Cave of Skulls|骷骨洞|WHO/573|0",
        "0|The Cheetah Planet|猎豹星球|WHO/574|0",
        "0|The Dark Barony|黑暗男爵领|HOP/OHOP6|0|PCA/OPCA19",
        "0|The Dining Car|餐车|WHO/578|0",
        "0|The Doctor's Childhood Barn|博士的童年谷仓|WHO/579|0",
        "0|The Doctor's Tomb|博士之墓|WHO/580|0",
        "0|The Drum, Mining Facility|鼓点采矿设施|WHO/581|0",
        "0|The Eon Fog|亘古迷雾|HOP/OHOP8|0|PCA/OPCA22",
        "0|The Fertile Lands of Saulvinia|撒维尼亚沃土|MOC/50|0",
        "0|The Food Court|美食广场|PUNK/PLA014|0",
        "0|The Fourth Sphere|四重天|HOP/OHOP11|0|PCA/OPCA25",
        "0|The Golden City of Orazca|欧拉兹卡黄金城|MOC/52|0",
        "0|The Great Aerie|王龙巢|MOC/53|0",
        "0|The Great Forest|茂翠林|HOP/OHOP14|0|MOC/144|PCA/OPCA32",
        "0|The Hippodrome|大竞赛场|HOP/OHOP16|0|PCA/OPCA36",
        "0|The Lux Foundation Library|拉克斯基金会图书馆|WHO/588|0",
        "0|The Maelstrom|涡心|HOP/OHOP23|0|PCA/OPCA49",
        "0|The Matrix of Time|时间矩阵|WHO/589|0",
        "0|The Moonbase|月面基地|WHO/591|0",
        "0|The Pit|暗渊|MOC/63|0",
        "0|The Pyramid of Mars|火星金字塔|WHO/597|0",
        "0|The Western Cloud|西际狂云|MOC/70|0",
        "0|The Wilds|幻野|MOC/71|0",
        "0|The Windy City|多风之城|PUNK/PLA009|0|PUNK/PLA009a",
        "0|The Zephyr Maze|西风迷宫|PC2/OPC240|0|PCA/OPCA86",
        "0|Time Distortion|扭曲时间|PC2/OPC28|P|PCA/OPCA8",
        "0|Towashi|都和市|MOC/67|0",
        "0|Trail of the Mage-Rings|法师环塔小径|PC2/OPC237|0|PCA/OPCA80",
        "0|Truga Jungle|楚加丛林|MOC/161|0|PC2/OPC238|PCA/OPCA81",
        "0|Turri Island|图里岛|HOP/OHOP38|0|MOC/162|PCA/OPCA82",
        "0|Two Streams Facility|双流设施|WHO/603|0",
        "0|UNIT Headquarters|联合情报特派组总部|WHO/604|0",
        "0|Undercity Reaches|地底城域|HOP/OHOP39|0|MOC/163|PCA/OPCA83",
        "0|Unleash the Flux|释放湮流|WHO/605|P",
        "0|Unyaro|文亚若|MOC/68|0",
        "0|Valor's Reach|英勇巅|MOC/69|0",
        "0|Velis Vel|贝理贝|HOP/OHOP40|0|PCA/OPCA84",
        "0|Windriddle Palaces|清风谜殿|PC2/OPC239|0|PCA/OPCA85",
        "1|A Display of My Dark Power|小试我的黑暗力量|OARC/8★|0",
        "1|A Premonition of Your Demise|预感你已穷途末路|DSC/353|0",
        "1|A Reckoning Approaches|清算之日步步迫临|OE01/16★|0",
        "1|All Shall Smolder in My Wake|行至之处万物灰灭|OARC/2★|0",
        "1|All in Good Time|一切时机恰到好处|OARC/1★|0",
        "1|Approach My Molten Realm|迈入我的熔火国度|OARC/3★|0",
        "1|Because I Have Willed It|凡我有旨皆得成真|OE01/1★|0",
        "1|Behold My Grandeur|仰望吾之伟岸英姿|OE01/2★|0",
        "1|Behold the Power of Destruction|一齐见证毁灭之力|DSC/328|0|OARC/4★",
        "1|Bow to My Command|屈膝臣服吾之命令|OE01/3★|0",
        "1|Chaos Is My Plaything|混沌是我掌中玩物|DSC/329|0",
        "1|Choose Your Champion|精心挑选出场斗士|DSC/330|0|OARC/5★",
        "1|Choose Your Demise|各种死法任君自选|DSC/331|0|OE01/4★",
        "1|Dance, Pathetic Marionette|起舞罢，可悲的弄偶|OARC/6★|0",
        "1|Dark Wings Bring Your Downfall|黑暗翅翼予你败亡|DSC/332|0",
        "1|Delight in the Hunt|于狩猎中纵享欢愉|OE01/5★|0",
        "1|Drench the Soil in Their Blood|彼之鲜血浇灌土地|DCI/57|0",
        "1|Embrace My Diabolical Vision|拥抱我的邪魔愿景|OARC/9★|0",
        "1|Every Dream a Nightmare|场场幻梦皆成噩梦|OE01/6★|0",
        "1|Every Hope Shall Vanish|一切希望终将破灭|OARC/10★|0",
        "1|Every Last Vestige Shall Rot|一切遗迹终将腐朽|OARC/11★|0",
        "1|Evil Comes to Fruition|邪恶之力开花结果|OARC/12★|0",
        "1|Fear My Authority|颤抖于我威权之前|DSC/333|0",
        "1|Feed the Machine|借你血肉滋养机械|OARC/14★|0",
        "1|For Each of You, a Gift|尔等人人有礼可拿|OE01/7★|0",
        "1|I Am Duskmourn|我即暮悲邸|DSC/334|0",
        "1|I Am Never Alone|我绝不是孤孑一身|DSC/335|0",
        "1|I Am Untouchable|幽身飘渺虚不可触|DSC/336|0",
        "1|I Bask in Your Silent Awe|容我沉醉尔等静畏|OARC/15★|0",
        "1|I Call for Slaughter|一声令下屠杀开始|DSC/337|0",
        "1|I Call on the Ancient Magics|吾令唤起远古魔法|OARC/16★|0",
        "1|I Delight in Your Convulsions|我乐见于你的抽搐|OARC/17★|0",
        "1|I Know All, I See All|无所不知，无所不见|OARC/18★|0",
        "1|I Will Savor Your Agony|我将细品你的苦痛|DSC/338|0",
        "1|Ignite the Cloneforge!|复制熔炉点火开工！|OARC/19★|0",
        "1|Imprison This Insolent Wretch|监禁此等无礼小人|DCI/58|0",
        "1|Into the Earthen Maw|深陷大地巨口之中|OARC/20★|0",
        "1|Introductions Are in Order|爪牙依序登台亮相|OARC/21★|0",
        "1|Kneel Before My Legions|屈膝于我军团之威|DSC/339|0",
        "1|Know Evil|细细领会何谓邪恶|OE01/8★|0",
        "1|Know Naught but Fire|所知所想唯余烈焰|OARC/23★|0",
        "1|Look Skyward and Despair|仰视天穹而后绝望|OARC/24★|0",
        "1|Make Yourself Useful|尔等亦可派上用场|OE01/9★|0",
        "1|May Civilization Collapse|愿那文明土崩瓦解|OARC/25★|0",
        "1|Mine Is the Only Truth|吾言方为唯一真理|DSC/340|0",
        "1|Mortal Flesh Is Weak|血肉之躯如此脆弱|OARC/26★|0",
        "1|My Champion Stands Supreme|我的斗士无人能敌|DSC/341|0",
        "1|My Crushing Masterstroke|我的妙举扑面而来|DSC/342|0|OARC/27★",
        "1|My Followers Ascend|我的从者尽数飞升|DSC/343|0",
        "1|My Forces Are Innumerable|我的部众数之不尽|OE01/11★|0",
        "1|My Genius Knows No Bounds|我的天才没有止境|OARC/28★|0",
        "1|My Laughter Echoes|我的笑声余音绕梁|DSC/344|0|OE01/12★",
        "1|My Tendrils Run Deep|我的根须深不可测|DSC/345|0",
        "1|My Undead Horde Awakens|我的不死大军已醒|OARC/29★|0",
        "1|My Wealth Will Bury You|我的财富将你埋葬|DSC/346|0",
        "1|My Will Is Irresistible|我的意志不可抵挡|DSC/347|0",
        "1|My Wings Enfold All|我的翅翼包囊万物|DSC/348|0",
        "1|My Wish Is Your Command|吾愿便是汝之号令|OARC/30★|0",
        "1|Nature Demands an Offering|自然要求献上祭品|OARC/31★|0",
        "1|Nature Shields Its Own|自然自会保护自己|OARC/32★|0",
        "1|No One Will Hear Your Cries|尔等悲鸣无人听闻|OE01/13★|0",
        "1|No Secret Is Hidden from Me|没有秘密能逃我眼|DSC/349|0",
        "1|Nothing Can Stop Me Now|无人再得挡我道路|OARC/33★|0",
        "1|Only Blood Ends Your Nightmares|你的噩梦唯血可止|OARC/34★|0",
        "1|Only I Know What Awaits|唯我知晓前路何存|DSC/350|0",
        "1|Pay Tribute to Me|俯身向我行礼致敬|OE01/14★|0",
        "1|Perhaps You've Met My Cohort|你曾见过我的同类|DCI/55|0",
        "1|Plots That Span Centuries|伟大计划绵延千年|DCI/54|0|DSC/351",
        "1|Power Without Equal|强大力量无可匹敌|DSC/352|0|OE01/15★",
        "1|Reality Is Mine to Control|实界全都由我掌控|DSC/354|0",
        "1|Realms Befitting My Majesty|与我威名相称领域|OARC/36★|0",
        "1|Roots of All Evil|一切邪恶于此根源|OARC/37★|0",
        "1|Rot Like the Scum You Are|你如浮渣腐朽沉沦|DSC/355|0",
        "1|Rotted Ones, Lay Siege|腐尸烂肉，起身围攻|OARC/38★|0",
        "1|Running Is Useless|亡命奔跑也是徒劳|DSC/356|0",
        "1|Surrender Your Thoughts|乖乖交出你的思绪|OARC/39★|0",
        "1|The Dead Shall Serve|死者皆应服侍于我|OARC/7★|0",
        "1|The Fate of the Flammable|好怒易燃配此宿命|OARC/13★|0",
        "1|The Iron Guardian Stirs|钢铁卫士猛搅轰鸣|OARC/22★|0",
        "1|The Mighty Will Fall|纵是强者亦得败落|OE01/10★|0",
        "1|The Pieces Are Coming Together|零件正在聚拢成形|OARC/35★|0",
        "1|The Very Soil Shall Shake|脚下大地也得震颤|OARC/41★|0",
        "1|There Is No Refuge|逃无可逃避无可避|OE01/17★|0",
        "1|This World Belongs to Me|此间天下尽归我有|OE01/18★|0",
        "1|Time Bends to My Will|时间亦将从我意志|DSC/357|0",
        "1|Tooth, Claw, and Tail|尖牙利爪再加鞭尾|OARC/40★|0",
        "1|What's Yours Is Now Mine|汝之所有归我掌握|OE01/19★|0",
        "1|When Will You Learn?|何时才能吸取教训？|DSC/358|0|OE01/20★",
        "1|Which of You Burns Brightest?|你们哪个烧得最旺？|OARC/42★|0",
        "1|You Are Unworthy of Mercy|你不值得慈悲悯怀|DSC/359|0",
        "1|You Cannot Hide from Me|你躲不开我的耳目|DSC/360|0",
        "1|You Exist Only to Amuse|你只配当玩物存在|DSC/361|0",
        "1|You Live Only Because I Will It|得我恩准方留活命|DSC/362|0",
        "1|You Will Know True Suffering|你将见识真实苦痛|DSC/363|0",
        "1|Your Fate Is Thrice Sealed|你的命运三重封定|OARC/43★|0",
        "1|Your Inescapable Doom|汝之末日无可逃避|DCI/56|0",
        "1|Your Mistake Is My Triumph|你之所失我之所得|DSC/364|0",
        "1|Your Nightmares Are Delicious|你的噩梦美味无比|DSC/365|0",
        "1|Your Own Face Mocks You|你的颜面也嘲笑你|DSC/366|0",
        "1|Your Plans Mean Nothing|你的计划一文不值|DSC/367|0",
        "1|Your Puny Minds Cannot Fathom|浅陋如你岂得参透|OARC/44★|0",
        "1|Your Will Is Not Your Own|你的意志不属于你|OARC/45★|0",
        "2|Akroma, Angel of Wrath Avatar|忿怒天使爱若玛化身|PMOA/33|0",
        "2|Arcanis, the Omnipotent Avatar|全能的阿卡尼思化身|PMOA/70|0",
        "2|Arcbound Overseer Avatar|能缰督军化身|PMOA/42|0",
        "2|Ashling the Pilgrim Avatar|朝圣客灰儿化身|PMOA/73|0",
        "2|Ashling, the Extinguisher Avatar|熄焰者灰儿化身|PMOA/81|0",
        "2|Ashnod|阿士诺|PVAN/401|0",
        "2|Barrin|巴林|PVAN/201|0",
        "2|Birds of Paradise Avatar|天堂鸟化身|PMOA/107|0|PMOA/8",
        "2|Bosh, Iron Golem Avatar|铁魔像霸西化身|PMOA/39|0",
        "2|Braids, Conjurer Adept Avatar|咒法专家布蕾德化身|PMOA/66|0",
        "2|Chronatog Avatar|时空阿托格化身|PMOA/59|0",
        "2|Crovax|寇维克斯|PVAN/202|0",
        "2|Dakkon Blackblade Avatar|乌锋达肯化身|PMOA/72|0",
        "2|Dauntless Escort Avatar|不屈卫士化身|PMOA/94|0",
        "2|Diamond Faerie Avatar|晶钻仙灵化身|PMOA/63|0",
        "2|Eight-and-a-Half-Tails Avatar|八尾半化身|PMOA/45|0",
        "2|Eladamri|艾拉达力|PVAN/301|0",
        "2|Eladamri, Lord of Leaves Avatar|叶海大帝艾拉达力化身|PMOA/88|0",
        "2|Elvish Champion Avatar|地精斗士化身|PMOA/37|0",
        "2|Enigma Sphinx Avatar|谜样史芬斯化身|PMOA/95|0",
        "2|Erhnam Djinn Avatar|厄罕巨灵化身|PMOA/27|0|PMOA/28",
        "2|Ertai|尔泰|PVAN/101|0",
        "2|Etched Oracle Avatar|蚀刻先知化身|PMOA/44|0",
        "2|Fallen Angel Avatar|堕天使化身|PMOA/9|0",
        "2|Figure of Destiny Avatar|天任斯人化身|PMOA/82|0",
        "2|Flametongue Kavu Avatar|焰舌卡甫化身|PMOA/14|0",
        "2|Frenetic Efreet Avatar|狂热魔神化身|PMOA/53|0",
        "2|Gerrard|杰拉尔德|PVAN/102|0",
        "2|Gix|基克斯|PVAN/402|0",
        "2|Goblin Warchief Avatar|鬼怪战酋长化身|PMOA/5|0|PMOA/6",
        "2|Greven il-Vec|维克黜人格利文|PVAN/203|0",
        "2|Grinning Demon Avatar|蔑笑恶魔化身|PMOA/29|0|PMOA/30",
        "2|Haakon, Stromgald Scourge Avatar|史卓古得祸根赫肯化身|PMOA/62|0",
        "2|Hanna|哈娜|PVAN/204|0",
        "2|Heartwood Storyteller Avatar|哈特森说书人化身|PMOA/68|0",
        "2|Hell's Caretaker Avatar|地狱总管化身|PMOA/51|0",
        "2|Hermit Druid Avatar|隐者德鲁依特化身|PMOA/93|0",
        "2|Higure, the Still Wind Avatar|凝风日暮化身|PMOA/47|0",
        "2|Ink-Eyes, Servant of Oni Avatar|邪鬼仆役墨目化身|PMOA/48|0",
        "2|Jaya Ballard Avatar|雅亚巴拉德化身|PMOA/64|0",
        "2|Jhoira of the Ghitu Avatar|基图的尤依拉化身|PMOA/69|0",
        "2|Karn|卡恩|PVAN/103|0",
        "2|Karona, False God Avatar|伪神卡若娜化身|PMOA/34|0",
        "2|Kresh the Bloodbraided Avatar|血辫奎许化身|PMOA/87|0",
        "2|Loxodon Hierarch Avatar|象族大主教化身|PMOA/54|0",
        "2|Lyna|莱娜|PVAN/302|0",
        "2|Lyzolda, the Blood Witch Avatar|血腥法术师莱佐妲化身|PMOA/60|0",
        "2|Maelstrom Archangel Avatar|涡心大天使化身|PMOA/91|0",
        "2|Malfegor Avatar|墨非葛化身|PMOA/90|0",
        "2|Maralen of the Mornsong Avatar|晨曲的马拉兰化身|PMOA/78|0",
        "2|Maraxus|马拉克瑟斯|PVAN/104|0",
        "2|Maro Avatar|玛洛化身|PMOA/52|0",
        "2|Master of the Wild Hunt Avatar|幽猎领袖化身|PMOA/96|0",
        "2|Mayael the Anima Avatar|谕灵梅燕化身|PMOA/86|0",
        "2|Mirri|米丽|PVAN/105|0",
        "2|Mirri the Cursed Avatar|受诅咒的米丽化身|PMOA/67|0",
        "2|Mirror Entity Avatar|镜身灵化身|PMOA/74|0",
        "2|Mishra|米斯拉|PVAN/403|0",
        "2|Momir Vig, Simic Visionary Avatar|析米克幻视师莫秘维化身|PMOA/61|0|PMOA/61a",
        "2|Morinfen Avatar|莫林芬化身|PMOA/76|0",
        "2|Multani|穆塔尼|PVAN/303|0",
        "2|Murderous Redcap Avatar|夺魂红帽客化身|PMOA/80|0",
        "2|Necropotence Avatar|死冥权能化身|PMOA/83|0",
        "2|Nekrataal Avatar|尼可拉塔化身|PMOA/58|0",
        "2|Oni of Wild Places Avatar|野地邪鬼化身|PMOA/50|0",
        "2|Oracle|神谕使|PVAN/304|0",
        "2|Orcish Squatters Avatar|半兽人屯垦民化身|PMOA/84|0",
        "2|Orim|欧琳|PVAN/205|0",
        "2|Peacekeeper Avatar|和平护卫化身|PMOA/75|0",
        "2|Phage the Untouchable Avatar|不可近的菲姬化身|PMOA/31|0",
        "2|Platinum Angel Avatar|白金天使化身|PMOA/108|0|PMOA/40",
        "2|Prodigal Sorcerer Avatar|放荡的术士化身|PMOA/17|0|PMOA/18",
        "2|Raksha Golden Cub Avatar|金狮王拉夏化身|PMOA/43|0",
        "2|Reaper King Avatar|夺命王者化身|PMOA/79|0",
        "2|Rith, the Awakener Avatar|醒眠龙王丽丝化身|PMOA/106|0|PMOA/85",
        "2|Rofellos|洛非罗斯|PVAN/305|0",
        "2|Royal Assassin Avatar|皇家刺客化身|PMOA/105|0|PMOA/38",
        "2|Rumbling Slum Avatar|踽行贫户化身|PMOA/56|0",
        "2|Sakashima the Impostor Avatar|冒名客逆岛化身|PMOA/49|0",
        "2|Selenia|撒琳妮雅|PVAN/206|0",
        "2|Serra|撒拉|PVAN/404|0",
        "2|Serra Angel Avatar|撒拉天使化身|PMOA/1|0|PMOA/2",
        "2|Seshiro the Anointed Avatar|蛇圣濑四郎化身|PMOA/46|0",
        "2|Sidar Kondo|西达将军刚多|PVAN/306|0",
        "2|Sisay|西赛|PVAN/106|0",
        "2|Sisters of Stone Death Avatar|石化眼姊妹化身|PMOA/55|0",
        "2|Sliver Queen Avatar|裂片妖后化身|PMOA/92|0",
        "2|Sliver Queen, Brood Mother|育母裂片妖后|PVAN/307|0",
        "2|Squee|斯奎|PVAN/107|0",
        "2|Squee, Goblin Nabob Avatar|鬼怪总督斯奎化身|PMOA/71|0",
        "2|Stalking Tiger Avatar|潜行之虎化身|PMOA/7|0",
        "2|Starke|史塔克|PVAN/207|0",
        "2|Stonehewer Giant Avatar|劈岩巨人化身|PMOA/77|0",
        "2|Stuffy Doll Avatar|填充娃娃化身|PMOA/65|0",
        "2|Tahngarth|坦格尔斯|PVAN/108|0",
        "2|Takara|塔卡菈|PVAN/308|0",
        "2|Tawnos|达硌士|PVAN/405|0",
        "2|Teysa, Orzhov Scion Avatar|欧佐夫传人泰莎化身|PMOA/57|0",
        "2|Titania|泰坦尼亚|PVAN/406|0",
        "2|Tradewind Rider Avatar|贸易风骑兵化身|PMOA/104|0|PMOA/89",
        "2|Two-Headed Giant of Foriys Avatar|佛绿耶斯双头巨人化身|PMOA/36|0",
        "2|Urza|克撒|PVAN/407|0",
        "2|Vampire Nocturnus Avatar|暗夜吸血鬼化身|PMOA/97|0",
        "2|Viridian Zealot Avatar|暗碧族狂信者化身|PMOA/41|0",
        "2|Volrath|瓦拉司|PVAN/208|0",
        "2|Xantcha|珊迦|PVAN/408|0",
        "3|Adriana's Valor|亚卓安娜之勇|CN2/1|1",
        "3|Advantageous Proclamation|昭告先机|CNS/1|0",
        "3|Assemble the Rank and Vile|集尸成军|CN2/2|1",
        "3|Backup Plan|后备计划|CNS/2|0",
        "3|Brago's Favor|布莱戈的恩惠|CNS/3|1",
        "3|Double Stroke|双重击打|CNS/4|1",
        "3|Echoing Boon|恩泽回响|CN2/3|1",
        "3|Emissary's Ploy|密使手法|CN2/4|0",
        "3|Hired Heist|雇佣抢匪|CN2/5|1",
        "3|Hold the Perimeter|坚守阵线|CN2/6|0",
        "3|Hymn of the Wilds|荒野赞歌|CN2/7|0|PLST/CN2-7",
        "3|Immediate Action|事不宜迟|CNS/5|1",
        "3|Incendiary Dissent|煽动异见|CN2/8|1",
        "3|Iterative Analysis|反复分析|CNS/6|1|PLST/CNS-6",
        "3|Muzzio's Preparations|穆奇奥的整备|CNS/7|1",
        "3|Natural Unity|自然同心|CN2/9|1",
        "3|Power Play|权力争斗|CNS/8|0",
        "3|Secret Summoning|隐秘召唤|CNS/9|1",
        "3|Secrets of Paradise|天堂奥秘|CNS/10|1",
        "3|Sentinel Dispatch|速遣哨兵|CNS/11|0",
        "3|Sovereign's Realm|君临全城|CN2/10|0",
        "3|Summoner's Bond|召唤师羁绊|CN2/11|2",
        "3|Unexpected Potential|意外潜能|CNS/12|1",
        "3|Weight Advantage|体格优势|CN2/12|0",
        "3|Worldknit|联世妙想|CNS/13|0",
        "5|Accessories to Murder|谋杀配备|UST/167|0",
        "5|Applied Aeronautics|应用航空装|UST/168|0",
        "5|Arms Depot|储备手段|UST/169|0",
        "5|Auto-Key|自动钥匙|UST/170|0",
        "4|Balloon Stand|气球站|UNF/200a|0|UNF/200b|UNF/200c|UNF/200d",
        "5|Bee-Bee Gun|嗡嗡枪|UST/171|0",
        "5|Boomflinger|齐鸣双管|UST/172|0",
        "4|Bounce Chamber|蹦跳屋|UNF/201a|0|UNF/201b|UNF/201c|UNF/201d",
        "4|Bumper Cars|碰碰车|UNF/202a|0|UNF/202b|UNF/202c|UNF/202d|UNF/202e|UNF/202f",
        "5|Buzz Buggy|嗡响蹦蹦车|UST/173|0",
        "4|Clown Extruder|挤小丑|UNF/204a|0|UNF/204b|UNF/204c|UNF/204d",
        "4|Concession Stand|小卖部|UNF/205a|0|UNF/205b|UNF/205c|UNF/205d",
        "4|Costume Shop|服装店|UNF/206a|0|UNF/206b|UNF/206c|UNF/206d|UNF/206e|UNF/206f",
        "5|Deadly Poison Sampler|猛毒取样器|UST/174|0",
        "5|Dictation Quillograph|自录羽笔械|UST/175|0",
        "5|Dispatch Dispensary|调度室|UST/176|0",
        "5|Division Table|切分台|UST/177|0",
        "5|Dogsnail Engine|狗蜗引擎|UST/178|0",
        "4|Drop Tower|跳楼机|UNF/209a|0|UNF/209b|UNF/209c|UNF/209d|UNF/209e|UNF/209f",
        "5|Dual Doomsuits|末日双装|UST/179|0",
        "5|Duplication Device|仿形装置|UST/180|0",
        "5|Faerie Aerie|仙灵空巢|UST/181|0",
        "4|Ferris Wheel|摩天轮|UNF/210|0",
        "4|Foam Weapons Kiosk|泡沫兵器架|UNF/211a|0|UNF/211b|UNF/211c|UNF/211d",
        "4|Fortune Teller|卜命机|UNF/212a|0|UNF/212b|UNF/212c|UNF/212d|UNF/212e|UNF/212f",
        "4|Gallery of Legends|传奇廊|UNF/F213a|0|UNF/F213b",
        "5|Genetic Recombinator|基因重组械|UST/182|0",
        "5|Gift Horse|礼品木马|UST/183|0",
        "5|Gnomeball Machine|侏球械|UST/184|0",
        "5|Goblin Slingshot|鬼怪弹弓|UST/185|0",
        "5|Guest List|宾客清单|UST/186|0",
        "4|Hall of Mirrors|镜像厅|UNF/216a|0|UNF/216b",
        "5|Hard Hat Area|施工现场|UST/187|0",
        "4|Haunted House|闹鬼屋|UNF/217a|0|UNF/217b",
        "5|Head Banger|锤头装|UST/188|0",
        "5|Hypnotic Swirly Disc|催眠旋碟|UST/189|0",
        "5|Inflation Station|通货膨站|UST/190|0",
        "4|Information Booth|咨询处|UNF/218a|0|UNF/218b|UNF/218c|UNF/218d",
        "5|Insufferable Syphon|难忍吸魂械|UST/191|0",
        "5|Jamming Device|扰人果酱机|UST/192|0",
        "4|Kiddie Coaster|儿童飞车|UNF/219a|0|UNF/219b|UNF/219c|UNF/219d|UNF/219e|UNF/219f",
        "5|Lackey Recycler|跟班回收械|UST/193|0",
        "5|Mandatory Friendship Shackles|强令交友枷|UST/194|0",
        "4|Merry-Go-Round|旋转木马|UNF/222a|0|UNF/222b",
        "5|Neural Network|神经网络|UST/195|0",
        "5|Oaken Power Suit|橡果动力甲|UST/196|0",
        "5|Optical Optimizer|光学优化器|UST/197|0",
        "5|Pet Project|宠物计划|UST/198|0",
        "4|Pick-a-Beeble|挑个哔宝精|UNF/223a|0|UNF/223b|UNF/223c|UNF/223d|UNF/223e|UNF/223f",
        "5|Quick-Stick Lick Trick|快粘舔舔缠|UST/199|0",
        "5|Rapid Prototyper|快造原型机|UST/200|0",
        "5|Record Store|录像仓库|UST/201|0",
        "5|Refibrillator|起颤仪|UST/202|0",
        "4|Roller Coaster|云霄飞车|UNF/225a|0|UNF/225b|UNF/225c|UNF/225d",
        "5|Sap Sucker|树液吸取械|UST/203|0",
        "4|Spinny Ride|旋转飞车|UNF/227a|0|UNF/227b|UNF/227c|UNF/227d|UNF/227e|UNF/227f",
        "4|Storybook Ride|童话书旅|UNF/229a|0|UNF/229b",
        "5|Sundering Fork|粉碎音叉|UST/204|0",
        "4|Swinging Ship|海盗摆船|UNF/231a|0|UNF/231b",
        "5|Targeting Rocket|制靶火箭|UST/205|0",
        "5|Thud-for-Duds|炸弹机台|UST/206|0",
        "5|Top-Secret Tunnel|绝密通道|UST/207|0",
        "4|Trash Bin|垃圾箱|UNF/232a|0|UNF/232b|UNF/232c|UNF/232d",
        "5|Tread Mill|碾步机|UST/208|0",
        "4|Tunnel of Love|爱情隧道|UNF/234a|0|UNF/234b",
        "5|Turbo-Thwacking Auto-Hammer|涡击自动锤|UST/209|0",
        "5|Twiddlestick Charger|充能旋杆|UST/210|0",
        "5|Widget Contraption|琐件机巧|UST/211|0",
    };
}
