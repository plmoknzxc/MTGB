using System;
using System.Linq;
using UnityEngine;

/// <summary>Server-side public projection. Never forward a player's requests or private zones.</summary>
public static class OnlineSpectatorView
{
    public static OnlinePlayerViewState Create(OnlinePlayerViewState source, int spectatorSeat)
    {
        if(source?.forge==null)return null;
        var view = source.forge;
        var result = new OnlinePlayerViewState {
            matchId=source.matchId, viewerSeat=spectatorSeat, appliedSequence=source.appliedSequence,
            outcome=source.outcome,
            forge=new DuelSeatView {
                anteEnabled=view.anteEnabled, archenemySeat=view.archenemySeat, winnerSeats=view.winnerSeats?.ToArray(),
                planarShared=view.planarShared,planarDeckCounts=view.planarDeckCounts?.ToArray(),
                seat=1, planarCards=view.planarCards, twoHeadedGiant=view.twoHeadedGiant, planechase=view.planechase, phase=view.phase, formatId=view.formatId,commanderEvent=view.commanderEvent,lokiSeat=view.lokiSeat,
                dayTime=view.dayTime,turn=view.turn, turnSeat=view.turnSeat,
                firstPlayerSeat=view.firstPlayerSeat,mulliganCounts=view.mulliganCounts?.ToArray(),mulliganHandSizes=view.mulliganHandSizes?.ToArray(),mulliganKept=view.mulliganKept?.ToArray(),
                prioritySeat=view.prioritySeat, heroAfterStackSeat=view.heroAfterStackSeat, stackCount=view.stackCount,
                heroVoteWindow=view.heroVoteWindow, heroVoters=view.heroVoters, heroVotes=view.heroVotes,
                heroCombatChoice=view.heroCombatChoice, heroCombatSeat=view.heroCombatSeat,
                combatFeedback=view.combatFeedback?.ToArray(), restartRevision=view.restartRevision,
                notices=(view.notices??Array.Empty<DuelNotice>()).Where(n=>n.publicNotice).Select(n=>new DuelNotice {
                    id=n.id,actorSeat=n.actorSeat,turn=n.turn,turnSeat=n.turnSeat,phase=n.phase,stackId=n.stackId,kind=n.kind,value=n.value,message=n.message,title=n.title,publicNotice=true,sourceCard=PublicCard(n.sourceCard),
                    reason=n.reason,fromZone=n.fromZone,toZone=n.toZone,cards=(n.cards??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray()
                }).ToArray(),
                globalEffects=(view.globalEffects??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray(),
                players=(view.players??Array.Empty<DuelPlayerView>()).Select(p=>new DuelPlayerView {
                    schemeDeckCount=p.schemeDeckCount,attractionDeckCount=p.attractionDeckCount,contraptionDeckCount=p.contraptionDeckCount,
                    crankCounter=p.crankCounter,junkyardCards=p.junkyardCards?.Select(PublicCard).ToArray(),
                    seat=p.seat,eliminated=p.eliminated,controllingSeat=p.controllingSeat,targetId=p.targetId,life=p.life,handCount=p.handCount,libraryCount=p.libraryCount,
                    anteCards=view.anteEnabled ? (p.anteCards??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray() : Array.Empty<DuelCardView>(),
                    commanderCastCounts=p.commanderCastCounts?.ToArray(),
                    commanders=(p.commanders??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray(),
                    commandCards=(p.commandCards??p.commanders??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray(),
                    libraryTop=p.libraryTopPublic?PublicCard(p.libraryTop):null,libraryTopPublic=p.libraryTopPublic,
                    libraryCards=(p.libraryCards??Array.Empty<DuelLibraryPosition>()).Where(c=>c!=null&&c.publicInfo&&c.card!=null)
                        .Select(c=>new DuelLibraryPosition{position=c.position,publicInfo=true,card=PublicCard(c.card)}).ToArray(),
                    redMana=p.redMana,manaPool=p.manaPool?.ToArray(),snowManaPool=p.snowManaPool?.ToArray(),
                    manaPoolEntries=p.manaPoolEntries?.Select(e=>new DuelManaPoolEntry {
                        id=e.id,symbol=e.symbol,count=e.count,snow=e.snow,restricted=e.restricted,
                        // A player's visible source name can come from their
                        // private hand. Observers need buckets, not that identity.
                        sourceName=""
                    }).ToArray(),graveyard=p.graveyard,exileCount=p.exileCount,
                    counters=p.counters,speed=p.speed,ringTemptedCount=p.ringTemptedCount,ringBearerId=p.ringBearerId,completedDungeons=p.completedDungeons,
                    graveyardCards=(p.graveyardCards??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray(),
                    exileCards=(p.exileCards??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray(),
                    publicPlayableExile=(p.publicPlayableExile??Array.Empty<DuelCardView>()).Where(c=>c!=null&&!c.faceDown).Select(PublicCard).ToArray(),
                    publicPlayableGraveyard=(p.publicPlayableGraveyard??Array.Empty<DuelCardView>()).Where(c=>c!=null&&!c.faceDown).Select(PublicCard).ToArray(),
                    usableSourceIds=(p.usableSourceIds??Array.Empty<int>()).Intersect((view.players??Array.Empty<DuelPlayerView>())
                        .SelectMany(owner=>(owner.graveyardCards??Array.Empty<DuelCardView>()).Concat(owner.exileCards??Array.Empty<DuelCardView>()).Concat(owner.commandCards??Array.Empty<DuelCardView>()))
                        .Where(c=>c!=null&&!c.faceDown).Select(c=>c.id)).ToArray(),
                    reviewGraveyard=(p.reviewGraveyard??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray(),
                    reviewExile=(p.reviewExile??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray(),
                    effectMarkers=(p.effectMarkers??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray(),
                    emblems=(p.emblems??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray(),
                    hand=Array.Empty<DuelCardView>(),battlefield=(p.battlefield??Array.Empty<DuelCardView>()).Select(PublicCard).ToArray()
                }).ToArray(),
                stackItems=(view.stackItems??Array.Empty<DuelStackItem>()).Select(s=>new DuelStackItem {
                    id=s.id,controllerSeat=s.controllerSeat,kind=s.kind,copied=s.copied,
                    castFrom=s.source!=null&&!s.source.faceDown?s.castFrom:null,
                    description=s.source?.faceDown==true?"Face-down spell":s.description,
                    rulesText=s.source?.faceDown==true?null:s.rulesText,
                    rulesSource=s.source?.faceDown==true?null:PublicCard(s.rulesSource),
                    hasPaymentReceipt=s.hasPaymentReceipt,payment=s.payment==null?null:ServerSnapshotJson.Copy(s.payment),
                    chosenModes=s.source?.faceDown==true?Array.Empty<DuelChosenMode>():s.chosenModes,
                    castingChoices=s.source?.faceDown==true?Array.Empty<DuelCastingChoice>():s.castingChoices,
                    hasXValue=s.source?.faceDown!=true&&s.hasXValue,xValue=s.source?.faceDown==true?0:s.xValue,
                    source=PublicCard(s.source)
                }).ToArray(),
                playableExile=Array.Empty<DuelCardView>(),playableGraveyard=Array.Empty<DuelCardView>(),playableCommand=Array.Empty<DuelCardView>()
            }
        };
        var stack=result.forge.stackItems;
        for(int i=0;i<stack.Length;i++){
            var targets=view.stackItems[i].targets;
            if(targets==null)continue;
            stack[i].targets=targets.Where(t=>t!=null).Select(t=>PublicTarget(t,result.forge)).ToArray();
        }
        result.forge.stack=stack.Select(s=>s.description).ToArray();
        result.SealHash();
        return result;
    }

    private static DuelStackTarget PublicTarget(DuelStackTarget target,DuelSeatView visible)
    {
        var copy=new DuelStackTarget{kind=target.kind,zone=target.zone,id=target.id,stackId=target.stackId,
            playerSeat=target.playerSeat,ownerSeat=target.ownerSeat,leftZone=target.leftZone};
        if(target.card==null)return copy;
        // Resolve identities from the observer's public zones, including the stack.
        // A target in the source player's hand can carry its private name and printing.
        if(!target.leftZone && !target.card.faceDown) {
            if(target.kind=="stack")
                copy.card=visible.stackItems.FirstOrDefault(s=>s.id==target.stackId&&s.source?.id==target.card.id)?.source;
            else foreach(var player in visible.players) {
                if(target.zone=="Library"){
                    copy.card=player.libraryCards?.FirstOrDefault(p=>p.card?.id==target.card.id)?.card;
                    if(copy.card!=null)break;
                }
                var cards=target.zone switch {
                    "Battlefield"=>player.battlefield, "Graveyard"=>player.graveyardCards,
                    "Exile"=>player.exileCards, "Command"=>player.commandCards, "Ante"=>player.anteCards, _=>null
                };
                copy.card=cards?.FirstOrDefault(c=>c?.id==target.card.id);
                if(copy.card!=null)break;
            }
        }
        copy.card??=new DuelCardView{id=target.card.id,ownerSeat=target.ownerSeat,zone=target.zone,faceDown=true};
        return copy;
    }

    private static DuelCardView PublicCard(DuelCardView card)
    {
        if(card==null)return null;
        if (card.faceDown && card.markerKind == "conspiracy")
            return new DuelCardView { id=card.id,ownerSeat=card.ownerSeat,faceDown=true,zone="Command",
                markerKind="conspiracy",name="隐藏议程",printingKey="",namedCards=Array.Empty<string>() };
        if(!card.faceDown) {
            var visible=ServerSnapshotJson.Copy(card);
            // Minimum proposals may depend on the caster's private resources.
            // Observers retain public printed/committed costs, not that estimate.
            visible.previewManaCost=visible.adventurePreviewManaCost=visible.secondaryPreviewManaCost=null;
            if(visible.componentCards!=null)visible.componentCards=visible.componentCards.Select(PublicCard).ToArray();
            return visible;
        }
        return new DuelCardView { id=card.id,ownerSeat=card.ownerSeat,faceDown=true,name="Face-down card",
            zone=card.zone,tapped=card.tapped,power=card.power,toughness=card.toughness,damage=card.damage,
            detained=card.detained,exertedBySeats=card.exertedBySeats,exertedThisTurn=card.exertedThisTurn,
            creature=card.creature,attacking=card.attacking,blocking=card.blocking,
            defenderId=card.defenderId,defenderKind=card.defenderKind,blockedAttackerIds=card.blockedAttackerIds,
            powerBaseChanged=card.powerBaseChanged,toughnessBaseChanged=card.toughnessBaseChanged,effectiveBasePower=card.effectiveBasePower,effectiveBaseToughness=card.effectiveBaseToughness,hasStatBaseline=card.hasStatBaseline,basePower=card.basePower,baseToughness=card.baseToughness,grantedKeywords=card.grantedKeywords,
            counters=card.counters,faceDownKind=card.faceDownKind,currentType=card.currentType,currentRules=card.currentRules,keywords=card.keywords };
    }
}
