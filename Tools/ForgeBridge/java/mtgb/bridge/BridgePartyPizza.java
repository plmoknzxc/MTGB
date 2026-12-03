// SPDX-License-Identifier: GPL-3.0-or-later
package mtgb.bridge;

import forge.card.CardRules;
import forge.card.CardRarity;
import forge.item.PaperCard;
import forge.game.Game;
import forge.game.ability.AbilityFactory;
import forge.game.ability.AbilityKey;
import forge.game.card.Card;
import forge.game.card.CardCollection;
import forge.game.event.GameEventCardChangeZone;
import forge.game.player.Player;
import forge.game.player.PlayerActionConfirmMode;
import forge.game.spellability.SpellAbility;
import forge.game.trigger.TriggerHandler;
import forge.game.zone.ZoneType;
import java.util.*;
import static mtgb.bridge.BridgeCommanderEvent.*;

final class BridgePartyPizza {
    static final String ID="mystery-pizza";
    private static final String PIZZA="神秘披萨";
    private static final String DELIVERY="每当佩带此武具的生物对一位玩家造成战斗伤害时，你可以送达披萨。若如此作，翻开奖励并结算，然后将它置于披萨牌库底。";
    private static final String[] REWARDS={"每位对手失去3点生命并弃一张牌。你抓一张牌并获得3点生命。","在目标己方生物上放一个护盾指示物。只要其上有护盾指示物，它额外是龟。","派出三个1/1黑色忍者。","检视牌库顶两张牌，匿伏其中一张，另一张置于牌库顶或坟墓场。","你与防御玩家各可搜寻一张基本地，将其横置进场并洗牌。","目标生物的拥有者将其洗入牌库，展示到第一张生物为止。该生物进场，其余随机置底。","每位对手各至多一个目标生物受煽惑。","你与防御玩家依次磨三张牌，各可从自己的坟墓场回收一张永久物牌。","你与防御玩家各可弃掉自己的手牌并抓四张。防御玩家若如此作，披萨对其造成4点伤害。","重置所有己方生物。"};
    private static final PaperCard FACE=new PaperCard(CardRules.fromScript(List.of(
        "Name:"+PIZZA,"ManaCost:no cost","Types:Artifact Food Equipment","K:Equip:1",
        "A:AB$ GainLife | Cost$ 2 T Return<1/CARDNAME> | CostDesc$ {2}, {T}，将此食品置于披萨牌库底： | LifeAmount$ 3 | SpellDescription$ 你获得3点生命。",
        "R:Event$ Moved | Origin$ Battlefield | ExcludeDestination$ Battlefield,None | ValidCard$ Card.Self | ReplaceWith$ Recycle | Description$ 若此牌将离开战场，改为将其置于披萨牌库底。",
        "SVar:Recycle:DB$ ChangeZone | Defined$ ReplacedCard | Origin$ Battlefield | Destination$ None",
        "Oracle:佩带{1}。"+DELIVERY+" {2}，{T}，将此食品置于披萨牌库底：你获得3点生命。")), "TMT",CardRarity.Special);
    private final Deque<Integer> deck=new ArrayDeque<>();
    private final Map<Integer,Integer> flavors=new HashMap<>();
    private final Card[] lastIssued=new Card[REWARDS.length];

    void start(Game game) {
        List<Integer> flavorsInDeck=new ArrayList<>();
        for(int i=0;i<REWARDS.length;i++) flavorsInDeck.add(i);
        Collections.shuffle(flavorsInDeck,forge.util.MyRandom.getRandom()); deck.addAll(flavorsInDeck);
        game.subscribeToEvents(this);
        for(Player p:game.getPlayers()) {
            Card board=effect(p,"披萨派送","在你的结束步骤开始时，若你未操控神秘披萨，将共用披萨牌库顶的牌在你操控下放进战场。"+DELIVERY,false);
            trigger(board,"Phase | Phase$ End of Turn | ValidPlayer$ You | IsPresent$ Card.named神秘披萨+YouCtrl | PresentCompare$ EQ0","领取神秘披萨",a->{
                if(!deck.isEmpty() && p.getCardsIn(ZoneType.Battlefield).stream().noneMatch(c->PIZZA.equals(c.getName()))) issue(p,a);
            });
            game.getAction().moveToCommand(board,null);
        }
    }

    @com.google.common.eventbus.Subscribe public void moved(GameEventCardChangeZone e) {
        if(e.to()!=null && e.to().zoneType()==ZoneType.None) {
            Integer flavor=flavors.remove(e.card().getId());
            if(flavor!=null) deck.addLast(flavor);
        }
    }

    private void issue(Player p,SpellAbility cause) {
        var game=p.getGame();
        int flavor=deck.removeFirst();
        Card previous=lastIssued[flavor];
        if(previous!=null)previous.getOwner().getZone(ZoneType.None).remove(previous);
        Card front=Card.fromPaperCard(FACE,p);
        p.getZone(ZoneType.None).add(front);
        var moves=AbilityKey.newMap();
        var table=AbilityKey.addCardZoneTableParams(moves,cause);
        Card c=game.getAction().moveToPlay(front,p,cause,moves);
        lastIssued[flavor]=c;
        if(c==null || !c.isInPlay()) {
            deck.addLast(flavor);
            table.triggerChangesZoneAll(game,cause);
            return;
        }
        flavors.put(c.getId(),flavor);
        var trigger=TriggerHandler.parseTrigger("Mode$ DamageDone | ValidSource$ Creature.EquippedBy | CombatDamage$ True | ValidTarget$ Player | TriggerZones$ Battlefield | TriggerDescription$ "+DELIVERY,c,true);
        var delivery=new EventAbility(c,a->{
            Card pizza=game.getCardState(a.getHostCard(),null);
            if(pizza==null || !pizza.isInPlay() || !pizza.equalsWithGameTimestamp(a.getHostCard()) || !flavors.containsKey(pizza.getId())) return;
            Player ctrl=a.getActivatingPlayer();
            if(!confirm(ctrl,a,"送达神秘披萨并翻开奖励？"))return;
            Player defender=(Player)a.getTriggeringObject(AbilityKey.Target);
            game.getAction().notifyOfValue(a,ctrl,"披萨送达："+REWARDS[flavor],null);
            reward(flavor,pizza,ctrl,defender,a);
            if(pizza.isInPlay()) {
                var params=AbilityKey.newMap();
                var changes=AbilityKey.addCardZoneTableParams(params,a);
                game.getAction().moveTo(ZoneType.None,pizza,a,params);
                changes.triggerChangesZoneAll(game,a);
            }
        });
        delivery.setDescription(DELIVERY); delivery.setStackDescription("送达神秘披萨");
        trigger.setOverridingAbility(delivery);c.addTrigger(trigger);
        game.getTriggerHandler().clearActiveTriggers(c,null);
        game.getTriggerHandler().registerActiveTrigger(c,false);
        table.triggerChangesZoneAll(game,cause);
    }
    static boolean confirm(Player p,SpellAbility a,String text) {
        return p.getController().confirmAction(a,PlayerActionConfirmMode.OptionalChoose,text,Map.of());
    }
    private static void reward(int i,Card c,Player p,Player defender,SpellAbility cause) {
        switch(i) {
            case 0 -> {
                resolve(c,"DB$ LoseLife | Defined$ Opponent | LifeAmount$ 3",p);
                resolve(c,"DB$ Discard | Defined$ Opponent | Mode$ TgtChoose | NumCards$ 1",p);
                resolve(c,"DB$ Draw | Defined$ You",p);resolve(c,"DB$ GainLife | Defined$ You | LifeAmount$ 3",p);
            }
            case 1 -> {
                c.setSVar("TurtleEffect","DB$ Effect | Duration$ Permanent | RememberObjects$ Targeted | ExileOnMoved$ Battlefield | StaticAbilities$ Turtle | Triggers$ EndTurtle");
                c.setSVar("Turtle","Mode$ Continuous | Affected$ Creature.IsRemembered+counters_GE1_SHIELD | AddType$ Turtle");
                c.setSVar("EndTurtle","Mode$ Always | IsPresent$ Creature.IsRemembered+counters_GE1_SHIELD | PresentCompare$ EQ0 | Static$ True | Execute$ ForgetTurtle");
                c.setSVar("ForgetTurtle","DB$ ChangeZone | Defined$ Self | Origin$ Command | Destination$ Exile");
                BridgePartyChoices.apply(c,"DB$ PutCounter | ValidTgts$ Creature.YouCtrl | CounterType$ SHIELD | CounterNum$ 1 | SubAbility$ TurtleEffect",p);
            }
            case 2 -> resolve(c,"DB$ Token | TokenScript$ b_1_1_ninja | TokenAmount$ 3",p);
            case 3 -> {
                var cards=new CardCollection(p.getTopXCardsFromLibrary(2)); if(cards.isEmpty())return;
                Card chosen=p.getController().chooseSingleEntityForEffect(cards,cause,"选择一张牌匿伏",false,Map.of());
                if(chosen==null)return;
                cards.remove(chosen);c.addRemembered(chosen);
                resolve(c,"DB$ Cloak | Defined$ Remembered",p);c.clearRemembered();
                if(!cards.isEmpty() && cards.getFirst().isInZone(ZoneType.Library) && confirm(p,cause,"将另一张牌置于坟墓场？"))
                    p.getGame().getAction().moveToGraveyard(cards.getFirst(),cause,AbilityKey.newMap());
            }
            case 4 -> { for(Player who:List.of(p,defender)) if(who.isInGame() && confirm(who,cause,"搜寻一张基本地并横置进场？"))
                resolve(c,"DB$ ChangeZone | DefinedPlayer$ You | Origin$ Library | Destination$ Battlefield | ChangeType$ Land.Basic | ChangeNum$ 1 | Tapped$ True | Shuffle$ True",who); }
            case 5 -> {
                c.setSVar("RevealCreature","DB$ DigUntil | Defined$ TargetedOwner | Amount$ 1 | Valid$ Creature | FoundDestination$ Battlefield | RevealedDestination$ Library | RevealedLibraryPosition$ -1 | RevealRandomOrder$ True");
                BridgePartyChoices.apply(c,"DB$ ChangeZone | ValidTgts$ Creature | Origin$ Battlefield | Destination$ Library | Shuffle$ True | SubAbility$ RevealCreature",p);
            }
            case 6 -> { c.setSVar("Opponents","PlayerCountOpponents$Amount"); BridgePartyChoices.apply(c,"DB$ Goad | ValidTgts$ Creature.OppCtrl | TargetMin$ 0 | TargetMax$ Opponents | TargetsForEachPlayer$ True",p); }
            case 7 -> {for(Player who:List.of(p,defender)) if(who.isInGame()){
                resolve(c,"DB$ Mill | Defined$ You | NumCards$ 3",who);
                resolve(c,"DB$ ChangeZone | DefinedPlayer$ You | Origin$ Graveyard | Destination$ Hand | ChangeType$ Permanent.YouOwn | ChangeNum$ 1",who);
            }}
            case 8 -> {for(Player who:List.of(p,defender)) if(who.isInGame() && confirm(who,cause,"弃掉手牌并抓四张牌？")){
                resolve(c,"DB$ Discard | Defined$ You | Mode$ Hand",who);resolve(c,"DB$ Draw | Defined$ You | NumCards$ 4",who);
                if(who==defender){c.addRemembered(who);resolve(c,"DB$ DealDamage | Defined$ Remembered | NumDmg$ 4",p);c.clearRemembered();}
            }}
            case 9 -> resolve(c,"DB$ UntapAll | ValidCards$ Creature.YouCtrl",p);
            default -> throw new IllegalArgumentException("Unknown pizza");
        }
    }
}
