using System;
using System.Reflection;

// Pure editor/registration checks. Engine identity and in-game effects have
// separate assertions in the bridge. This never writes to the user's decks.
public static class CommanderColorValidation
{
    public static string Run()
    {
        int checks = 0;
        void Check(bool result, string what)
        {
            if (!result) throw new InvalidOperationException("Commander colors: " + what);
            ++checks;
        }
        CardDefinition Card(string key) => new CardDefinition
        {
            setCode = key.Split('/')[0], collectorNumberText = key.Split('/')[1],
            cardName = DeckCommanderColors.Name(key) ?? key
        };
        bool Select(DeckDefinition deck, string key, char color = '-') =>
            DeckCommander.Select(deck, Card(key), new[] { key }, deck.commanders.Count > 0, new[] { key }, false, color);
        var reader = typeof(DeckRepository).GetMethod("LoadLineDeck", BindingFlags.Static | BindingFlags.NonPublic);
        var clone = typeof(MainMenuController).GetMethod("CloneDeck", BindingFlags.Static | BindingFlags.NonPublic);
        foreach (string key in new[] { "CMR/1", "CMR/546", "CMM/1", "CLB/1", "WHO/9", "WHO/332", "WHO/614", "WHO/923" })
        {
            var deck = new DeckDefinition { format = "commander" };
            Check(Select(deck,key), key);
            Check(!OnlineMessageGuard.ValidateDeckShape(deck,out _), key + " missing color");
            for (int i = 0; i < 5; ++i)
            {
                char color = "WUBRG"[i];
                DeckCommanderColors.Set(deck, 0, color);
                Check(DeckCommanderColors.Mask(deck) == (1 << i) && OnlineMessageGuard.ValidateDeckShape(deck,out _), key + color);
            }
            string data = DeckRepository.SerializeLineDeck(deck);
            var loaded = (DeckDefinition)reader.Invoke(null,new object[]{"proof.mdk", data});
            Check(loaded.commanderColors == "G" && DeckCommanderColors.Valid(loaded,out _), key + " load");
            var copy = (DeckDefinition)clone.Invoke(null,new object[]{loaded});
            Check(copy.commanderColors == "G", key + " clone");
            var imported = new DeckTextExchange(new[] {Card(key)}).Import(data);
            Check(imported.Success && imported.Deck.commanderColors == "G", key + " native exchange");
            foreach (string bad in new[] { "C", "?", "g", "-", "GU", "W-" })
            {
                deck.commanderColors = bad;
                Check(!OnlineMessageGuard.ValidateDeckShape(deck,out _), key + " accepted invalid " + bad);
            }
        }
        var pair = new DeckDefinition { format = "commander" };
        Check(Select(pair,"CMR/197") && pair.commanderColors=="" && OnlineMessageGuard.ValidateDeckShape(pair,out _), "ordinary");
        Check(Select(pair,"CMR/1",'U') && pair.commanderColors=="-U", "second");
        pair.commanderColors = "RU";
        Check(!OnlineMessageGuard.ValidateDeckShape(pair,out _),"extra color on ordinary partner");
        pair.commanderColors = "-U";
        DeckCommander.MoveToMain(pair,pair.commanders[0]);
        Check(pair.commanderColors=="U" && DeckCommanderColors.Mask(pair)==2,"remove first partner");
        Check(Select(pair,"CMR/197") && pair.commanderColors=="U-","first");
        DeckCommander.Remove(pair,pair.commanders[0]);
        Check(pair.commanderColors=="" && DeckCommanderColors.Mask(pair)==0 && OnlineMessageGuard.ValidateDeckShape(pair,out _), "remove special");
        return checks + " commander color checks passed";
    }
}
