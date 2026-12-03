// SPDX-License-Identifier: GPL-3.0-or-later
package mtgb.bridge;

import forge.game.Game;
import forge.game.ability.AbilityFactory;
import forge.game.ability.AbilityKey;
import forge.game.card.Card;
import forge.game.player.Player;
import forge.game.spellability.SpellAbility;
import java.util.*;
import static mtgb.bridge.BridgeCommanderEvent.*;

final class BridgePartyFrontier {
    static final String ID="thunder-junction-bounties", NAME="光雷驿悬赏";
    private static final String[] PLACES={"银行","邮局","驻军营地","杂货店","酒馆"};
    private static final String[] REWARDS={"每枚派出一个已横置的珍宝","每两枚抓一张牌","每枚派出一个1/1红色佣兵","在所选生物上放置等量+1/+1指示物","重置至多等量的目标永久物"};
    private final int[] bounty=new int[PLACES.length];
    private final Map<Player,Card> boards=new LinkedHashMap<>();
    private final Map<Player,Integer> wanted=new HashMap<>(), robbedTurn=new HashMap<>();

    private Game game;
    void start(Game game) {
        this.game=game;
        game.subscribeToEvents(this);
        for(Player p:game.getPlayers()) {
            Card board=effect(p,NAME,"结束步骤开始时，把两枚赏金指示物分配到地点。守法市民每回合限一次，于法术时机抢劫一个地点并拿走全部赏金。逃犯可于法术时机支付{X}移去自己身上的X枚赏金。守法市民的一个或更多生物对逃犯造成战斗伤害时，市民抓一张牌，逃犯每枚赏金失去1点生命并清空赏金。",false);
            boards.put(p,board);
            trigger(board,"Phase | Phase$ End of Turn | ValidPlayer$ You","分配两枚赏金",sa->{
                for(int i=0;i<2;i++) {
                    String[] choices=new String[PLACES.length];
                    for(int j=0;j<choices.length;j++) choices[j]=PLACES[j]+" · "+bounty[j]+" · "+REWARDS[j];
                    bounty[BridgePartyChoices.pick(board,sa,"放置第"+(i+1)+"枚赏金",choices)]++;
                    refresh();
                }
            });
            for(int i=0;i<PLACES.length;i++) addRobbery(board,p,i);
            board.setSVar("X","Count$xPaid");
            var pay=AbilityFactory.getAbility("AB$ Draw | Cost$ X | ActivationZone$ Command | SorcerySpeed$ True | SpellDescription$ 支付{X}，移去自己身上的X枚赏金。",board);
            BridgePartyChoices.action(board,pay,()->amount(p)>0,sa->{
                wanted.put(p,Math.max(0,amount(p)-sa.getXManaCostPaid()));
                refresh();
            });
            trigger(board,"DamageDoneOnce | ValidSource$ Creature.YouCtrl | ValidTarget$ Player.IsRemembered | CombatDamage$ True","领取逃犯赏金",sa->{
                if (!(sa.getTriggeringObject(AbilityKey.Target) instanceof Player fugitive)) return;
                int n=amount(fugitive);
                resolve(board,"DB$ Draw | Defined$ You | NumCards$ 1",p);
                if(n>0)BridgePartyChoices.loseLife(board,fugitive,n);
                wanted.put(fugitive,0); refresh();
            });
            game.getAction().moveToCommand(board,null);
        }
        refresh();
    }
    // At this point Forge has accepted the activation and put the actual ability on the stack.
    @com.google.common.eventbus.Subscribe public void activated(forge.game.event.GameEventSpellAbilityCast event) {
        for(var item:game.getStack()) {
            if(item.getId()!=event.si().getId())continue;
            SpellAbility sa=item.getSpellAbility();
            if(sa.isCopied() || !sa.hasParam("RobLocale"))return;
            Player p=sa.getActivatingPlayer();
            if(boards.get(p)!=sa.getHostCard())return;
            int i=Integer.parseInt(sa.getParam("RobLocale"));
            int n=bounty[i]; bounty[i]=0;
            sa.setSVar("RobbedAmount",Integer.toString(n));
            wanted.put(p,n);robbedTurn.put(p,game.getPhaseHandler().getTurn());refresh();
            return;
        }
    }
    private int amount(Player p){return wanted.getOrDefault(p,0);}
    private void addRobbery(Card board,Player p,int i) {
        String tgt=i==4?" | ValidTgts$ Permanent | TargetMin$ 0 | TargetMax$ SaloonBounty":"";
        var base=AbilityFactory.getAbility("AB$ Draw | Cost$ 0 | ActivationZone$ Command | SorcerySpeed$ True | RobLocale$ "+i+tgt+" | SpellDescription$ 抢劫"+PLACES[i]+"："+REWARDS[i]+"。",board);
        BridgePartyChoices.action(board,base,()->amount(p)==0 && robbedTurn.getOrDefault(p,-1)!=p.getGame().getPhaseHandler().getTurn(),sa->{
            int n=Integer.parseInt(sa.getSVar("RobbedAmount").isEmpty()?"0":sa.getSVar("RobbedAmount"));
            if(n<=0)return;
            switch(i) {
                case 0 -> resolve(board,"DB$ Token | TokenScript$ c_a_treasure_sac | TokenTapped$ True | TokenAmount$ "+n,p);
                case 1 -> { if(n>=2)resolve(board,"DB$ Draw | Defined$ You | NumCards$ "+(n/2),p); }
                case 2 -> resolve(board,"DB$ Token | TokenScript$ r_1_1_mercenary | TokenAmount$ "+n,p);
                case 3 -> BridgePartyChoices.choosePermanent(board,sa,p.getGame().getCardsIn(forge.game.zone.ZoneType.Battlefield).stream().filter(Card::isCreature).toList(),"选择获得指示物的生物","DB$ PutCounter | Defined$ Remembered | CounterType$ P1P1 | CounterNum$ "+n);
                case 4 -> {for(Card c:sa.getTargets().getTargetCards()) c.untap();}
            }
        });
    }
    private void refresh(){
        var places=new StringJoiner("　");
        for(int i=0;i<PLACES.length;i++)places.add(PLACES[i]+" "+bounty[i]);
        boards.forEach((p,c)->{
            c.setOverlayText((amount(p)>0?"逃犯 · 赏金 "+amount(p):"守法市民")+"\n"+places);
            c.clearRemembered();
            if(amount(p)==0) for(Player other:boards.keySet())if(amount(other)>0)c.addRemembered(other);
            c.setSVar("SaloonBounty","Number$"+bounty[4]);
        });
    }
}
