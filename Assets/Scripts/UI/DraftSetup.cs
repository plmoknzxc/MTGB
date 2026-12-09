using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

internal sealed class DraftSetup
{
    internal readonly RectTransform Root;
    private readonly Button boostersButton, cubeButton, singleSeries, browse, rules;
    private readonly SealedPackPicker packs;
    private readonly Text note, sourceLabel;
    private readonly bool lan;
    private readonly Dropdown cubePool, variant;
    private string singleSet;
    private bool cube;
    internal bool DoublePick => variant.value == 1;
    private bool omniscience => variant.value == 2;
    internal event Action Changed;
    internal bool Complete => cube || (omniscience ? singleSet != null : packs.Complete);
    internal string Format => omniscience ? LimitedDraft.Omniscience : cube ? "cube" : "draft";
    internal string[] Products {
        get {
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
            font,new System.Collections.Generic.List<string>{"轮抓","Pick 2 轮抓","全知全能轮抓"});
        MenuVisualTheme.StyleArchiveDropdown(variant);
        variant.onValueChanged.AddListener(_ => {
            if (DoublePick || omniscience) cube=false;
            packs.Refresh();
            Refresh();
            Changed?.Invoke();
        });
        sourceLabel=ReplayWidgets.Label(Root,"牌池",189,168,358,32,19);
        sourceLabel.color=MenuVisualTheme.Stone;
        boostersButton = ReplayWidgets.Button(Root,"补充包",96,119,172,() => SelectCube(false));
        cubeButton = ReplayWidgets.Button(Root,"Cube",283,119,172,() => SelectCube(true));
        packs = new SealedPackPicker(Root,() => { Refresh(); Changed?.Invoke(); },LimitedDraft.Rounds,
            codes => SealedPool.Title("draft",codes,DoublePick),LimitedDraft.AllowsSet);
        singleSeries = ReplayWidgets.Button(Root,"选择系列",189,119,358,() =>
            SealedEditionPicker.Show(Root,0,singleSet,SelectSeries,LimitedDraft.AllowsSet));
        MenuVisualTheme.StyleDeckTool(singleSeries);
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

    private string TableDescription => lan ? "八人同桌抓牌，空余抓牌位由 AI 补齐。" : "与七个 AI 同桌。";
    private string PickDescription => DoublePick ? "每手取两张，剩一张时取一张。" :
        Array.Exists(Products,s=>s is "2XM" or "2X2") ? "双星大师系列每包第一手取两张，之后每手取一张。" : "每手取一张。";

    private void ShowRules()
    {
        if (omniscience) GiantRulesDialog.Show(Root,Format,false);
        else GiantRulesDialog.ShowDraft(Root,SealedPool.Title(Format,Products,DoublePick),TableDescription,
            cube ? "从所选牌池随机取 360 张，分成 24 包，每人三包。" : "每位玩家按设置中的系列顺序各开三包。",
            PickDescription);
    }

    internal void RestoreMode(string format,bool doublePick)
    {
        int mode=format==LimitedDraft.Omniscience ? 2 : doublePick ? 1 : 0;
        if (variant.value==mode && cube==(format=="cube")) return;
        variant.SetValueWithoutNotify(mode);
        cube=format=="cube";
        packs.Refresh();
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
        var variantRect=(RectTransform)variant.transform;
        variantRect.sizeDelta=new Vector2(DoublePick ? 738 : 338,50);
        variantRect.anchoredPosition=new Vector2(DoublePick ? 0 : -201,119);
        sourceLabel.text=omniscience ? "补充包系列" : "牌池";
        sourceLabel.gameObject.SetActive(!DoublePick);
        boostersButton.gameObject.SetActive(!omniscience && !DoublePick);
        cubeButton.gameObject.SetActive(!omniscience && !DoublePick);
        MenuVisualTheme.StyleDeckTool(boostersButton,!cube);
        MenuVisualTheme.StyleDeckTool(cubeButton,cube);
        browse.gameObject.SetActive(cube);
        cubePool.gameObject.SetActive(cube);
        packs.Root.gameObject.SetActive(!cube && !omniscience);
        singleSeries.gameObject.SetActive(omniscience);
        if (omniscience) singleSeries.GetComponentInChildren<Text>().text = singleSet == null ? "选择系列" : SealedEditionPicker.Caption(singleSet);
        note.rectTransform.anchoredPosition=new Vector2(0,omniscience ? 16 : cube ? -65 : -135);
        note.text=omniscience ? "起手三张，可从手上免费施放咒语。" : PickDescription;
        note.color=MenuVisualTheme.Silver;
    }
}

public sealed partial class MainMenuController
{
    private void StartLocalDraft(RectTransform root, DraftSetup setup, Text error)
    {
        try {
            var draft = new LimitedDraft(setup.Format,setup.Products,setup.DoublePick,false);
            var hand=draft.View(0);
            DraftPicker.Show(() => hand, choice => { draft.Pick(0,choice); hand=draft.View(0); },() => {
                var pool=draft.Pool(0);
                var service=OnlineMatchService.EnsureInstance();
                service.PrepareDraftRoom(pool,draft.Pool(LimitedDraft.GuestSeat));
                OpenLocalSealedRoom(service);
                SealedDeckBuilder.Show(pool,service.PracticeDeck,"使用这副牌组",deck => {
                    service.SetPracticeDeck(deck);
                    OpenLocalSealedRoom(service);
                },() => service.LocalPracticePool == pool);
            },() => root != null && root.gameObject.activeInHierarchy);
        } catch (Exception ex) { error.text=ex.Message; }
    }
}
