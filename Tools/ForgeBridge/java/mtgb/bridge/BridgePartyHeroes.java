// SPDX-License-Identifier: GPL-3.0-or-later
package mtgb.bridge;

import forge.game.Game;
import forge.game.ability.AbilityFactory;
import forge.game.ability.effects.RollDiceEffect;
import forge.game.card.Card;
import forge.game.player.Player;
import forge.game.spellability.SpellAbility;
import forge.game.zone.ZoneType;
import java.util.*;
import static mtgb.bridge.BridgeCommanderEvent.*;

final class BridgePartyHeroes {
    static final String ID="final-fantasy-quests", NAME="英雄任务";
    private static final String[] QUESTS={"战斗入门 · 本回合有对手受到战斗伤害","学习魔法 · 本回合你已施放至少两个咒语","扩充队伍 · 操控至少四个生物","探索世界 · 操控至少六个地","打倒最终首领 · 操控一个本回合对玩家造成过战斗伤害的英雄"};
    private static final String[] REWARDS={"金币 · 珍宝","基萨尔野菜 · 食品","经验值 · +1/+1指示物","眼药 · 占卜2","重要道具 · 抓一张牌","凤凰尾巴 · 回收生物牌"};

    void start(Game game) {
        for(Player p:game.getPlayers()) {
            Card c=effect(p,NAME,"{2}：若你未操控英雄衍生物，派出一个1/1无色英雄。只能于法术时机起动，每回合限一次。\n在你的结束步骤开始时，若你操控英雄，可以依序完成下一项符合的任务，掷一颗六面骰领取奖励。完成第五项便获胜。\n"+String.join("\n",QUESTS)+"\n骰点1至6："+String.join("；",REWARDS),false);
            c.addSpellAbility(AbilityFactory.getAbility("AB$ Token | Cost$ 2 | TokenScript$ c_1_1_hero | ConditionPresent$ Hero.token+YouCtrl | ConditionCompare$ EQ0 | ActivationLimit$ 1 | SorcerySpeed$ True | ActivationZone$ Command | SpellDescription$ 招募一个1/1无色英雄衍生物。",c));
            int[] done={0};
            c.setOverlayText("任务 0/5 · "+QUESTS[0]);
            trigger(c,"Phase | Phase$ End of Turn | ValidPlayer$ You | IsPresent$ Hero.YouCtrl","检查下一项英雄任务",sa->{
                int step=done[0];
                if(step>=5 || p.getCreaturesInPlay().stream().noneMatch(x->x.getType().hasSubtype("Hero")) || !meets(p,c,sa,step))return;
                if(!BridgePartyPizza.confirm(p,sa,"完成任务「"+QUESTS[step]+"」并领取奖励？"))return;
                done[0]++;
                int die=RollDiceEffect.rollDiceForPlayer(sa,p,1,6);
                if(die>=1 && die<=6)reward(p,c,sa,die);
                c.setOverlayText("任务 "+done[0]+"/5"+(done[0]<5?" · "+QUESTS[done[0]]:" · 已完成")+"\n上次奖励 · "+die+(die>=1 && die<=6?" · "+REWARDS[die-1]:""));
                if(done[0]==5)resolve(c,"DB$ WinsGame | Defined$ You",p);
            });
            game.getAction().moveToCommand(c,null);
        }
    }
    private boolean meets(Player p,Card board,SpellAbility sa,int step) {
        return switch(step) {
            case 0 -> !p.getGame().getDamageDoneThisTurn(true,true,null,"Opponent",board,p,sa).isEmpty();
            case 1 -> p.getSpellsCastThisTurn()>=2;
            case 2 -> p.getCreaturesInPlay().size()>=4;
            case 3 -> p.getCardsIn(ZoneType.Battlefield).stream().filter(Card::isLand).count()>=6;
            case 4 -> p.getCreaturesInPlay().stream().anyMatch(c->c.getType().hasSubtype("Hero") && c.getDamageHistory().getDamageDoneThisTurn(true,true,null,"Player",board,p,sa)>0);
            default -> false;
        };
    }
    private void reward(Player p, Card c,SpellAbility sa,int die) {
        switch(die) {
            case 1 -> resolve(c,"DB$ Token | TokenScript$ c_a_treasure_sac",p);
            case 2 -> resolve(c,"DB$ Token | TokenScript$ c_a_food_sac",p);
            case 3 -> BridgePartyChoices.choosePermanent(c,sa,p.getCreaturesInPlay(),"选择获得指示物的生物","DB$ PutCounter | Defined$ Remembered | CounterType$ P1P1 | CounterNum$ 1");
            case 4 -> resolve(c,"DB$ Scry | ScryNum$ 2",p);
            case 5 -> resolve(c,"DB$ Draw | Defined$ You | NumCards$ 1",p);
            case 6 -> BridgePartyChoices.choosePermanent(c,sa,p.getCardsIn(ZoneType.Graveyard).stream().filter(Card::isCreature).toList(),"选择回到手上的生物牌","DB$ ChangeZone | Defined$ Remembered | Origin$ Graveyard | Destination$ Hand");
        }
    }
}
