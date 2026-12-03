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
            forge=new ForgeSeatView {
                seat=1, planarCards=view.planarCards, twoHeadedGiant=view.twoHeadedGiant, planechase=view.planechase, phase=view.phase, formatId=view.formatId,commanderEvent=view.commanderEvent,lokiSeat=view.lokiSeat,
                dayTime=view.dayTime,turn=view.turn, turnSeat=view.turnSeat,
                firstPlayerSeat=view.firstPlayerSeat,mulliganCounts=view.mulliganCounts?.ToArray(),mulliganHandSizes=view.mulliganHandSizes?.ToArray(),mulliganKept=view.mulliganKept?.ToArray(),
                prioritySeat=view.prioritySeat, heroAfterStackSeat=view.heroAfterStackSeat, stackCount=view.stackCount,
                heroVoteWindow=view.heroVoteWindow, heroVoters=view.heroVoters, heroVotes=view.heroVotes,
                heroCombatChoice=view.heroCombatChoice, heroCombatSeat=view.heroCombatSeat,
                combatFeedback=view.combatFeedback?.ToArray(), restartRevision=view.restartRevision,
                notices=(view.notices??Array.Empty<ForgeNotice>()).Where(n=>n.publicNotice).Select(n=>new ForgeNotice {
                    id=n.id,actorSeat=n.actorSeat,turn=n.turn,turnSeat=n.turnSeat,phase=n.phase,stackId=n.stackId,kind=n.kind,value=n.value,message=n.message,title=n.title,publicNotice=true,sourceCard=PublicCard(n.sourceCard),
                    reason=n.reason,fromZone=n.fromZone,toZone=n.toZone,cards=(n.cards??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray()
                }).ToArray(),
                globalEffects=(view.globalEffects??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray(),
                players=(view.players??Array.Empty<ForgePlayerView>()).Select(p=>new ForgePlayerView {
                    seat=p.seat,eliminated=p.eliminated,controllingSeat=p.controllingSeat,targetId=p.targetId,life=p.life,handCount=p.handCount,libraryCount=p.libraryCount,
                    commanders=(p.commanders??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray(),
                    commandCards=(p.commandCards??p.commanders??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray(),
                    libraryTop=p.libraryTopPublic?PublicCard(p.libraryTop):null,libraryTopPublic=p.libraryTopPublic,
                    libraryCards=(p.libraryCards??Array.Empty<ForgeLibraryPosition>()).Where(c=>c!=null&&c.publicInfo&&c.card!=null)
                        .Select(c=>new ForgeLibraryPosition{position=c.position,publicInfo=true,card=PublicCard(c.card)}).ToArray(),
                    redMana=p.redMana,manaPool=p.manaPool?.ToArray(),snowManaPool=p.snowManaPool?.ToArray(),
                    manaPoolEntries=p.manaPoolEntries?.Select(e=>new ForgeManaPoolEntry {
                        id=e.id,symbol=e.symbol,count=e.count,snow=e.snow,restricted=e.restricted,
                        // A player's visible source name can come from their
                        // private hand. Observers need buckets, not that identity.
                        sourceName=""
                    }).ToArray(),graveyard=p.graveyard,exileCount=p.exileCount,
                    counters=p.counters,speed=p.speed,ringTemptedCount=p.ringTemptedCount,ringBearerId=p.ringBearerId,completedDungeons=p.completedDungeons,
                    graveyardCards=(p.graveyardCards??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray(),
                    exileCards=(p.exileCards??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray(),
                    publicPlayableExile=(p.publicPlayableExile??Array.Empty<ForgeCardView>()).Where(c=>c!=null&&!c.faceDown).Select(PublicCard).ToArray(),
                    publicPlayableGraveyard=(p.publicPlayableGraveyard??Array.Empty<ForgeCardView>()).Where(c=>c!=null&&!c.faceDown).Select(PublicCard).ToArray(),
                    usableSourceIds=(p.usableSourceIds??Array.Empty<int>()).Intersect((view.players??Array.Empty<ForgePlayerView>())
                        .SelectMany(owner=>(owner.graveyardCards??Array.Empty<ForgeCardView>()).Concat(owner.exileCards??Array.Empty<ForgeCardView>()).Concat(owner.commandCards??Array.Empty<ForgeCardView>()))
                        .Where(c=>c!=null&&!c.faceDown).Select(c=>c.id)).ToArray(),
                    reviewGraveyard=(p.reviewGraveyard??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray(),
                    reviewExile=(p.reviewExile??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray(),
                    effectMarkers=(p.effectMarkers??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray(),
                    emblems=(p.emblems??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray(),
                    hand=Array.Empty<ForgeCardView>(),battlefield=(p.battlefield??Array.Empty<ForgeCardView>()).Select(PublicCard).ToArray()
                }).ToArray(),
                stackItems=(view.stackItems??Array.Empty<ForgeStackItem>()).Select(s=>new ForgeStackItem {
                    id=s.id,controllerSeat=s.controllerSeat,kind=s.kind,copied=s.copied,
                    description=s.source?.faceDown==true?"Face-down spell":s.description,
                    rulesText=s.source?.faceDown==true?null:s.rulesText,
                    rulesSource=s.source?.faceDown==true?null:PublicCard(s.rulesSource),
                    hasPaymentReceipt=s.hasPaymentReceipt,payment=s.payment==null?null:ServerSnapshotJson.Copy(s.payment),
                    chosenModes=s.source?.faceDown==true?Array.Empty<ForgeChosenMode>():s.chosenModes,
                    castingChoices=s.source?.faceDown==true?Array.Empty<ForgeCastingChoice>():s.castingChoices,
                    hasXValue=s.source?.faceDown!=true&&s.hasXValue,xValue=s.source?.faceDown==true?0:s.xValue,
                    source=PublicCard(s.source)
                }).ToArray(),
                playableExile=Array.Empty<ForgeCardView>(),playableGraveyard=Array.Empty<ForgeCardView>(),playableCommand=Array.Empty<ForgeCardView>()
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

    private static ForgeStackTarget PublicTarget(ForgeStackTarget target,ForgeSeatView visible)
    {
        var copy=new ForgeStackTarget{kind=target.kind,zone=target.zone,id=target.id,stackId=target.stackId,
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
                    "Exile"=>player.exileCards, "Command"=>player.commandCards, _=>null
                };
                copy.card=cards?.FirstOrDefault(c=>c?.id==target.card.id);
                if(copy.card!=null)break;
            }
        }
        copy.card??=new ForgeCardView{id=target.card.id,ownerSeat=target.ownerSeat,zone=target.zone,faceDown=true};
        return copy;
    }

    private static ForgeCardView PublicCard(ForgeCardView card)
    {
        if(card==null)return null;
        if(!card.faceDown) {
            var visible=ServerSnapshotJson.Copy(card);
            // Minimum proposals may depend on the caster's private resources.
            // Observers retain public printed/committed costs, not that estimate.
            visible.previewManaCost=visible.adventurePreviewManaCost=visible.secondaryPreviewManaCost=null;
            if(visible.componentCards!=null)visible.componentCards=visible.componentCards.Select(PublicCard).ToArray();
            return visible;
        }
        return new ForgeCardView { id=card.id,ownerSeat=card.ownerSeat,faceDown=true,name="Face-down card",
            zone=card.zone,tapped=card.tapped,power=card.power,toughness=card.toughness,damage=card.damage,
            detained=card.detained,exertedBySeats=card.exertedBySeats,exertedThisTurn=card.exertedThisTurn,
            creature=card.creature,attacking=card.attacking,blocking=card.blocking,
            defenderId=card.defenderId,defenderKind=card.defenderKind,blockedAttackerIds=card.blockedAttackerIds,
            powerBaseChanged=card.powerBaseChanged,toughnessBaseChanged=card.toughnessBaseChanged,effectiveBasePower=card.effectiveBasePower,effectiveBaseToughness=card.effectiveBaseToughness,hasStatBaseline=card.hasStatBaseline,basePower=card.basePower,baseToughness=card.baseToughness,grantedKeywords=card.grantedKeywords,
            counters=card.counters,faceDownKind=card.faceDownKind,currentType=card.currentType,currentRules=card.currentRules,keywords=card.keywords };
    }
}
