using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

internal sealed class DraftSeatPicker
{
    internal readonly RectTransform Root;
    private readonly Text count;
    private readonly Button fewer, more;

    internal DraftSeatPicker(Transform parent, Action<int> adjust)
    {
        Root=ReplayWidgets.Rect(parent,"DraftSeats",0,0,306,42);
        ReplayWidgets.Label(Root,"抓牌席位",-100,0,106,38,19).color=MenuVisualTheme.ArchivePaper;
        count=ReplayWidgets.Label(Root,"",55,0,90,38,21,TextAnchor.MiddleCenter);
        fewer=Step("−",-19,-1);
        more=Step("+",129,1);
        Button Step(string label,int x,int delta)
        {
            var button=ReplayWidgets.Button(Root,label,x,0,48,()=>adjust(delta));
            button.GetComponent<RectTransform>().sizeDelta=new Vector2(48,38);
            MenuVisualTheme.StyleDeckTool(button);
            return button;
        }
    }

    internal void Refresh(int seats,bool editable,int minimum=LimitedDraft.MinSeats)
    {
        count.text=$"{seats} 人";
        fewer.interactable=editable && seats>minimum;
        more.interactable=editable && seats<LimitedDraft.StandardSeats;
    }
}

internal sealed class DraftSetup
{
    internal readonly RectTransform Root;
    private readonly Button boostersButton, cubeButton, singleSeries, browse, rules;
    private readonly SealedPackPicker packs;
    private readonly Text note, sourceLabel;
    private readonly bool lan;
    private readonly Dropdown cubePool, variant, commanderSet;
    private readonly DraftSeatPicker seatPicker;
    private readonly Text packCount;
    private readonly Button fill;
    internal bool RequireFull { get; private set; }
    private int rochesterSeats=LimitedDraft.MinSeats, commanderSeats=4, regularSeats=LimitedDraft.StandardSeats;
    internal int Seats => Commander ? commanderSeats : Standard && Conspiracy ? regularSeats : LimitedDraft.IsRochester(Format) ? rochesterSeats : DoublePick ? 4 : Mathf.Max(regularSeats,4);
    private string singleSet;
    private bool cube;
    private bool Commander => variant.value == 4;
    internal bool DoublePick => variant.value == 1 || Commander;
    private bool omniscience => variant.value == 2;
    internal event Action Changed;
    private bool Standard => Format == "draft" && !DoublePick;
    internal bool Conspiracy => !cube && !omniscience && !Commander && packs.Selected.Any(SealedPool.IsConspiracy);
    internal bool Complete => Commander || cube || (omniscience ? singleSet != null : packs.Complete && (Standard || !Conspiracy));
    internal string Format => variant.value switch {
        2 => LimitedDraft.Omniscience,
        3 => cube ? LimitedDraft.RochesterCube : LimitedDraft.Rochester,
        4 => LimitedDraft.Commander,
        _ => cube ? "cube" : "draft"
    };
    internal string[] Products {
        get {
            if (Commander) return new[]{CommanderDraft.Sets[commanderSet.value]};
            if (cube) return new[]{LimitedDraft.CubePools[cubePool.value].file};
            if (omniscience) return new[]{singleSet};
            var selected = packs.Selected;
            return packs.Complete && selected.All(code => code == selected[0]) ? new[]{selected[0]} : selected;
        }
    }

    internal DraftSetup(Transform parent, Transform heading, bool lan)
    {
        this.lan = lan;
        Root = ReplayWidgets.Rect(parent,"DraftSettings",0,0,756,370);
        var font=GamePreferences.Font ?? Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf");
        ReplayWidgets.Label(Root,"轮抓方式",-201,168,338,32,19).color=MenuVisualTheme.Stone;
        variant=OnlineLobbyPanel.AddDropdown(Root,"DraftVariant",new Vector2(-201,119),new Vector2(338,50),
            font,new System.Collections.Generic.List<string>{"轮抓","Pick 2 轮抓","全知全能轮抓",LimitedDraft.RochesterTitle,"指挥官轮抽"});
        MenuVisualTheme.StyleArchiveDropdown(variant);
        variant.template.sizeDelta=new Vector2(0,variant.options.Count*50);
        variant.onValueChanged.AddListener(_ => {
            if (DoublePick || omniscience) cube=false;
            Refresh();
            Changed?.Invoke();
        });
        sourceLabel=ReplayWidgets.Label(Root,"牌池",189,168,358,32,19);
        sourceLabel.color=MenuVisualTheme.Stone;
        boostersButton = ReplayWidgets.Button(Root,"补充包",96,119,172,() => SelectCube(false));
        cubeButton = ReplayWidgets.Button(Root,"Cube",283,119,172,() => SelectCube(true));
        packs = new SealedPackPicker(Root,() => { Refresh(); Changed?.Invoke(); },LimitedDraft.Rounds,
            codes => SealedPool.Title(Format,codes,DoublePick),code => LimitedDraft.AllowsSet(code) && (Standard || !SealedPool.IsConspiracy(code)));
        singleSeries = ReplayWidgets.Button(Root,"选择系列",189,119,358,() =>
            SealedEditionPicker.Show(Root,0,singleSet,SelectSeries,code => LimitedDraft.AllowsSet(code) && !SealedPool.IsConspiracy(code)));
        MenuVisualTheme.StyleDeckTool(singleSeries);
        commanderSet=OnlineLobbyPanel.AddDropdown(Root,"CommanderSet",new Vector2(154,119),new Vector2(428,50),
            font,CommanderDraft.Sets.Select(code=>$"{CommanderDraft.SetName(code)} · {code}").ToList());
        MenuVisualTheme.StyleArchiveDropdown(commanderSet);
        commanderSet.template.sizeDelta=new Vector2(0,commanderSet.options.Count*50);
        commanderSet.onValueChanged.AddListener(_=>Changed?.Invoke());
        cubePool=OnlineLobbyPanel.AddDropdown(Root,"CubePool",new Vector2(-120,25),new Vector2(498,50),
            font,
            LimitedDraft.CubePools.Select(pool=>pool.label).ToList());
        MenuVisualTheme.StyleArchiveDropdown(cubePool);
        cubePool.template.sizeDelta=new Vector2(0,cubePool.options.Count*46);
        cubePool.onValueChanged.AddListener(_=>Changed?.Invoke());
        browse=ReplayWidgets.Button(Root,"查看卡池",259,25,220,() => {
            try { DraftPicker.ShowCube(Root,Products[0]); }
            catch (Exception ex) { note.text=ex.Message; }
        });
        MenuVisualTheme.StyleDeckTool(browse);
        rules=ReplayWidgets.Button(heading,"玩法规则",0,0,144,ShowRules);
        var ruleRect=(RectTransform)rules.transform;
        ruleRect.anchorMin=ruleRect.anchorMax=ruleRect.pivot=new Vector2(1,.5f);
        ruleRect.anchoredPosition=Vector2.zero;
        ruleRect.sizeDelta=new Vector2(144,44);
        MenuVisualTheme.StyleDeckTool(rules);
        note=ReplayWidgets.Label(Root,"",0,-111,738,80,19,TextAnchor.UpperLeft);
        seatPicker=new DraftSeatPicker(Root,delta=>{
            if (Commander) commanderSeats=Mathf.Clamp(commanderSeats+delta,4,8);
            else if(LimitedDraft.IsRochester(Format)) rochesterSeats=Mathf.Clamp(rochesterSeats+delta,LimitedDraft.MinSeats,LimitedDraft.StandardSeats);
            else regularSeats=Mathf.Clamp(Seats+delta,Conspiracy ? 2 : 4,LimitedDraft.StandardSeats);
            Refresh();
            Changed?.Invoke();
        });
        fill=ReplayWidgets.Button(Root,"AI 补位", -251,-42,236,()=>{
            RequireFull=!RequireFull;
            Refresh();
            Changed?.Invoke();
        });
        packCount=ReplayWidgets.Label(seatPicker.Root,"",377,0,360,40,19,TextAnchor.MiddleRight);
        packCount.color=MenuVisualTheme.Silver;
        Refresh();
    }

    internal void SetVisible(bool visible)
    {
        Root.gameObject.SetActive(visible);
        rules.gameObject.SetActive(visible);
    }

    private void SelectSeries(string selected)
    {
        singleSet=selected;
        Refresh();
        Changed?.Invoke();
    }

    private string TableDescription => DoublePick
        ? (lan ? "四人同桌，空位由 AI 补齐。" : "你与三名 AI 同桌。")
        : (lan ? $"{Seats} 人同桌，空位由 AI 补齐。" : $"你与 {Seats-1} 名 AI 同桌。");
    private string PickDescription => DoublePick ? "每手取两张，剩一张时取一张。" :
        Array.Exists(Products,s=>s is "2XM" or "2X2") ? "双星大师系列每包第一手取两张，之后每手取一张。" : "每手取一张。";

    private void ShowRules()
    {
        if (Standard && Conspiracy) GiantRulesDialog.ShowConspiracy(Root,Seats,lan && RequireFull);
        else if (Commander) GiantRulesDialog.Show(Root,Format,false,Seats,Products[0]);
        else if (omniscience || LimitedDraft.IsRochester(Format)) GiantRulesDialog.Show(Root,Format,false,Seats);
        else GiantRulesDialog.ShowDraft(Root,SealedPool.Title(Format,Products,DoublePick),TableDescription,
            cube ? $"从所选牌池随机取 {Seats*45} 张，分成 {Seats*3} 包，每人三包。" : "每人共三包，按所选系列的顺序逐包打开。",
            PickDescription);
    }

    internal void RestoreMode(string format,bool doublePick,int seats,string[] products=null)
    {
        int mode=format==LimitedDraft.Commander ? 4 : LimitedDraft.IsRochester(format) ? 3 :
            format==LimitedDraft.Omniscience ? 2 : doublePick ? 1 : 0;
        if (variant.value==mode && cube==LimitedDraft.IsCube(format) && (mode==1 || seats==Seats) &&
            (mode!=4 || products?.FirstOrDefault()==CommanderDraft.Sets[commanderSet.value])) return;
        if (mode==4) {
            commanderSeats=Mathf.Clamp(seats,4,8);
            int index=Array.IndexOf(CommanderDraft.Sets,products?.FirstOrDefault());
            if (index>=0) commanderSet.SetValueWithoutNotify(index);
        }
        if (mode==0 || mode==2) regularSeats=LimitedDraft.TableSeats(format,false,seats,products);
        if (mode==3) rochesterSeats=Mathf.Clamp(seats,LimitedDraft.MinSeats,LimitedDraft.StandardSeats);
        variant.SetValueWithoutNotify(mode);
        cube=LimitedDraft.IsCube(format);
        Refresh();
    }

    private void SelectCube(bool selected)
    {
        cube = selected;
        Refresh();
        Changed?.Invoke();
    }

    private void Refresh()
    {
        packs.Refresh(LimitedDraft.IsRochester(Format));
        var variantRect=(RectTransform)variant.transform;
        bool wide=DoublePick && !Commander;
        float width=wide ? 738 : Commander ? 268 : 338;
        variantRect.sizeDelta=new Vector2(width,50);
        variantRect.anchoredPosition=new Vector2(-370+width/2,119);
        sourceLabel.rectTransform.sizeDelta=new Vector2(Commander ? 428 : 358,32);
        sourceLabel.rectTransform.anchoredPosition=new Vector2(Commander ? 154 : 189,168);
        sourceLabel.text=omniscience || Commander ? "补充包系列" : "牌池";
        sourceLabel.gameObject.SetActive(!wide);
        boostersButton.gameObject.SetActive(!omniscience && !DoublePick);
        cubeButton.gameObject.SetActive(!omniscience && !DoublePick);
        MenuVisualTheme.StyleDeckTool(boostersButton,!cube);
        MenuVisualTheme.StyleDeckTool(cubeButton,cube);
        browse.gameObject.SetActive(cube);
        cubePool.gameObject.SetActive(cube);
        packs.Root.gameObject.SetActive(!cube && !omniscience && !Commander);
        singleSeries.gameObject.SetActive(omniscience);
        commanderSet.gameObject.SetActive(Commander);
        if (omniscience) singleSeries.GetComponentInChildren<Text>().text = singleSet == null ? "选择系列" : SealedEditionPicker.Caption(singleSet);
        fill.gameObject.SetActive(lan && Commander);
        fill.GetComponentInChildren<Text>().text=RequireFull?"AI 补位：关":"AI 补位：开";
        MenuVisualTheme.StyleDeckTool(fill,!RequireFull);
        note.rectTransform.anchoredPosition=new Vector2(0,Commander ? -114 : omniscience ? -65 : cube ? -105 : -140);
        note.text=Commander ? (lan ? RequireFull?"真人坐满后开抓。":"空席由 AI 抓牌、组牌并参战。" : $"你与 {Seats-1} 位 AI 同桌轮抽。")+"每手取两张，含主将至少 60 张。" :
            omniscience ? "起手三张，可从手上免费施放咒语。" :
            !Conspiracy ? "" : !Standard ? "诡局系列仅支持普通轮抓，请更换系列。" :
            "诡局混战 · 每人 20 点生命，主牌至少 40 张。";
        note.raycastTarget=false;
        seatPicker.Root.gameObject.SetActive(!wide);
        seatPicker.Root.anchoredPosition=new Vector2(-216,Commander || omniscience ? 26 : cube ? -55 : -108);
        seatPicker.Refresh(Seats,true,LimitedDraft.IsRochester(Format) || Conspiracy ? LimitedDraft.MinSeats : 4);
        packCount.text=Commander || Conspiracy ? $"共 {Seats*LimitedDraft.Rounds} 包　·　{CommanderDraft.Tables(Seats)}" : $"每轮 {Seats} 包　·　共 {Seats*LimitedDraft.Rounds} 包";
        note.color=MenuVisualTheme.Silver;
    }
}

public sealed partial class MainMenuController
{
    private void StartLocalDraft(RectTransform root, DraftSetup setup, Text error)
    {
        try {
            var draft = new LimitedDraft(setup.Format,setup.Products,setup.DoublePick,false,draftSeats:setup.Seats);
            var hand=draft.View(0);
            DraftPicker.Show(() => hand, choice => { draft.Pick(0,choice); hand=draft.View(0); },() => {
                try {
                    var service=OnlineMatchService.EnsureInstance();
                    service.PrepareLocalDraft(draft);
                    var pool=service.LocalPracticePool;
                    OpenLocalSealedRoom(service);
                    SealedDeckBuilder.Show(pool,service.PracticeDeck,"使用这副牌组",deck => {
                        service.SetPracticeDeck(deck);
                        OpenLocalSealedRoom(service);
                    },() => service.LocalPracticePool == pool);
                } catch (Exception ex) {
                    if (error != null) error.text=ex.Message;
                    else Debug.LogException(ex);
                }
            },() => root != null && root.gameObject.activeInHierarchy);
        } catch (Exception ex) { error.text=ex.Message; }
    }
}
