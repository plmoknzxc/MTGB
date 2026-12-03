// SPDX-License-Identifier: GPL-3.0-or-later
package mtgb.bridge;

import forge.ai.PlayerControllerAi;
import forge.game.ability.AbilityFactory;
import forge.game.ability.AbilityUtils;
import forge.game.card.Card;
import forge.game.player.Player;
import forge.game.spellability.SpellAbility;
import forge.util.MyRandom;
import java.util.*;

final class BridgePartyChoices {
    private BridgePartyChoices() {}
    static int pick(Card guide, SpellAbility cause, String prompt, String... labels) {
        Player p = guide.getController();
        if (p.getController() instanceof PlayerControllerAi) return MyRandom.getRandom().nextInt(labels.length);
        List<SpellAbility> choices = new ArrayList<>();
        for (String label : labels) {
            SpellAbility option = new SpellAbility.EmptySa(guide);
            option.setDescription(label);
            choices.add(option);
        }
        var selected = p.getController().chooseSpellAbilitiesForEffect(choices,cause,prompt,1,Map.of());
        return choices.indexOf(selected.get(0));
    }
    static void action(Card host, SpellAbility base, java.util.function.BooleanSupplier allowed, java.util.function.Consumer<SpellAbility> perform) {
        var action = new forge.game.ability.AbilityApiBased(base.getApi(),host,base.getPayCosts(),base.getTargetRestrictions(),base.getMapParams()) {
            @Override public boolean canPlay() { return allowed.getAsBoolean() && super.canPlay(); }
            @Override public void resolve() { perform.accept(this); }
            @Override public String getStackDescription() { return getDescription(); }
        };
        action.setDescription(base.getDescription());
        action.setRestrictions(base.getRestrictions());
        host.addSpellAbility(action);
    }

    static void choosePermanent(Card host, SpellAbility cause, Iterable<Card> candidates, String prompt, String script) {
        var cards=new forge.game.card.CardCollection(candidates);
        if(cards.isEmpty()) return;
        Card chosen=host.getController().getController().chooseSingleEntityForEffect(cards,cause,prompt,Map.of());
        if(chosen==null)return;
        host.addRemembered(chosen);
        try { BridgeCommanderEvent.resolve(host,script,host.getController()); }
        finally { host.removeRemembered(chosen); }
    }
    static void loseLife(Card host, Player player, int amount) {
        BridgeCommanderEvent.resolve(host,"DB$ LoseLife | Defined$ PlayerUID_"+player.getId()+" | LifeAmount$ "+amount,host.getController());
    }
    static void apply(Card host, String script, Player p) {
        SpellAbility a = AbilityFactory.getAbility(script,host);
        a.setActivatingPlayer(p);
        if (a.usesTargeting() && (!p.getController().chooseTargetsFor(a))) return;
        AbilityUtils.resolve(a);
    }
}
