using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using UnityEngine;

// Share the pinned deck facets across editor and room validation.
public static class DeckCompanionInspector
{
    [Serializable] public sealed class Result{public string[] legal;public string error;[NonSerialized] internal bool native;public bool Allows(DeckDefinition deck)=>!DeckCompanion.Has(deck)||legal?.Contains(deck.companion.PrintingKey,StringComparer.OrdinalIgnoreCase)==true;}
    [Serializable] sealed class Config
    {
        public bool commander;
        public int minimum;
        public List<DeckEntry> cards,sideboard;
    }
    static readonly Dictionary<string,Task<Result>> cache=new();
    public static Task<Result> Inspect(DeckDefinition deck, string format=null)
    {
        // Commanders are part of the starting deck for companion restrictions.
        // Yorion's extra twenty cards cannot fit a fixed-size Commander/Brawl deck.
        format ??= deck.format;
        bool commander=DeckCommander.IsFormat(format);
        int minimum=SealedPool.Supports(format) ? DraftConspiracies.Minimum(deck) : 60;
        var config = new Config
        {
            cards = commander ? deck.cards.Concat(deck.commanders).ToList() : deck.cards,
            sideboard = deck.sideboard, commander = commander, minimum = minimum
        };
        string json=JsonUtility.ToJson(config);
        if(cache.TryGetValue(json,out var existing)&&(!existing.IsCompleted||existing.Status==TaskStatus.RanToCompletion&&existing.Result.error==null))return existing;
        var task=InspectSnapshot(json);
        if(cache.Count>64)cache.Clear();
        cache[json]=task;
        return task;
    }

    static async Task<Result> InspectSnapshot(string json)
    {
        try
        {
            await DeckEditorRules.LoadAsync();
            return InspectRegistered(JsonUtility.FromJson<Config>(json)) ?? new Result { error="engine" };
        }
        catch (Exception) { return new Result { error="engine" }; }
    }

    // The per-card mask already encodes mana value, symbols, abilities and
    // creature types. Lutri, Umori and Yorion also depend on the whole deck.
    static Result InspectRegistered(Config deck)
    {
        var database=CardDatabaseRepository.LoadAll();
        int mask=-1, sharedTypes=-1;
        long size=0;
        bool duplicates=false;
        var names=new HashSet<string>(StringComparer.Ordinal);
        foreach (var entry in deck.cards)
        {
            var card=DeckRepository.ResolveCard(entry,database);
            var rule=DeckEditorRules.Get(card);
            if (rule==null || entry.count<=0) return null;
            mask &= rule.companions;
            size += entry.count;
            if (rule.land) continue;
            sharedTypes &= rule.types;
            duplicates |= entry.count>1 || !names.Add(card.cardName);
        }
        var legal=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var entry in deck.sideboard)
        {
            var card=DeckRepository.ResolveCard(entry,database);
            if (DeckEditorRules.Get(card)==null || entry.count<=0) return null;
            int index=DeckEditorRules.CompanionIndex(card);
            if (index<0)
            {
                if (DeckCompanion.IsCompanion(card)) return null;
                continue;
            }
            if ((mask & (1<<index))==0) continue;
            if (card.cardName=="Lutri, the Spellchaser" && duplicates ||
                card.cardName=="Umori, the Collector" && sharedTypes==0 ||
                card.cardName=="Yorion, Sky Nomad" && (deck.commander || size<deck.minimum+20)) continue;
            legal.Add(card.PrintingKey);
        }
        return new Result { legal=legal.ToArray(), native=true };
    }

    public static string Status(Result r,bool selectedLegal)=>r?.error!=null?
        DeckCompanion.Text("暂时无法检查行侣，请重试。","Companion check unavailable; retry.","相棒条件を確認できません。再試行してください。"):
        selectedLegal?DeckCompanion.Text("起始牌组满足行侣构筑条件（含主将）。","The starting deck meets this companion's restriction, including commanders.","統率者を含む開始時のデッキは相棒条件を満たしています。"):
        DeckCompanion.Text("起始牌组不满足此行侣的构筑条件（含主将）。","The starting deck does not meet this companion's restriction, including commanders.","統率者を含む開始時のデッキはこの相棒条件を満たしていません。");
}
