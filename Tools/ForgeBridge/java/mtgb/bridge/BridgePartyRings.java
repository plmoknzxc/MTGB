// SPDX-License-Identifier: GPL-3.0-or-later
package mtgb.bridge;

import forge.game.Game;
import forge.game.ability.AbilityKey;
import forge.game.card.Card;
import forge.game.cost.Cost;
import forge.game.player.Player;
import forge.game.spellability.SpellAbility;
import java.util.*;
import static mtgb.bridge.BridgeCommanderEvent.*;

final class BridgePartyRings {
    static final String ID = "rings-of-power";
    private static final String[] FACTIONS = {"霍比特人","精灵","矮人","刚铎与洛汗"};
    private static final String[] BOONS = {"派出一个食品。","占卜二。","在至多一个目标生物上放一个护盾指示物。","在至多一个目标生物上放一个+1/+1指示物。"};
    private static final String[] RINGS = {"精灵三戒","矮人七戒","人类九戒","至尊魔戒"};
    private static final String[] GIFTS = {"抓一张牌","派出一个已横置的珍宝","派出一个2/2红色人类／骑士","本回合己方生物不能被阻挡，每位对手派出一个3/3具有威慑的黑色怨灵"};
    private static final int[] CAPACITY = {3,7,9,1};
    private final int[] counts = new int[4];
    private final List<Card> boards = new ArrayList<>();
    private final Set<Card> tempted = new HashSet<>();
    private final Map<Card,Integer> lastRecoveryTurn = new HashMap<>();

    private Runnable afterDraw;
    @com.google.common.eventbus.Subscribe public void phaseChanged(forge.game.event.GameEventTurnPhase phase) {
        Runnable action = afterDraw;
        afterDraw = null;
        if (action != null) action.run();
    }

    void start(Game g) {
        g.subscribeToEvents(this);
        for (Player p : g.getPlayers()) {
            Card c = effect(p,"力量之戒","选择你的中洲阵营。",false);
            int f = BridgePartyChoices.pick(c,new EventAbility(c,a->{}),"选择中洲阵营",
                java.util.stream.IntStream.range(0,4).mapToObj(i->FACTIONS[i]+" · "+BOONS[i]).toArray(String[]::new));
            c.setName("力量之戒 · "+FACTIONS[f]);
            c.setOracleText("每当一位主将进场时，"+BOONS[f]+"若是你的主将，再抓一张牌。\n抓牌步骤后选择一戒。全桌共用各类戒指的格数。填满一类时，获得奖励，清空该类格数，然后将你的阵营翻至诱惑面。\n诱惑期间阵营异能失效。抓牌步骤后失去4点生命，然后可以支付{2}翻回正面。若如此作，每位对手抓一张牌，你本回合不能再选戒。");
            c.setSVar("FaceUp","Number$1");
            String entry="ChangesZone | Destination$ Battlefield | ValidCard$ Card.IsCommander | CheckSVar$ FaceUp | SVarCompare$ EQ1";
            String[] scripts={"DB$ Token | TokenScript$ c_a_food_sac","DB$ Scry | ScryNum$ 2",
                "DB$ PutCounter | ValidTgts$ Creature | TargetMin$ 0 | TargetMax$ 1 | CounterType$ SHIELD | CounterNum$ 1",
                "DB$ PutCounter | ValidTgts$ Creature | TargetMin$ 0 | TargetMax$ 1 | CounterType$ P1P1 | CounterNum$ 1"};
            c.setSVar("MyCommanderDraw","DB$ Draw | Defined$ You | NumCards$ 1 | ConditionDefined$ TriggeredCard | ConditionPresent$ Card.YouOwn");
            nativeTrigger(c,entry,BOONS[f]+"若是你的主将，再抓一张牌。",scripts[f]+" | SubAbility$ MyCommanderDraw");
            trigger(c,"Phase | Phase$ Draw | ValidPlayer$ You | Static$ True","抓牌步骤后选择力量之戒",a->{
                // Defer until this draw step has finished, including responses to drawn cards.
                afterDraw = () -> { if (p.isInGame()) chooseRing(p,c,a); };
            });
            boards.add(c);
            g.getAction().moveToCommand(c,null);
        }
        update();
    }
    private void chooseRing(Player p, Card c, SpellAbility cause) {
        int turn=p.getGame().getPhaseHandler().getTurn();
        if (tempted.contains(c)) {
            resolve(c,"DB$ LoseLife | Defined$ You | LifeAmount$ 4",p);
            if (p.getController().payCostToPreventEffect(new Cost("2",false),cause,false,p.getGame().getPlayers())) {
                tempted.remove(c);
                lastRecoveryTurn.put(c,turn);
                c.setSVar("FaceUp","Number$1");
                resolve(c,"DB$ Draw | Defined$ Opponent | NumCards$ 1",p);
            }
        } else {
            if(Objects.equals(lastRecoveryTurn.get(c),turn)) return;
            String[] labels=new String[4];
            for(int i=0;i<4;i++) labels[i]=RINGS[i]+" "+counts[i]+"/"+CAPACITY[i]+" · "+GIFTS[i];
            int i=BridgePartyChoices.pick(c,cause,"选择力量之戒",labels);
            counts[i]++;
            switch(i) {
                case 0 -> resolve(c,"DB$ Draw | Defined$ You",p);
                case 1 -> resolve(c,"DB$ Token | TokenScript$ c_a_treasure_sac | TokenTapped$ True",p);
                case 2 -> resolve(c,"DB$ Token | TokenScript$ w_2_2_knight | TokenTypes$ Human | TokenColors$ Red",p);
                case 3 -> {
                    resolve(c,"DB$ PumpAll | ValidCards$ Creature.YouCtrl | KW$ CARDNAME can't be blocked.",p);
                    resolve(c,"DB$ Token | TokenScript$ b_3_3_wraith_menace | TokenOwner$ Opponent",p);
                }
            }
            if (counts[i]==CAPACITY[i]) {
                counts[i]=0; tempted.add(c); c.setSVar("FaceUp","Number$0");
            }
        }
        update();
    }
    private void update() {
        String tally="精灵 "+counts[0]+"/3 · 矮人 "+counts[1]+"/7 · 人类 "+counts[2]+"/9";
        for(Card c:boards) c.setOverlayText((tempted.contains(c)?"已受诱惑 · ":"")+tally);
    }
}
