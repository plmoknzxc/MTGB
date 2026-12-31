using System;
using System.Collections.Generic;
using System.Linq;

public sealed partial class OnlineLobbyPanel
{
    private static string StartingLifeLabel(string mode, int life) => mode == OnlineRoomConfig.Loki
        ? DeckCompanion.Text("洛基 60 · 英雄共享 60","Loki 60 · Heroes share 60","ロキ60 · 英雄は60を共有")
        : DeckCompanion.Text("初始生命 ","Starting life ","初期ライフ ")+life;
    private List<DeckEntry> SideboardDisplayEntries=>selectedDeck?.format=="duelcommander"?selectedDeck.commanders:selectedDeck?.sideboard;
    private void OnSetupFormatChanged()
    {
        if (DeckCommander.IsFormat(SetupCardFormat) || SetupCardFormat==LimitedDraft.Commander || teamDropdown.value==1) {
            if (lifeInput.interactable) freeStartingLife = lifeInput.text;
        } else if (!lifeInput.interactable) {
            lifeInput.SetTextWithoutNotify(freeStartingLife);
        }
        if (creatingRoom) Refresh(); else RefreshFormatRules();
    }

    internal static string EventDescription(string key) => key switch {
        OnlineRoomConfig.Arkenstone => DeckCompanion.Text("以战斗伤害夺宝。持有者的生物得 +1/+1，结束步骤抓一张牌。\n持有者在维持时得 1 点胜利点，累计 3 点获胜。","Claim the Arkenstone through combat damage. Its holder buffs their creatures and draws at end step. Earn a point each upkeep. Three points win.","戦闘ダメージでアーケン石を奪い合う。所持者のクリーチャーは+1/+1。終了時に1枚引き、アップキープに1点を得る。計3点で勝利。"),
        OnlineRoomConfig.Dragonstorm => DeckCompanion.Text("各选一个氏族。累积阵营指示物以发动异能，全桌达到十五个时引发龙暴。","Choose a clan. Spend faction counters on abilities. At fifteen counters the Dragonstorm breaks.","氏族を選び、その能力に陣営カウンターを使用。合計15個で龍嵐が発生。"),
        OnlineRoomConfig.Pizza => DeckCompanion.Text("结束步骤获得神秘披萨。可以吃掉它，或装备给生物，打中玩家后送达并翻开奖励。","Receive a Mystery Pizza at your end step. Eat it or equip it and deliver it by dealing combat damage to a player.","終了時に謎のピザを入手。食べるか、装備してプレイヤーに戦闘ダメージを与えて配達。"),
        OnlineRoomConfig.MiddleEarth => DeckCompanion.Text("各选一个阵营。抓牌步骤后选择力量之戒；同类戒指放满时，你的阵营翻至诱惑面。","Choose a faction. After your draw step choose a ring. Filling its shared track flips your faction to Temptation.","陣営を選ぶ。ドロー・ステップ後に指輪を選び、共通の枠が埋まると自分の陣営が誘惑面になる。"),
        OnlineRoomConfig.Frontier => DeckCompanion.Text("结束步骤分配赏金。抢劫地点换取奖励，逃犯会被其他市民追捕。","Distribute bounty counters, rob a locale, and collect bounties on outlaws.","賞金を置き、場所を襲撃する。逃走中の相手から賞金を得られる。"),
        OnlineRoomConfig.Heroes => DeckCompanion.Text("招募英雄，按顺序完成五项任务。每项掷骰领奖，完成最终任务获胜。","Recruit a Hero and complete five quests in order. Roll for rewards and win on the fifth.","英雄を仲間にして順に五つのクエストを達成。報酬を得て最後に勝利する。"),
        OnlineRoomConfig.Ixalan => DeckCompanion.Text("施放足够大的咒语，或攻击至少两位对手以推进。选择空置地点，到达奇密理后选择一位神的祝福。","Cast a qualifying spell or attack two opponents to advance. Claim an unoccupied site, then a god at Chimil.","条件を満たす呪文を唱えるか対戦相手二人を攻撃し、空いている場所を経て神の祝福を得る。"),
        OnlineRoomConfig.Nauctis => DeckCompanion.Text("节选从广袤海域开始。各自坟墓场有至少20张永久物牌时进入雄伟大洋。","This excerpt starts in the preceding region. Reach the Grand Marine with 20 permanent cards in your own graveyard.","直前の海域から開始。自分の墓地にパーマネント・カードが20枚以上あると次の海域へ進む。"),
        OnlineRoomConfig.Loki => DeckCompanion.Text("洛基以 60 点生命先手，每回合选择诡计。英雄共享 60 点生命和回合，可替队友阻挡。\n清栈后轮到发起者的下家。英雄全员确认前可撤回，确认后洛基仍可响应。","Loki starts at 60, goes first and chooses tricks. Heroes share 60 life, turns and blocks. Once a hero’s stack clears, the next hero acts. Heroes vote to end each step and may cancel before unanimity. Loki can still respond.","ロキはライフ60点で先攻し、毎ターン策略を選ぶ。英雄はライフ60点とターンを共有し、仲間を守れる。スタックが空になったら起点の次の英雄が行動する。英雄全員が終了に同意するまで撤回でき、ロキも対応できる。"),
        _ => ""
    };

    private void RefreshFormatRules()
    {
        if(cardFormatDropdown==null||lifeInput==null)return;
        string format=OnlineMatchService.Instance?.LobbyState?.config?.formatId ?? SetupCardFormat;
        bool showBracket=format=="commander";
        bool canTeam=OnlineRoomConfig.AllowsGiant(format);
        if (!canTeam) teamDropdown.SetValueWithoutNotify(0);
        bool teamed=teamDropdown.value==1;
        setupGiantRules.gameObject.SetActive(teamed);
        if (teamed) roomEventDropdown.SetValueWithoutNotify(0);
        roomEventLabel.gameObject.SetActive(showBracket);
        roomEventDropdown.gameObject.SetActive(showBracket);
        if (!showBracket) roomEventDropdown.SetValueWithoutNotify(0);
        bool isSealed = SealedPool.Supports(format);
        roomEventDropdown.interactable=cardFormatDropdown.interactable && !teamed;
        bool hasVariant=DeckCommander.IsFormat(format);
        roomVariantLabel.gameObject.SetActive(hasVariant);
        roomVariantDropdown.gameObject.SetActive(hasVariant);
        roomBanlistLabel.gameObject.SetActive(hasVariant);
        roomBanlistDropdown.gameObject.SetActive(hasVariant);
        LayoutCreationForm(showBracket, isSealed, hasVariant);
        bool drafting=LimitedDraft.IsDraft(format);
        draftSetup.SetVisible(drafting);
        limitedModeLabel.gameObject.SetActive(isSealed);
        limitedMode.gameObject.SetActive(isSealed);
        limitedMode.interactable=cardFormatDropdown.interactable;
        sealedPacks.Root.gameObject.SetActive(isSealed && !drafting);
        hostButton.transform.parent.Find("Heading").GetComponent<UnityEngine.UI.Text>().text = drafting ? "轮抓设置" : isSealed ? "现开补充包" : "对局规则";
        teamLabel.gameObject.SetActive(!isSealed);
        teamDropdown.gameObject.SetActive(!isSealed);
        planarLabel.gameObject.SetActive(!isSealed);
        planarToggle.gameObject.SetActive(!isSealed);
        customContentToggle.gameObject.SetActive(!isSealed);
        noShuffleToggle.gameObject.SetActive(!isSealed);
        if (isSealed) {
            SetPlanarSwitch(false);
            noShuffleToggle.SetIsOnWithoutNotify(false);
            skipDeckCheckToggle.SetIsOnWithoutNotify(false);
        }
        bool eventSelected = showBracket && !teamed && roomEventDropdown.value != 0;
        setupEventRules.gameObject.SetActive(eventSelected);
        var eventField = (UnityEngine.RectTransform)roomEventDropdown.transform;
        bool showSeats = showBracket && !eventSelected && !teamed;
        roomSeatCountLabel.gameObject.SetActive(showSeats);
        roomSeatCount.gameObject.SetActive(showSeats);
        eventField.SetSizeWithCurrentAnchors(UnityEngine.RectTransform.Axis.Horizontal,eventSelected ? 430 : showSeats ? 408 : 580);
        eventField.anchoredPosition = new UnityEngine.Vector2(eventSelected ? -75 : showSeats ? -86 : 0,eventField.anchoredPosition.y);
        roomBracketLabel.gameObject.SetActive(showBracket);
        roomBracketDropdown.gameObject.SetActive(showBracket);
        teamDropdown.interactable=cardFormatDropdown.interactable && canTeam;
        RefreshPublicDecks(format,teamed,eventSelected);
        bool selectable = showSeats && !planarToggle.isOn && publicDecks == null;
        if (!selectable) roomSeatCount.SetValueWithoutNotify(1);
        roomSeatCount.interactable = selectable && cardFormatDropdown.interactable;
        int count = roomSeatCount.value + 3;
        roomSetupHeading.text = drafting ? "建立轮抓大厅" : showSeats
            ? DeckCompanion.Text($"建立 {count} 人房间",$"Create a {count}-player room",$"{count}人部屋を作成")
            : showBracket || teamed
            ? DeckCompanion.Text("建立四人房间","Create a four-player room","4人部屋を作成")
            : DeckCompanion.Text("建立双人房间","Create a two-player room","2人部屋を作成");
        bool command=DeckCommander.IsFormat(format),editable=cardFormatDropdown.interactable;
        bool conspiracy=drafting && format=="draft" && draftSetup?.Conspiracy==true;
        if(command || conspiracy || format==LimitedDraft.Commander)lifeInput.SetTextWithoutNotify(format is "commander" or LimitedDraft.Commander?"40":format=="brawl"?"25":"20");
        if(showBracket && EventKeys[roomEventDropdown.value]==OnlineRoomConfig.Loki)lifeInput.SetTextWithoutNotify("60");
        if(teamed)lifeInput.SetTextWithoutNotify(OnlineRoomConfig.GiantStartingLife(format).ToString());
        lifeInput.interactable=editable&&!command&&!conspiracy&&!teamed&&format!=LimitedDraft.Commander;
        bool singleGame=teamed || conspiracy || format is "commander" or "brawl" or LimitedDraft.Commander;
        if(singleGame)formatDropdown.SetValueWithoutNotify(0);
        formatDropdown.interactable=editable&&!singleGame;
        FixedRoomRule.Refresh(lifeInput);
        FixedRoomRule.Refresh(formatDropdown);
        FixedRoomRule.Refresh(teamDropdown);
        if (showBracket) FixedRoomRule.Refresh(roomEventDropdown);
        if((command || SealedPool.Supports(format))&&customContentToggle!=null)customContentToggle.SetIsOnWithoutNotify(false);
        if(customContentToggle!=null)customContentToggle.interactable=editable&&!command&&!SealedPool.Supports(format);
        UpdateCustomContentLabel();
        UpdateAnteLabel();
    }
    private async void MoveCommanderCard(DeckEntry entry,bool toCommand)
    {
        var deck=selectedDeck;
        try{await DeckEditorRules.LoadAsync();}
        catch(Exception){sideboardStatusText.text=DeckCompanion.Text("无法读取主将资料，请重试。","Commander data unavailable; retry.","統率者データを読み込めません。");return;}
        if(this==null||deck!=selectedDeck||SideboardEditingLocked||OnlineMatchService.Instance?.IsSpectator==true||OnlineMatchService.Instance?.LobbyState?.series?.betweenGames!=true)return;
        var database=CardDatabaseRepository.LoadAll();
        var source=toCommand?deck.cards:deck.commanders;
        entry=source.Find(e=>SamePrinting(e,entry));if(entry==null)return;
        var card=DeckRepository.ResolveCard(entry,database);
        if(toCommand&&(!DeckEditorRules.CanCommand(card,"duelcommander")||deck.commanders.Count>=2
            ||deck.commanders.Count==1&&!DeckEditorRules.CanPartner(DeckRepository.ResolveCard(deck.commanders[0],database),card))){
            sideboardStatusText.text=DeckCompanion.Text("请先将旧主将移回主牌，再放入新主将；两位主将必须能合法共同担任。","Return the old commander to the deck before replacing it. Two commanders must form a legal pair.","旧統率者をメインへ戻してから変更してください。2枚は適正な組み合わせが必要です。");return;
        }
        void Move(char color)
        {
            if(deck!=selectedDeck||SideboardEditingLocked||OnlineMatchService.Instance?.IsSpectator==true||
               OnlineMatchService.Instance?.LobbyState?.series?.betweenGames!=true||!source.Contains(entry))return;
            if(toCommand){
                var promoted=CloneEntry(entry);
                promoted.count=1;
                deck.commanders.Add(promoted);
                if(--entry.count==0)source.Remove(entry);
                DeckCommanderColors.Set(deck,deck.commanders.Count-1,color);
            }else if(DeckCommanderColors.Detach(deck,entry)){
                var existing=deck.cards.Find(e=>SamePrinting(e,entry));
                if(existing==null)deck.cards.Add(CloneEntry(entry));else existing.count+=entry.count;
            }
            deckRejection = null;
            DeckCopyOrder.Synchronize(deck);RefreshDeckSummary();RefreshSideboardControls(OnlineMatchService.Instance?.LobbyState?.series);
        }
        string name=toCommand?DeckCommanderColors.Name(entry.PrintingKey):null;
        if(name!=null)SpiresDialog.ShowCommander(transform,name,'-',Move);
        else Move('-');
    }
}
