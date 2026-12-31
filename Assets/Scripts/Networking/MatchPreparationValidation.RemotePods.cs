#if UNITY_EDITOR
using System;
using System.Collections;
using System.IO;
using System.Linq;
using UnityEngine;

public sealed partial class MatchPreparationValidation
{
    // Keep each probe's raw messages across channel changes so the client UI
    // cannot hide a misrouted packet. Send from both sides on the same frame.
    IEnumerator VerifyChatRouting(Probe[] first, Probe[] second, string phase, string stale = null, Probe[] waiting = null)
    {
        yield return new WaitForSecondsRealtime(1f);
        var sides = new[] { first, second, waiting }.Where(g => g != null && g.Length > 0).ToArray();
        string tag = Guid.NewGuid().ToString("N").Substring(0, 8);
        var channels = sides.Select(side => side.First().lobby.chatChannel).ToArray();
        Check(channels.All(c => !string.IsNullOrEmpty(c)) && channels.Distinct().Count() == sides.Length,
            phase + " channel collision");
        for (int i = 0; i < sides.Length; i++) {
            Check(sides[i].All(p => p.lobby.chatChannel == channels[i]), phase + " channel mismatch");
            if (i == 0 && stale != null) {
                Check(stale != channels[i], "swap did not change channel");
                first[0].Send(OnlineProtocol.SendChat, new OnlineChatMessage { channel = stale, body = tag + "旧桌" });
            }
            sides[i][0].Send(OnlineProtocol.SendChat, new OnlineChatMessage {
                channel = channels[i], body = tag + " 同桌 " + i, seat = 123, sender = "伪造", spectator = true
            });
        }
        bool Tagged(OnlineChatMessage m) => m.body.StartsWith(tag, StringComparison.Ordinal);
        yield return Wait(() => sides.All(side => side.All(p => p.chat.Any(Tagged))), 8);
        yield return new WaitForSecondsRealtime(.5f);
        for (int i = 0; i < sides.Length; i++) {
            var author = sides[i][0];
            int seat = author.lobby.tableSeat > 0 ? author.lobby.tableSeat : author.welcome.seat;
            foreach (var peer in sides[i]) {
                var received = peer.chat.Where(Tagged).ToArray();
                Check(received.Length == 1 && received[0].channel == channels[i] &&
                    received[0].body == tag + " 同桌 " + i && !received[0].spectator &&
                    received[0].seat == seat && received[0].sender != "伪造",
                    $"{phase} seat {peer.welcome.seat} got {JsonUtility.ToJson(received.FirstOrDefault())} count {received.Length}");
            }
        }
        ReportPod($"PASS chat {phase} ({string.Join("+", sides.Select(g => g.Length))}), sender and isolation");
    }

    // Exercise the public protocol without reading the server's local room registry.
    public static void RunRemoteCommanderTables(string address, ushort port, int seats)
    {
        if (!CommanderDraft.ValidSeats(seats)) throw new ArgumentOutOfRangeException(nameof(seats));
        if (running || !Application.isPlaying || OnlineMatchService.Instance?.IsOnline == true) return;
        Directory.CreateDirectory(".tools/room-browser");
        var test = new GameObject("Remote commander tables").AddComponent<MatchPreparationValidation>();
        DontDestroyOnLoad(test);
        test.resultPath = $".tools/room-browser/remote-tables-{seats}.txt";
        File.WriteAllText(test.resultPath, $"START {seats} seats");
        running = true;
        test.StartCoroutine(test.Guard(test.RemoteCommanderTables(address, port, seats)));
    }

    IEnumerator RemoteCommanderTables(string address, ushort port, int seats)
    {
        string id = "qa-" + Guid.NewGuid().ToString("N").Substring(0,12);
        var config = new OnlineRoomConfig { formatId = LimitedDraft.Commander, draftSeats = seats,
            requireFullDraft = true, sealedBoosters = new[] { "CMR" } };
        var clients = new Probe[seats];
        string Errors() => string.Join(" ", clients.Where(p => p != null).Select(p => p.error ?? p.rejection ?? p.reason));
        for (int i = 0; i < seats; ++i) {
            var p = clients[i] = Connect("QA " + (i+1), i == 0 ? "create" : "join", config,
                port:port, address:address, roomId:id);
            yield return Wait(() => p.lobby?.pod != null || p.error != null || p.dropped, 25);
            Check(p.lobby?.pod?.seat == i+1 && p.welcome.supportsDraftTables &&
                p.lobby.config.PlayerCapacity == seats && p.lobby.config.requireFullDraft, "join " + i + Errors());
        }
        var host = clients[0];
        yield return Wait(() => host.lobby.players.Count(m => m.connected && !m.isAi) == seats);
        Table(host,"begin");
        for (int pick = 0; pick < 30; ++pick) {
            yield return Wait(() => clients.All(p => p.draft?.hand?.picked?.Length == 2*pick && !p.draft.hand.waiting), 18);
            foreach (var p in clients) {
                var h = p.draft?.hand;
                Check(h != null && h.timed && !h.waiting && h.viewerSeat == p.welcome.seat &&
                    h.required == 2 && h.picked.Length == pick*2, "pick " + pick + Errors());
                p.Send(OnlineProtocol.DraftPick, TakeFirst(h));
            }
        }
        yield return Wait(() => clients.All(p => p.draft.pool?.opened.Length == 60), 20);
        foreach (var p in clients) {
            Check(p.draft.pool?.opened.Length == 60, "pool " + Errors());
            p.Send(OnlineProtocol.SubmitDeck, new OnlineDeckMessage { deck = p.draft.pool.Suggest() });
        }
        bool Registered() => clients.All(p => p.lobby.players.Count(m => m.hasDeck) == seats);
        yield return Wait(Registered, 20);
        Check(Registered(), "registration " + Errors());
        ReportPod("PASS 30 picks, 60 cards each, no AI, registration");
        int split = CommanderDraft.FirstTable(seats);
        var order = host.lobby.pod.order;
        if (split < seats) {
            int a = order[0], b = order[split];
            var target = clients[b-1];
            IEnumerator Chat(string phase, string stale = null) => VerifyChatRouting(
                order.Take(split).Select(s => clients[s-1]).ToArray(),
                order.Skip(split).Select(s => clients[s-1]).ToArray(), phase, stale);
            var before = Chat("commander deck building");
            while (before.MoveNext()) yield return before.Current;
            string previous = target.lobby.chatChannel;
            Table(clients[a-1],"swap",b);
            yield return Wait(() => target.lobby.pod.swapFrom == a);
            Check(target.lobby.pod.swapFrom == a, "missing offer");
            Table(target,"accept",a);
            Table(target,"accept",a);
            order = order.Select(s => s == a ? b : s == b ? a : s).ToArray();
            bool Swapped() => clients.All(p => p.lobby.pod.order.SequenceEqual(order));
            yield return Wait(Swapped);
            Check(Swapped(), "swap " + Errors());
            ReportPod("PASS cross-table swap with duplicate accept");
            var after = Chat("commander swap and stale packet rejection", previous);
            while (after.MoveNext()) yield return after.Current;
        }
        foreach (var p in clients) { Table(p,"ready"); Table(p,"ready"); }
        bool Synced() => clients.All(p => p.view?.matchId != null && p.confirmedMatch == p.view.matchId);
        yield return Wait(() => Synced() || clients.Any(p => p.error != null), 60);
        Check(Synced(), "start " + Errors());
        var groups = clients.GroupBy(p => p.view.matchId).Select(g => g.OrderBy(p => p.lobby.tableSeat).ToArray()).ToArray();
        Check(groups.Length == (split == seats ? 1 : 2), "table count");
        if (groups.Length == 2) {
            var live = VerifyChatRouting(groups[0], groups[1], "commander simultaneous games");
            while (live.MoveNext()) yield return live.Current;
        }
        var ids = new int[seats];
        foreach (var group in groups) {
            var expected = order[0] == group[0].welcome.seat ? order.Take(split) : order.Skip(split);
            Check(group.Select(p => p.welcome.seat).SequenceEqual(expected), "wrong battle roster");
            foreach (var p in group) {
                int s = p.lobby.tableSeat;
                Check(group[s-1] == p && p.view.HasValidHash() && p.view.forge.players.Length == group.Length &&
                    p.view.forge.players.All(m => m.life == 40 && m.hand.Length == (m.seat == s ? 7 : 0)), "privacy");
            }
            ReportPod($"PASS {group.Length} seats, 40 life, hands private");
        }
        yield return new WaitForSecondsRealtime(5);
        foreach (var group in groups) {
            int last = group.Length;
            bool Played() => group.All(p => p.view.forge.players.Single(m => m.seat == last).battlefield.Any(c => c.land));
            double until = Time.realtimeSinceStartupAsDouble + 105;
            var seen = new long?[last];
            while (!Played() && Time.realtimeSinceStartupAsDouble < until) {
                foreach (var p in group) {
                    Check(p.error == null && p.rejection == null && !p.dropped, "action " + Errors());
                    var v = p.view.forge;
                    var r = v.request;
                    int s = p.lobby.tableSeat;
                    if (!v.awaitingInput || r == null || seen[s-1] == r.requestId) continue;
                    Check(r.seat == s && v.players.All(m => m.seat == s || m.hand.Length == 0), "private decision");
                    seen[s-1] = r.requestId;
                    int Find(string key) => Array.FindIndex(r.options,o => !o.disabled && o.id == key);
                    int choice = Find(r.kind == "InputMulligan" ? "keep" : "ok");
                    if (r.kind == "InputPassPriority" && v.phase == "MAIN1" && v.turnSeat == s && s == last) {
                        var land = v.players.Single(m => m.seat == s).hand.FirstOrDefault(c => c.land && Find("card:"+c.id) >= 0);
                        if (land != null) choice = Find("card:"+land.id);
                    }
                    if (choice < 0) choice = Array.FindIndex(r.options,o => !o.disabled && !o.selected &&
                        o.id is not ("cancel" or "back" or "undo"));
                    Check(choice >= 0, "no option " + r.kind);
                    p.Send(OnlineProtocol.SubmitAction, new OnlineActionMessage { matchId = p.view.matchId,
                        requestId = ++ids[p.welcome.seat-1], action = new GameAction { type = GameActionType.ConfirmChoice,
                        playerId = s, sourceObjectId = r.requestId, optionId = choice } });
                }
                yield return new WaitForSecondsRealtime(.11f);
            }
            Check(Played(), $"seat {last} did not play a land, actions {string.Join(",",ids)} " + Errors());
            ReportPod($"PASS seat {last} played a land, all {last} views agree, actions {string.Join(",",ids)}");
        }
        foreach (var group in groups) foreach (var p in group.Take(group.Length-1))
            p.Send(OnlineProtocol.SubmitAction, new OnlineActionMessage { matchId = p.view.matchId,
                requestId = ++ids[p.welcome.seat-1], action = new GameAction { type = GameActionType.Concede, playerId = p.lobby.tableSeat } });
        yield return Wait(() => clients.All(p => p.ended != null), 45);
        Check(groups.All(g => g.All(p => p.ended?.winnerSeat == g.Length && !p.ended.aborted)), "result " + Errors());
        foreach (var p in clients) p.Send<object>(OnlineProtocol.LeaveReview,null);
        bool Back() => groups.All(g => g.All(p => p.lobby.pod?.history?.SingleOrDefault()?.opponents?.Length == g.Length-1));
        yield return Wait(Back, 20);
        Check(Back(), "history " + Errors());
        ReportPod("PASS result and return");
    }
}
#endif
