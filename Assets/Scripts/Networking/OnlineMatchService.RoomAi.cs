using System;
using System.Linq;
using UnityEngine;

public sealed partial class OnlineMatchService
{
    private const ulong AiClientId = ulong.MaxValue;

    private string submittedAiName, submittedAiFingerprint;
    private int submittedAiSeat;
    private bool sawAiCheck;
    // Servers predating the optional host-only fields still report start/end of validation.
    private string legacyAiName, legacyAiFingerprint;
    public string AcceptedRoomAiDeckName => !string.IsNullOrEmpty(LobbyState?.aiDeckFingerprint)
        ? LobbyState.aiDeckName : legacyAiName;
    public bool RoomAiChangePending => submittedAiFingerprint != null || LobbyState?.aiPending == true;

    public bool MatchesAcceptedRoomAiDeck(DeckDefinition deck, int seat = 0)
    {
        if (seat > 0 && LobbyState.config.PlayerCapacity > 2) {
            var bot = LobbyState.players.FirstOrDefault(p => p.seat == seat && p.isAi);
            return deck != null && bot?.aiDeckName == deck.name && bot?.aiDeckFingerprint == AiFingerprintForRoom(deck);
        }
        if (deck == null || deck.name != AcceptedRoomAiDeckName) return false;
        var key = LobbyState?.aiDeckFingerprint;
        if (string.IsNullOrEmpty(key)) key = legacyAiFingerprint;
        return !string.IsNullOrEmpty(key) && key == AiFingerprintForRoom(deck);
    }

    private string AiFingerprintForRoom(DeckDefinition deck)
    {
        var copy = CloneDeck(deck);
        copy.format = LobbyState.config?.formatId;
        return AiFingerprint(copy);
    }

    private static string AiFingerprint(DeckDefinition deck) => Hash128.Compute(JsonUtility.ToJson(deck)).ToString();

    public void ConfigureRoomAi(DeckDefinition deck, bool remove = false, int seat = 0, bool cancelCheck = false)
    {
        if (!HasJoinedLobby || IsInMatch || IsSpectator || LobbyState.hostSeat != LocalSeat) return;
        if (cancelCheck && !LobbyState.supportsAiCheckCancellation) return;
        if (!remove && !cancelCheck && !SealedPool.Supports(LobbyState.config?.formatId))
        {
            if (deck == null || RoomAiChangePending || MatchesAcceptedRoomAiDeck(deck, seat)) return;
            submittedAiName = deck.name;
            submittedAiSeat = seat;
            submittedAiFingerprint = AiFingerprintForRoom(deck);
            sawAiCheck = false;
        }
        SendToServer(OnlineProtocol.ConfigureAi, new OnlineAiMessage { seat = seat, deck = deck, remove = remove, cancelCheck = cancelCheck });
    }

    private void ClearAiSubmission()
    {
        submittedAiName = submittedAiFingerprint = null;
        submittedAiSeat = 0;
        sawAiCheck = false;
    }

    private void ObserveAiLobby(OnlineLobbyState lobby)
    {
        if (lobby == null || lobby.hostSeat != LocalSeat || IsSpectator)
        {
            ClearAiSubmission();
            legacyAiName = legacyAiFingerprint = null;
            return;
        }
        bool aiPresent = lobby.players?.Any(player => player.isAi) == true;
        if (!aiPresent) legacyAiName = legacyAiFingerprint = null;
        if (submittedAiFingerprint == null) return;
        if (lobby.aiPending) { sawAiCheck = true; return; }
        bool multiplayer = lobby.config?.PlayerCapacity > 2;
        string accepted = multiplayer ? lobby.players?.Find(p => p.seat == submittedAiSeat && p.isAi)?.aiDeckFingerprint : lobby.aiDeckFingerprint;
        if (sawAiCheck || submittedAiFingerprint == accepted)
        {
            if (!multiplayer && aiPresent && string.IsNullOrEmpty(lobby.aiDeckFingerprint))
            {
                legacyAiName = submittedAiName;
                legacyAiFingerprint = submittedAiFingerprint;
            }
            ClearAiSubmission();
        }
    }

    private static bool CanConfigureAi(OnlineRoomState room, OnlineRoomMember actor)
        => room != null && room.draft?.Started != true && actor != null && !actor.isAi && !actor.IsSpectator && actor.connected
            && room.hostSeat == actor.seat && !room.RetainsPlayers && !actor.reviewing
            && room.playDrawChooserSeat == 0;

    private async void HandleConfigureAi(ulong clientId, OnlineAiMessage message)
    {
        if (!TryGetMember(clientId, out var room, out var actor)) return;
        if(room.pod!=null || room.draftParent!=null)return;
        void Reject(string value) => Send(clientId, OnlineProtocol.Error,
            new OnlineErrorMessage { code = "invalid-ai", message = value });
        if (message == null || !CanConfigureAi(room, actor)) { Reject("只有参赛房主可以在比赛开始前配置 AI。"); return; }
        int targetSeat = message.seat == 0 && room.config.PlayerCapacity == 2 ? 3 - actor.seat : message.seat;
        if (targetSeat < 1 || targetSeat > room.config.PlayerCapacity || targetSeat == actor.seat) { Reject("请选择一个空席或 AI 席位。"); return; }
        if (message.cancelCheck)
        {
            if (room.pendingAiSeat == targetSeat) { room.CancelPendingAiCheck(); BroadcastLobby(room); }
            return;
        }
        room.members.TryGetValue(targetSeat, out var previous);
        if (previous != null && !previous.isAi) { Reject("对面席位已有玩家，不能替换为 AI。"); return; }
        if (message.remove)
        {
            if (room.pendingAiSeat == targetSeat) room.CancelPendingAiCheck();
            if (previous != null) room.members.Remove(targetSeat);
            BroadcastLobby(room); return;
        }
        if (room.aiPending) { Reject("正在检查 AI 卡组，请稍候。"); return; }
        if (room.draft != null) {
            if (previous != null) return;
            room.members[targetSeat] = new OnlineRoomMember {
                seat=targetSeat, playerCapacity=2, isAi=true, clientId=AiClientId, displayName="AI",
                connected=true, sceneReady=true
            };
            actor.ready=false;
            BroadcastLobby(room);
            SendDraftHands(room);
            return;
        }
        long revision = ++room.aiRevision;
        room.pendingAiSeat = targetSeat;
        BroadcastLobby(room);
        bool Current() => this != null && roomRegistry.TryGet(room.roomId, out var current) && current == room
            && room.aiRevision == revision && TryGetMember(clientId, out var currentRoom, out var currentActor)
            && currentRoom == room && currentActor == actor && CanConfigureAi(room, actor)
            && (!room.members.TryGetValue(targetSeat, out var occupant) || occupant == previous);
        try
        {
            SealedPool pool = null;
            if (SealedPool.Supports(room.config.formatId)) {
                if (previous != null) return;
                pool = SealedPool.Open(room.config.formatId, room.config.sealedBoosters);
            }
            var deck = pool != null ? pool.Suggest() : CloneDeck(message.deck);
            if (deck != null) deck.format = room.config.formatId;
            if (!ValidateDeck(deck, room.config, out string error, pool) || !ValidateCommanderBracket(deck, room.config, out error) || !ValidateTeamDeck(room, targetSeat, deck, out error)) { Reject(error); return; }
            if (!room.config.skipDeckCheck && DeckCommander.IsFormat(room.config.formatId))
            {
                var result = await DeckCommanderInspector.Inspect(deck);
                if (!Current()) return;
                if (result.error != null || !string.IsNullOrEmpty(result.problem)) { Reject(DeckCommanderInspector.Status(result)); return; }
            }
            if (!room.config.skipDeckCheck && DeckCompanion.Has(deck))
            {
                var result = await DeckCompanionInspector.Inspect(deck);
                if (!Current()) return;
                if (result.error != null || !result.Allows(deck)) { Reject(DeckCompanionInspector.Status(result, false)); return; }
            }
            if (!Current()) return;
            if (!ValidateTeamDeck(room, targetSeat, deck, out error)) { Reject(error); return; }
            var fingerprint = AiFingerprint(deck);
            if (previous != null && previous.aiDeckFingerprint == fingerprint) return;
            room.members[targetSeat] = new OnlineRoomMember {
                seat = targetSeat, playerCapacity = room.config.PlayerCapacity, isAi = true, clientId = AiClientId, displayName = "AI",
                aiDeckFingerprint = fingerprint, sealedPool = pool,
                connected = true, ready = true, sceneReady = true, deck = deck
            };
            // Changing the opponent requires the human to confirm readiness again.
            actor.ready = false;
        }
        catch (Exception error)
        {
            if (Current()) Reject("AI 卡组检查失败：" + error.Message);
        }
        finally
        {
            if (this != null && room.aiRevision == revision)
            {
                room.pendingAiSeat = 0;
                if (roomRegistry.TryGet(room.roomId, out var current) && current == room) BroadcastLobby(room);
            }
        }
    }

    // AI is a participant, never a network client or an elected room host.
    private static void RemoveOrphanedAi(OnlineRoomState room)
    {
        if (room == null || room.RetainsPlayers || room.members.Values.Any(m => !m.isAi)) return;
        room.CancelPendingAiCheck();
        foreach (var bot in room.members.Values.Where(m => m.isAi).ToArray()) room.members.Remove(bot.seat);
    }
}
