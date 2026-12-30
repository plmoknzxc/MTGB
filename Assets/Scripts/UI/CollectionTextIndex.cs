using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Threading;

// Printings keep their individual identity and order. Each distinct text only needs one
// substring check per search, even when hundreds of printings share a name or paragraph.
internal sealed class CollectionTextIndex
{
    readonly List<string> fields = new();
    readonly List<int> references = new();
    readonly int[] ends;
    readonly bool[] matches;
    readonly bool[] fieldMatches;
    readonly Dictionary<CardDefinition, List<int>> displayCandidates = new();
    readonly List<(string text, List<int> rows)> additions = new();
    readonly Dictionary<string, List<int>> aliasRows = new(StringComparer.OrdinalIgnoreCase);
    bool aliasQuery;
    string lastQuery;
    StringComparison comparison;

    internal CollectionTextIndex(CardDefinition[] cards, IReadOnlyDictionary<string,string[]> locale,
        bool english, CancellationToken cancellation)
    {
        ends = new int[cards.Length];
        matches = new bool[cards.Length];
        var fieldIds = new Dictionary<string,int>(StringComparer.Ordinal);
        var representatives = new Dictionary<(string, string, bool), CardDefinition>();
        void Add(string value)
        {
            if (string.IsNullOrEmpty(value)) return;
            if (!fieldIds.TryGetValue(value, out int id))
            {
                id = fields.Count;
                fields.Add(value);
                fieldIds.Add(value, id);
            }
            references.Add(id);
        }
        string[] AddFace(string name)
        {
            if (string.IsNullOrEmpty(name)) return null;
            Add(name);
            if (!locale.TryGetValue(name, out var row)) return null;
            Add(row[1]);
            Add(row[2]);
            Add(row[3]);
            return row;
        }

        for (int i = 0; i < cards.Length; i++)
        {
            if ((i & 255) == 0) cancellation.ThrowIfCancellationRequested();
            var card = cards[i];
            if (card != null)
            {
                if (CardSearchAliases.HasAliases(card))
                {
                    if (!aliasRows.TryGetValue(card.cardName, out var rows))
                        aliasRows.Add(card.cardName, rows = new List<int>());
                    rows.Add(i);
                }
                var row = AddFace(card.cardName);
                Add(card.description);
                Add(card.PrintingKey);
                if (card.features != null)
                    foreach (var face in card.features)
                        if (face != null && face.cardName != card.cardName) AddFace(face.cardName);

                string rules = string.IsNullOrWhiteSpace(row?[3]) ? card.description : row[3];
                // Display formatting can add a generated name, a normalized newline or a translated
                // native ability. Ordinary published text is already fully searchable above.
                if (row == null || (card.cardName?.Contains(" (") == true) ||
                    rules != null && (rules.Contains("\\n") || !english && HasLatinPair(rules)))
                {
                    var key = (card.cardName, rules, card.HasType(CardType.Planeswalker));
                    if (!representatives.TryGetValue(key, out var representative))
                    {
                        representatives.Add(key, representative = card);
                        displayCandidates.Add(card, new List<int>());
                    }
                    displayCandidates[representative].Add(i);
                }
            }
            ends[i] = references.Count;
        }
        fieldMatches = new bool[fields.Count];
    }

    static bool HasLatinPair(string text)
    {
        bool previous = false;
        foreach (char c in text)
        {
            bool latin = c is >= 'A' and <= 'Z' or >= 'a' and <= 'z';
            if (latin && previous) return true;
            previous = latin;
        }
        return false;
    }

    internal bool[] Find(string query)
    {
        if (query == lastQuery) return matches;
        lastQuery = query;
        var names = CardSearchAliases.Resolve(query);
        aliasQuery = names != null;
        if (aliasQuery)
        {
            Array.Clear(matches, 0, matches.Length);
            foreach (string name in names)
                if (aliasRows.TryGetValue(name, out var rows))
                    foreach (int i in rows) matches[i] = true;
            return matches;
        }
        comparison = StringComparison.Ordinal;
        foreach (char c in query)
        {
            // Surrogate pairs can represent letters with a case mapping.
            if (char.IsSurrogate(c) || char.ToUpperInvariant(c) != char.ToLowerInvariant(c))
            {
                comparison = StringComparison.OrdinalIgnoreCase;
                break;
            }
        }
        for (int i = 0; i < fields.Count; i++) fieldMatches[i] = Contains(fields[i]);
        int start = 0;
        for (int i = 0; i < matches.Length; i++)
        {
            matches[i] = false;
            for (int j = start; j < ends[i]; j++)
                if (fieldMatches[references[j]]) { matches[i] = true; break; }
            start = ends[i];
        }
        foreach (var extra in additions)
            if (Contains(extra.text)) foreach (int i in extra.rows) matches[i] = true;
        return matches;
    }

    bool Contains(string field) => field.IndexOf(lastQuery, comparison) >= 0;

    // The renderer can consult Unity Localization. Only resolve its supplemental fields on
    // the main thread, between frames, and repaint only if the current result actually grew.
    internal IEnumerator CompleteDisplayText(Func<bool> visible, Action<string> refresh)
    {
        var timer = Stopwatch.StartNew();
        string changedQuery = null;
        void AddExtra(string text, string original, string published, List<int> rows)
        {
            if (string.IsNullOrEmpty(text) || text == (published ?? original)) return;
            additions.Add((text, rows));
            if (lastQuery == null || aliasQuery || !Contains(text)) return;
            foreach (int i in rows)
            {
                if (!matches[i]) changedQuery = lastQuery;
                matches[i] = true;
            }
        }
        foreach (var entry in displayCandidates)
        {
            while (!visible()) yield return null;
            var card = entry.Key;
            AddExtra(GamePreferences.CardName(card), card.cardName, GamePreferences.PublishedName(card.cardName), entry.Value);
            AddExtra(GamePreferences.CardRules(card), card.description, GamePreferences.PublishedRules(card.cardName), entry.Value);
            if (timer.ElapsedMilliseconds < 2) continue;
            if (changedQuery != null && changedQuery == lastQuery) refresh(changedQuery);
            changedQuery = null;
            yield return null;
            timer.Restart();
        }
        displayCandidates.Clear();
        if (changedQuery != null && changedQuery == lastQuery) refresh(changedQuery);
    }
}
