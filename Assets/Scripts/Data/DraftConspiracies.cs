using System;
using System.Collections.Generic;
using System.Linq;
using Newtonsoft.Json.Linq;

// Per-copy choices are private deck-registration data. Unlike immutable draft notes,
// a player may change them between games. The server owns the actual pool.
[Serializable]
public sealed class DraftConspiracy
{
    public string key;
    public string[] names = Array.Empty<string>();
}

internal static class DraftConspiracies
{
    private static readonly Dictionary<string, SaTableSetup.Card> Cards = SaTableSetup.ByName.Values
        .Where(c => c.section == SaTableSetup.Section.Conspiracies).ToDictionary(c => c.key);

    internal static bool IsCard(string key) => key != null && Cards.ContainsKey(key);
    internal static bool Enabled(DeckDefinition deck) => deck?.draftSetup?.agendas?.Length > 0;
    internal static int Required(string key) => Cards[key].agendas;
    internal static int Minimum(DeckDefinition deck) => Math.Max(7, SealedPool.Minimum -
        5 * (deck?.draftSetup?.agendas?.Count(c => c?.key == "CNS/1") ?? 0));

    internal static bool Accepts(SealedPool pool, DeckDefinition deck, out string error)
    {
        error = null;
        if (!Enabled(deck)) return true;
        var entries = deck.draftSetup.agendas;
        if (pool.format != "draft" || pool.draftDoublePick || !(pool.draftSetup?.seat > 0) ||
            entries.Length > Math.Min(500, pool.opened.Length))
        {
            error = "只能登记本次轮抓获得的诡局牌。";
            return false;
        }
        var available = pool.opened.Where(IsCard).ToList();
        var db = CardDatabaseRepository.LoadAll();
        var names = deck.cards.Concat(deck.sideboard).Select(e => DeckRepository.ResolveCard(e, db)?.cardName)
            .Where(n => !string.IsNullOrEmpty(n)).ToHashSet(StringComparer.Ordinal);
        foreach (var item in entries)
        {
            if (item == null || !available.Remove(item.key))
            {
                error = "登记的诡局牌与轮抓牌池不符。";
                return false;
            }
            if ((item.names?.Length ?? 0) != Required(item.key) ||
                item.names?.Any(n => !names.Contains(n)) == true ||
                item.names?.Length == 2 && item.names[0] == item.names[1])
            {
                error = "请从主牌或备牌中指定不同的议程牌名。";
                return false;
            }
            if (item.key == "CN2/10" && deck.cards.Any(e =>
                DeckRepository.ResolveCard(e, db)?.HasSupertype(CardSupertype.Basic) != false))
            {
                error = "使用君临全城时，主牌不能有基本地。";
                return false;
            }
        }
        return true;
    }

    internal static void Suggest(SealedPool pool, DeckDefinition deck)
    {
        if (pool.format != "draft" || !(deck.draftSetup?.seat > 0) || !pool.opened.Any(IsCard)) return;
        var db = CardDatabaseRepository.LoadAll();
        var spells = deck.cards.OrderByDescending(e => e.count)
            .Select(e => DeckRepository.ResolveCard(e, db)).Where(c => c != null && !c.HasType(CardType.Land)).ToArray();
        bool Spell(CardDefinition c) => c.HasType(CardType.Sorcery) || c.HasType(CardType.Instant);
        var choices = new List<DraftConspiracy>();
        foreach (string key in pool.opened.Where(IsCard))
        {
            if (key == "CN2/10" || key == "CN2/7" && spells.Any(Spell) ||
                key == "CNS/13" && deck.sideboard.Count != 0) continue;
            int count = Required(key);
            var selected = spells.Where(c => key switch {
                "CNS/4" or "CNS/6" => Spell(c),
                "CNS/3" or "CNS/12" => true,
                _ => c.HasType(CardType.Creature)
            }).Select(c => c.cardName).Distinct().Take(count).ToArray();
            if (selected.Length == count)
                choices.Add(new DraftConspiracy { key = key, names = selected });
        }
        deck.draftSetup.agendas = choices.ToArray();
    }

    // Only run after the authority has checked each submission against that seat's pool.
    // Keep the draft copy and seat mapping untouched, including on rematches.
    internal static string Opening(string opening, DeckDefinition[] decks)
    {
        if (!decks.Any(Enabled)) return opening;
        var document = JObject.Parse(opening);
        var rows = (JArray)document["decks"];
        for (int i = 0; i < decks.Length; i++)
        {
            if (!Enabled(decks[i])) continue;
            var selected = decks[i].draftSetup.agendas;
            var row = (JObject)rows[i];
            if (row["conspiracies"] != null || row["conspiracyNames"] != null)
                throw new InvalidOperationException("不能重复登记诡局牌。");
            row["conspiracies"] = new JArray(selected.Select(c => c.key));
            row["conspiracyNames"] = new JArray(selected.Select(c =>
                new JObject { ["names"] = new JArray(c.names ?? Array.Empty<string>()) }));
            (row["draftSetup"] as JObject)?.Remove("agendas");
        }
        return document.ToString(Newtonsoft.Json.Formatting.None);
    }
}
