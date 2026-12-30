using System;
using System.Collections.Generic;
using System.Linq;
using Card = SaTableSetup.Card;
using Section = SaTableSetup.Section;

// A row per seat. Each entry is an exact public printing key. There is deliberately
// no field for an agenda, private choice, play order, card text or script.
internal static class SaRoomTable
{
    private static readonly Dictionary<string, Card> PublicCards = SaTableSetup.ByName.Values
        .Where(c => c.section is Section.Planes or Section.Schemes or Section.Vanguards)
        .ToDictionary(c => c.key, StringComparer.Ordinal);

    internal static bool Supports(string format) => format is "none" or "standard" or "pioneer" or "modern"
        or "premodern" or "legacy" or "vintage" or "pauper" or "historic" or "timeless" or "commander" or "duelcommander";

    internal static string Encode(SaTableSetup table)
    {
        if (table == null || table.Count == 0) return "";
        string Key((Card card, string[] names) item)
        {
            if (item.names?.Length != 0 || !PublicCards.TryGetValue(item.card.key, out var known) || known != item.card)
                throw new ArgumentException(SaTableSetup.Unavailable);
            return known.key;
        }
        return string.Join(";", table.seats.Select(row => string.Join(",", row.Select(Key))));
    }

    internal static bool TryDecode(OnlineRoomConfig config, out SaTableSetup table)
    {
        table = null;
        string text = config?.publicTable;
        if (string.IsNullOrEmpty(text) || text.Length > 16384 || !Supports(config.formatId) ||
            config.twoHeadedGiant || config.draftPod || config.bestOf != 1 || config.allowCustomContent ||
            config.useAnte || config.noShuffle || config.skipDeckCheck || !string.IsNullOrEmpty(config.commanderEvent))
            return false;
        string[] rows = text.Split(';');
        if (rows.Length != config.PlayerCapacity) return false;
        var draft = new SaTableSetup(rows.Length);
        for (int i = 0; i < rows.Length; i++)
        {
            if (rows[i].Length == 0) continue;
            foreach (string key in rows[i].Split(','))
            {
                if (!PublicCards.TryGetValue(key, out var card)) return false;
                draft.seats[i].Add((card, Array.Empty<string>()));
            }
        }
        if (draft.Count == 0 || draft.Problem() != null || (draft.HasPlanes && !config.planechase) ||
            (draft.Archenemy != 0 && config.startingLife != (config.formatId == "commander" ? 40 : 20)))
            return false;
        table = draft;
        return true;
    }

    internal static bool TryApply(OnlineRoomConfig source, OnlineRoomConfig config, out string error)
    {
        error = "";
        if (config.useAnte && (config.twoHeadedGiant || config.skipDeckCheck))
        {
            error = config.twoHeadedGiant ? "赌注只适用于双人对局。" : "启用赌注时需要检查牌组。";
            return false;
        }
        if (string.IsNullOrEmpty(source?.publicTable)) return true;
        if (!TryDecode(source, out var table) || config.formatId != source.formatId ||
            config.PlayerCapacity != table.seats.Length || config.skipDeckCheck)
        {
            error = SaTableSetup.Unavailable;
            return false;
        }
        config.localTable = table;
        config.publicTable = Encode(table);
        if (table.Archenemy != 0) config.firstPlayerSeat = table.Archenemy;
        return true;
    }

    internal static bool IsAuthorized(OnlineRoomConfig config)
    {
        if (config?.localTable == null || !TryDecode(config, out var canonical) ||
            canonical.seats.Length != config.localTable.seats.Length ||
            (canonical.Archenemy > 0 && config.firstPlayerSeat != canonical.Archenemy)) return false;
        for (int i = 0; i < canonical.seats.Length; i++)
        {
            var expected = canonical.seats[i];
            var actual = config.localTable.seats[i];
            if (actual.Count != expected.Count) return false;
            for (int j = 0; j < expected.Count; j++)
                if (actual[j].card != expected[j].card || actual[j].names?.Length != 0) return false;
        }
        return true;
    }

    internal static bool HasVanguard(SaTableSetup table) =>
        table?.seats.Any(row => row.Any(p => p.card.section == Section.Vanguards)) == true;
}
