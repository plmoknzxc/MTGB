using System;
using System.Collections.Generic;

// Full search terms only. Use canonical names so every printing has the same aliases,
// even when the printed name is localized or the two colors are on different faces.
internal static class CardSearchAliases
{
    static readonly Dictionary<string, HashSet<string>> byQuery = new(StringComparer.OrdinalIgnoreCase);
    static readonly HashSet<string> knownNames = new(StringComparer.OrdinalIgnoreCase);
    static readonly string[] pairs = { "WU", "UB", "BR", "RG", "GW", "WB", "UR", "BG", "RW", "GU" };

    static CardSearchAliases()
    {
        // Each row follows the pair order above. A missing member is deliberately null.
        Land("找地地 找地 fetch", "Flooded Strand", "Polluted Delta", "Bloodstained Mire", "Wooded Foothills", "Windswept Heath",
            "Marsh Flats", "Scalding Tarn", "Verdant Catacombs", "Arid Mesa", "Misty Rainforest");
        Land("老圈 老圈地", "Tundra", "Underground Sea", "Badlands", "Taiga", "Savannah",
            "Scrubland", "Volcanic Island", "Bayou", "Plateau", "Tropical Island", typed: true);
        Land("新圈 新圈地 电震地 电震圈 shock", "Hallowed Fountain", "Watery Grave", "Blood Crypt", "Stomping Ground", "Temple Garden",
            "Godless Shrine", "Steam Vents", "Overgrown Tomb", "Sacred Foundry", "Breeding Pool", typed: true);
        Land("刺探圈 刺探地", "Meticulous Archive", "Undercity Sewers", "Raucous Theater", "Commercial District", "Lush Portico",
            "Shadowy Backstreet", "Thundering Falls", "Underground Mortuary", "Elegant Parlor", "Hedge Maze", typed: true);
        Land("快地", "Seachrome Coast", "Darkslick Shores", "Blackcleave Cliffs", "Copperline Gorge", "Razorverge Thicket",
            "Concealed Courtyard", "Spirebluff Canal", "Blooming Marsh", "Inspiring Vantage", "Botanical Sanctum");
        Land("慢地 慢慢地", "Deserted Beach", "Shipwreck Marsh", "Haunted Ridge", "Rockfall Vale", "Overgrown Farmland",
            "Shattered Sanctum", "Stormcarved Coast", "Deathcap Glade", "Sundown Pass", "Dreamroot Cascade");
        Land("痛地", "Adarkar Wastes", "Underground River", "Sulfurous Springs", "Karplusan Forest", "Brushland",
            "Caves of Koilos", "Shivan Reef", "Llanowar Wastes", "Battlefield Forge", "Yavimaya Coast");
        Land("检查地", "Glacial Fortress", "Drowned Catacomb", "Dragonskull Summit", "Rootbound Crag", "Sunpetal Grove",
            "Isolated Chapel", "Sulfur Falls", "Woodland Cemetery", "Clifftop Retreat", "Hinterland Harbor");
        Land("展示地", "Port Town", "Choked Estuary", "Foreboding Ruins", "Game Trail", "Fortified Village",
            "Shineshadow Snarl", "Frostboil Snarl", "Necroblossom Snarl", "Furycalm Snarl", "Vineglimmer Snarl");
        Land("占卜地", "Temple of Enlightenment", "Temple of Deceit", "Temple of Malice", "Temple of Abandon", "Temple of Plenty",
            "Temple of Silence", "Temple of Epiphany", "Temple of Malady", "Temple of Triumph", "Temple of Mystery");
        Land("通路 通路地", "Hengegate Pathway", "Clearwater Pathway", "Blightstep Pathway", "Cragcrown Pathway", "Branchloft Pathway",
            "Brightclimb Pathway", "Riverglide Pathway", "Darkbore Pathway", "Needleverge Pathway", "Barkchannel Pathway");
        Land("串地 滤色地", "Mystic Gate", "Sunken Ruins", "Graven Cairns", "Fire-Lit Thicket", "Wooded Bastion",
            "Fetid Heath", "Cascade Bluffs", "Twilight Mire", "Rugged Prairie", "Flooded Grove");
        Land("林冠地", null, null, null, null, "Horizon Canopy",
            "Silent Clearing", "Fiery Islet", "Nurturing Peatland", "Sunbaked Canyon", "Waterlogged Grove");
        Land("多人地 观众地", "Sea of Clouds", "Morphic Pool", "Luxury Suite", "Spire Garden", "Bountiful Promenade",
            "Vault of Champions", "Training Center", "Undergrowth Stadium", "Spectator Seating", "Rejuvenating Springs");
        Land("基基圈 战境地", "Prairie Stream", "Sunken Hollow", "Smoldering Marsh", "Cinder Glade", "Canopy Vista",
            "Eclipsed Steppe", "Scorched Geyser", "Vernal Fen", "Radiant Summit", "Sodden Verdure", typed: true);
        Land("循环圈", "Irrigated Farmland", "Fetid Pools", "Canyon Slough", "Sheltered Thicket", "Scattered Groves",
            "Umbral Expanse", "Coastal Peak", "Festering Thicket", "Glittering Massif", "Rain-Slicked Copse", typed: true);
        Land("雪境圈 雪圈", "Glacial Floodplain", "Ice Tunnel", "Sulfurous Mire", "Highland Forest", "Arctic Treeline",
            "Snowfield Sinkhole", "Volatile Fjord", "Woodland Chasm", "Alpine Meadow", "Rimewood Falls", typed: true);
        Land("横进圈", "Idyllic Beachfront", "Contaminated Aquifer", "Geothermal Bog", "Wooded Ridgeline", "Radiant Grove",
            "Sunlit Marsh", "Molten Tributary", "Haunted Mire", "Sacred Peaks", "Tangled Islet", typed: true);
        Land("公会门", "Azorius Guildgate", "Dimir Guildgate", "Rakdos Guildgate", "Gruul Guildgate", "Selesnya Guildgate",
            "Orzhov Guildgate", "Izzet Guildgate", "Golgari Guildgate", "Boros Guildgate", "Simic Guildgate");
        Land("回手地 弹回地", "Azorius Chancery", "Dimir Aqueduct", "Rakdos Carnarium", "Gruul Turf", "Selesnya Sanctuary",
            "Orzhov Basilica", "Izzet Boilerworks", "Golgari Rot Farm", "Boros Garrison", "Simic Growth Chamber");
        Land("边陲地", "Floodfarm Verge", "Gloomlake Verge", "Blazemire Verge", "Thornspire Verge", "Hushwood Verge",
            "Bleachbone Verge", "Riverpyre Verge", "Wastewood Verge", "Sunbillow Verge", "Willowrush Verge");
        Land("桥地 神器桥", "Razortide Bridge", "Mistvault Bridge", "Drossforge Bridge", "Slagwoods Bridge", "Thornglint Bridge",
            "Goldmire Bridge", "Silverbluff Bridge", "Darkmoss Bridge", "Rustvale Bridge", "Tanglepool Bridge");

        Triome("WUB", "Raffine's Tower");
        Triome("UBR", "Xander's Lounge");
        Triome("BRG", "Ziatora's Proving Ground");
        Triome("RGW", "Jetmir's Garden");
        Triome("GWU", "Spara's Headquarters");
        Triome("WBG", "Indatha Triome");
        Triome("URW", "Raugrin Triome");
        Triome("BGU", "Zagoth Triome");
        Triome("RWB", "Savai Triome");
        Triome("GUR", "Ketria Triome");

        string[] guilds = { "Azorius", "Dimir", "Rakdos", "Gruul", "Selesnya", "Orzhov", "Izzet", "Golgari", "Boros", "Simic" };
        string[] talismans = { "Progress", "Dominance", "Indulgence", "Impulse", "Unity", "Hierarchy", "Creativity", "Resilience", "Conviction", "Curiosity" };
        for (int i = 0; i < pairs.Length; i++)
        {
            string signet = guilds[i] + " Signet";
            string talisman = "Talisman of " + talismans[i];
            Add("印记", signet);
            Add("公会印记", signet);
            Add("双色印记", signet);
            Add("饰符", talisman);
            Add("双色饰符", talisman);
            Colored(pairs[i], "印记", signet);
            Colored(pairs[i], "饰符", talisman);
        }
        Add("印记", "Arcane Signet");
        Add("阳戒", "Sol Ring");
        Add("秘印", "Arcane Signet");
        Add("FOW", "Force of Will");
        Add("STP", "Swords to Plowshares");
        Add("化剑", "Swords to Plowshares");
        Add("PTE", "Path to Exile");
        Add("BOP", "Birds of Paradise");
        Add("苗地", "Gaea's Cradle");
        Add("Bolt", "Lightning Bolt");
    }

    static void Land(string labels, string wu, string ub, string br, string rg, string gw,
        string wb, string ur, string bg, string rw, string gu, bool typed = false)
    {
        string[] names = { wu, ub, br, rg, gw, wb, ur, bg, rw, gu };
        string[] terms = labels.Split(' ');
        for (int i = 0; i < pairs.Length; i++)
        {
            string name = names[i];
            if (name == null) continue;
            string colors = pairs[i];
            Add("双色地", name);
            Colored(colors, "地", name);
            if (typed)
            {
                Add("圈地", name);
                Colored(colors, "圈", name);
                Colored(colors, "圈地", name);
            }
            foreach (string term in terms)
            {
                // "Shock" is a spell in its own right. Only accept RGshock etc.
                if (term != "shock") Add(term, name);
                Colored(colors, term, name);
                if (term.EndsWith("地", StringComparison.Ordinal))
                    Colored(colors, term.Substring(0, term.Length - 1), name);
            }
        }
    }

    static void Triome(string colors, string name)
    {
        Add("圈地", name);
        Add("三色圈", name);
        Add("三色圈地", name);
        Add("Triome", name);
        for (int i = 0; i < 3; i++)
        {
            string order = colors.Substring(i) + colors.Substring(0, i);
            Colored(order, "圈", name);
            Colored(order, "圈地", name);
            Colored(order, "地", name);
        }
    }

    static void Colored(string colors, string suffix, string name)
    {
        var chars = colors.ToCharArray();
        Array.Reverse(chars);
        foreach (string order in new[] { colors, new string(chars) })
        {
            Add(order + suffix, name);
            string zh = order.Replace('W', '白').Replace('U', '蓝').Replace('B', '黑').Replace('R', '红').Replace('G', '绿');
            Add(zh + suffix, name);
            Add(zh.Replace('红', '紅').Replace('蓝', '藍').Replace('绿', '綠') + suffix, name);
        }
    }

    static void Add(string term, string name)
    {
        if (!byQuery.TryGetValue(term, out var names))
            byQuery.Add(term, names = new HashSet<string>(StringComparer.OrdinalIgnoreCase));
        names.Add(name);
        knownNames.Add(name);
    }

    internal static bool HasAliases(CardDefinition card) => !card.customContent && knownNames.Contains(card.cardName);
    internal static HashSet<string> Resolve(string term) =>
        !string.IsNullOrEmpty(term) && byQuery.TryGetValue(term, out var names) ? names : null;
    internal static bool? Matches(CardDefinition card, string term) =>
        Resolve(term) is { } names ? !card.customContent && names.Contains(card.cardName) : (bool?)null;
}
