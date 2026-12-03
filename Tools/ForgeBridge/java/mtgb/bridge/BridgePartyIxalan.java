// SPDX-License-Identifier: GPL-3.0-or-later
package mtgb.bridge;

import forge.game.Game;
import forge.game.ability.AbilityKey;
import forge.game.card.Card;
import forge.game.player.Player;
import forge.game.replacement.ReplacementHandler;
import forge.game.spellability.SpellAbility;
import forge.game.zone.ZoneType;
import java.util.*;
import static mtgb.bridge.BridgeCommanderEvent.*;

final class BridgePartyIxalan {
    static final String ID="ixalan-inner-sun", NAME="寻找内阳奇密理";
    private static final String[] MAP={"欧拉兹卡","莽霸联盟 · 派出珍宝","暮影军团 · 抓二失二","川流使 · 两个辟邪人鱼","烈阳帝国 · 践踏恐龙","智蕈 · 令永久物牌从坟墓场进场","豹族 · 强化一个生物","欧尔特克 · 复制一个神器","内阳奇密理"};
    private static final String[] GODS={"塔克尊神","阿洛佐兹","巴帕提尊神","安雄理尊神","卡司勒尊神","远古祖神"};
    private static final String[] RULES={"你派出的生物衍生物数量改为三倍。在你的维持开始时，若你操控至少六十个生物，你赢得此盘游戏。","每当你攻击一位手牌数多于你的玩家，该玩家弃两张牌。以此法弃掉的永久物牌在你操控下进战场。每张以此法弃掉的瞬间或法术牌使其拥有者失去4点生命。","每当你从手上施放瞬间咒语，它获得弹回。每当你从放逐区施放瞬间，复制之。你可以为复制品选择新的目标。","若一个来源将对一位对手造成少于4点伤害，改为造成4点。若一个来源将对一位对手造成至少8点伤害，改为造成两倍伤害。","每当你操控的一个生物对玩家造成战斗伤害，你可以展示你牌库顶等量的牌，将其中所有生物牌和地牌横置进场，其余随机置于牌库底。每回合只可如此作一次。","每当你磨掉一张永久物牌，你可以施放它，且须额外弃一张牌。在你的维持开始时磨八张牌。"};
    private final Map<Player,Integer> position=new LinkedHashMap<>(), patrons=new LinkedHashMap<>();
    private final Map<Player,Card> guides=new LinkedHashMap<>();
    void start(Game game) {
        for(Player p:game.getPlayers()) {
            Card board=effect(p,NAME,"从欧拉兹卡出发。在你的结束步骤开始时，若本回合你施放过法术力值至少为3／4／5的咒语（依所在层而定），或攻击过至少两位对手，前往下一层空置地点并立即获得奖励。到达奇密理时选择一位尚未被选取的神，永久获得其祝福。",false);
            guides.put(p,board); position.put(p,0);
            board.setSVar("AttackRoutes","PlayerCountPropertyYou$OpponentsAttackedThisTurn/HalfDown");
            setRouteCondition(board,0);
            trigger(board,"Phase | Phase$ End of Turn | ValidPlayer$ You | CheckSVar$ OpenRoutes | SVarCompare$ GE1","深入依夏兰",sa->{
                int location=position.get(p);
                if(location==8 || forge.game.ability.AbilityUtils.calculateAmount(board,"OpenRoutes",sa)<1)return;
                List<Integer> options=new ArrayList<>();
                for(int i=location==0?1:location<=4?5:8;i<=(location==0?4:location<=4?7:8);i++){
                    final int next=i;
                    if(i==8 || position.entrySet().stream().noneMatch(e->e.getKey().isInGame() && e.getValue()==next)) options.add(i);
                }
                if(options.isEmpty())return;
                int next=options.size()==1?options.get(0):options.get(BridgePartyChoices.pick(board,sa,"前往未被占用的地点",options.stream().map(i->MAP[i]).toArray(String[]::new)));
                position.put(p,next);setRouteCondition(board,next);refresh();
                arrive(board,p,sa,next);
            });
            game.getAction().moveToCommand(board,null);
        }
        refresh();
    }
    private void setRouteCondition(Card board,int location) {
        int threshold=location==0?3:location<=4?4:5;
        board.setSVar("OpenRoutes",location==8?"Number$0":"Count$ThisTurnCast_Card.YouCtrl+cmcGE"+threshold+"/Plus.AttackRoutes");
    }
    private void refresh(){
        guides.forEach((p,c)->c.setOverlayText(MAP[position.get(p)]+(patrons.containsKey(p)?" · "+GODS[patrons.get(p)]:"")));
    }
    private void arrive(Card c,Player p,SpellAbility sa,int n) {
        switch(n) {
            case 1 -> resolve(c,"DB$ Token | TokenScript$ c_a_treasure_sac",p);
            case 2 -> {resolve(c,"DB$ Draw | Defined$ You | NumCards$ 2",p);resolve(c,"DB$ LoseLife | Defined$ You | LifeAmount$ 2",p);}
            case 3 -> resolve(c,"DB$ Token | TokenScript$ u_1_1_merfolk_hexproof | TokenAmount$ 2",p);
            case 4 -> resolve(c,"DB$ Token | TokenScript$ g_3_3_dinosaur_trample",p);
            case 5 -> BridgePartyChoices.choosePermanent(c,sa,p.getCardsIn(ZoneType.Graveyard).stream().filter(Card::isPermanent).toList(),"选择进战场的永久物牌","DB$ ChangeZone | Defined$ Remembered | Origin$ Graveyard | Destination$ Battlefield");
            case 6 -> {
                c.setSVar("FirstStrike","DB$ PutCounter | Defined$ Remembered | CounterType$ First Strike | CounterNum$ 1 | SubAbility$ Trample");
                c.setSVar("Trample","DB$ PutCounter | Defined$ Remembered | CounterType$ Trample | CounterNum$ 1");
                BridgePartyChoices.choosePermanent(c,sa,p.getCreaturesInPlay(),"选择获得指示物的生物","DB$ PutCounter | Defined$ Remembered | CounterType$ P1P1 | CounterNum$ 4 | SubAbility$ FirstStrike");
            }
            case 7 -> BridgePartyChoices.choosePermanent(c,sa,p.getCardsIn(ZoneType.Battlefield).stream().filter(Card::isArtifact).toList(),"选择要复制的神器","DB$ CopyPermanent | Defined$ Remembered");
            case 8 -> {
                List<Integer> opts=new ArrayList<>();
                for(int i=0;i<GODS.length;i++)if(!patrons.containsValue(i))opts.add(i);
                int god=opts.get(BridgePartyChoices.pick(c,sa,"选择尚未有人选取的神",opts.stream().map(i->GODS[i]+" · "+RULES[i]).toArray(String[]::new)));
                patrons.put(p,god); grant(p,god);refresh();
            }
        }
    }
    static void grant(Player p,int god) {
        Card c=effect(p,"奇密理祝福 · "+GODS[god],RULES[god],false);
        switch(god) {
            case 0 -> {
                c.setSVar("Triple","DB$ ReplaceToken | Type$ Amount | Amount$ Thrice");
                replace(c,"CreateToken | ValidToken$ Creature.YouCtrl | ReplaceWith$ Triple");
                nativeTrigger(c,"Phase | Phase$ Upkeep | ValidPlayer$ You | IsPresent$ Creature.YouCtrl | PresentCompare$ GE60","众生祝福","DB$ WinsGame | Defined$ You | ConditionPresent$ Creature.YouCtrl | ConditionCompare$ GE60");
            }
            case 1 -> {
                for(Player defender:p.getOpponents()) {
                    String who="PlayerUID_"+defender.getId();
                    trigger(c,"AttackersDeclared | AttackingPlayer$ You | AttackedTarget$ Opponent."+who+"+hasMoreCardsInHand","掠夺"+defender.getName(),sa->{
                        if(!defender.isInGame())return;
                        try {
                            resolve(c,"DB$ Discard | Defined$ "+who+" | Mode$ TgtChoose | NumCards$ 2 | RememberDiscarded$ True",p);
                            for(Object o:com.google.common.collect.Lists.newArrayList(c.getRemembered()))if(o instanceof Card lost){
                                if(lost.isInstant() || lost.isSorcery())BridgePartyChoices.loseLife(c,lost.getOwner(),4);
                                else if(lost.isPermanent() && lost.isInZone(ZoneType.Graveyard)){
                                    c.clearRemembered();c.addRemembered(lost);
                                    resolve(c,"DB$ ChangeZone | Defined$ Remembered | Origin$ Graveyard | Destination$ Battlefield | GainControl$ True",p);
                                }
                            }
                        } finally {c.clearRemembered();}
                    });
                }
            }
            case 2 -> {
                nativeTrigger(c,"SpellCast | ValidCard$ Instant.wasCastFromYourHand | ValidActivatingPlayer$ You","瞬间获得弹回","DB$ Pump | Defined$ TriggeredCard | KW$ Rebound | PumpZone$ Stack");
                nativeTrigger(c,"SpellCast | ValidCard$ Instant.wasCastFromExile | ValidActivatingPlayer$ You","复制从放逐区施放的瞬间","DB$ CopySpellAbility | Defined$ TriggeredSpellAbility | MayChooseTarget$ True");
            }
            case 3 -> {
                c.setSVar("Four","DB$ ReplaceEffect | VarName$ DamageAmount | VarValue$ 4");
                c.setSVar("Double","DB$ ReplaceEffect | VarName$ DamageAmount | VarValue$ X");
                c.setSVar("X","ReplaceCount$DamageAmount/Twice");
                replace(c,"DamageDone | ValidTarget$ Opponent | DamageAmount$ LT4 | ReplaceWith$ Four");
                replace(c,"DamageDone | ValidTarget$ Opponent | DamageAmount$ GE8 | ReplaceWith$ Double");
            }
            case 4 -> {
                int[] last={-1};
                trigger(c,"DamageDone | ValidSource$ Creature.YouCtrl | CombatDamage$ True | ValidTarget$ Player","揭示地心生机",sa->{
                    int turn=p.getGame().getPhaseHandler().getTurn();
                    if(turn==last[0] || !BridgePartyPizza.confirm(p,sa,"展示牌库顶的牌？本回合只可如此作一次。"))return;
                    last[0]=turn;
                    resolve(c,"DB$ Dig | DigNum$ "+sa.getTriggeringObject(AbilityKey.DamageAmount)+" | Reveal$ True | ChangeNum$ All | ChangeValid$ Creature,Land | DestinationZone$ Battlefield | Tapped$ True | RestRandomOrder$ True",p);
                });
            }
            case 5 -> {
                nativeTrigger(c,"Milled | ValidPlayer$ You | ValidCard$ Permanent.nonLand","弃一张牌以施放磨掉的永久物牌","DB$ Play | Defined$ TriggeredCard | ValidSA$ Spell | PlayRaiseCost$ Discard<1/Card> | Optional$ True");
                nativeTrigger(c,"Phase | Phase$ Upkeep | ValidPlayer$ You","磨八张牌","DB$ Mill | Defined$ You | NumCards$ 8");
            }
        }
        p.getGame().getAction().moveToCommand(c,null);
    }
    private static void replace(Card c,String rule) {
        c.addReplacementEffect(ReplacementHandler.parseReplacement("Event$ "+rule+" | ActiveZones$ Command | Description$ "+c.getOracleText(),c,true));
    }
}
