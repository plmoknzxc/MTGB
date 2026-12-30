using System;
using System.Collections.Generic;
using System.Text.RegularExpressions;

// A copied ability, old recording or bare choice label can lack a source
// printing. Resolve exact published paragraphs and granted abilities by text.
internal static class PublishedAbilityText
{
    static readonly Regex EnglishQuote = new Regex("[\"“]([^\"”]+)[\"”]");
    static readonly Regex LocalQuote = new Regex("[「“\"]([^」”\"]+)[」”\"]");
    static readonly Regex Grant = new Regex(@"\b(?:with|has|have|gain|gains)\s+$");
    static readonly Dictionary<string,string> translations = new(StringComparer.Ordinal);
    static int catalogRevision = -1;
    static string language;

    internal static string FromCreator(CardDefinition creator, string rule)
    {
        if (string.IsNullOrEmpty(rule) || GamePreferences.Language=="en-US") return null;
        string result = null;
        bool conflict = false;
        void Match(string name, string original)
        {
            if (original == null || !original.Contains(rule, StringComparison.Ordinal)) return;
            Visit(name, original, true, (key, value) => {
                if (key != rule) return;
                if (result != null && result != value) conflict = true;
                result = value;
            });
        }
        Match(creator.cardName, creator.description);
        if (creator.features != null)
            foreach (var face in creator.features)
                if (face != null) Match(face.cardName, face.description);
        return conflict ? null : result;
    }

    internal static bool TryLookup(string rule, out string translation)
    {
        translation = null;
        if (!IsRule(rule)) return false;
        var catalog = CardDatabaseRepository.LoadedCatalog;
        if (catalog == null) return false;
        if (catalogRevision != CardDatabaseRepository.CatalogRevision || language != GamePreferences.Language)
        {
            translations.Clear();
            var seen = new HashSet<(string,string)>();
            void Index(string name, string original)
            {
                if (string.IsNullOrEmpty(original) || !seen.Add((name,original))) return;
                Visit(name, original, false, (key, value) => {
                    if (translations.TryGetValue(key,out var existing) && existing != value) value = null;
                    translations[key] = value;
                });
            }
            foreach (var card in catalog)
            {
                if (card == null || card.printingAmbiguous) continue;
                Index(card.cardName,card.description);
                if (card.features != null)
                    foreach (var face in card.features)
                        if (face != null) Index(face.cardName,face.description);
            }
            language = GamePreferences.Language;
            catalogRevision = CardDatabaseRepository.CatalogRevision;
        }
        return translations.TryGetValue(rule,out translation) && translation != null;
    }

    static bool IsRule(string text) => text.Length >= 8 && text[0] <= 127 && text.Contains(' ');

    static void Visit(string name, string original, bool quotesOnly, Action<string,string> accept)
    {
        string local = GamePreferences.PublishedRules(name);
        if (string.IsNullOrEmpty(local) || original == local) return;
        string[] Lines(string s) => s.Replace("\\n","\n").Replace("\r","").Split('\n',StringSplitOptions.RemoveEmptyEntries);
        var english = Lines(original);
        var translated = Lines(local);
        if (english.Length != translated.Length) return;
        for (int i = 0; i < english.Length; i++)
        {
            string nativeLine = english[i].Trim(), localLine = translated[i].Trim();
            // A source-free label cannot supply CARDNAME. A translation that
            // introduces the printing's own name also needs the real source.
            if (!quotesOnly && IsRule(nativeLine) && nativeLine != localLine && localLine.Length>0
                && !nativeLine.Contains("CARDNAME") && !nativeLine.Contains("NICKNAME"))
            {
                string localName = GamePreferences.PublishedName(name);
                if (string.IsNullOrEmpty(localName) || !localLine.Contains(localName) || nativeLine.Contains(name))
                    accept(nativeLine,localLine);
            }
            if (nativeLine.IndexOf('"') < 0 && nativeLine.IndexOf('“') < 0) continue;
            var quote = EnglishQuote.Match(nativeLine);
            if (!quote.Success || quote.NextMatch().Success || !Grant.IsMatch(nativeLine.Substring(0,quote.Index))) continue;
            var match = LocalQuote.Match(localLine);
            if (!match.Success || match.NextMatch().Success) continue;
            string key = quote.Groups[1].Value, value = match.Groups[1].Value;
            if (key != value) accept(key,value);
        }
    }
}
