using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

public sealed partial class MainMenuController
{
    // A library preview must not mutate the active deck, fit options or editor badges.
    sealed class DeckFit
    {
        int identity,companion=-1,types=-1;
        readonly HashSet<string> exemptions=new(StringComparer.Ordinal);
        readonly HashSet<string> partners=new(StringComparer.Ordinal);
        readonly Dictionary<string,int> names=new(StringComparer.Ordinal);
        public readonly bool HasCommander;
        public readonly string Key, CommanderSource, CompanionSource;
        public bool HasCompanion => companion>=0;

        public DeckFit(DeckDefinition deck,List<CardDefinition> cards)
        {
            identity=DeckCommanderColors.Mask(deck);HasCommander=DeckCommander.IsFormat(deck?.format)&&DeckCommander.Has(deck);
            var commanders=deck?.commanders?.Where(e=>e.count>0).Select(e=>DeckRepository.ResolveCard(e,cards)).ToArray()??Array.Empty<CardDefinition>();
            if(HasCommander)foreach(var commander in commanders){
                var rule=DeckEditorRules.Get(commander);
                identity|=rule?.identity??CardSearchMetadata.Get(commander)?.identity??0;
                if(rule?.exemptions!=null)exemptions.UnionWith(rule.exemptions);
                if(commanders.Length==1&&rule?.partners!=null)partners.UnionWith(rule.partners);
            }
            companion=DeckCompanion.Has(deck)?DeckEditorRules.CompanionIndex(DeckRepository.ResolveCard(deck.companion,cards)):-1;
            foreach(var entry in (deck?.cards??new List<DeckEntry>()).Concat(HasCommander?deck.commanders:Enumerable.Empty<DeckEntry>())){
                if(entry==null||entry.count<=0)continue;
                var card=DeckRepository.ResolveCard(entry,cards);if(card==null)continue;
                names.TryGetValue(card.cardName,out int count);names[card.cardName]=count+entry.count;
                var rule=DeckEditorRules.Get(card);if(rule!=null&&!rule.land)types&=rule.types;
            }
            Key=HasCommander+":"+identity+":"+string.Join("|",commanders.Select(c=>c?.cardName))+":"+companion+":"+(companion==7?types:-1)+(companion==5?":"+string.Join("|",names.Keys.OrderBy(n=>n,StringComparer.Ordinal)):"");
            CommanderSource=HasCommander?string.Join("|",commanders.Select(c=>c?.cardName).OrderBy(n=>n,StringComparer.Ordinal)):null;
            CompanionSource=companion>=0?companion.ToString():null;
        }
        bool MatchesCommanderIdentity(CardDefinition card,bool includePartners)
        {
            if(!HasCommander)return true;
            var rule=DeckEditorRules.Get(card);
            int? cardIdentity=rule?.identity??CardSearchMetadata.Get(card)?.identity;
            // Unknown DIY data stays visible, without claiming native validation.
            return !cardIdentity.HasValue||(cardIdentity.Value&~identity)==0||exemptions.Contains(card.cardName)||includePartners&&partners.Contains(card.cardName);
        }
        bool MatchesCompanionCard(CardDefinition card)
        {
            if(companion<0)return true;
            var rule=DeckEditorRules.Get(card);if(rule==null)return true;
            if((rule.companions&(1<<companion))==0)return false;
            return companion!=7||rule.land||(rule.types&types)!=0;
        }
        public bool Matches(CardDefinition card, AdvancedCardSearch advancedSearch)=>(!advancedSearch.CommanderFit||MatchesCommanderIdentity(card,true))
            &&(!advancedSearch.CompanionFit||MatchesCompanionCard(card)
            &&(companion!=5||DeckEditorRules.Get(card)?.land!=false||!names.ContainsKey(card.cardName)));
        public string Problem(MainMenuCardTile tile)
        {
            if(!MatchesCommanderIdentity(tile.Card,false))return DeckCompanion.Text("标识色","Identity","固有色");
            if(tile.Zone==MainMenuCardTileZone.Sideboard)return null;
            if(!MatchesCompanionCard(tile.Card))return DeckCompanion.Text("行侣","Companion","相棒");
            if(companion==5&&DeckEditorRules.Get(tile.Card)?.land==false&&names.TryGetValue(tile.Card.cardName,out int count)
                &&count>=(tile.Zone==MainMenuCardTileZone.Collection?1:2))return DeckCompanion.Text("行侣","Companion","相棒");
            return null;
        }
    }

    DeckFit deckFit;
    string ConstructionCardProblem(MainMenuCardTile tile) => deckFit?.Problem(tile);
    string constructionFilterKey;
    Coroutine constructionFilterRefresh;
    DeckDefinition constructionSearchDeck;
    string searchDeckFormat,searchDeckBanlist;
    string commanderSearchSource,companionSearchSource;


    void RefreshConstructionFilters()
    {
        DeckCompanion.ClearMissing(currentDeck);
        deckFit = new DeckFit(currentDeck,cards);
        string commanderSource=deckFit.CommanderSource;
        string companionSource=deckFit.CompanionSource;
        bool newDeck=!ReferenceEquals(constructionSearchDeck,currentDeck);
        bool formatChanged=newDeck||searchDeckFormat!=currentDeck?.format||searchDeckBanlist!=currentDeck?.banlist;
        bool searchChanged=formatChanged||commanderSource!=commanderSearchSource||companionSource!=companionSearchSource;
        bool oldCommanderFit=advancedSearch.CommanderFit, oldCompanionFit=advancedSearch.CompanionFit;
        if(newDeck||commanderSource!=commanderSearchSource)advancedSearch.CommanderFit=commanderSource!=null;
        if(newDeck||companionSource!=companionSearchSource)advancedSearch.CompanionFit=companionSource!=null;
        PreparedCollection prepared = null;
        if(formatChanged&&currentDeck!=null){
            searchDeckFormat=currentDeck.format;
            searchDeckBanlist=currentDeck.banlist;
            var draft=advancedSearch.Copy();
            draft.UseDeckFormat(searchDeckFormat,searchDeckBanlist);
            if (newDeck && deferDeckArt) prepared = FindPreparedCollection(draft, deckFit);
            if (prepared != null || draft.Format!=advancedSearch.Format||draft.Banlist!=advancedSearch.Banlist||
               draft.Status!=advancedSearch.Status||draft.Games!=advancedSearch.Games||
               draft.CommanderNoBanlist!=advancedSearch.CommanderNoBanlist)
                SetCollectionCriteria(draft, prepared);
            else RefreshAdvancedSearchButton();
        }else if(searchChanged)RefreshAdvancedSearchButton();
        constructionSearchDeck=currentDeck;commanderSearchSource=commanderSource;companionSearchSource=companionSource;
        RefreshBracketCounts();
        string key=deckFit.Key;
        if(key==constructionFilterKey&&!searchChanged)return;
        if(key!=constructionFilterKey||oldCommanderFit!=advancedSearch.CommanderFit||oldCompanionFit!=advancedSearch.CompanionFit)
            cachedCollectionQuery=null;
        if (prepared != null)
        {
            filteredCollection.Clear();
            filteredCollection.AddRange(prepared.Results);
            cachedCollectionQuery = collectionQuery;
            cachedCollectionFilter = collectionContentFilter;
        }
        constructionFilterKey=key;collectionPage=0;
        if(collectionLoad!=null){StopCoroutine(collectionLoad);collectionLoad=null;}
        if(constructionFilterRefresh!=null)StopCoroutine(constructionFilterRefresh);
        if(isActiveAndEnabled)constructionFilterRefresh=StartCoroutine(RefreshConstructionCollection());
    }
    IEnumerator RefreshConstructionCollection()
    {
        yield return null;
        while(!GamePreferences.Ready)yield return null;
        constructionFilterRefresh=null;
        if(collectionContent!=null&&deckBuilderGroup!=null&&deckBuilderGroup.gameObject.activeInHierarchy)RefreshCollection(true);
    }
}
