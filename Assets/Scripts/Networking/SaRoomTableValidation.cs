#if UNITY_EDITOR_WIN
using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;
using Section = SaTableSetup.Section;

public static class SaRoomTableValidation
{
    public static string Run()
    {
        int count = 0;
        void Check(bool success, string what)
        {
            if (!success) throw new InvalidOperationException("公开变体校验失败 " + what);
            count++;
        }
        var ante = new OnlineRoomConfig { formatId = "none", allowCustomContent = true, useAnte = true, planechase = true };
        Check(SaRoomTable.TryApply(ante, ante, out _), "双人时空竞逐赌注");
        ante.twoHeadedGiant = true;
        Check(!SaRoomTable.TryApply(ante, ante, out _), "双头巨人赌注");
        ante.twoHeadedGiant = false;
        ante.skipDeckCheck = true;
        Check(!SaRoomTable.TryApply(ante, ante, out _), "跳过校验的赌注牌组");
        var cards = SaTableSetup.ByName.Values;
        var planes = cards.Where(c => c.section == Section.Planes && !c.phenomenon).Take(40).ToArray();
        var schemes = cards.Where(c => c.section == Section.Schemes).Take(20).ToArray();
        var avatar = cards.First(c => c.section == Section.Vanguards);
        var secret = cards.First(c => c.agendas > 0);
        foreach (int seats in new[] { 2, 4 })
        {
            OnlineRoomConfig Config() => new OnlineRoomConfig {
                formatId = seats == 2 ? "none" : "commander", startingLife = seats == 2 ? 20 : 40,
                planechase = true
            };
            var table = new SaTableSetup(seats);
            foreach (var plane in planes) table.seats[0].Add((plane, Array.Empty<string>()));
            foreach (var scheme in schemes) table.seats[seats-1].Add((scheme, Array.Empty<string>()));
            table.seats[0].Add((avatar, Array.Empty<string>()));
            var setup = Config();
            setup.publicTable = SaRoomTable.Encode(table);
            setup.localTable = table;
            var incoming = JsonUtility.FromJson<OnlineRoomConfig>(JsonUtility.ToJson(setup));
            Check(incoming.localTable == null, "本地引用泄漏");
            var host = Config();
            Check(SaRoomTable.TryApply(incoming,host,out var error), error);
            Check(host.firstPlayerSeat == seats && host.localTable.Count == 61 && SaRoomTable.IsAuthorized(host), "混合配置");
            Check(SaRoomTable.TryDecode(JsonUtility.FromJson<OnlineRoomConfig>(JsonUtility.ToJson(host)),out var again)
                && SaRoomTable.Encode(again) == setup.publicTable, "大厅同步");
            host.firstPlayerSeat = 1;
            Check(!SaRoomTable.IsAuthorized(host),"先手");
            host.firstPlayerSeat = seats;
            host.localTable.seats[0].Add((secret,new[]{"Island"}));
            Check(!SaRoomTable.IsAuthorized(host),"非公开字段");
            foreach (string key in new[] { secret.key, "CN2/10", "UST/1", "UNKNOWN", " ", avatar.key, planes[0].key, schemes[0].key })
            {
                incoming.publicTable = key + "," + setup.publicTable;
                Check(!SaRoomTable.TryApply(incoming,Config(),out _), "非法印次或数量 " + key);
            }
            incoming.publicTable = setup.publicTable + ";";
            Check(!SaRoomTable.TryApply(incoming,Config(),out _), "席位");
            foreach (var change in new Action<OnlineRoomConfig>[] {
                c=>c.bestOf=3,c=>c.allowCustomContent=true,c=>c.noShuffle=true,c=>c.twoHeadedGiant=true,
                c=>c.skipDeckCheck=true,c=>c.commanderEvent=OnlineRoomConfig.Loki,c=>c.startingLife=19,c=>c.planechase=false,
                c=>c.draftPod=true,c=>c.formatId="draft",c=>c.publicTable=new string(';',16385)
            })
            {
                incoming = JsonUtility.FromJson<OnlineRoomConfig>(JsonUtility.ToJson(setup));
                change(incoming);
                Check(!SaRoomTable.TryApply(incoming,Config(),out _),"冲突玩法");
            }
        }
        return $"Public table settings passed {count}";
    }

    public static string RunPicker()
    {
        if (!Application.isPlaying) throw new InvalidOperationException("请先进入播放模式。");
        var canvas = ReplayWidgets.Canvas("PublicTablePickerProbe", 20002);
        try { return OnlineLobbyPanel.VerifyPublicDecks((RectTransform)canvas.transform); }
        finally { UnityEngine.Object.Destroy(canvas.gameObject); }
    }
}

public sealed partial class OnlineLobbyPanel
{
    internal static string VerifyPublicDecks(RectTransform root)
    {
        var panel = Create(root);
        panel.creatingRoom = true;
        panel.serverRoom = true;
        panel.cardFormatDropdown.SetValueWithoutNotify(Array.IndexOf(panel.RoomFamilies,"none"));
        panel.teamDropdown.SetValueWithoutNotify(0);
        panel.formatDropdown.SetValueWithoutNotify(0);
        panel.customContentToggle.SetIsOnWithoutNotify(false);
        panel.noShuffleToggle.SetIsOnWithoutNotify(false);
        panel.lifeInput.SetTextWithoutNotify("20");
        panel.Refresh();
        Button Find(string id) => root.GetComponentsInChildren<Button>()
            .SingleOrDefault(b => b.gameObject.activeInHierarchy && b.name == id);
        void Click(string id)
        {
            var button = Find(id);
            if (button == null || !button.IsInteractable()) throw new InvalidOperationException("不可用按钮 "+id);
            button.onClick.Invoke();
        }
        Click("PublicTableDecks");
        if (Find("Conspiracies") != null) throw new InvalidOperationException("公开变体中出现隐藏议程");
        Click("Fill");
        Click("Seat2");
        Click("Schemes");
        Click("Fill");
        Click("Seat1");
        Click("Vanguards");
        Click("Add0");
        Click("Apply");
        var config = panel.ReadRoomConfig();
        if (!SaRoomTable.TryDecode(config,out var table) || table.Count != 61 || table.Archenemy != 2 ||
            !config.planechase || panel.planarToggle.interactable)
            throw new InvalidOperationException("建房配置未保存");
        Click("PublicTableDecks");
        Click("Reset");
        Click("Cancel");
        if (panel.ReadRoomConfig().publicTable != config.publicTable) throw new InvalidOperationException("取消时更改了牌表");
        LocalTablePicker.Room(root,2,table);
        if (Find("Apply") != null || Find("Reset") != null || Find("Add0") != null)
            throw new InvalidOperationException("房间牌表不应允许修改");
        Click("SelectedNext");
        Click("Seat2");
        Click("Schemes");
        Click("Close");
        Click("PublicTableDecks");
        Click("Reset");
        Click("Apply");
        if (!string.IsNullOrEmpty(panel.ReadRoomConfig().publicTable) || !panel.planarToggle.interactable)
            throw new InvalidOperationException("未清空配置");
        return "Public table picker passed";
    }
}
#endif
