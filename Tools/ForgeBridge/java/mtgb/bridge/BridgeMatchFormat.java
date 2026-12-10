// SPDX-License-Identifier: GPL-3.0-or-later
package mtgb.bridge;

import forge.deck.Deck;
import forge.deck.DeckFormat;
import forge.deck.DeckSection;
import forge.game.GameRules;
import forge.game.GameType;
import forge.game.player.RegisteredPlayer;
import java.util.*;

/** Room-selected match rules. Deck metadata never selects the server's variant. */
final class BridgeMatchFormat {
    static String id() {
        return ForgeBridge.config.has("formatId") ? ForgeBridge.config.get("formatId").getAsString() : "none";
    }
    static boolean enabled(String key) {
        return ForgeBridge.config.has(key) && ForgeBridge.config.get(key).getAsBoolean();
    }
    static Set<GameType> variants() {
        Set<GameType> result = switch (id()) {
            case "commander", "duelcommander" -> EnumSet.of(GameType.Commander);
            case "brawl" -> EnumSet.of(GameType.Brawl);
            default -> EnumSet.noneOf(GameType.class);
        };
        if (enabled("twoHeadedGiant")) result.add(GameType.TwoHeadedGiant);
        if (enabled("planechase")) result.add(GameType.Planechase);
        return result;
    }
    static boolean commanders() { return id().equals("commander") || id().equals("duelcommander") || id().equals("brawl"); }
    static final String OMNISCIENCE = "omniscience-draft";
    static final String EMBLEM = "全知全能徽记";

    static void installDraftEmblems(forge.game.Game game) {
        if (!OMNISCIENCE.equals(id())) return;
        String free = "你可以从手上施放咒语，且不支付其法术力费用。";
        String mana = "加{W}{U}{B}{R}{G}。每回合只能启动一次。";
        String undo = enabled("allowDraftEmblemManaUndo") ? " | MtgbDraftManaUndo$ True" : "";
        for (var player : game.getPlayers()) {
            var card = BridgeCommanderEvent.effect(player, EMBLEM, free + "\n" + mana, true);
            card.addStaticAbility("Mode$ Continuous | EffectZone$ Command | Affected$ Card.nonLand+YouOwn | MayPlay$ True | MayPlayWithoutManaCost$ True | AffectedZone$ Hand | Description$ " + free);
            card.setSVar("AllowFreeCast", "Always");
            card.addSpellAbility(forge.game.ability.AbilityFactory.getAbility(
                "AB$ Mana | Cost$ 0 | ActivationZone$ Command | Produced$ W U B R G | ActivationLimit$ 1" + undo + " | SpellDescription$ " + mana, card));
            game.getAction().moveToCommand(card, null);
        }
    }

    static RegisteredPlayer register(Deck deck) {
        if (!commanders()) {
            if (!deck.getCommanders().isEmpty()) throw new IllegalArgumentException("Room format does not use commanders");
            var player = new RegisteredPlayer(deck);
            if (OMNISCIENCE.equals(id())) player.setStartingHand(3);
            return player;
        }
        String problem=(id().equals("brawl")?DeckFormat.Brawl:DeckFormat.Commander).getDeckConformanceProblem(deck);
        if(problem!=null)throw new IllegalArgumentException("Invalid commander deck: "+problem);
        int side=deck.getOrCreate(DeckSection.Sideboard).countAll();
        if(side>1)throw new IllegalArgumentException("Only a designated companion may be outside the deck");
        return RegisteredPlayer.forVariants(ForgeBridge.config.getAsJsonArray("decks").size(),variants(),deck,null,false,null,null);
    }
    // One curated communal deck is valid for both two- and four-seat tables.
    static List<forge.item.PaperCard> communalPlanes() {
        var data = forge.StaticData.instance();
        List<forge.item.PaperCard> cards = new ArrayList<>();
        for (String name : List.of(
            "Tazeem", "Celestine Reef", "Horizon Boughs",
            "Mirrored Depths", "Tember City", "Academy at Tolaria West",
            "Fields of Summer", "The Fourth Sphere", "Glimmervoid Basin",
            "Goldmeadow", "The Great Forest", "Grixis",
            "The Hippodrome", "Immersturm", "Isle of Vesuva",
            "Izzet Steam Maze", "The Aether Flues", "Krosa",
            "Lethe Lake", "Llanowar", "The Maelstrom",
            "Minamo", "Murasa", "Naar Isle",
            "Naya", "Otaria", "Panopticon",
            "Agyrem", "Pools of Becoming", "Raven's Run",
            "Sanctum of Serra", "Sea of Sand", "Shiv",
            "Skybreen", "Sokenzan", "Stronghold Furnace",
            "Chaotic Aether", "Mutual Epiphany", "Planewide Disaster",
            "Spatial Merging")) {
            data.attemptToLoadCard(name);
            var card = data.getVariantCards().getCard(name);
            if (card == null) throw new IllegalStateException("Missing planar card: " + name);
            cards.add(card);
        }
        return cards;
    }
    static void apply(GameRules rules) {
        rules.setAppliedVariants(variants());
        rules.setSharedPlanarDeck(enabled("planechase"));
        rules.setDuelCommander(id().equals("duelcommander"));
    }
    static int startingLife(int requested) {
        // Local practice explicitly permits a custom life total; online variant rules stay fixed.
        if(ForgeBridge.config.has("localPractice")&&ForgeBridge.config.get("localPractice").getAsBoolean())return requested;
        if(enabled("twoHeadedGiant"))return id().equals("commander") ? 60 : 30;
        if(id().equals("commander"))return 40;
        return commanders() ? (id().equals("brawl")?25:20) : requested;
    }
}
