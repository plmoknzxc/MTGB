using System;
using System.Collections.Generic;

[Serializable]
public sealed class DeckDefinition
{
    public string name = "New Deck";
    // Local file identity, never included in the network deck payload.
    [NonSerialized] public string sourcePath;
    // Optional printing for local display and MTGB exports, outside the match payload.
    [NonSerialized] public string coverKey = "";
    public string format = "standard";
    public int commanderBracket;
    public string commanderColors = "";
    public string banlist = "current";
    public List<DeckEntry> commanders = new List<DeckEntry>();
    public List<DeckEntry> cards = new List<DeckEntry>();
    public List<DeckEntry> sideboard = new List<DeckEntry>();
    // One pair per physical copy in registration order, main before sideboard.
    // mainOrder/sideboardOrder only affect the visible order, not these marks.
    public string crypticSpiresColors = "";
    public DraftRegistration draftSetup;
    // Optional physical-copy order. Empty keeps legacy grouped-entry order.
    public List<string> mainOrder = new List<string>();
    public List<string> sideboardOrder = new List<string>();
    // A designation referencing one existing sideboard card, not another copy.
    public DeckEntry companion;
    public List<DeckEntry> attractions = new List<DeckEntry>();
    public List<DeckEntry> contraptions = new List<DeckEntry>();

    public DeckEntry FindCoverEntry()
    {
        if (string.IsNullOrEmpty(coverKey)) return null;
        bool Matches(DeckEntry entry) => entry != null && entry.count > 0
            && string.Equals(DeckCopyOrder.Key(entry), coverKey, StringComparison.OrdinalIgnoreCase);
        return commanders?.Find(Matches) ?? cards?.Find(Matches) ?? sideboard?.Find(Matches);
    }

    internal void NormalizeCover()
    {
        DeckEntry cover = FindCoverEntry();
        coverKey = cover == null ? "" : DeckCopyOrder.Key(cover);
    }
}

public static class SpiresChoices
{
    public const string Colors = "WUBRG";
    public static bool IsSpires(string key) =>
        string.Equals(key, "2X2/332", StringComparison.OrdinalIgnoreCase) ||
        string.Equals(key, "PLST/2X2-332", StringComparison.OrdinalIgnoreCase);

    public static int Count(List<DeckEntry> cards)
    {
        int count = 0;
        if (cards != null) foreach (var entry in cards)
            if (entry != null && IsSpiresEntry(entry)) count += entry.count;
        return count;
    }

    private static bool IsSpiresEntry(DeckEntry entry) =>
        (string.Equals(entry.setCode?.Trim(), "2X2", StringComparison.OrdinalIgnoreCase) ||
         string.Equals(entry.setCode?.Trim(), "PLST", StringComparison.OrdinalIgnoreCase)) && IsSpires(entry.PrintingKey);

    // Insert/remove the last copy in the affected printing group. A different
    // printing further down the list must keep its own colors.
    public static void Resize(DeckDefinition deck, DeckEntry changed, bool reserve, int delta)
    {
        if (!IsSpiresEntry(changed) || string.IsNullOrEmpty(deck.crypticSpiresColors)) return;
        int offset = reserve ? Count(deck.cards) : 0;
        foreach (var entry in reserve ? deck.sideboard : deck.cards)
        {
            if (entry == changed) break;
            if (IsSpiresEntry(entry)) offset += entry.count;
        }
        string marks = deck.crypticSpiresColors;
        int at = 2 * (offset + Math.Max(0, changed.count + Math.Min(0, delta)));
        if (at >= marks.Length) return;
        deck.crypticSpiresColors = delta < 0
            ? marks.Remove(at, Math.Min(-2 * delta, marks.Length - at))
            : marks.Insert(at, new string('?', 2 * delta));
    }

    public static int Total(DeckDefinition deck) => Count(deck.cards) + Count(deck.sideboard);
    public static bool Valid(DeckDefinition deck, out string error)
    {
        string marks = deck.crypticSpiresColors ?? "";
        error = "请为每张隐密尖峰选择两种不同的颜色。";
        int main = Count(deck.cards);
        // An unused Limited reserve need not have circles yet.
        if (marks.Length != main * 2 && marks.Length != (main + Count(deck.sideboard)) * 2) return false;
        for (int i = 0; i < marks.Length; i += 2)
            if (marks[i] == marks[i+1] || Colors.IndexOf(marks[i]) < 0 || Colors.IndexOf(marks[i+1]) < 0)
                return false;
        error = null;
        return true;
    }
}

public static class DeckCopyOrder
{
    public static void Synchronize(DeckDefinition deck)
    {
        if (deck == null) return;
        Synchronize(deck.cards, deck.mainOrder);
        Synchronize(deck.sideboard, deck.sideboardOrder);
    }
    public static string Key(DeckEntry entry) => string.IsNullOrEmpty(entry.PrintingKey) ? "id:" + entry.cardId : entry.PrintingKey;

    public static List<DeckEntry> Expand(List<DeckEntry> entries, List<string> order)
    {
        var remaining = new Dictionary<string, Queue<DeckEntry>>(StringComparer.OrdinalIgnoreCase);
        var grouped = new List<DeckEntry>();
        if (entries != null) foreach (var entry in entries)
        {
            if (entry == null || entry.count <= 0) continue;
            string key = Key(entry);
            if (!remaining.TryGetValue(key, out var copies)) remaining[key] = copies = new Queue<DeckEntry>();
            for (int i = 0; i < entry.count; i++) { copies.Enqueue(entry); grouped.Add(entry); }
        }
        var result = new List<DeckEntry>(grouped.Count);
        if (order != null) foreach (string key in order)
            if (key != null && remaining.TryGetValue(key, out var copies) && copies.Count > 0) result.Add(copies.Dequeue());
        foreach (var entry in grouped)
            if (remaining.TryGetValue(Key(entry), out var copies) && copies.Count > 0) result.Add(copies.Dequeue());
        return result;
    }

    public static void Synchronize(List<DeckEntry> entries, List<string> order)
    {
        if (order == null || order.Count == 0) return;
        var copies = Expand(entries, order);
        order.Clear();
        foreach (var entry in copies) order.Add(Key(entry));
    }

    public static bool IsValid(List<DeckEntry> entries, List<string> order, int limit)
    {
        if (order == null || order.Count == 0) return true;
        if (order.Count > limit) return false;
        var counts = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        int total = 0;
        if (entries != null) foreach (var entry in entries)
        {
            if (entry == null || entry.count <= 0 || entry.count > limit - total) return false;
            string key = Key(entry);
            counts.TryGetValue(key, out int count); counts[key] = count + entry.count; total += entry.count;
        }
        if (total != order.Count) return false;
        foreach (string key in order)
        {
            if (key == null || key.Length > 64 || !counts.TryGetValue(key, out int count) || count <= 0) return false;
            counts[key] = count - 1;
        }
        return true;
    }
}

[Serializable]
public sealed class DeckEntry
{
    public string setCode;
    public string collectorNumber;
    public int cardId;
    public int count = 1;

    public string PrintingKey => string.IsNullOrWhiteSpace(setCode) || string.IsNullOrWhiteSpace(collectorNumber)
        ? string.Empty
        : $"{setCode.Trim()}/{collectorNumber.Trim()}";
}
