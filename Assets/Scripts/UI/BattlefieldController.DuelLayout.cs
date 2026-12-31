using System;
using System.Linq;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class BattlefieldController
{
    private readonly Dictionary<string,string> counterLaneKeys=new Dictionary<string,string>();
    private static string SeriesPresentationKey(OnlineSeriesState series)=>series==null?"":series.bestOf+"/"+series.player1Wins+"/"+series.player2Wins;
    private void PresentPlayerSummary(string plate,DuelPlayerView player,OnlineSeriesState series)
    {
        bool four=IsFourPlayerScene;
        bool commander=DeckCommander.IsFormat(view?.formatId)||player.commanderCastCounts is {Length:>0}
            ||player.commanders?.Any(c=>c?.commander==true)==true;
        int slots=series?.WinsRequired??1;
        bool showWins=!four&&slots>1;
        float left=four?-118:HudTheme!=null?-82:-99;
        const float subtitleY=-19;
        var name=SceneText(plate+"/Name").rectTransform;
        float columnWidth=four?184:HudTheme!=null?140:148;
        float winsWidth=slots*16;
        bool besideName=showWins&&commander;
        name.sizeDelta=new Vector2(besideName?columnWidth-winsWidth-8:columnWidth,four?32:name.sizeDelta.y);
        float nameY=four?(player.commanders is {Length:>0}?23:0):commander||showWins?16:0;
        name.anchoredPosition=new Vector2(left+name.sizeDelta.x*.5f,nameY);
        PresentCommanderTax(plate,player,commander,left,subtitleY);

        var caption=SceneText(plate+"/Sub");
        caption.gameObject.SetActive(four);
        if(four){
            caption.alignment=TextAnchor.MiddleLeft;
            caption.rectTransform.anchoredPosition=new Vector2(left+columnWidth*.5f,-18);
            caption.rectTransform.sizeDelta=new Vector2(columnWidth,player.commanders is {Length:>1}?46:30);
            if(HudTheme!=null)MenuTypography.Use(caption,MenuTypography.Face.Control);
            PreferenceText.SetSize(caption,16);
        }
        var row=Node(plate).Find("SeriesWins") as RectTransform;
        if(!showWins){
            if(row!=null)row.gameObject.SetActive(false);
            return;
        }
        if(row==null) row=Rect(Node(plate),"SeriesWins",Vector2.zero,new Vector2(winsWidth,20));
        row.sizeDelta=new Vector2(winsWidth,20);
        row.gameObject.SetActive(true);
        row.anchoredPosition=besideName?new Vector2(left+columnWidth-winsWidth*.5f,nameY)
            :new Vector2(left+winsWidth*.5f,subtitleY);
        int wins=player.seat==1?series.player1Wins:series.player2Wins;
        for(int i=0;i<Math.Max(slots,row.childCount);i++) {
            var diamond=(RectTransform)row.Find("Win_"+i);
            if(diamond==null) {
                diamond=Panel(row,"Win_"+i,Vector2.zero,new Vector2(9,9),Paper);
                diamond.localRotation=Quaternion.Euler(0,0,45);
                diamond.GetComponent<Image>().raycastTarget=false;
            }
            diamond.gameObject.SetActive(i<slots);
            if(i>=slots)continue;
            diamond.anchoredPosition=new Vector2((i-(slots-1)*.5f)*16,0);
            diamond.GetComponent<Image>().color=i<wins?new Color(.96f,.79f,.43f):new Color(.34f,.41f,.46f);
        }
    }
    private void PresentCommanderTax(string plate,DuelPlayerView player,bool show,float left,float y)
    {
        var parent=Node(plate);
        var label=parent.Find("CommanderTax")?.GetComponent<Text>();
        if(!show){if(label!=null)label.gameObject.SetActive(false);return;}
        if(label==null){
            label=Label(parent,"CommanderTax","",Vector2.zero,new Vector2(140,24),16,Gold);
            label.alignment=TextAnchor.MiddleLeft;
            label.raycastTarget=false;
            if(HudTheme!=null){MenuTypography.Use(label,MenuTypography.Face.Control);MenuTypography.OutlineOnArt(label);}
            label.resizeTextForBestFit=true;label.resizeTextMinSize=12;label.resizeTextMaxSize=label.fontSize;
        }
        label.gameObject.SetActive(true);
        if(IsFourPlayerScene){
            label.alignment=TextAnchor.MiddleCenter;
            label.rectTransform.sizeDelta=new Vector2(122,25);
            label.rectTransform.anchoredPosition=new Vector2(144,-23);
        }else label.rectTransform.anchoredPosition=new Vector2(left+70,y);
        var casts=player.commanderCastCounts;
        if(casts==null||casts.Length==0)casts=RecordedCommanderCasts(player);
        label.text=TapPaymentText("主将税 ","Cmdr tax ","統率者税 ")+(casts.Length==0?"—":string.Join(" / ",casts.Select(n=>"+"+(2*n))));
    }

    // Old recordings stored the count on card views. The cast notice captures
    // the source before the increment, and the stack and zones after it.
    private int[] RecordedCommanderCasts(DuelPlayerView player)
    {
        var counts=new SortedDictionary<int,int>();
        void Observe(DuelCardView card,int increment=0){
            if(card?.commander!=true||card.ownerSeat!=player.seat)return;
            counts.TryGetValue(card.id,out int previous);
            counts[card.id]=Math.Max(previous,card.commanderCastCount+increment);
        }
        foreach(var p in view.players)
            foreach(var zone in new[]{p.commanders,p.hand,p.battlefield,p.exileCards,p.graveyardCards})
                if(zone!=null)foreach(var c in zone)Observe(c);
        foreach(var item in view.stackItems??Array.Empty<DuelStackItem>())Observe(item.source);
        foreach(var note in view.notices??Array.Empty<DuelNotice>())
            if(note.kind=="cast"&&note.fromZone=="Command")Observe(note.sourceCard,1);
        return counts.Values.ToArray();
    }
    private void PresentPlayerLife(string plate)
    {
        if(battlefieldNumeralFont==null)battlefieldNumeralFont=Font.CreateDynamicFontFromOSFont(new[]{"Times New Roman","Liberation Serif","Georgia"},24);
        var life=SceneText(plate+"/Life");var preference=life.GetComponent<PreferenceText>();
        if(preference==null)preference=life.gameObject.AddComponent<PreferenceText>();preference.KeepFont=true;preference.enabled=false;
        life.font=battlefieldNumeralFont;life.fontSize=Mathf.RoundToInt(42*GamePreferences.TextScale);
        life.fontStyle=FontStyle.Normal;life.alignment=TextAnchor.MiddleCenter;life.resizeTextForBestFit=false;life.verticalOverflow=VerticalWrapMode.Overflow;
        bool themed=HudTheme!=null;
        life.rectTransform.anchoredPosition=new Vector2(110,themed?9:0);life.rectTransform.sizeDelta=new Vector2(112,themed?57:80);
        if(life.GetComponent<CenteredNumeralMesh>()==null)life.gameObject.AddComponent<CenteredNumeralMesh>();
        var caption=SceneText(plate+"/LifeCaption");
        caption.gameObject.SetActive(themed);
        if(themed){
            MenuTypography.OutlineOnArt(life);
            caption.text=TapPaymentText("生命","Life","ライフ");
            MenuTypography.Use(caption,MenuTypography.Face.Control);
            PreferenceText.SetSize(caption,12);caption.color=HudMuted;
            caption.alignment=TextAnchor.MiddleCenter;caption.raycastTarget=false;
            caption.rectTransform.anchoredPosition=new Vector2(110,-26);caption.rectTransform.sizeDelta=new Vector2(106,23);
        }
        if(IsFourPlayerScene){
            life.rectTransform.anchoredPosition=new Vector2(themed?162:144,14);
            life.rectTransform.sizeDelta=new Vector2(themed?79:116,48);
            life.resizeTextForBestFit=true;life.resizeTextMinSize=18;life.resizeTextMaxSize=life.fontSize;
            caption.rectTransform.anchoredPosition=new Vector2(102,14);
            caption.rectTransform.sizeDelta=new Vector2(40,26);
        }
    }
    // Authored paths remain stable for native target and choice bindings.
    private void ApplyDuelLayout()
    {
        ArenaPlace("CornerCluster",new Vector2(1,0),new Vector2(-186,133),new Vector2(300,230));
        ArenaPlace("CornerCluster/ControlRow",new Vector2(.5f,.5f),Vector2.zero,new Vector2(300,160));
        ArenaPlace("CornerCluster/ControlRow/SkipCombatButton",new Vector2(.5f,.5f),new Vector2(48,-20),new Vector2(184,48));
        bool compact = HudTheme != null;
        var center = new Vector2(.5f,.5f);
        ArenaPlace("CornerCluster/ControlRow/PhaseText",center,compact?new Vector2(48,52):new Vector2(0,67),compact?new Vector2(184,38):new Vector2(280,44));
        ArenaTextSize("CornerCluster/ControlRow/PhaseText",22);
        var phase=SceneText("CornerCluster/ControlRow/PhaseText");
        phase.alignment=compact?TextAnchor.MiddleLeft:TextAnchor.MiddleRight;
        var turnSize=compact?new Vector2(184,28):new Vector2(280,36);
        ArenaPlace("CornerCluster/ControlRow/TurnChip",center,compact?new Vector2(48,82):new Vector2(0,105),turnSize);
        Node("CornerCluster/ControlRow/TurnChip").GetComponent<Image>().color=Color.clear;
        var number=SceneText("CornerCluster/ControlRow/TurnChip/TurnNumber");
        number.gameObject.SetActive(compact);
        ArenaPlace("CornerCluster/ControlRow/TurnChip/TurnLabel",center,Vector2.zero,turnSize);
        ArenaTextSize("CornerCluster/ControlRow/TurnChip/TurnLabel",15);
        var turn=SceneText("CornerCluster/ControlRow/TurnChip/TurnLabel");
        turn.alignment=phase.alignment;
        if(compact){
            ArenaPlace("CornerCluster/ControlRow/PhaseText",center,new Vector2(48,49),new Vector2(174,43));
            ArenaPlace("CornerCluster/ControlRow/TurnChip/TurnNumber",center,new Vector2(-49,0),new Vector2(78,26));
            ArenaPlace("CornerCluster/ControlRow/TurnChip/TurnLabel",center,new Vector2(42,0),new Vector2(92,26));
            ArenaTextSize("CornerCluster/ControlRow/TurnChip/TurnNumber",14);
            number.fontStyle=FontStyle.Normal;
            number.alignment=TextAnchor.MiddleLeft;turn.alignment=TextAnchor.MiddleRight;
            FitPhaseLabel(number);
            FitPhaseLabel(phase);
            FitPhaseLabel(turn);
        }
        Node("CornerCluster/ControlRow/RoundText").gameObject.SetActive(false);
        Node("CornerCluster/ControlRow/Divider").gameObject.SetActive(false);
        ArenaPlace("CornerCluster/ManaRow",new Vector2(.5f,.5f),Vector2.zero,new Vector2(300,34));
        Node("PriorityPill").gameObject.SetActive(false);
        StyleAdvanceButton();
    }
    private static void FitPhaseLabel(Text label)
    {
        label.resizeTextForBestFit=true;
        label.resizeTextMinSize=12;
        label.resizeTextMaxSize=label.fontSize;
        label.horizontalOverflow=HorizontalWrapMode.Wrap;
        label.verticalOverflow=VerticalWrapMode.Truncate;
    }

    private void StyleAdvanceButton()
    {
        if(advanceButton==null)return;
        var image=advanceButton.GetComponent<Image>();
        image.color=Color.clear;
        var rect=(RectTransform)advanceButton.transform;
        var face=rect.Find("ActionFace") as RectTransform;
        if(face==null){
            face=Rect(rect,"ActionFace",Vector2.zero,rect.sizeDelta);face.SetAsFirstSibling();
            face.gameObject.AddComponent<DuelActionButtonGraphic>().raycastTarget=false;
            var arrow=Rect(rect,"Direction",new Vector2(61,0),new Vector2(22,22)).gameObject.AddComponent<StackControlIcon>();arrow.SetKind(StackControlIcon.Kind.Right);arrow.color=new Color(.13f,.11f,.075f);arrow.raycastTarget=false;
        }
        var graphic=face.GetComponent<DuelActionButtonGraphic>();advanceButton.targetGraphic=graphic;
        graphic.ApplyTheme(HudTheme,phaseAdvance:true);
        Color actionText=HudTheme!=null?(Color)HudTheme.ActionText:new Color(.13f,.11f,.075f);
        if(HudTheme!=null)((RectTransform)rect.Find("Direction")).anchoredPosition=new Vector2(rect.rect.width*.5f-19,0);
        rect.Find("Direction").GetComponent<StackControlIcon>().color=actionText;
        rect.Find("Direction").GetComponent<StackControlIcon>().SetKind(StackControlIcon.Kind.Right);
        var colors=advanceButton.colors;
        colors.normalColor=colors.selectedColor=HudTheme!=null?new Color(.92f,.92f,.92f):Color.white;
        colors.highlightedColor=Color.white;colors.pressedColor=new Color(.77f,.77f,.77f);
        colors.disabledColor=new Color(.55f,.55f,.55f);colors.fadeDuration=0;
        advanceButton.colors=colors;
        var outline=advanceButton.GetComponent<Outline>();
        if(outline!=null)outline.enabled=false;
        foreach(var text in advanceButton.GetComponentsInChildren<Text>()) {
            text.color=actionText;PreferenceText.SetSize(text,21);text.resizeTextForBestFit=false;
            if(HudTheme!=null)MenuTypography.Use(text,MenuTypography.Face.Control);
            text.rectTransform.anchoredPosition=new Vector2(-14,0);text.rectTransform.sizeDelta=new Vector2(126,44);
            if(HudTheme!=null){
                text.alignment=TextAnchor.MiddleLeft;
                var caption=text.rectTransform;
                caption.anchorMin=Vector2.zero;caption.anchorMax=Vector2.one;
                caption.offsetMin=new Vector2(12,2);caption.offsetMax=new Vector2(-43,-2);
                FitPhaseLabel(text);
            }
            if(view?.request?.kind=="InputPassPriority")
                text.text = view.commanderEvent == OnlineRoomConfig.Loki || view.archenemySeat > 0 && IsFourPlayerScene
                    ? TapPaymentText("让过","Pass","パス") : TapPaymentText("下一步","Next","次へ");
        }
        PresentPhaseTrack();
    }
    private RectTransform planarPanel;
    private UnityEngine.UI.Button clanActionButton;
    private Image formatActionArt;
    private static readonly Vector2 FormatActionSize = new Vector2(218, 35);
    private static Vector2 FormatActionPosition(float top) => new Vector2(36, top + 28);

    private int FormatActionOption()
    {
        var request = view?.request;
        if (!canAct || submitted || submit == null || request?.kind == null || request.seat != seat ||
            request.options == null || service?.IsSpectator == true) return -1;
        if (view.formatId == LimitedDraft.Omniscience) {
            if (request.kind != "InputPassPriority" && !request.kind.StartsWith("InputPayMana", StringComparison.Ordinal)) return -1;
            if (AutomaticPriorityOption() >= 0) return -1;
            var emblem = view.players?.FirstOrDefault(p => p.seat == seat)?.emblems?.FirstOrDefault(IsDraftEmblem);
            return emblem == null ? -1 : Array.FindIndex(request.options, option => !option.disabled && option.id == "card:" + emblem.id);
        }
        if (request.kind != "InputPassPriority") return -1;
        var guide = view.players?.FirstOrDefault(p => p.seat == seat)?.effectMarkers?
            .FirstOrDefault(card => card?.name is "光雷驿悬赏" or "英雄任务" || card?.name?.StartsWith("龙暴 · ", StringComparison.Ordinal) == true);
        if (guide == null) return -1;
        return Array.FindIndex(request.options, option => !option.disabled && option.id == "card:" + guide.id);
    }

    private void PresentClanAction()
    {
        bool draft = view?.formatId == LimitedDraft.Omniscience;
        bool available = (draft || view?.commanderEvent is OnlineRoomConfig.Dragonstorm or OnlineRoomConfig.Frontier or OnlineRoomConfig.Heroes) && FormatActionOption() >= 0;
        if (!available) {
            if (clanActionButton != null) clanActionButton.gameObject.SetActive(false);
            return;
        }
        if (clanActionButton == null) {
            clanActionButton = Button(Node("CornerCluster/ControlRow"), "ActivateClan",
                TapPaymentText("氏族异能", "Clan ability", "氏族能力"), Vector2.zero, FormatActionSize, () => {
                    int option = FormatActionOption();
                    if (option >= 0) Choose(option, view.request.requestId);
                }, HudInk);
            MenuVisualTheme.StyleDeckTool(clanActionButton, primary:true);
        }
        var label = clanActionButton.GetComponentInChildren<UnityEngine.UI.Text>(true);
        if (draft && formatActionArt == null) {
            var icon = Rect((RectTransform)clanActionButton.transform, "EmblemArt", Vector2.zero, new Vector2(26,26));
            icon.anchorMin = icon.anchorMax = new Vector2(0,.5f);
            icon.anchoredPosition = new Vector2(20,0);
            formatActionArt = icon.gameObject.AddComponent<Image>();
            formatActionArt.sprite = Resources.Load<Sprite>("UI/Battlefield/OmniscienceEmblem");
            formatActionArt.preserveAspect = true;
            formatActionArt.raycastTarget = false;
        }
        if (formatActionArt != null) formatActionArt.gameObject.SetActive(draft);
        if (label != null) label.text = draft ? TapPaymentText("徽记产费", "Add emblem mana", "紋章からマナを加える") : view.commanderEvent switch {
            OnlineRoomConfig.Frontier => TapPaymentText("地点悬赏", "Bounties", "賞金"),
            OnlineRoomConfig.Heroes => TapPaymentText("招募英雄", "Recruit Hero", "英雄を募集"),
            _ => TapPaymentText("氏族异能", "Clan ability", "氏族能力")
        };
        float top = PhaseDockTop;
        if (planarPanel != null && planarPanel.gameObject.activeSelf)
            top = Mathf.Max(top, planarPanel.anchoredPosition.y + planarPanel.rect.height / 2);
        if (undoManaButton != null && undoManaButton.gameObject.activeSelf) {
            var undo = (RectTransform)undoManaButton.transform;
            top = Mathf.Max(top, undo.anchoredPosition.y + undo.rect.height / 2);
        }
        ((RectTransform)clanActionButton.transform).anchoredPosition = FormatActionPosition(top);
        clanActionButton.gameObject.SetActive(true);
    }
    private Button planarRoll, planarDetails;
    private int planarCardIndex;
    private void PresentPlanechase()
    {
        if (view?.planechase != true) {
            if(planarPanel!=null) planarPanel.gameObject.SetActive(false);
            return;
        }
        if (planarPanel==null) {
            planarPanel=Panel(Node("CornerCluster/ControlRow"),"Planechase",Vector2.zero,new Vector2(230,78),HudInk);
            planarDetails=Button(planarPanel,"CurrentPlane","",new Vector2(0,17),new Vector2(218,35),()=>{
                var cards=view?.planarCards;
                if(cards==null || cards.Length==0)return;
                InspectIntegratedCore(cards[planarCardIndex++ % cards.Length],true);
            },HudInk);
            planarRoll=Button(planarPanel,"RollPlanarDie","",new Vector2(0,-19),new Vector2(218,32),()=>{
                var req=view?.request;
                int index=PlanarRollOption(req);
                if(index>=0)Choose(index,req.requestId);
            },HudInk);
            MenuVisualTheme.StyleDeckTool(planarRoll,primary:true);
            MenuVisualTheme.StyleDeckTool(planarDetails);
        }
        planarPanel.gameObject.SetActive(true);
        var row=(RectTransform)planarPanel.parent;
        float top=PhaseDockTop;
        void Above(RectTransform item){
            if(item==null || !item.gameObject.activeInHierarchy)return;
            var peak=item.TransformPoint(new Vector3(item.rect.center.x,item.rect.yMax));
            top=Mathf.Max(top,row.InverseTransformPoint(peak).y);
        }
        Above(phaseDockBacking);
        Above((RectTransform)Node("CornerCluster/ControlRow/TurnChip"));
        Above(undoManaButton==null?null:(RectTransform)undoManaButton.transform);
        Above(lokiPriorityPanel);
        planarPanel.anchoredPosition=new Vector2(36,top+planarPanel.rect.height*.5f+9);
        var planes=view.planarCards;
        planarDetails.interactable=planes!=null && planes.Length>0;
        planarDetails.GetComponentInChildren<Text>().text=planarDetails.interactable?
            ExileCardName(planes[planarCardIndex % planes.Length]) : TapPaymentText("当前时空","Current plane","現在の次元");
        planarRoll.gameObject.SetActive(service?.IsSpectator!=true);
        planarRoll.GetComponentInChildren<Text>().text=TapPaymentText("掷时空骰","Roll planar die","次元ダイスを振る")+"  ·  "+
            (view.planarDieCost==0?TapPaymentText("免费","Free","無料"):TapPaymentText(view.planarDieCost+" 点法术力",view.planarDieCost+" mana",view.planarDieCost+" マナ"));
        planarRoll.interactable=submit!=null && PlanarRollOption(view.request)>=0;
    }
    private int PlanarRollOption(DuelRequest req)
    {
        if(req?.kind!="InputPassPriority" || req.options==null || view.planarDieId<=0)return -1;
        string id="card:"+view.planarDieId;
        return Array.FindIndex(req.options,o=>o.id==id && !o.disabled);
    }
    private string visiblePhaseKey;
    private float phaseVisibleUntil;
    private void PresentPhaseTrack()
    {
        var row=Node("CornerCluster/ControlRow");
        var track=row.Find("PhaseTrack") as RectTransform;if(track==null)track=Rect(row,"PhaseTrack",new Vector2(56,25),new Vector2(168,5));
        bool themed=HudTheme!=null;
        if(themed)track.anchoredPosition=new Vector2(48,19);
        string phase=view?.phase??"";int current=phase=="MAIN1"?1:phase=="MAIN2"?3:phase.Contains("COMBAT")||phase.Contains("ATTACK")||phase.Contains("BLOCK")||phase.Contains("DAMAGE")?2:phase.Contains("END")||phase.Contains("CLEANUP")?4:0;
        string key=(view?.turnSeat??0)+"/"+(view?.turn??0)+"/"+current;
        bool changed=key!=visiblePhaseKey;
        if(changed){visiblePhaseKey=key;phaseVisibleUntil=Time.unscaledTime+.24f;}
        for(int i=0;i<5;i++){
            var bar=track.Find("Phase_"+i) as RectTransform;if(bar==null)bar=Panel(track,"Phase_"+i,new Vector2(-70+i*35,0),new Vector2(28,5),Paper);
            Color target=i<current?new Color(.71f,.73f,.67f):new Color(.45f,.53f,.54f,.47f);
            if(themed){
                bar.sizeDelta=new Vector2(30,3);
                target=i<current?Color.Lerp(HudInk,HudAccent,.53f):Color.Lerp(HudInk,HudMuted,.29f);
            }
            var fade=bar.GetComponent<DuelPhaseBarFade>()??bar.gameObject.AddComponent<DuelPhaseBarFade>();fade.SetTarget(target);
            bar.GetComponent<Image>().raycastTarget=false;
        }
        var cursor=track.Find("CurrentPhase") as RectTransform;
        var destination=new Vector2(-70+current*35,0);
        var cursorSize=themed?new Vector2(30,4):new Vector2(28,5);
        if(cursor==null) {
            cursor=Panel(track,"CurrentPhase",destination,cursorSize,new Color(.91f,.76f,.48f));
            cursor.GetComponent<Image>().raycastTarget=false;
        } else if(changed)DuelUiMotion.On(cursor).MoveTo(destination,cursorSize,angle:0,seconds:.24f);
        if(themed){
            cursor.GetComponent<Image>().color=HudAccent;
        }
        cursor.SetAsLastSibling();
    }
    private void PresentPlayerCounters(DuelPlayerView player,bool own)
    {
        var plate=Node(own?"PlayerPlate":"OpponentPlate");
        var row=plate.Find("PlayerCounters") as RectTransform;
        if(row==null)row=Rect(plate,"PlayerCounters",new Vector2(0,own?114:-114),new Vector2(310,30));
        if (IsRedesignLayout) row.anchoredPosition = new Vector2(0, (own ? 1 : -1) * (114 + RedesignPlayerManaReserve));
        var counters=(player.counters??Array.Empty<DuelCardCounter>()).Where(c=>c.count>0).ToArray();
        // Only rebuild when the actual counter values or locale changes.
        string pageKey="counters:"+player.seat;
        int page=pages.TryGetValue(pageKey,out int saved)?saved:0;
        string counterKey=player.seat+"/"+page+"/"+string.Join("|",counters.Select(c=>c.kind+":"+c.count+":"+c.label))+"/"+GamePreferences.Revision;
        string slot=own?"own":"opponent";
        if(counterLaneKeys.TryGetValue(slot,out var oldKey)&&oldKey==counterKey)return;
        counterLaneKeys[slot]=counterKey;
        Clear(row);
        var chips=new List<RectTransform>();
        foreach(var counter in counters) {
            var chip=Rect(row,"Counter_"+counter.kind,Vector2.zero,new Vector2(48,34));
            if(counter.kind=="ENERGY") {
                if(poolGlyphFont==null)poolGlyphFont=Resources.Load<Font>("UI/ManaSymbols/ManaGlyphs");
                var glyph=Rect(chip,"Symbol",new Vector2(-8,4),new Vector2(30,32)).gameObject.AddComponent<Text>();
                glyph.font=poolGlyphFont;glyph.text="\uE907";glyph.fontSize=16;glyph.color=Color.white;
                glyph.alignment=TextAnchor.MiddleCenter;glyph.horizontalOverflow=HorizontalWrapMode.Overflow;glyph.verticalOverflow=VerticalWrapMode.Overflow;glyph.raycastTarget=false;
                var preference=glyph.gameObject.AddComponent<PreferenceText>();preference.KeepFont=true;preference.enabled=false;
                // Fit normalizes the visible span below. Rasterize at that span
                // first, rather than enlarging a 16px glyph mesh to 28 units.
                glyph.font=poolGlyphFont;preference.SetBaseSize(IsRedesignLayout?32:16);
            } else if(counter.kind=="EXPERIENCE") {
                var icon=Rect(chip,"Symbol",new Vector2(-8,4),new Vector2(28,28)).gameObject.AddComponent<ExperienceCounterIcon>();
                icon.color=Color.white;icon.raycastTarget=false;
                icon.SmoothEdges=IsRedesignLayout;
            } else if(PlayerCounterIcons.TryLoad(counter.kind,out var sprite)) {
                var icon=Rect(chip,"Symbol",new Vector2(-8,4),new Vector2(28,28)).gameObject.AddComponent<Image>();
                icon.sprite=sprite;icon.preserveAspect=true;icon.raycastTarget=false;
            } else Label(chip,"Symbol",counter.label??counter.kind,new Vector2(-8,4),new Vector2(48,28),12,Paper).raycastTarget=false;
            var symbol=chip.Find("Symbol").GetComponent<Graphic>();
            if(symbol is Image || symbol is ExperienceCounterIcon || counter.kind=="ENERGY") {
                symbol.rectTransform.sizeDelta=new Vector2(32,32);
                symbol.gameObject.AddComponent<PlayerCounterSymbolFit>();
            }
            var count=Label(chip,"Count",counter.count.ToString(),new Vector2(-2,-7),new Vector2(24,30),18,Color.white);
            if(battlefieldNumeralFont==null)battlefieldNumeralFont=Font.CreateDynamicFontFromOSFont(new[]{"Times New Roman","Liberation Serif","Georgia"},24);
            var numeral=count.GetComponent<PreferenceText>()??count.gameObject.AddComponent<PreferenceText>();numeral.KeepFont=true;numeral.enabled=false;
            count.font=battlefieldNumeralFont;count.fontSize=Mathf.RoundToInt(18*GamePreferences.TextScale);count.fontStyle=FontStyle.Normal;count.supportRichText=false;
            count.alignment=TextAnchor.MiddleLeft;count.horizontalOverflow=HorizontalWrapMode.Overflow;count.raycastTarget=false;
            var shadow=count.gameObject.AddComponent<Outline>();shadow.effectColor=new Color(0,0,0,.95f);shadow.effectDistance=new Vector2(1,-1);
            float width=24+Mathf.Max(16,count.preferredWidth)+8;
            chip.sizeDelta=new Vector2(width,34);chips.Add(chip);
            ((RectTransform)chip.Find("Symbol")).anchoredPosition=new Vector2(-width*.5f+16,4);
            count.rectTransform.pivot=new Vector2(0,.5f);count.rectTransform.anchoredPosition=new Vector2(-width*.5f+22,-7);count.rectTransform.sizeDelta=new Vector2(width-26,30);
            if (IsRedesignLayout) {
                // The old lower-right numeral covered the shield's outline, so
                // different counts made the same experience symbol look different.
                width=32+Mathf.Max(16,count.preferredWidth)+6;
                chip.sizeDelta=new Vector2(width,34);
                symbol.rectTransform.anchoredPosition=new Vector2(-width*.5f+16,2);
                count.rectTransform.anchoredPosition=new Vector2(-width*.5f+32,-2);
                count.rectTransform.sizeDelta=new Vector2(width-34,30);
            }
        }
        // Pack by the real numeral widths rather than an arbitrary type count.
        var packed=new List<List<RectTransform>>();var current=new List<RectTransform>();float used=0;
        foreach(var chip in chips) {
            if(current.Count>0 && used+chip.rect.width>280){packed.Add(current);current=new List<RectTransform>();used=0;}
            current.Add(chip);used+=chip.rect.width;
        }
        if(current.Count>0)packed.Add(current);
        int maxPage=Math.Max(0,packed.Count-1);page=Mathf.Clamp(page,0,maxPage);pages[pageKey]=page;
        foreach(var chip in chips)chip.gameObject.SetActive(false);
        float x=-140;
        if(packed.Count>0)foreach(var chip in packed[page]){chip.gameObject.SetActive(true);chip.anchoredPosition=new Vector2(x+chip.rect.width*.5f,0);x+=chip.rect.width;}
        if(maxPage>0)foreach(int direction in new[]{-1,1}) {
            var button=StackIcon(row,direction<0?"Previous":"Next",direction<0?StackControlIcon.Kind.Left:StackControlIcon.Kind.Right,()=>{pages[pageKey]=Mathf.Clamp(page+direction,0,maxPage);PresentIntegrated(connectionText.text);});
            ((RectTransform)button.transform).anchoredPosition=new Vector2(direction*166,0);((RectTransform)button.transform).sizeDelta=new Vector2(24,28);
            button.interactable=direction<0?page>0:page<maxPage;
        }
    }
}
