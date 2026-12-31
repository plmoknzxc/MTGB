using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;
using ReplayState = OnlineMatchService.ReplayChoiceState;

public sealed partial class BattlefieldController
{
    private Canvas endCanvas;
    private RectTransform endShade;
    private Text resultHeading,resultSummary;
    private MenuThemeStyle resultTheme;
    private SeriesReplayPrompt seriesPrompt;
    private string LimitedRoomName()
    {
        var config = service.LobbyState.config;
        if (config.commanderDraft) return SealedPool.RoomName(LimitedDraft.Commander, null, true);
        return SealedPool.RoomName(config.formatId, config.sealedBoosters, config.draftDoublePick);
    }

    private string EndDestination(OnlineMatchEndedMessage ended) => service.IsSealedPlayer ? "返回" + LimitedRoomName() : service.IsLocalAiMatch ? "返回主菜单"
        : !service.IsSpectator && ended.series?.betweenGames==true ? "前往换备" : "返回房间";

    private string EndSummary(OnlineMatchEndedMessage ended)
    {
        var board=ended.finalView?.forge;
        if (service.IsSealedPlayer) return $"即将返回{LimitedRoomName()}，可用本次牌池调整牌组。";
        if (!ended.aborted && ended.winnerSeat>0 && board!=null) {
            if (board.commanderEvent==OnlineRoomConfig.Arkenstone) {
                var winner=Array.Find(board.players,p=>p.seat==ended.winnerSeat);
                if (Array.Exists(winner?.effectMarkers??Array.Empty<DuelCardView>(),c=>c.name=="山中之心" && c.markerStatus=="胜利点 3/3"))
                    return TapPaymentText("山中之心 · 阿肯宝石持有者累计获得 3 点胜利点。","Heart of the Mountain · The Arkenstone’s bearer reached 3 victory points.","山の心 · アーケン石の所持者が勝利点を3点獲得しました。");
            } else if (board.commanderEvent==OnlineRoomConfig.Loki && board.lokiSeat>0)
                return TapPaymentText($"诡计之神 · 第 {board.lokiSeat} 席担任洛基，其余三席组成英雄阵营。",$"God of Mischief · Seat {board.lokiSeat} was Loki. The other three seats were the Heroes.",$"いたずらの神 · 席{board.lokiSeat}がロキ、残る3席が英雄チーム。");
        }
        return GamePreferences.T("可以留在战场查看局面，准备好后再继续");
    }

    private void StyleEndResult(OnlineMatchEndedMessage ended)
    {
        var theme=HudTheme ?? (seriesPrompt!=null ? MenuThemeCatalog.Current : null);
        if(theme==null || resultTheme==theme)return;
        resultTheme=theme;
        paintedReplayChoice=null;
        bool replay=endReplaySection.gameObject.activeSelf;
        if(endShade==null){
            endShade=ReplayWidgets.Panel(endCanvas.transform,"BattlefieldShade",0,0,0,0,theme.DialogShade);
            endShade.anchorMin=Vector2.zero;endShade.anchorMax=Vector2.one;
            endShade.offsetMin=endShade.offsetMax=Vector2.zero;
            endShade.SetAsFirstSibling();
            endShade.GetComponent<Image>().raycastTarget=true;
        }
        Color shade=theme.DialogShade;shade.a=.54f;
        endShade.GetComponent<Image>().color=shade;
        endShade.gameObject.SetActive(endDialog.gameObject.activeSelf);
        if(seriesPrompt!=null){
            seriesPrompt.Style(theme);
            return;
        }
        endDialog.sizeDelta=new Vector2(800,replay?388:250);
        MenuVisualTheme.StyleDeckDialogSurface(endDialog,resultHeading,98);
        var panorama=endDialog.Find("DialogLintel/Panorama").GetComponent<Image>();
        panorama.color=new Color(1,1,1,.50f);
        MenuTypography.Use(resultSummary,MenuTypography.Face.Control);
        resultSummary.color=theme.Silver;
        resultSummary.alignment=TextAnchor.MiddleLeft;
        resultSummary.rectTransform.sizeDelta=new Vector2(728,56);
        resultSummary.rectTransform.anchoredPosition=new Vector2(0,replay?63:-7);
        if(ended.series?.bestOf is 3 or 5){
            var series=ended.series;
            int game=Mathf.Max(1,series.gameNumber-(series.betweenGames?1:0));
            string gameLabel=TapPaymentText($"第 {game} 局",$"Game {game}",$"第{game}ゲーム");
            resultSummary.text=$"BO{series.bestOf}   ·   {gameLabel}     {PlayerDisplayName(1)}  {series.player1Wins} — {series.player2Wins}  {PlayerDisplayName(2)}";
            resultSummary.GetComponent<PreferenceText>().Literal=true;
            resultSummary.resizeTextForBestFit=true;
            resultSummary.resizeTextMinSize=14;
            resultSummary.resizeTextMaxSize=22;
        }
        endReplaySection.anchoredPosition=new Vector2(0,-28);
        StyleEndReplaySection(theme);
        foreach(var button in endDialog.GetComponentsInChildren<Button>(true)){
            MenuVisualTheme.StyleDeckTool(button,button==returnEndReviewButton);
            if(button!=saveEndReplay && button!=skipEndReplay)DisabledButtonVisual.Bind(button);
        }
        var secondary=(RectTransform)endViewFieldButton.transform;
        var primary=(RectTransform)returnEndReviewButton.transform;
        float footerY=replay?-141:-78;
        secondary.anchoredPosition=new Vector2(-220,footerY);secondary.sizeDelta=new Vector2(288,54);
        primary.anchoredPosition=new Vector2(151,footerY);primary.sizeDelta=new Vector2(426,54);
    }
    private RectTransform endDialog, endDetail, endReplaySection;
    private Text endReplayTitle, endReplayLabel;
    private Button saveEndReplay, skipEndReplay, leaveReviewButton, returnEndReviewButton, endViewFieldButton;
    private string reviewedMatch;
    private string resultBoardMatch;
    private ReplayState? paintedReplayChoice;
    private bool paintedSaveAvailable;
    private int replayChoiceRevision;
    private void PresentResultBoard(OnlineMatchEndedMessage ended)
    {
        var snapshot=ended.finalView?.forge;
        if((snapshot?.players?.Length??0)<2)snapshot=service.DuelView?.forge;
        if((snapshot?.players?.Length??0)<2)snapshot=view;
        if(snapshot!=null){snapshot.awaitingInput=false;snapshot.inputPending=false;snapshot.request=null;}
        submitted=false;
        Present(snapshot,service.IsSpectator?1:service.LocalSeat,false,null,null,"本局已结束 · 可继续查看局面");
        if(controlModeButton!=null)controlModeButton.gameObject.SetActive(false);
        if(integrated){SetText("PriorityPill/Text","本局已结束");Node("CornerCluster/ControlRow").gameObject.SetActive(false);}
    }
    private void PresentEndReview()
    {
        var ended = service.EndReview;
        if (resultBoardMatch != ended.matchId) {
            PresentResultBoard(ended);
            resultBoardMatch = ended.matchId;
        }
        if (!ended.aborted && combatStrikeAge < BattlefieldWorldCard.AttackLungeDuration)
            return;
        if (reviewedMatch != ended.matchId && !ended.aborted && (ended.winnerSeat > 0 || ended.localPlayerConceded) && service.LocalSeat > 0 && !service.IsSpectator)
            GameAudio.Play(OnlineRoomConfig.SeatWon(ended.finalView?.forge ?? view,ended.winnerSeat,service.LocalSeat) ? TableSound.Victory : TableSound.Defeat);
        if (service.CurrentPuzzle is LocalPuzzle puzzle)
        {
            if (reviewedMatch == ended.matchId) { if(service.OffersEndReplay)RefreshEndReplayChoice(); return; }
            reviewedMatch = ended.matchId;
            seriesPrompt=null;
            endCanvas = ReplayWidgets.Canvas("PuzzleResult", 600);
            var shade = ReplayWidgets.Panel(endCanvas.transform, "Shade", 0, 0, 0, 0, new Color(.03f,.03f,.05f,.68f));
            shade.anchorMin = Vector2.zero; shade.anchorMax = Vector2.one; shade.offsetMin = shade.offsetMax = Vector2.zero;
            bool replay=service.OffersEndReplay;
            endDialog = ReplayWidgets.Panel(shade, "Result", 0, 0, 800, replay?390:268, MenuVisualTheme.ArchivePanel);
            string outcome = ended.aborted ? "残局中止" : ended.winnerSeat == 1 ? "残局破解" : "挑战未完成";
            var heading = ReplayWidgets.Label(endDialog, outcome, 0, replay?180:119, 720, 64, 38);
            MenuVisualTheme.StyleDeckDialogSurface(endDialog, heading, 94);
            var summary=ReplayWidgets.Label(endDialog, ended.aborted ? ended.reason : puzzle.title + "   ·   " + puzzle.Objective, 0, replay?60:0, 720, 72, 24);
            if(!ended.aborted && summary.preferredWidth>summary.rectTransform.rect.width)
                summary.text=puzzle.title+"\n"+puzzle.Objective;
            if(replay){
                BuildEndReplayChoice(true);
                endReplaySection.anchoredPosition=new Vector2(0,-29);
                StyleEndReplaySection(HudTheme);
                RefreshEndReplayChoice();
            }
            float footer=replay?-142:-83;
            MenuVisualTheme.StyleDeckTool(ReplayWidgets.Button(endDialog, "返回残局列表", -180, footer, 352, () => service.LeavePuzzle(false)));
            MenuVisualTheme.StyleDeckTool(ReplayWidgets.Button(endDialog, "再次挑战", 180, footer, 352, () => service.LeavePuzzle(true)), true);
            if(!ended.aborted)service.PreparePuzzleOpening(service.PuzzleEditorSource,endDialog.gameObject);
            return;
        }
        if (reviewedMatch != ended.matchId)
        {
            reviewedMatch = ended.matchId;
            paintedReplayChoice=null;
            endCanvas = ReplayWidgets.Canvas("MatchResult", 600);
            string winner = OnlineRoomConfig.WinnerLabel(ended.finalView?.forge,ended.winnerSeat,PlayerDisplayName(ended.winnerSeat));
            string title = ended.localPlayerConceded ? TapPaymentText("你已认输","You conceded","投了しました") :
                ended.aborted ? "对局中止" : ended.winnerSeat == 0 ? "本局平局" : TapPaymentText(winner+" 获胜",winner+" wins",winner+"の勝利");
            bool hasReplayChoice=service.OffersEndReplay;
            var games=hasReplayChoice ? ended.replaySeries?.games : null;
            bool showSeries=games is { Length: > 0 } && ended.series?.finished==true;
            endDialog = ReplayWidgets.Panel(endCanvas.transform, "Result", 0, 30, 720, hasReplayChoice?350:260, new Color(.075f,.075f,.095f,.98f));
            var heading = ReplayWidgets.Label(endDialog, title, 0, hasReplayChoice?125:80, 650, 82, 40, TextAnchor.MiddleCenter);
            if(!ended.aborted&&ended.winnerSeat>0)SetNamedPlayerText(heading,title);
            heading.fontStyle = FontStyle.Bold; heading.color = Gold;
            var subtitle=ReplayWidgets.Label(endDialog, EndSummary(ended), 0, hasReplayChoice?62:18, 650, 40, 19, TextAnchor.MiddleCenter);
            subtitle.color=new Color(.68f,.71f,.76f);
            BuildEndReplayChoice(hasReplayChoice && !showSeries);
            float actionsY=hasReplayChoice?-116:-72;
            endViewFieldButton=ReplayWidgets.Button(endDialog, "查看战场", -204, actionsY, 216, ViewBattlefield);
            StyleFieldShortcut(endViewFieldButton,false);
            endViewFieldButton.interactable=view?.players?.Length>=2;
            returnEndReviewButton=ReplayWidgets.Button(endDialog, EndDestination(ended), 140, actionsY, 344, () => service.LeaveEndReview(false), true);
            // Result buttons retain the user's font size while the dialog is
            // hidden and reopened; ReplayWidgets' generic best-fit is unsuitable here.
            foreach (var label in endDialog.GetComponentsInChildren<Text>(true))
            {
                label.resizeTextForBestFit = false;
                label.GetComponent<PreferenceText>()?.Apply();
            }
            resultHeading=heading;resultSummary=subtitle;resultTheme=null;
            seriesPrompt=showSeries ? new SeriesReplayPrompt(endDialog,heading,subtitle,games,ended.series,
                endViewFieldButton,returnEndReviewButton,service.DecideSeriesReplays) : null;
            leaveReviewButton = Button(integrated ? Node("GearBox") : surface, "LeaveReview", TapPaymentText("返回结算","Results menu","結果に戻る"),
                new Vector2(110, 0), new Vector2(152, 44), ReopenEndResult, Ink);
            PreferenceText.SetSize(leaveReviewButton.GetComponentInChildren<Text>(),19);
            StyleFieldShortcut(leaveReviewButton,true);
            // Keep the existing settings-adjacent position clickable over a
            // readonly card browser, which is raised within the battlefield canvas.
            SetOverlayLayer((RectTransform)leaveReviewButton.transform,(HudTheme!=null?InspectLayerOffset:DecisionLayerOffset)+2,true);
            leaveReviewButton.gameObject.SetActive(false);
        }
        StyleEndResult(ended);
        // The result canvas remains hidden while the player reviews the field.
        // Its label still needs updating without querying only active children.
        returnEndReviewButton.GetComponentInChildren<Text>(true).text=GamePreferences.T(EndDestination(ended));
        RefreshEndReplayChoice();
    }

    private void BuildEndReplayChoice(bool visible)
    {
        paintedReplayChoice=null;
        endReplaySection=ReplayWidgets.Panel(endDialog,"ReplayChoice",0,-20,-72,100,new Color(.11f,.13f,.16f));
        endReplaySection.anchorMin=new Vector2(0,.5f);
        endReplaySection.anchorMax=new Vector2(1,.5f);
        endReplaySection.gameObject.SetActive(visible);
        saveEndReplay=skipEndReplay=null;
        if(!visible)return;
        const float inset=16, gap=12, choiceWidth=142, columnGap=18, verticalInset=8;
        var viewport=ReplayWidgets.Panel(endReplaySection,"ReplayMessage",0,0,0,0,Color.clear);
        viewport.anchorMin=Vector2.zero;viewport.anchorMax=Vector2.one;
        viewport.offsetMin=new Vector2(inset,verticalInset);
        viewport.offsetMax=new Vector2(-(inset+2*choiceWidth+gap+columnGap),-verticalInset);
        viewport.gameObject.AddComponent<RectMask2D>();
        var content=ReplayWidgets.Rect(viewport,"Text",0,0,0,0);
        content.anchorMin=Vector2.up;content.anchorMax=Vector2.one;content.pivot=Vector2.up;
        var group=content.gameObject.AddComponent<VerticalLayoutGroup>();
        group.childAlignment=TextAnchor.MiddleLeft;
        group.spacing=4;
        group.childControlHeight=group.childControlWidth=group.childForceExpandWidth=true;
        group.childForceExpandHeight=false;
        content.gameObject.AddComponent<LayoutElement>().minHeight=endReplaySection.rect.height-2*verticalInset;
        content.gameObject.AddComponent<ContentSizeFitter>().verticalFit=ContentSizeFitter.FitMode.PreferredSize;
        endReplayTitle=ReplayWidgets.Label(content,TapPaymentText("本局录像","Match replay","対戦リプレイ"),0,0,0,0,23);
        endReplayLabel=ReplayWidgets.Label(content,"",0,0,0,0,18);
        var scroll=viewport.gameObject.AddComponent<ScrollRect>();
        scroll.viewport=viewport;scroll.content=content;scroll.horizontal=false;
        scroll.movementType=ScrollRect.MovementType.Clamped;scroll.scrollSensitivity=28;
        Button Choice(string caption,float right,float width,Action click)
        {
            var b=ReplayWidgets.Button(endReplaySection,caption,right,0,width,click);
            var rect=(RectTransform)b.transform;
            rect.anchorMin=rect.anchorMax=rect.pivot=new Vector2(1,.5f);
            rect.sizeDelta=new Vector2(width,48);
            var label=b.GetComponentInChildren<Text>();
            label.rectTransform.anchorMin=Vector2.zero;label.rectTransform.anchorMax=Vector2.one;
            label.rectTransform.offsetMin=new Vector2(12,0);label.rectTransform.offsetMax=new Vector2(-12,0);
            label.horizontalOverflow=HorizontalWrapMode.Wrap;
            label.resizeTextMinSize=12;label.resizeTextMaxSize=24;
            label.alignment=TextAnchor.MiddleCenter;label.alignByGeometry=true;
            PreferenceText.SetSize(label,18);
            return b;
        }
        saveEndReplay=Choice("保存录像",-(inset+choiceWidth+gap),choiceWidth,()=>service.DecideEndReplay(true));
        skipEndReplay=Choice("不保存",-inset,choiceWidth,()=>service.DecideEndReplay(false));
    }

    private void StyleEndReplaySection(MenuThemeStyle theme)
    {
        if(theme==null || !endReplaySection.gameObject.activeSelf)return;
        endReplaySection.GetComponent<Image>().color=theme.Recess;
        MenuVisualTheme.SectionTop(endReplaySection,theme.Etching);
        MenuTypography.Use(endReplayTitle,MenuTypography.Face.Control);
        MenuTypography.Use(endReplayLabel,MenuTypography.Face.Control);
        endReplayTitle.color=theme.ArchivePaper;
        endReplayLabel.color=theme.Silver;
    }

    private void RefreshEndReplayChoice()
    {
        if(seriesPrompt!=null) {
            seriesPrompt.Refresh(service.ReplayChoice,service.EndReplayStatus);
            return;
        }
        if (saveEndReplay != null)
        {
            var state=service.ReplayChoice;
            endReplayLabel.text=state==ReplayState.Undecided && service.EndReplayStatus=="是否保存本局录像？" ? (service.CurrentPuzzle!=null
                ? TapPaymentText("直接返回或重试将不保存录像。","No autosave on exit or retry.","戻る・再挑戦では自動保存なし。")
                : TapPaymentText("直接离开结算将不保存录像。","No autosave on exit.","終了時は自動保存されません。"))
                : GamePreferences.T(service.EndReplayStatus);
            bool available=state!=ReplayState.Skipped || service.CanRequestEndReplay;
            if(paintedReplayChoice==state && paintedSaveAvailable==available && replayChoiceRevision==GamePreferences.Revision)return;
            paintedSaveAvailable=available;
            paintedReplayChoice=state;replayChoiceRevision=GamePreferences.Revision;
            bool selected=state is ReplayState.Waiting or ReplayState.Saving or ReplayState.Saved;
            bool locked=state is ReplayState.Saving or ReplayState.Saved or ReplayState.Unavailable;
            string saveLabel=state switch{
                ReplayState.Waiting=>TapPaymentText("已选保存","Save selected","保存を選択済み"),
                ReplayState.Saving=>TapPaymentText("正在保存…","Saving…","保存中…"),
                ReplayState.Saved=>TapPaymentText("已保存","Saved","保存済み"),
                ReplayState.Failed=>TapPaymentText("重试保存","Retry save","保存を再試行"),
                ReplayState.Unavailable=>TapPaymentText("录像不可用","Unavailable","保存不可"),
                _=>GamePreferences.T("保存录像")
            };
            PaintReplayButton(saveEndReplay,saveLabel,selected,available&&!locked&&!selected);
            bool skipped=state==ReplayState.Skipped;
            PaintReplayButton(skipEndReplay,skipped?TapPaymentText("已跳过","Skipped","スキップ済み"):GamePreferences.T("不保存"),skipped,!locked&&!skipped);
        }
    }

    private static void PaintReplayButton(Button button,string caption,bool selected,bool interactive)
    {
        MenuVisualTheme.StyleDeckTool(button,selected);
        var label=button.GetComponentInChildren<Text>(true);
        label.GetComponent<PreferenceText>().Literal=true;
        label.text=caption;
        label.GetComponent<PreferenceText>().Apply();
        var colors=button.colors;
        if(selected)colors.disabledColor=colors.normalColor;
        button.colors=colors;
        button.interactable=interactive;
        button.targetGraphic.CrossFadeColor(interactive||selected?colors.normalColor:colors.disabledColor,0,true,true);
    }

    private void ContinueEndReview()
    {
        endDialog.gameObject.SetActive(false);
        if(endShade!=null)endShade.gameObject.SetActive(false);
        leaveReviewButton.gameObject.SetActive(true);
        RefreshBattlefieldViewControls();
    }

    private void ReopenEndResult()
    {
        CloseReviewCards();
        leaveReviewButton.gameObject.SetActive(false);
        endDialog.gameObject.SetActive(true);
        if(endShade!=null)endShade.gameObject.SetActive(true);
        endDialog.SetAsLastSibling();
        RefreshBattlefieldViewControls();
    }

    private void CloseReviewCards()
    {
        browsedZone=null;browsedComponentId=0;zoneBrowserSignature=null;
        if (cardSelectionOverlay != null) cardSelectionOverlay.gameObject.SetActive(false);
        if (endDetail != null) Destroy(endDetail.gameObject);
        selectionLayoutKey = null;
        cardSelectionReadOnly=false;
    }

    private void ShowReviewCards(string title, DuelCardView[] cards)
    {
        if (endDialog!=null && endDialog.gameObject.activeSelf) return;
        CloseReviewCards();
        selectionPage = 0;
        RenderCardSelection(new DuelRequest {
            kind = "ReviewCards", options = Array.Empty<DuelOption>(),
            previewCards = cards ?? Array.Empty<DuelCardView>()
        }, title);
    }

    private string PickerDetailText(DuelCardView card)
    {
        if(card.faceDown)return GamePreferences.T("牌背");
        string rules=PrintedRuleText(card,card.currentRules??card.originalRules);
        if(rules==null && ComponentDefinition(card,false) is CardDefinition definition) {
            var face=definition.features?.FirstOrDefault(f=>f.cardName==card.name);
            rules=face==null?GamePreferences.CardRules(definition):GamePreferences.FeatureRules(face);
        }
        string type=VisibleCardType(card);
        if(card.creature)type+="   "+card.power+" / "+card.toughness;
        return string.IsNullOrEmpty(rules)?type:type+"\n\n"+rules;
    }

    private void ShowReviewDetail(DuelCardView card)
    {
        if(endDetail!=null){endDetail.gameObject.SetActive(false);Destroy(endDetail.gameObject);}
        var list=selectionPanel;
        list.gameObject.SetActive(false);
        endDetail=DrawChoiceDetail(cardSelectionOverlay,card,()=>{
            endDetail=null;
            if(list!=null)list.gameObject.SetActive(true);
        });
    }

    private void InspectWindowCard(RectTransform window,DuelCardView card)
    {
        if(window==null||!window.gameObject.activeInHierarchy||window.Find("ChoiceDetailShade")!=null)return;
        // Make the detail page a child of this decision so a replaced request also removes it.
        var shade=Panel(window,"ChoiceDetailShade",Vector2.zero,surface.rect.size*2,new Color(.025f,.032f,.048f,.93f));
        DrawChoiceDetail(shade,card,()=>{shade.gameObject.SetActive(false);Destroy(shade.gameObject);});
    }

    private RectTransform DrawChoiceDetail(RectTransform host,DuelCardView card,Action onBack)
    {
        bool themed=HudTheme!=null;
        float height=Mathf.Min(themed?760:660,surface.rect.height-32);
        float width=Mathf.Min(themed?460:380,surface.rect.width-32);
        var detail=ReplayWidgets.Panel(host,"ReviewDetail",0,0,width,height,Ink);
        if(themed){
            StyleZoneSheet(detail);
            string title=card.faceDown?TapPaymentText("牌背","Card back","カード裏面"):GamePreferences.CardFaceName(card.name);
            var name=Label(detail,"Title",title,new Vector2(0,height*.5f-30),new Vector2(width-48,42),24,HudText);
            MenuTypography.Use(name,MenuTypography.Face.Heading);name.alignment=TextAnchor.MiddleLeft;
            MenuTypography.OutlineOnArt(name);
            name.resizeTextForBestFit=true;name.resizeTextMinSize=14;name.resizeTextMaxSize=24;
        }
        string cost=themed?PickerCostText(card):"";
        float costHeight=cost.Length>0?Mathf.Ceil(26*GamePreferences.TextScale)+6:0;
        if(costHeight>0)PresentPickerCost(detail,cost,width-44,54,costHeight);
        float artWidth=Mathf.Min(width-44,(height-158-costHeight)/1.4f);
        var artwork=Panel(detail,"Artwork",new Vector2(0,4-costHeight/2),new Vector2(artWidth,artWidth*1.4f),Ink);
        TryBattlefieldArt(card,out var sprite);
        var image=artwork.GetComponent<Image>();image.sprite=sprite;image.preserveAspect=true;
        image.color=sprite==null?Ink:Color.white;
        bool componentFace=PresentComponentFace(artwork,card);
        if(IsPreparedSpell(card))PresentPreparedSpellFace(artwork,card,artwork.sizeDelta);
        if(!themed)PresentLegacyCost(artwork,card);
        if(sprite==null&&!componentFace&&!IsPreparedSpell(card)) {
            var size=artwork.sizeDelta-new Vector2(24,24);
            var content=Scroll(artwork,"RulesScroll",Vector2.zero,size);
            var rules=Label(content,"CardRules",card.faceDown?GamePreferences.T("牌背"):
                (themed?"":GamePreferences.CardFaceName(card.name)+"\n\n")+PickerDetailText(card),
                Vector2.zero,new Vector2(size.x-12,size.y),20,Paper);
            rules.supportRichText=false;rules.resizeTextForBestFit=false;rules.alignment=TextAnchor.UpperLeft;
            PreferenceText.SetSize(rules,20);
            rules.rectTransform.anchorMin=rules.rectTransform.anchorMax=rules.rectTransform.pivot=new Vector2(.5f,1);
            float textHeight=Mathf.Max(size.y,Mathf.Ceil(rules.preferredHeight)+8);
            rules.rectTransform.sizeDelta=new Vector2(size.x-12,textHeight);
            content.sizeDelta=new Vector2(size.x,textHeight);
            content.parent.GetComponent<ScrollRect>().vertical=textHeight>size.y;
        }
        var back=ReplayWidgets.Button(detail,TapPaymentText("返回列表","Back to list","一覧に戻る"),themed?width*.5f-99:0,-height*.5f+34,158,()=>{
            detail.gameObject.SetActive(false);Destroy(detail.gameObject);
            onBack();
        });
        if(themed)StyleZoneButton(back);
        return detail;
    }
}

// The final results screen and a recovered series in the lobby share the
// same selector. Keep the selection local until the player makes one decision.
public sealed class SeriesReplayPrompt
{
    const int VisibleRows=5;
    const float Pitch=64, Width=820, Header=90;
    readonly RectTransform dialog;
    readonly Text heading,score,status,caption,who,time;
    readonly Toggle[] rows;
    readonly (Text number,Text winner,Text duration)[] cells;
    readonly Toggle all;
    readonly Button view,leave,save,skip;
    readonly OnlineSeriesReplay[] games;
    MenuThemeStyle theme;
    ReplayState? state;

    static string L(string cn,string en,string ja) => GamePreferences.Language switch {
        "zh-CN"=>cn,"ja-JP"=>ja,_=>en
    };

    internal SeriesReplayPrompt(RectTransform panel,Text title,Text summary,OnlineSeriesReplay[] entries,
        OnlineSeriesState series,Button field,Button back,Action<string[]> decide)
    {
        dialog=panel;heading=title;score=summary;view=field;leave=back;
        games=entries.OrderBy(g=>g.gameNumber).ToArray();
        float listHeight=Pitch*Math.Min(VisibleRows,games.Length);
        float height=Header+66+listHeight+100;
        float top=height/2, footer=50-top;
        dialog.anchoredPosition=Vector2.zero;
        dialog.sizeDelta=new Vector2(Width,height);
        if(series!=null) {
            var winner=games.LastOrDefault(g=>g.winnerSeat>0 && g.winnerSeat==series.winnerSeat)?.winnerName;
            if(!string.IsNullOrWhiteSpace(winner))
                Literal(heading,L(winner+" 获胜",winner+" wins",winner+"の勝利"));
            int first=series.winnerSeat==2?series.player2Wins:series.player1Wins;
            int second=series.winnerSeat==2?series.player1Wins:series.player2Wins;
            Literal(score,$"BO{series.bestOf}   ·   {first} — {second}");
        } else Literal(score,L($"共 {games.Length} 局",$"{games.Length} games",$"全{games.Length}ゲーム"));
        Place(score.rectTransform,248,top-Header/2,250,62);
        score.alignment=TextAnchor.MiddleRight;
        PreferenceText.SetSize(score,26);
        float headY=top-Header-34;
        all=ReplayWidgets.PreferenceToggle(panel,"SelectAll",L("全选","All","すべて"),true,selected=>{
            foreach(var row in rows)row.SetIsOnWithoutNotify(selected);
            PaintSelection();
        });
        Place((RectTransform)all.transform,-261,headY,196,46);
        who=Cell(panel,L("获胜玩家","Winner","勝者"),-7,headY,354,19);
        time=Cell(panel,L("时长","Duration","時間"),268,headY,142,19,TextAnchor.MiddleRight);
        float listCenter=top-Header-66-listHeight/2;
        var content=panel;
        if(games.Length>VisibleRows) {
            // A drawn game need not count toward the number of wins.
            ReplayWidgets.VerticalScroll(panel,"SeriesList",0,listCenter,750,listHeight,out content);
            content.sizeDelta=new Vector2(0,games.Length*Pitch);
            listCenter=0;
        }
        rows=new Toggle[games.Length];
        cells=new (Text,Text,Text)[games.Length];
        for(int i=0;i<games.Length;i++) {
            var game=games[i];
            int n=game.gameNumber;
            var row=rows[i]=ReplayWidgets.PreferenceToggle(content,"Game"+n,
                L($"第 {n} 局",$"Game {n}",$"第{n}ゲーム"),true,_=>PaintSelection());
            Place((RectTransform)row.transform,0,listCenter+((games.Length-1)*.5f-i)*Pitch,744,Pitch-4);
            row.targetGraphic.rectTransform.anchoredPosition=new Vector2(32,0);
            var label=row.GetComponentInChildren<Text>();
            label.rectTransform.offsetMin=new Vector2(60,0);
            label.rectTransform.offsetMax=new Vector2(-562,0);
            PreferenceText.SetSize(label,22);
            string winner=game.winnerSeat<=0 ? L("平局","Draw","引き分け")
                : !string.IsNullOrWhiteSpace(game.winnerName) ? game.winnerName
                : L($"玩家 {game.winnerSeat}",$"Player {game.winnerSeat}",$"プレイヤー{game.winnerSeat}");
            cells[i]=(label,Cell(row.transform,winner,-7,0,354,23),
                Cell(row.transform,ReplayWidgets.TimeText(game.duration),268,0,142,22,TextAnchor.MiddleRight));
        }
        if(view!=null)Place((RectTransform)view.transform,-272,footer,202,54);
        if(leave!=null)Place((RectTransform)leave.transform,238,footer,270,54);
        status=Cell(panel,"",-34,footer,250,18,TextAnchor.MiddleCenter);
        skip=ReplayWidgets.Button(panel,GamePreferences.T("不保存"),38,footer,178,()=>decide(Array.Empty<string>()));
        save=ReplayWidgets.Button(panel,"SaveSelected",260,footer,226,()=>{
            var selected=games.Where((_,i)=>rows[i].isOn).Select(g=>g.matchId).ToArray();
            if(selected.Length>0)decide(selected);
        },true);
        caption=save.GetComponentInChildren<Text>();
        DisabledButtonVisual.Bind(save);
        if(view!=null)DisabledButtonVisual.Bind(view);
    }

    static void Place(RectTransform rect,float x,float y,float width,float height)
    {
        rect.sizeDelta=new Vector2(width,height);
        rect.anchoredPosition=new Vector2(x,y);
    }
    static void Literal(Text text,string value)
    {
        var binding=text.GetComponent<PreferenceText>();
        binding.Literal=true;
        text.text=value;
        binding.Apply();
    }
    static Text Cell(Transform parent,string value,float x,float y,float width,int size,TextAnchor alignment=TextAnchor.MiddleLeft)
    {
        var text=ReplayWidgets.Label(parent,"",x,y,width,50,size,alignment);
        text.resizeTextForBestFit=true;
        text.resizeTextMinSize=13;
        text.resizeTextMaxSize=size;
        Literal(text,value);
        return text;
    }

    internal void Style(MenuThemeStyle style)
    {
        theme=style;
        MenuVisualTheme.StyleDeckDialogSurface(dialog,heading,Header);
        heading.rectTransform.offsetMax=new Vector2(-305,0);
        heading.resizeTextForBestFit=true;
        heading.resizeTextMinSize=16;
        heading.resizeTextMaxSize=38;
        MenuTypography.Use(score,MenuTypography.Face.Control);
        MenuTypography.OutlineOnArt(score);
        score.color=theme.ArchivePaper;
        who.color=time.color=status.color=theme.Silver;
        MenuVisualTheme.StyleDeckTool(save,true);
        MenuVisualTheme.StyleDeckTool(skip);
        if(view!=null)MenuVisualTheme.StyleDeckTool(view);
        if(leave!=null)MenuVisualTheme.StyleDeckTool(leave,true);
        foreach(var cell in cells) {
            cell.winner.color=theme.ArchivePaper;
            cell.duration.color=theme.Silver;
        }
        PaintSelection();
    }

    void PaintSelection()
    {
        int count=rows.Count(r=>r.isOn);
        all.SetIsOnWithoutNotify(count==rows.Length);
        MenuVisualTheme.StylePreferenceToggle(all);
        for(int i=0;i<rows.Length;i++) {
            var row=rows[i];
            MenuVisualTheme.StylePreferenceToggle(row);
            row.GetComponent<Image>().color=row.isOn ? Color.Lerp(theme.Recess,theme.MainAccent,.13f) : theme.Recess;
            cells[i].number.color=row.isOn ? theme.MainAccent : theme.Silver;
        }
        save.interactable=count>0;
        Literal(caption,L($"保存录像 ({count})",$"Save replays ({count})",$"保存 ({count})"));
    }

    internal void Refresh(ReplayState next,string message)
    {
        if(status.text!=message)status.text=GamePreferences.T(message??"");
        if(state==next)return;
        state=next;
        bool pending=next==ReplayState.Undecided;
        foreach(var row in rows) {
            row.interactable=pending;
            if(next==ReplayState.Skipped)row.SetIsOnWithoutNotify(false);
        }
        all.interactable=pending;
        skip.gameObject.SetActive(pending);
        save.gameObject.SetActive(pending);
        status.gameObject.SetActive(!pending);
        if(leave!=null)leave.gameObject.SetActive(!pending);
        PaintSelection();
    }

    static Canvas popup;
    internal static void CloseRecovered()
    {
        if(popup==null || popup.name!="SeriesReplay")return;
        popup.gameObject.SetActive(false);
        UnityEngine.Object.Destroy(popup.gameObject);
        popup=null;
    }
    public static void Show(OnlineMatchService service)
    {
        if(service.SeriesReplays is { Length: > 0 } games)
            Open(games,service.DecideSeriesReplays);
    }

    static void Open(OnlineSeriesReplay[] games,Action<string[]> decide,OnlineSeriesState preview=null)
    {
        if(popup!=null)return;
        var canvas=popup=ReplayWidgets.Canvas(preview==null?"SeriesReplay":"SeriesReplayPreview",850);
        // Recovered offers can arrive just before the room scene replaces
        // the sideboarding screen. Keep the question until the player replies.
        if(preview==null)UnityEngine.Object.DontDestroyOnLoad(canvas.gameObject);
        var theme=MenuThemeCatalog.Current;
        var shade=ReplayWidgets.Panel(canvas.transform,"Shade",0,0,0,0,theme.DialogShade);
        shade.anchorMin=Vector2.zero;shade.anchorMax=Vector2.one;shade.offsetMin=shade.offsetMax=Vector2.zero;
        var panel=ReplayWidgets.Panel(shade,"Result",0,0,0,0,theme.ArchivePanel);
        var title=ReplayWidgets.Label(panel,L("比赛录像","Match replays","リプレイ"),0,0,0,0,38);
        var score=ReplayWidgets.Label(panel,"",0,0,0,0,24);
        void Close() {
            popup=null;
            canvas.gameObject.SetActive(false);
            UnityEngine.Object.Destroy(canvas.gameObject);
        }
        var view=preview==null?null:ReplayWidgets.Button(panel,"查看战场",0,0,202,Close);
        var prompt=new SeriesReplayPrompt(panel,title,score,games,preview,view,null,ids=>{
            Close();
            decide?.Invoke(ids);
        });
        prompt.Style(theme);
        prompt.Refresh(ReplayState.Undecided,"");
    }

#if UNITY_EDITOR
    public static void Preview()
    {
        var games=new[]{ 681, 1109, 422, 987, 1508 }.Select((duration,i)=>new OnlineSeriesReplay {
            gameNumber=i+1,matchId="sample-"+i,duration=duration,winnerSeat=i%2+1,
            winnerName=i%2==0?"晨星":"月白"
        }).ToArray();
        Open(games,null,new OnlineSeriesState {bestOf=5,winnerSeat=1,player1Wins=3,player2Wins=2,finished=true});
    }
#endif
}
