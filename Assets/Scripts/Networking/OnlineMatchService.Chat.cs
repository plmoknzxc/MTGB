using System;
using UnityEngine;

// Chat travels separately from the game state, action log and replay stream.
[Serializable]
internal sealed class OnlineChatMessage
{
    public const int MaxLength = 160;
    public string channel, body;
    public string sender;
    public bool spectator;
    public int seat;

    internal static string Clean(string value)
    {
        if (string.IsNullOrWhiteSpace(value) || value.Length > MaxLength) return null;
        value = value.Trim();
        for (int i = 0; i < value.Length; i++)
        {
            char c = value[i];
            if (char.IsSurrogatePair(value, i)) { i++; continue; }
            if (char.IsSurrogate(c) || char.IsControl(c) || c is '\u2028' or '\u2029'
                || c is >= '\u202a' and <= '\u202e' or >= '\u2066' and <= '\u2069') return null;
        }
        return value;
    }
}

public sealed partial class OnlineMatchService
{
    private RoomChatPanel chatPanel;
    internal RoomChatPanel Chat => chatPanel;
    private string chatChannel;

    // The server resolves the seat on every send. The channel in a request is
    // only a stale-message guard, never an address supplied by the sender.
    internal static string ChatChannel(OnlineRoomState room, OnlineRoomMember member)
    {
        var root = room.draftParent ?? room;
        var origin = member.origin ?? member;
        var table = origin.table;
        if (table != null && !table.config.GroupedBattle) return "T" + table.chatId;
        // Commander players already have a table while building their decks.
        // Use their original draft seats even after battle seats are renumbered.
        var group = root.pod?.ChatGroup(origin.seat);
        if (group != null) return "T" + root.chatId + "." + group;
        return table == null ? "R" + root.chatId : "T" + table.chatId;
    }

    private void HandleRoomChat(ulong clientId, OnlineChatMessage request)
    {
        if (request == null || !TryGetMember(clientId, out var room, out var member)) return;
        var sender = member.origin ?? member;
        double now = Time.realtimeSinceStartupAsDouble;
        if (sender.isAi || !sender.supportsChat || now < sender.nextChatAt) return;
        string channel = ChatChannel(room, member);
        if (request.channel != channel) return;
        string body = OnlineChatMessage.Clean(request.body);
        if (body == null) return;
        sender.nextChatAt = now + .75;
        var message = new OnlineChatMessage {
            channel = channel, body = body, sender = OnlineChatMessage.Clean(member.displayName) ?? "—",
            spectator = member.IsSpectator, seat = member.seat
        };
        foreach (var peer in room.members.Values)
        {
            var owner = peer.origin ?? peer;
            if (!peer.connected || !owner.connected || peer.isAi || owner.isAi || !owner.supportsChat) continue;
            if (room.draftParent == null && peer.table != null) continue;
            if (ChatChannel(room, peer) == channel)
                Send(peer.clientId, OnlineProtocol.RoomChat, message);
        }
    }

    private void ChangeChatChannel(string channel)
    {
        if (string.IsNullOrEmpty(channel))
        {
            chatChannel = null;
            if (chatPanel != null) {
                chatPanel.gameObject.SetActive(false);
                Destroy(chatPanel.gameObject);
                chatPanel = null;
            }
            return;
        }
        if (chatPanel != null && chatChannel == channel) return;
        chatChannel = channel;
        if (chatPanel == null) chatPanel = RoomChatPanel.Create(this);
        chatPanel.ResetChannel(channel.StartsWith("T", StringComparison.Ordinal));
    }

    internal bool SendRoomChat(string body)
    {
        body = OnlineChatMessage.Clean(body);
        if (body == null || chatChannel == null || !IsClient || !HasJoinedLobby) return false;
        SendToServer(OnlineProtocol.SendChat, new OnlineChatMessage { channel = chatChannel, body = body });
        return true;
    }

    private void ReceiveRoomChat(OnlineChatMessage message)
    {
        if (chatPanel != null && message != null && message.channel == chatChannel)
            chatPanel.Receive(message);
    }
}
