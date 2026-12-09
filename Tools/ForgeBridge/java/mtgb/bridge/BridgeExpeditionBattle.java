package mtgb.bridge;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import forge.StaticData;
import forge.card.CardEdition;
import forge.card.CardRarity;
import forge.card.CardRules;
import forge.deck.Deck;
import forge.deck.DeckSection;
import forge.game.GameRules;
import forge.game.GameType;
import forge.game.player.RegisteredPlayer;
import forge.item.IPaperCard;
import forge.item.PaperCard;
import forge.localinstance.properties.ForgeConstants;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.List;

/** Applies the opening supplied by MTGB. The caller owns campaign progress. */
final class BridgeExpeditionBattle {
    private final JsonObject spec;
    private EnumSet<GameType> variants;

    BridgeExpeditionBattle(JsonObject spec) {
        this.spec = spec;
    }

    List<RegisteredPlayer> players() {
        variants = EnumSet.of(GameType.Commander);
        String plane = string(spec, "plane");
        List<PaperCard> planes = new ArrayList<>();
        boolean withPlane = plane != null && !plane.isBlank();
        if (withPlane) {
            variants.add(GameType.Planechase);
            var card = StaticData.instance().getVariantCards().getCard(plane);
            if (card == null) throw new IllegalArgumentException("Unknown expedition plane: " + plane);
            planes.add(card);
        }
        var human = player("ownDeck", "ownLife", planes).setPlayer(new ForgeBridge.BridgePlayer(string(spec, "commander")));
        var enemy = player("enemyDeck", "enemyLife", planes).setPlayer(new ForgeBridge.BridgeAiPlayer(string(spec, "opponent")));
        if (spec.has("enemyExtraCards")) {
            enemy.setStartingHand(enemy.getStartingHand() + spec.get("enemyExtraCards").getAsInt());
        }
        if (spec.has("carry") && !spec.getAsJsonArray("carry").isEmpty()) {
            List<IPaperCard> carry = new ArrayList<>();
            carry.add(ruleCard("rogue_carry_card_enabler.txt"));
            for (JsonElement element : spec.getAsJsonArray("carry")) {
                var entry = element.getAsJsonObject();
                String script = string(entry, "script");
                carry.add(script == null || script.isBlank() ? resolve(entry) : ruleCard(script));
            }
            human.addExtraCardsInCommandZone(carry);
        }
        if (spec.has("traits")) {
            List<IPaperCard> traits = new ArrayList<>();
            for (JsonElement effect : spec.getAsJsonArray("traits")) traits.add(ruleCard(effect.getAsString()));
            human.addExtraCardsInCommandZone(traits);
        }
        return List.of(human, enemy);
    }

    GameRules rules() {
        var rules = new GameRules(GameType.Constructed);
        rules.setAppliedVariants(variants);
        return rules;
    }

    private RegisteredPlayer player(String deckKey, String lifeKey, List<PaperCard> planes) {
        var deck = new Deck(deckKey);
        for (JsonElement element : spec.getAsJsonObject(deckKey).getAsJsonArray("sections")) {
            var section = element.getAsJsonObject();
            var type = DeckSection.smartValueOf(string(section, "name"));
            if (type == null || type == DeckSection.Planes) continue;
            var pool = deck.getOrCreate(type);
            for (JsonElement entry : section.getAsJsonArray("cards")) {
                var card = entry.getAsJsonObject();
                pool.add(resolve(card), card.get("count").getAsInt());
            }
        }
        var player = RegisteredPlayer.forVariants(2, variants, deck, null, false, planes, null);
        player.setStartingLife(spec.get(lifeKey).getAsInt());
        return player;
    }

    private static PaperCard ruleCard(String filename) {
        if (!filename.matches("rogue_[a-z0-9_]+\\.txt"))
            throw new IllegalArgumentException("Invalid expedition rule reference");
        try {
            var path = Path.of(ForgeConstants.RES_DIR, "rogue", "cards", filename);
            var rules = new CardRules.Reader().readCard(Files.readAllLines(path), filename.substring(0, filename.length() - 4));
            rules.setCustom();
            var card = new PaperCard(rules, CardEdition.UNKNOWN_CODE, CardRarity.Special);
            StaticData.instance().getVariantCards().addCard(card);
            return card;
        } catch (IOException error) {
            throw new IllegalArgumentException("Missing expedition rule: " + filename, error);
        }
    }

    private static PaperCard resolve(JsonObject card) {
        return resolve(string(card, "name"), string(card, "edition"), string(card, "collector"),
            card.has("art") ? card.get("art").getAsInt() : 0, card.has("foil") && card.get("foil").getAsBoolean());
    }

    private static PaperCard resolve(String name, String edition, String collector, int art, boolean foil) {
        var data = StaticData.instance();
        var card = data.getOrLoadCommonCard(name, edition == null || edition.isBlank() ? null : edition, art, foil);
        if (collector != null && !collector.isBlank() && edition != null && !edition.isBlank()) {
            var exact = data.getCommonCards().getCard(name, edition, collector);
            if (exact != null) card = foil ? exact.getFoiled() : exact;
        }
        if (card == null) {
            // Printed alternate names are stored in edition entries rather than script filenames.
            var printing = edition == null ? null : data.getEditions().get(edition);
            if (printing != null) {
                for (var entry : printing.getAllCardsInSet()) {
                    if (name.equalsIgnoreCase(entry.getFlavorName())) {
                        card = collector != null && !collector.isBlank()
                            ? exactAlias(data, entry.name(), edition, collector, foil)
                            : data.getOrLoadCommonCard(entry.name(), edition, art, foil);
                        if (card != null) break;
                    }
                }
            }
        }
        if (card == null) card = data.getOrLoadCommonCard(name, null, 0, foil);
        if (card == null) throw new IllegalArgumentException("Unknown expedition card: " + name);
        return card;
    }

    private static PaperCard exactAlias(StaticData data, String name, String edition, String collector, boolean foil) {
        data.attemptToLoadCard(name);
        var card = data.getCommonCards().getCard(name, edition, collector);
        return card == null || !foil ? card : card.getFoiled();
    }

    private static String string(JsonObject object, String field) {
        return object.has(field) && !object.get(field).isJsonNull() ? object.get(field).getAsString() : null;
    }
}

