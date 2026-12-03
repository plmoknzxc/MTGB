package mtgb.bridge;

import forge.StaticData;
import java.util.List;

/** Supply a known starting board, then hand all actions to the normal match loop. */
public final class ResolutionFixture {
    public static void main(String[] args) throws Exception {
        ForgeBridge.run(args, () -> {
            var players = ForgeBridge.game.getRegisteredPlayers();
            var positions = ForgeBridge.config.getAsJsonArray("positions");
            for (int i = 0; i < players.size(); i++) {
                StateBranchFixture.setup(players.get(i), positions.get(i).getAsJsonObject());
            }
            ForgeBridge.game.getAction().checkStaticAbilities();
        }, players -> {
            if (ForgeBridge.config.has("fixturePlane")) {
                var name = ForgeBridge.config.get("fixturePlane").getAsString();
                players.get(0).setPlanes(List.of(StaticData.instance().getVariantCards().getCard(name)));
            }
        });
    }
}
