using System;
using System.Linq;
using UnityEngine;

public sealed partial class BattlefieldController
{
    BattlefieldWorldTable worldTable;
    bool worldActionHintsBlocked;
    void UpdateWorldActionHintVisibility()
    {
        bool blocked=viewingBattlefield||GameSettingsPanel.IsOpen;
        if(worldActionHintsBlocked==blocked)return;
        worldActionHintsBlocked=blocked;
        if(blocked)ClearWorldActionHints();
        else if(integrated&&view!=null)PresentIntegrated(connectionText.text);
    }
    BattlefieldWorldActionHint WorldActionHint(DuelCardView card,bool hand,bool selected,bool playableHand)
    {
        if(card==null||!canAct||submitted||viewingBattlefield||GameSettingsPanel.IsOpen
            ||view?.awaitingInput!=true||view.request==null||view.request.seat!=seat)return BattlefieldWorldActionHint.None;
        if(selected && (!hand || !card.faceDown))return BattlefieldWorldActionHint.Selected;
        if(hand)return playableHand?BattlefieldWorldActionHint.HandAvailable:BattlefieldWorldActionHint.None;
        if(card.zone!="Battlefield")return BattlefieldWorldActionHint.None;
        var options=view.request.options??Array.Empty<DuelOption>();
        if(view.request.kind=="InputAttack"&&!selected&&!card.attacking&&options.Any(o=>!o.disabled&&o.attackerId==card.id&&o.id?.StartsWith("attack:",StringComparison.Ordinal)==true))
            return BattlefieldWorldActionHint.Attack;
        if((view.request.kind=="InputPassPriority"||view.request.kind?.StartsWith("InputPayMana",StringComparison.Ordinal)==true)
            &&options.Any(o=>o.id=="card:"+card.id&&!o.disabled&&!o.requiresPaymentCheck))return BattlefieldWorldActionHint.Activate;
        return BattlefieldWorldActionHint.None;
    }
    internal static string SicknessBadge=>GamePreferences.Language=="zh-CN"?"失调":"Zzz";
    void BindWorldCard(ArenaCard item,DuelCardView card,int count,bool hand,int order,bool selected,bool actionable,BattlefieldWorldActionHint actionHint,BattlefieldExilePreview exile)
    {
        ResolveBattlefieldArt(card,out var art,out bool standaloneIllustration);
        Color accent=selected?DuelPlayableGlow.ChosenLight:card.attacking?new Color(1,.4f,.23f):!hand&&actionable?new Color(.31f,.78f,.88f):new Color(.25f,.29f,.30f);
        if(card.land&&!hand&&!selected&&!actionable)RedesignLandPalette(card,out accent,out _);
        var attributes=AttributeStateLabels(card,includeSickness:hand).ToList();
        if(card.detained)attributes.Add(TapPaymentText("拘留","Detained","留置"));
        // Marked damage is shown on the battlefield toughness digit. The
        // inspector still reports native toughness and damage separately.
        if(card.ringBearer)attributes.Add(TapPaymentText("持戒人","Ring-bearer","指輪所持者"));
        if(card.pendingDepartures?.Length>0)attributes.Add(TapPaymentText("延迟触发","Delayed","遅延誘発"));
        foreach(var counter in card.counters??Array.Empty<DuelCardCounter>()) {
            // Loyalty and defense already occupy the card's numeric shield.
            if(card.planeswalker&&string.Equals(counter.kind,"LOYALTY",StringComparison.OrdinalIgnoreCase)
                || card.battle&&string.Equals(counter.kind,"DEFENSE",StringComparison.OrdinalIgnoreCase))continue;
            attributes.Add(PermanentCounterName(counter)+" "+counter.count);
        }
        var costs=WorldCosts(card);
        item.world.Bind(card,art,hand,count,order,accent,costs.main,costs.secondary,string.Join(" · ",attributes.Distinct()),costs,
            selected||card.attacking||actionable&&actionHint==BattlefieldWorldActionHint.None,actionHint,exile:exile,standaloneIllustration:standaloneIllustration);
    }
    void ClearWorldActionHints()
    {
        foreach(var item in arenaCards.Values){
            if(item.world==null||item.world.ActionHint==BattlefieldWorldActionHint.None)continue;
            item.world.ClearActionHint();item.appearance=null;
        }
    }
    BattlefieldWorldCosts WorldCosts(DuelCardView card)
    {
        var definition=ComponentDefinition(card,false);
        bool commander=card.commander&&card.zone=="Command"&&!card.faceDown;
        // Some snapshots leave the commander cost blank. Prefer the engine's
        // preview, including explicit free casts, to any reconstructed cost.
        string intrinsic=card.manaCost;
        if(commander&&string.IsNullOrWhiteSpace(intrinsic))
            intrinsic=string.IsNullOrWhiteSpace(card.originalManaCost)?null:card.originalManaCost;
        string BaseCost(string cost)
        {
            if(!commander||card.commanderCastCount<=0||string.IsNullOrWhiteSpace(cost)||!cost.StartsWith("{",StringComparison.Ordinal))return cost;
            int tax=2*card.commanderCastCount;
            int end=cost.IndexOf('}');
            if(end>1&&int.TryParse(cost.Substring(1,end-1),out int generic))
                return "{"+(generic+tax)+"}"+cost.Substring(end+1);
            return "{"+tax+"}"+cost;
        }
        var result=new BattlefieldWorldCosts{main=card.previewManaCost??BaseCost(intrinsic??(commander?definition?.manaCost:null))};
        if(definition?.features==null||card.faceDown)return result;
        var f=definition.features.FirstOrDefault(x=>x.cardName==card.name&&x.faceIndex==(card.backFace?1:0))
            ??definition.features.FirstOrDefault(x=>x.faceIndex==(card.backFace?1:0));
        var primary=definition.features.FirstOrDefault(x=>x.faceIndex==0&&x.featureIndex==0)??f;
        var secondary=definition.features.FirstOrDefault(x=>x.faceIndex==1&&x.featureIndex==0)
            ??definition.features.FirstOrDefault(x=>x.faceIndex==0&&x.featureIndex>0);
        bool pair=secondary!=null&&new[]{"Adventure","Omen","Modal","Transform","Split","Room"}.Contains(definition.printingSplitType);
        string Cost(CardFeatureDefinition feature){
            if(feature==null)return result.main;
            var offered=(view?.request?.options??Array.Empty<DuelOption>()).Select(x=>x.castingFace).FirstOrDefault(x=>x!=null&&x.id==card.id&&x.name==feature.cardName);
            if(offered?.previewManaCost!=null)return offered.previewManaCost;
            if(feature==secondary&&card.secondaryPreviewManaCost!=null)return card.secondaryPreviewManaCost;
            if(feature==secondary&&definition.printingSplitType=="Adventure"&&card.adventurePreviewManaCost!=null)return card.adventurePreviewManaCost;
            if(feature==f&&(!pair||card.name==feature.cardName)&&card.previewManaCost!=null)return card.previewManaCost;
            return BaseCost(feature==f&&(!pair||card.name==feature.cardName)?intrinsic??feature.manaCost??definition.manaCost:feature.manaCost);
        }
        bool inset=definition.printingSplitType is "Adventure" or "Omen";
        result.rotated=definition.printingSplitType is "Split" or "Room";
        result.printed=result.rotated||inset?primary?.manaCost:f?.manaCost??definition.manaCost;
        result.main=Cost(pair?primary:f);
        result.secondary=pair?Cost(secondary):null;
        result.printedSecondary=pair&&(inset||result.rotated)?secondary.manaCost:null;
        result.highTitle=((f?.cardTypes??definition.cardTypes)&CardType.Planeswalker)!=0;
        result.printedIsSecondary=pair&&!inset&&!result.rotated&&f==secondary;
        if(card.battle||definition.printingSplitType=="Aftermath")result.printed=result.printedSecondary=null;
        return result;
    }
}
