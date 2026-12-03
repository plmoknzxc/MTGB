// SPDX-License-Identifier: GPL-3.0-or-later
package mtgb.bridge;

import forge.game.Game;
import forge.game.ability.AbilityFactory;
import forge.game.card.Card;
import forge.game.card.CounterType;
import forge.game.player.Player;
import forge.game.spellability.SpellAbility;
import forge.game.ability.AbilityApiBased;
import forge.game.zone.ZoneType;
import java.util.*;
import static mtgb.bridge.BridgeCommanderEvent.*;

final class BridgePartyClans {
    static final String ID="tarkir-dragonstorm";
    private static final String[] NAMES={"铁木尔","玛尔都","苏勒台","洁斯凯","阿布赞"};
    private static final String[] COLORS={"G U R","R W B","B G U","U R W","W B G"};
    private static final String[] SECOND={"目标生物力量与防御力加倍并获得践踏直到回合结束。","己方生物得+1/+1并获得敏捷直到回合结束。","磨三张牌。你可以从中将一张永久物牌置于手上。","本回合从手上施放的下一个法术力值不大于四的瞬间或法术获得弹回。","将三个+1/+1指示物分配给你操控的生物。"};
    private static final String[] LAST={"派出一条4/4红色飞行龙。你可以从自己坟墓场施放一个瞬间或法术，并可横置一个己方生物，以其力量减少通用费用。该咒语若将进入坟墓场，改为放逐。","派出一条4/4红色飞行龙，直到你的下一个结束步骤它具有动员3与敏捷。","你可以放逐自己坟墓场中至多一张目标生物牌。若如此作，派出其衍生复制品，它额外是4/4具有飞行的红色龙。否则派出一条4/4红色飞行龙。","派出一条4/4红色飞行龙，然后倾探3。","派出一条4/4红色飞行龙。它坚忍3。"};
    private static final String DRAGON="Token | TokenScript$ r_4_4_dragon_flying";
    private static final CounterType FACTION=CounterType.getType("阵营"), READY=CounterType.getType("氏族行动");
    private final Map<Card,Integer> boards=new LinkedHashMap<>();

    void start(Game g) {
        for(Player p:g.getPlayers()) {
            Card c=effect(p,"鞑契龙暴","选择氏族",false);
            int clan=BridgePartyChoices.pick(c,new EventAbility(c,a->{}),"选择氏族",java.util.stream.IntStream.range(0,5).mapToObj(i->NAMES[i]+" · "+SECOND[i]+" "+LAST[i]).toArray(String[]::new));
            boards.put(c,clan); c.setName("龙暴 · "+NAMES[clan]);
            c.setOracleText("当你施放主将、龙咒语，或从手上施放法术力值至少为四的非生物咒语，以及当你的一个或多个生物对一位对手造成战斗伤害时，积累一个阵营指示物。\n每个自己的回合限一次，于法术时机移去阵营指示物。\n1：加一点氏族色组的法术力。\n3："+SECOND[clan]+"\n6："+LAST[clan]+"\n结束步骤开始时，若龙暴上共有至少十五个指示物，每位有指示物的玩家免费发动自己的最后一项异能，然后清空龙暴。");
            nativeTrigger(c,"SpellCast | ValidCard$ Card.IsCommander,Dragon,Card.nonCreature+cmcGE4+wasCastFromYourHand | ValidActivatingPlayer$ You | Static$ True","积累阵营指示物","DB$ PutCounter | Defined$ Self | CounterType$ 阵营 | CounterNum$ 1");
            nativeTrigger(c,"DamageDoneOnce | CombatDamage$ True | ValidSource$ Creature.YouCtrl | ValidTarget$ Opponent | Static$ True","积累阵营指示物","DB$ PutCounter | Defined$ Self | CounterType$ 阵营 | CounterNum$ 1");
            trigger(c,"Phase | Phase$ End of Turn | ValidPlayer$ You | Static$ True","检查龙暴",a->storm());
            c.setCounters(READY,1);
            trigger(c,"Phase | Phase$ Main1,Main2 | ValidPlayer$ You | Static$ True","准备氏族异能",a->{
                String turn=Integer.toString(g.getPhaseHandler().getTurn());
                if(!turn.equals(c.getSVar("ClanTurn"))) { c.setSVar("ClanTurn",turn); c.setCounters(READY,1); }
            });
            String middle=switch(clan) {
                case 0 -> "Pump | ValidTgts$ Creature | NumAtt$ Double | NumDef$ Double | KW$ Trample";
                case 1 -> "PumpAll | ValidCards$ Creature.YouCtrl | NumAtt$ +1 | NumDef$ +1 | KW$ Haste";
                case 2 -> "Mill | NumCards$ 3 | RememberMilled$ True | SubAbility$ Recover";
                case 3 -> "DelayedTrigger | Mode$ SpellCast | ValidCard$ Instant.cmcLE4+wasCastFromYourHand,Sorcery.cmcLE4+wasCastFromYourHand | ValidActivatingPlayer$ You | ThisTurn$ True | Static$ True | Execute$ Rebound";
                default -> "PutCounter | ValidTgts$ Creature.YouCtrl | TargetMin$ 1 | TargetMax$ 3 | DividedAsYouChoose$ 3 | CounterType$ P1P1 | CounterNum$ 3";
            };
            c.setSVar("Clear","DB$ Cleanup | ClearRemembered$ True");
            c.setSVar("Recover","DB$ ChangeZone | Origin$ Graveyard | Destination$ Hand | ChangeType$ Permanent.IsRemembered | ChangeNum$ 1 | SubAbility$ Clear");
            c.setSVar("Rebound","DB$ Pump | Defined$ TriggeredCard | KW$ Rebound | PumpZone$ Stack");
            String ult=switch(clan) {
                case 0 -> DRAGON;
                case 1 -> {
                    c.setSVar("Mobilize","DB$ Pump | Defined$ Remembered | KW$ Mobilize:3 & Haste | Duration$ UntilYourNextEndStep | SubAbility$ Clear");
                    yield DRAGON+" | RememberTokens$ True | SubAbility$ Mobilize";
                }
                case 2 -> {
                    c.setSVar("Copy","DB$ CopyPermanent | Defined$ Remembered | SetPower$ 4 | SetToughness$ 4 | SetColor$ Red | AddTypes$ Dragon | AddKeywords$ Flying | SubAbility$ Fallback");
                    c.setSVar("Fallback","DB$ "+DRAGON+" | ConditionDefined$ Remembered | ConditionPresent$ Card | ConditionCompare$ EQ0 | SubAbility$ Clear");
                    yield "ChangeZone | Origin$ Graveyard | Destination$ Exile | ValidTgts$ Creature.YouOwn | TgtZone$ Graveyard | TargetMin$ 0 | TargetMax$ 1 | RememberChanged$ True | SubAbility$ Copy";
                }
                case 3 -> {c.setSVar("Discover","DB$ Discover | Num$ 3"); yield DRAGON+" | SubAbility$ Discover";}
                default -> {c.setSVar("Endure","DB$ Endure | Defined$ Remembered | Num$ 3 | SubAbility$ Clear");yield DRAGON+" | RememberTokens$ True | SubAbility$ Endure";}
            };
            add(c,1,"Mana | Produced$ Combo "+COLORS[clan],"加一点氏族色组的法术力。");
            add(c,3,middle,SECOND[clan]); add(c,6,ult,LAST[clan]);
            c.setSVar("Ultimate",ult);
            g.getAction().moveToCommand(c,null);
        }
    }

    private void add(Card guide,int n,String script,String text) {
        var ability=AbilityFactory.getAbility("AB$ "+script+" | Cost$ SubCounter<"+n+"/阵营> SubCounter<1/氏族行动> | SorcerySpeed$ True | ActivationZone$ Command | SpellDescription$ "+text,guide);
        guide.addSpellAbility(n==6 && boards.get(guide)==0 ? temur(ability) : ability);
    }

    private static SpellAbility temur(SpellAbility base) {
        var combined=new AbilityApiBased(base.getApi(),base.getHostCard(),base.getPayCosts(),null,base.getMapParams()) {
            @Override public void resolve() {
                super.resolve();
                Player player=getActivatingPlayer();
                if(player.getCardsIn(ZoneType.Graveyard).stream().noneMatch(c->c.isInstant() || c.isSorcery())) return;
                var powers=player.getCreaturesInPlay().stream().filter(Card::isUntapped).map(Card::getNetPower).distinct().sorted().toList();
                List<String> labels=new ArrayList<>(List.of("跳过施放","施放，不横置生物"));
                for(int power:powers) labels.add("施放，横置一个力量为"+power+"的生物");
                int choice=BridgePartyChoices.pick(getHostCard(),this,"从坟墓场施放瞬间或法术",labels.toArray(String[]::new));
                if(choice==0)return;
                String cost="";
                if(choice>=2) {
                    int power=powers.get(choice-2);
                    cost=" | PlayReduceCost$ "+Math.max(0,power)+" | PlayRaiseCost$ tapXType<1/Creature.powerEQ"+power+"/生物>";
                }
                BridgeCommanderEvent.resolve(getHostCard(),"DB$ Play | Valid$ Instant.YouOwn,Sorcery.YouOwn | ValidZone$ Graveyard | ReplaceGraveyard$ Exile | Optional$ True"+cost,player);
            }
        };
        combined.setDescription(base.getDescription());
        combined.setRestrictions(base.getRestrictions());
        return combined;
    }

    void describe(Card card, Map<String,Object> marker) {
        if(!boards.containsKey(card))return;
        int total=boards.keySet().stream().filter(c->c.getController().isInGame()).mapToInt(c->c.getCounters(FACTION)).sum();
        marker.put("markerStatus","阵营指示物 "+card.getCounters(FACTION)+" · 龙暴 "+total+"/15");
    }

    private void storm() {
        var live=boards.keySet().stream().filter(c->c.getController().isInGame()).toList();
        if(live.stream().mapToInt(c->c.getCounters(FACTION)).sum()<15) return;
        for(Player p:live.get(0).getGame().getPlayersInTurnOrder()) for(Card c:live) if(c.getController()==p && c.getCounters(FACTION)>0) {
            var ability=AbilityFactory.getAbility("AB$ "+c.getSVar("Ultimate")+" | Cost$ 0 | SpellDescription$ "+LAST[boards.get(c)],c);
            if(boards.get(c)==0) ability=temur(ability);
            ability.setActivatingPlayer(c.getController());
            if (!ability.usesTargeting() || c.getController().getController().chooseTargetsFor(ability)) c.getGame().getStack().add(ability);
        }
        for(Card c:live)c.setCounters(FACTION,0);
    }
}

