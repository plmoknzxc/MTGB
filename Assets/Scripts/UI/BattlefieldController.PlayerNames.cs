using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class BattlefieldController
{
    // Presentation only. All selection and ownership continue to use native IDs.
    private string[] replayPlayerNames;
    private string PlayerNickname(int playerSeat)
    {
        if(replayPlayerNames!=null&&playerSeat>0&&playerSeat<=replayPlayerNames.Length)return replayPlayerNames[playerSeat-1];
        var player=service?.LobbyState?.players?.FirstOrDefault(p=>p!=null&&p.seat==playerSeat);
        if(player?.isAi == true && (player.displayName == "Forge AI" || player.displayName == "SA AI" || player.displayName == "Forge AI " + playerSeat))
            return "AI";
        return player?.displayName;
    }
    private string PlayerIdentityName(int playerSeat)
    {
        string name=PlayerNickname(playerSeat);
        if(!string.IsNullOrWhiteSpace(name))return name;
        return playerSeat>0?TapPaymentText("玩家 ","Player ","プレイヤー ")+playerSeat
            :TapPaymentText("未知玩家","Unknown player","不明なプレイヤー");
    }
    private string PlayerDisplayName(int playerSeat)
    {
        string name=PlayerNickname(playerSeat);
        if(!string.IsNullOrWhiteSpace(name))return name;
        if(playerSeat==seat&&service?.IsSpectator!=true)return TapPaymentText("你","You","あなた");
        if(service?.IsSpectator!=true&&playerSeat>0&&(view?.players?.Length??2)<=2)
            return TapPaymentText("对手","Opponent","対戦相手");
        return TapPaymentText("玩家 ","Player ","プレイヤー ")+playerSeat;
    }
    private readonly System.Collections.Generic.List<(bool exists,int seat,string name,bool connected,bool hasDeck,bool ready,string avatar)> nameInputs=new();
    private string playerNamesKey=string.Empty;
    private string PlayerNamesKey()
    {
        var players=service?.LobbyState?.players;
        int count=players?.Count??0;
        bool changed=count!=nameInputs.Count;
        for(int i=0;!changed&&i<count;i++) {
            var p=players[i];
            changed=nameInputs[i]!=(p!=null,p?.seat??0,p?.displayName,p?.connected??false,p?.hasDeck??false,p?.ready??false,p?.avatarId);
        }
        if(!changed)return playerNamesKey;
        nameInputs.Clear();
        for(int i=0;i<count;i++) {
            var p=players[i];nameInputs.Add((p!=null,p?.seat??0,p?.displayName,p?.connected??false,p?.hasDeck??false,p?.ready??false,p?.avatarId));
        }
        // Serialize only when lobby values change, retaining the exact original
        // identity for nicknames containing separators and updates made in place.
        playerNamesKey=players==null?string.Empty:string.Join("|",players.Where(p=>p!=null).Select(p=>p.seat+":"+JsonUtility.ToJson(p)));
        return playerNamesKey;
    }

    // Carry native identity through generated prose without adding visible IDs.
    private static string PlayerTextReference(int playerSeat)=>"\uE000"+playerSeat+"\uE001";

    // Role words in rules prose are not player nicknames. An explicit native
    // player reference can still identify a real nickname that equals one.
    private static readonly System.Collections.Generic.HashSet<string> playerRoleWords=new(StringComparer.OrdinalIgnoreCase) {
        "你","我","对手","自己","你的","我的","you","your","yours","yourself","yourselves",
        "I","me","my","mine","myself","opponent","opponents","あなた","私","わたし","自分","相手","対戦相手"
    };

    // The surrounding fixed words have already been localized. A nickname is
    // literal user data, even if it happens to equal a key such as "Ready".
    private string PlayerNamesRichText(string value,int exactSeat=0)
    {
        value=value??"";
        bool four=IsFourPlayerScene && view?.players!=null;
        bool colors=four || service?.IsSpectator!=true&&(view?.players?.Length??0)==2;
        string Color(int player)=>four?"#"+ColorUtility.ToHtmlStringRGB(FourSeatColor(player)):player==seat?"#5DB9F5":"#F17C7C";
        if(exactSeat>0)return colors&&(four || !string.IsNullOrWhiteSpace(PlayerNickname(exactSeat)))?ColoredDetail(value,Color(exactSeat)):SafeDetail(value);
        var references=System.Text.RegularExpressions.Regex.Matches(value,"\uE000([0-9]+)\uE001");
        if(references.Count>0) {
            var resolved=new System.Text.StringBuilder();int from=0;
            foreach(System.Text.RegularExpressions.Match reference in references) {
                resolved.Append(PlayerNamesRichText(value.Substring(from,reference.Index-from)));
                int player=int.Parse(reference.Groups[1].Value);
                resolved.Append(PlayerNamesRichText(PlayerDisplayName(player),player));
                from=reference.Index+reference.Length;
            }
            return resolved.Append(PlayerNamesRichText(value.Substring(from))).ToString();
        }
        if(!colors)return SafeDetail(value);
        var names=view.players.Where(p=>p.seat>0).Select(p=>new{p.seat,name=PlayerNickname(p.seat)})
            .Where(p=>!string.IsNullOrWhiteSpace(p.name)&&!playerRoleWords.Contains(p.name))
            .GroupBy(p=>p.name).Where(g=>g.Count()==1).Select(g=>g.First()).OrderByDescending(p=>p.name.Length).ToArray();
        if(names.Length==0)return SafeDetail(value);
        string pattern=string.Join("|",names.Select(p=>
            (p.name[0]<128&&char.IsLetterOrDigit(p.name[0])?@"(?<![A-Za-z0-9_/{])":"")
            +System.Text.RegularExpressions.Regex.Escape(p.name)
            +(p.name[p.name.Length-1]<128&&char.IsLetterOrDigit(p.name[p.name.Length-1])?@"(?![A-Za-z0-9_/}])":"")));
        var result=new System.Text.StringBuilder();int at=0;
        foreach(System.Text.RegularExpressions.Match match in System.Text.RegularExpressions.Regex.Matches(value,pattern)) {
            result.Append(SafeDetail(value.Substring(at,match.Index-at)));
            var player=names.First(p=>p.name==match.Value);
            result.Append(ColoredDetail(match.Value,Color(player.seat)));at=match.Index+match.Length;
        }
        return result.Append(SafeDetail(value.Substring(at))).ToString();
    }
    internal static Color PlayerNameColor(int playerSeat, int localSeat, int count, bool spectator)
    {
        if (count == 2 && spectator || count < 2 || count > FourSeatColors.Length ||
            playerSeat < 1 || playerSeat > count) return Paper;
        int origin = spectator ? 1 : Mathf.Clamp(localSeat, 1, count);
        return FourSeatColors[(playerSeat - origin + count) % count];
    }

    private void SetNamedPlayerText(Text label,string value,int playerSeat=0)
    {
        var binding=label.GetComponent<PreferenceText>()??label.gameObject.AddComponent<PreferenceText>();
        binding.Literal=true;
        if(playerSeat>0) {
            // Marquee truncation operates on literal text elements, not tags.
            label.supportRichText=false;label.text=SafeDetail(value);
            label.color=IsFourPlayerScene?FourSeatColor(playerSeat):
                PlayerNameColor(playerSeat,seat,view?.players?.Length??0,service?.IsSpectator==true);
        } else {label.supportRichText=true;label.text=PlayerNamesRichText(value);}
        binding.Apply();
    }
}
