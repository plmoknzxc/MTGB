#if UNITY_EDITOR
using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using UnityEditor;
using UnityEngine;

public static class OnlineAuthorityValidation
{
    private static OnlineMatchSession session;
    private static double deadline;
    private static bool answered;
    public static bool IsRunning => session != null;
    public static string LastResult { get; private set; }

    [MenuItem("MTGB/验证/联机/权威与权限")]
    public static void Run()
    {
        if (IsRunning) throw new InvalidOperationException("Authority validation is running.");
        LastResult = "RUNNING";
        try
        {
            var cache = typeof(OnlineMatchService).GetField("saPrintings", BindingFlags.Static | BindingFlags.NonPublic);
            var previous = cache.GetValue(null);
            var watch = Stopwatch.StartNew();
            var local = OnlineContentManifest.Build();
            watch.Stop();
            // A client may use a different engine/catalog or only have display data.
            // Older diagnostic fields are deliberately different and must not gate admission.
            var remote = JsonUtility.FromJson<OnlineContentManifest>(
                "{\"protocolVersion\":" + OnlineProtocol.Version + ",\"gameVersion\":\"different-release\","
                + "\"forgeProtocol\":999,\"forgeRevision\":\"other-engine\",\"forgeRuntimeHash\":\"other-resources\","
                + "\"cardDataHash\":\"other-catalog\",\"contentHash\":\"other-content\"}");
            Require(local.IsCompatibleWith(remote, out _) && remote.IsCompatibleWith(local, out _),
                "Compatible protocol rejected because of local resources or release label.");
            remote.protocolVersion++;
            Require(!local.IsCompatibleWith(remote, out _), "Incompatible protocol accepted.");
            remote.protocolVersion = 0;
            Require(!local.IsCompatibleWith(remote, out _), "Missing protocol accepted.");
            Require(!local.IsCompatibleWith(null, out _), "Missing handshake accepted.");
            Require(ReferenceEquals(previous, cache.GetValue(null)), "Handshake loaded the battle index.");
            ValidateLaunchConfiguration();

            var deck = DeckRepository.CreateDefaultDeck(CardDatabaseRepository.LoadAll());
            ValidateServerDecks(deck);
            Require(ReferenceEquals(previous, cache.GetValue(null)), "Deck checks loaded the battle index.");
            session = new OnlineMatchSession(Guid.NewGuid().ToString("N"), deck, deck, 42);
            Require(session.IsSa, "Incorrect duel worker.");
            answered = false;
            deadline = EditorApplication.timeSinceStartup + 60;
            EditorApplication.update += Tick;
            UnityEngine.Debug.Log($"Online authority: handshake {watch.Elapsed.TotalMilliseconds:F2} ms; compatibility, launch and server deck checks passed.");
        }
        catch (Exception error) { Finish(error); throw; }
    }

    private static void ValidateLaunchConfiguration()
    {
        foreach (var target in new[] { RuntimePlatform.LinuxServer, RuntimePlatform.LinuxPlayer, RuntimePlatform.LinuxEditor })
            Require(SaRuntimeFiles.WorkerName(target) == "mtgb-sa" &&
                SaRuntimeFiles.WorkerName(target) == SaRuntimeFiles.WorkerName(true), "Wrong Linux worker for " + target);
        foreach (var target in new[] { RuntimePlatform.WindowsServer, RuntimePlatform.WindowsPlayer, RuntimePlatform.WindowsEditor })
            Require(SaRuntimeFiles.WorkerName(target) == "mtgb-sa.exe" &&
                SaRuntimeFiles.WorkerName(target) == SaRuntimeFiles.WorkerName(false), "Wrong Windows worker for " + target);
        string root = Path.Combine(Application.temporaryCachePath, "sa-authority-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(root);
        string worker = Path.Combine(root, "fixture.bin");
        string table = Path.Combine(root, SaRuntimeFiles.Table);
        try
        {
            // This descriptor is never launched. Check both digests independently.
            const string rows = "10E/1\tAncestor's Chosen\n";
            string Digest(string text)
            {
                using var hash = System.Security.Cryptography.SHA256.Create();
                return BitConverter.ToString(hash.ComputeHash(System.Text.Encoding.UTF8.GetBytes(text))).Replace("-", "");
            }
            void WriteTable(string protocol, string body) => File.WriteAllText(table,
                protocol + "\t" + Digest("fixture") + "\t" + Digest(body) + "\n" + body);
            WriteTable(SaRuntimeFiles.Protocol, rows);
            Reject(() => SaRuntimeFiles.ReadVerified(worker, out _), "Missing worker accepted.");
            File.WriteAllText(worker, "fixture");
            Require(SaRuntimeFiles.ReadVerified(worker, out var digest).SetEquals(new[] { "10E/1" }) &&
                    digest == Digest("fixture"), "Normal pair refused.");
            File.AppendAllText(table, rows);
            Reject(() => SaRuntimeFiles.ReadVerified(worker, out _), "Modified table accepted.");
            const string mixed = "SET/1\t中文名\nSET/1a\tÉlan\nSET/1A\tLast";
            WriteTable(SaRuntimeFiles.Protocol, mixed);
            string crlf = File.ReadAllText(table).Replace("\n", "\r\n");
            File.WriteAllText(table, crlf, new System.Text.UTF8Encoding(true));
            Require(SaRuntimeFiles.ReadVerified(worker, out _).SetEquals(new[] { "SET/1", "SET/1a", "SET/1A" }),
                "BOM, CRLF, non-ASCII, case-sensitive key or unterminated last row changed.");
            File.WriteAllText(table, crlf, System.Text.Encoding.Unicode);
            Require(SaRuntimeFiles.ReadVerified(worker, out _).SetEquals(new[] { "SET/1", "SET/1a", "SET/1A" }),
                "Legacy BOM detection changed the printing keys.");
            foreach (string malformed in new[] { "", "\n", "\tname\n", "SET/1\t", "SET/1\n", rows + "\n" })
            {
                WriteTable(SaRuntimeFiles.Protocol, malformed);
                Reject(() => SaRuntimeFiles.ReadVerified(worker, out _), "Malformed printing accepted.");
            }
            WriteTable(SaRuntimeFiles.Protocol, rows + rows);
            Reject(() => SaRuntimeFiles.ReadVerified(worker, out _), "Duplicate printing accepted.");
            WriteTable("SA0", rows);
            Reject(() => SaRuntimeFiles.ReadVerified(worker, out _), "Wrong protocol accepted.");
            WriteTable(SaRuntimeFiles.Protocol, rows);
            File.WriteAllText(worker, "changed");
            Reject(() => SaRuntimeFiles.ReadVerified(worker, out _), "Changed worker accepted.");
        }
        finally
        {
            File.Delete(table);
            File.Delete(worker);
            Directory.Delete(root);
        }
    }

    private static void ValidateServerDecks(DeckDefinition deck)
    {
        var owner = new GameObject("OnlineAuthorityValidation");
        owner.SetActive(false); // Do not register a singleton or open a network connection.
        var service = owner.AddComponent<OnlineMatchService>();
        var validate = typeof(OnlineMatchService).GetMethod("ValidateDeck", BindingFlags.Instance | BindingFlags.NonPublic);
        try
        {
            bool Accepted(DeckDefinition candidate)
            {
                var args = new object[] { candidate, new OnlineRoomConfig(), null, null };
                return (bool)validate.Invoke(service, args);
            }
            Require(Accepted(deck), "Server rejected the valid fixture deck.");
            var ante = new OnlineRoomConfig { formatId = "none", allowCustomContent = true,
                useAnte = true, minimumMainDeckSize = 1, bestOf = 1 };
            var small = new DeckDefinition { format = "none", cards = {
                new DeckEntry { setCode = "10E", collectorNumber = "364", count = 7 } } };
            bool ValidAnte(int count)
            {
                small.cards[0].count = count;
                return (bool)validate.Invoke(service, new object[] { small, ante, null, null });
            }
            Require(!ValidAnte(7) && ValidAnte(8), "An ante must leave seven cards.");
            ante.bestOf = 3;
            Require(!ValidAnte(8) && ValidAnte(9), "BO3 must survive losing the first ante.");
            ante.bestOf = 5;
            Require(!ValidAnte(9) && ValidAnte(10), "BO5 must survive losing the first two antes.");
            small.cards[0].count = 8;
            typeof(OnlineRoomConfig).GetField("authorizedSeriesPool", BindingFlags.Instance | BindingFlags.NonPublic)
                .SetValue(ante, JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(small)));
            Require(ValidAnte(8) && !ValidAnte(7), "Invalid between-game ante pool.");
            var unknown = JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(deck));
            unknown.cards[0].setCode = "UNKNOWN";
            unknown.cards[0].collectorNumber = "999999";
            Require(!Accepted(unknown), "Server accepted a printing absent from its own catalog.");
            var excessive = JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(deck));
            var spell = excessive.cards.Find(entry => entry.count == 4);
            Require(spell != null, "Fixture needs a four-copy spell.");
            spell.count = 5;
            Require(!Accepted(excessive), "Server accepted an illegal fifth copy.");
        }
        finally { UnityEngine.Object.DestroyImmediate(owner); }
    }

    private static void Tick()
    {
        try
        {
            Require(EditorApplication.timeSinceStartup < deadline, "Authority session timed out.");
            session.Poll();
            Require(session.Failure == null, session.Failure);
            if (session.GetView(1).outcome.isFinished)
            {
                Require(answered && session.GetView(1).outcome.winnerPlayerId == 2, "Incorrect authority result.");
                Finish(null);
                return;
            }
            if (answered) return;
            for (int seat = 1; seat <= 2; seat++)
            {
                var view = session.GetView(seat);
                if (!view.forge.awaitingInput) continue;
                var opponent = session.GetView(3 - seat);
                Require(!opponent.forge.awaitingInput && (opponent.forge.request?.requestId ?? 0) == 0, "Private request leaked.");
                foreach (var player in view.forge.players)
                    if (player.seat != seat) Require(player.hand.Length == 0, "Opponent hand leaked.");
                var request = view.forge.request;
                var action = new GameAction { type = GameActionType.ConfirmChoice, playerId = 3 - seat,
                    sourceObjectId = request.requestId, optionId = 0 };
                Require(!session.ApplyAction(action).accepted, "Wrong seat answered authority input.");
                action.playerId = seat;
                action.optionId = request.options.Length;
                Require(!session.ApplyAction(action).accepted, "Out-of-range response accepted.");
                action.optionId = 0;
                Require(session.ApplyAction(action).accepted, "Valid response rejected.");
                Require(!session.ApplyAction(action).accepted, "Duplicate response accepted.");
                Require(session.ApplyAction(new GameAction { type = GameActionType.Concede, playerId = 1 }).accepted,
                    "Concession rejected.");
                answered = true;
                return;
            }
        }
        catch (Exception error) { Finish(error); UnityEngine.Debug.LogException(error); }
    }

    private static void Finish(Exception error)
    {
        EditorApplication.update -= Tick;
        session?.Dispose();
        session = null;
        LastResult = error?.ToString() ?? "PASS protocol admission without battle index, SA worker hashes, deck validation, private views, rejection and concession.";
        if (error == null) UnityEngine.Debug.Log(LastResult);
    }

    private static void Reject(Action action, string message)
    {
        try { action(); }
        catch (InvalidDataException) { return; }
        catch (FileNotFoundException) { return; }
        throw new InvalidOperationException(message);
    }

    private static void Require(bool valid, string message)
    {
        if (!valid) throw new InvalidOperationException(message);
    }
}
#endif
