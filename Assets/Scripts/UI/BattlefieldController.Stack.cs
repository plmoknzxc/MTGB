using System;
using System.Linq;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class BattlefieldController
{
    private Scrollbar stackScrollbar;
    private string stackLayoutKey;
    private sealed class StackCardVisual
    {
        public RectTransform row, tile;
        public Image image, rim;
        public Text fallback, caption;
        public DuelCardView source;
        public DuelStackItem entry;
        public string printing;
        public DuelStackGlow glow;
    }
    private readonly Dictionary<string, StackCardVisual> stackCards = new Dictionary<string, StackCardVisual>();
    private RectTransform abilityOrder;
    private string abilityOrderKey;
    private StackCardVisual hoveredStack;
    private readonly List<DuelTargetArrow> stackTargetArrows=new();

    private void PresentCommittedTargets(DuelStackItem entry)
    {
        int used=0;
        if(entry?.targets!=null && !IsTargeting && !stackCollapsed &&
            stackCards.TryGetValue("id:"+entry.id,out var origin)) {
            foreach(var target in entry.targets) {
                if(target==null||target.leftZone)continue;
                RectTransform end=null;
                if(target.kind=="card"&&target.zone=="Battlefield")end=TargetEntity("card:"+target.id);
                else if(target.kind=="stack")end=TargetEntity("stack:"+target.stackId);
                else if(target.kind=="player") {
                    var player=view.players?.FirstOrDefault(p=>p.seat==target.playerSeat);
                    if(player!=null)end=TargetEntity("player:"+player.targetId);
                }
                if(end==null||end==origin.tile)continue;
                if(used==stackTargetArrows.Count)stackTargetArrows.Add(NewAttackArrow("StackTargetArrow_"+used));
                var arrow=stackTargetArrows[used++];
                var face=target.kind=="card"&&worldTable!=null?arenaCards.Values.FirstOrDefault(c=>c.root==end)?.world:null;
                arrow.FollowCombat(origin.tile,null,end,face,TargetInk);
                arrow.SetVisible(true);
            }
        }
        for(int i=used;i<stackTargetArrows.Count;i++)stackTargetArrows[i].SetVisible(false);
    }
    private void ShowStackHover(StackCardVisual item)
    {
        if(item.source==null||CardPickerCoversBattlefield)return;
        InspectIntegratedCore(item.source,item.entry?.kind=="spell",item);
    }

    private void ApplyStackInspection(StackCardVisual item)
    {
        string detailRules=SceneText("InspectPanel/Rules").text;
        if(item.entry!=null && item.entry.kind!="spell") {
            string rules=NamedAbilityEffectText(item.source,item.entry.description);
            if((item.entry.targets?.Length??0)>0) {
                string targetLine="\n"+TapPaymentText("目标：","Targets: ","対象：");
                int at=rules.LastIndexOf(targetLine,StringComparison.Ordinal);if(at>=0)rules=rules.Substring(0,at);
            }
            detailRules=PlayerNamesRichText(rules);
        }
        if(HasSpellChoices(item.entry)) {
            detailRules=ChosenSpellRules(item.entry);
        }
        string metadata=RedesignStackEffect(item.entry,"");
        SetText("InspectPanel/Rules",string.IsNullOrWhiteSpace(metadata)?detailRules:metadata.Trim()+"\n\n"+detailRules);
        inspectedStackTargets=item.entry?.targets;
    }
    private void PresentAbilityOrder()
    {
        bool optional=view?.awaitingInput==true&&view.request.selectionPurpose=="optionalReplacement";
        if(view?.awaitingInput!=true || view.request.kind!="OrderAbilities"&&!optional) {if(abilityOrder!=null)abilityOrder.gameObject.SetActive(false);return;}
        var ordered=view.request.orderedAbilities??Array.Empty<DuelStackItem>();
        bool replacement=view.request.selectionPurpose=="replacementOrder"||optional;
        var options=view.request.options.Where(o=>o.id.StartsWith("order:")).ToArray();
        var entries=ordered.Concat(options.Select(o=>o.ability??new DuelStackItem{description=o.label})).ToArray();
        bool localOrder=view.request.options.Any(o=>o.id=="submit-order");
        if(localOrder) {
            if(localAbilityOrderRequest!=requestId) {localAbilityOrderRequest=requestId;localAbilityOrder=entries.Select(e=>e.id).ToList();}
            var byId=entries.ToDictionary(e=>e.id);entries=localAbilityOrder.Where(byId.ContainsKey).Select(id=>byId[id]).ToArray();
        }
        float width=Mathf.Min(surface.rect.width-100,Mathf.Max(540,entries.Length*238+36));
        if(abilityOrder==null)abilityOrder=Panel(surface,"AbilityOrder",Vector2.zero,new Vector2(width,548),Ink);
        abilityOrder.gameObject.SetActive(true);SetOverlayLayer(abilityOrder,DecisionLayerOffset,true);abilityOrder.SetAsLastSibling();
        string key=string.Join("|",entries.OrderBy(e=>e.id).Select(e=>e.id+":"+e.description+":"+ServerSnapshotJson.Serialize(e.source)))+"/"+width+"/"+replacement+"/"+optional+"/"+GamePreferences.Revision;
        bool rebuild=abilityOrderKey!=key;
        if(rebuild){
            // Destroy is deferred. Detach old controls so Find cannot reuse a
            // button that will disappear at the end of this frame.
            foreach(var child in abilityOrder.Cast<Transform>().ToArray()){child.gameObject.SetActive(false);child.SetParent(null,false);Destroy(child.gameObject);}
            abilityOrderKey=key;
            if(HudTheme!=null)StyleZoneSheet(abilityOrder);
        }
        abilityOrder.sizeDelta=new Vector2(width,548);
        if(HudTheme==null)abilityOrder.GetComponent<Image>().sprite=IntegratedUiUtility.RoundedRect(600,548,14);
        if(rebuild){
            var title=Label(abilityOrder,"Title",optional?TapPaymentText("使用替代效果？","Apply replacement effect?","置換効果を適用しますか？"):replacement?TapPaymentText("排列替代效果","Order replacement effects","置換効果の順序"):TapPaymentText("排列结算顺序","Order ability resolution","能力の解決順序"),new Vector2(0,235),new Vector2(width-24,34),25,Paper);
            if(HudTheme!=null)MenuTypography.OutlineOnArt(title);
            var direction=Label(abilityOrder,"Direction",optional?"":replacement?TapPaymentText("先应用 → 后应用 · 选择后确认","Apply first → last · Choose, then confirm","適用順に選択 · 選択後に確認"):TapPaymentText("先结算 → 后结算 · 拖曳调整顺序","Resolve first → last · Drag to reorder","先に解決 → 後に解決 · ドラッグで並べ替え"),new Vector2(0,198),new Vector2(width-24,28),18,Paper);
            (title.GetComponent<PreferenceText>()??title.gameObject.AddComponent<PreferenceText>()).SetBaseSize(21);(direction.GetComponent<PreferenceText>()??direction.gameObject.AddComponent<PreferenceText>()).SetBaseSize(16);title.resizeTextForBestFit=false;direction.resizeTextForBestFit=false;title.rectTransform.sizeDelta=new Vector2(width-24,48);title.rectTransform.anchoredPosition=new Vector2(0,244);direction.rectTransform.sizeDelta=new Vector2(width-24,40);direction.rectTransform.anchoredPosition=new Vector2(0,197);
            var added=Scroll(abilityOrder,"OrderScroll",new Vector2(0,-5),new Vector2(width-28,360));
            var scroll=added.parent.GetComponent<ScrollRect>();scroll.horizontal=true;scroll.vertical=false;
            added.anchorMin=added.anchorMax=added.pivot=new Vector2(0,1);added.sizeDelta=new Vector2(Mathf.Max(width-28,entries.Length*238),360);
        }
        if(optional){
            string affected=view.request.replacementAffectedPlayerSeat>0?PlayerDisplayName(view.request.replacementAffectedPlayerSeat):view.request.replacementAffectedCard!=null?GamePreferences.CardFaceName(view.request.replacementAffectedCard.name):"";
            SetNamedPlayerText(abilityOrder.Find("Direction").GetComponent<Text>(),TapPaymentText("受影响对象：","Affected: ","影響を受ける対象：")+affected);
        }
        var content=abilityOrder.GetComponentInChildren<ScrollRect>().content;
        for(int i=0;i<entries.Length;i++) {
            var entry=entries[i];bool chosen=i<ordered.Length;
            var tile=content.Find("OrderedAbility_"+entry.id) as RectTransform;
            if(tile==null){
                tile=Panel(content,"OrderedAbility_"+entry.id,Vector2.zero,new Vector2(216,306),Gold);
                tile.anchorMin=tile.anchorMax=tile.pivot=new Vector2(0,1);
                tile.GetComponent<Image>().sprite=AbilityShape();
                var face=Panel(tile,"Face",Vector2.zero,new Vector2(211,301),Ink);face.GetComponent<Image>().raycastTarget=false;
                PresentAbilityFace(face,entry.source,entry.description,entry.kind,true);
                Label(tile,"Order","",new Vector2(0,171),new Vector2(40,28),23,Gold).raycastTarget=false;
                tile.gameObject.AddComponent<Button>().targetGraphic=tile.GetComponent<Image>();
            }
            tile.anchoredPosition=new Vector2(optional?(content.rect.width-216)/2:10+i*238,-32);
            tile.GetComponent<Image>().color=chosen?Gold:new Color(.25f,.48f,.57f);
            tile.Find("Order").gameObject.SetActive(false);
            int index=chosen?-1:OptionIndex(options[i-ordered.Length].id);long captured=requestId;
            var button=tile.GetComponent<Button>();button.interactable=!chosen && canAct && !submitted;button.onClick.RemoveAllListeners();button.onClick.AddListener(()=>Choose(index,captured));
            if(localOrder) {
                button.onClick.RemoveAllListeners();button.interactable=canAct&&!submitted;
                var drag=tile.GetComponent<AbilityOrderDrag>()??tile.gameObject.AddComponent<AbilityOrderDrag>();
                drag.Id=entry.id;drag.CanDrag=canAct&&!submitted;
                drag.Move=(id,to)=>{if(!canAct||submitted||requestId!=captured)return;int at=localAbilityOrder.IndexOf(id);to=Mathf.Min(to,localAbilityOrder.Count-1);if(at==to||at<0)return;localAbilityOrder.RemoveAt(at);localAbilityOrder.Insert(to,id);PresentAbilityOrder();};
                drag.Snap=PresentAbilityOrder;
                // The rule text's vertical scroller must not consume the card
                // drag intended to move this ability in the queue.
                foreach(var ruleScroll in tile.GetComponentsInChildren<ScrollRect>())ruleScroll.enabled=false;
            }
        }
        var confirm=BindDecisionButton(abilityOrder,"ConfirmOrder",TapPaymentText("确认","Confirm","確認"),optional?"ok":"confirm-order",new Vector2(-94,-234));
        var reset=BindDecisionButton(abilityOrder,"ResetOrder",TapPaymentText("重新排序","Reset order","順序をリセット"),optional?"cancel":"reset-order",new Vector2(94,-234));
        if(HudTheme!=null){StyleZoneButton(confirm,true);StyleZoneButton(reset);}
        if(localOrder) {
            confirm.interactable=reset.interactable=canAct&&!submitted;
            long orderRequest=requestId;
            confirm.onClick.RemoveAllListeners();confirm.onClick.AddListener(()=>{
                if(viewingBattlefield||!canAct||submitted||submitOrder==null||requestId!=orderRequest)return;
                if(service!=null&&(service.DuelView?.forge?.request?.requestId!=orderRequest||!service.CanSubmitRuleAction))return;
                submitted=true;DisableIntegratedChoices();submitOrder(OptionIndex("submit-order"),localAbilityOrder.ToArray());
            });
            reset.onClick.RemoveAllListeners();reset.onClick.AddListener(()=>{localAbilityOrderRequest=0;PresentAbilityOrder();});
        }
        if(replacement){confirm.GetComponentInChildren<Text>().text=optional?TapPaymentText("使用","Apply","適用"):TapPaymentText("确认","Confirm","確認");reset.GetComponentInChildren<Text>().text=optional?TapPaymentText("不使用","Decline","適用しない"):TapPaymentText("重新排序","Reset order","順序をリセット");}
    }
    private long localAbilityOrderRequest;
    private List<int> localAbilityOrder=new List<int>();
    private void AddStackScrollIndicator(RectTransform content, float gripExtension = 0)
    {
        var scroll=content.parent.GetComponent<ScrollRect>();
        var track=Panel(content.parent,"Scrollbar",Vector2.zero,new Vector2(5,scroll.viewport.rect.height),new Color(.12f,.18f,.21f));
        track.anchorMin=track.anchorMax=track.pivot=new Vector2(1,1);
        scroll.verticalScrollbar=CreateStackScrollbar(track,new Color(.48f,.67f,.73f),gripExtension);
        scroll.verticalScrollbarVisibility=ScrollRect.ScrollbarVisibility.AutoHide;scroll.scrollSensitivity=35;
    }

    private Scrollbar CreateStackScrollbar(RectTransform track, Color color, float gripExtension)
    {
        var handle = Panel(track, "Handle", Vector2.zero, Vector2.zero, color);
        handle.anchorMin = Vector2.zero;
        handle.anchorMax = Vector2.one;
        handle.offsetMin = new Vector2(-gripExtension, 0);
        handle.offsetMax = Vector2.zero;
        var graphic = handle.GetComponent<Image>();
        if (gripExtension > 0) {
            // The transparent part belongs to the thumb so a near-edge drag grabs it without a page jump.
            graphic.color = Color.clear;
            var ink = Panel(handle, "Ink", Vector2.zero, Vector2.zero, color);
            ink.anchorMin = Vector2.zero;
            ink.anchorMax = Vector2.one;
            ink.offsetMin = new Vector2(gripExtension, 0);
            ink.offsetMax = Vector2.zero;
            graphic = ink.GetComponent<Image>();
            graphic.raycastTarget = false;
            track.GetComponent<Image>().raycastPadding = new Vector4(-gripExtension, 0, 0, 0);
        }
        var bar = track.gameObject.AddComponent<Scrollbar>();
        bar.direction = Scrollbar.Direction.BottomToTop;
        bar.handleRect = handle;
        bar.targetGraphic = graphic;
        return bar;
    }
    private DuelStackItem[] DisplayedStackEntries()
    {
        var entries=view?.stackItems??Array.Empty<DuelStackItem>();
        return PendingCastEntry() is DuelStackItem pending?new[]{pending}.Concat(entries).ToArray():entries;
    }

    private void PresentStackCards()
    {
        bool resolvingWhileFolded=HudTheme!=null&&stackCollapsed;
        if (IsRedesignLayout) redesignStackOffset = stackContent.anchoredPosition.y;
        const float cardWidth=240,cardHeight=335,rowHeight=389;
        var entries=DisplayedStackEntries();
        List<StackCardVisual> handArrivals=null;
        var text=view?.stack ?? Array.Empty<string>();
        int count=Math.Max(entries.Length,text.Length);
        // Keep the dock bounded. The independent overview exposes every object.
        bool choosingStack=IsTargeting&&view.request.kind=="SelectStackTarget";
        float spread=Mathf.Min(Mathf.Max(0,count-1)*36,120);
        float depth=Mathf.Min(Mathf.Max(0,count-1)*10,36);
        float angle=Mathf.Min(Mathf.Max(0,count-1)*3,3);
        float columnWidth=288+spread;
        float contentHeight=cardHeight+depth+86;
        // Requests change the controls, never the stack's battlefield dock.
        const float stackTop=260;
        float viewportHeight=Mathf.Min(Mathf.Min(430,Mathf.Max(408,contentHeight)),Mathf.Max(220,surface.rect.height-stackTop-270));
        var column=(RectTransform)Node("StackColumn");
        column.sizeDelta=new Vector2(columnWidth,viewportHeight+40);
        DuelUiMotion.On(column).Cancel();
        column.anchoredPosition=new Vector2(-28,-stackTop);
        var viewport=(RectTransform)Node("StackColumn/Viewport");
        viewport.anchorMin=viewport.anchorMax=viewport.pivot=new Vector2(.5f,1);
        viewport.sizeDelta=new Vector2(columnWidth,viewportHeight);
        // The fan includes empty space beside and below its cards. Only the
        // visible cards and scrollbar should intercept battlefield input there.
        viewport.GetComponent<Image>().raycastTarget=false;
        viewport.GetComponent<Image>().color=new Color(.035f,.05f,.07f,.76f);
        viewport.GetComponent<Image>().sprite=IntegratedUiUtility.RoundedRect(296,viewportHeight,10);
        viewport.GetComponent<Mask>().showMaskGraphic=false;
        var scroll=viewport.GetComponent<ScrollRect>();
        scroll.viewport=viewport;scroll.content=stackContent;scroll.horizontal=false;scroll.vertical=true;
        scroll.movementType=ScrollRect.MovementType.Clamped;scroll.scrollSensitivity=38;
        ArenaTextSize("StackColumn/Header",20);
        SceneText("StackColumn/Header").alignment=TextAnchor.MiddleLeft;
        ((RectTransform)Node("StackColumn/Header")).sizeDelta=new Vector2(280,28);
        SetText("StackColumn/Header","");
        PresentStackControls(column,count,viewport,viewportHeight);
        string key=string.Join("|",entries.Select(e=>e.id+":"+e.description))+"/"+string.Join("|",text)+"/"+viewportHeight+"/"+contentHeight;
        stackContent.anchorMin=stackContent.anchorMax=stackContent.pivot=new Vector2(.5f,1);
        stackContent.sizeDelta=new Vector2(columnWidth-16,Math.Max(viewportHeight,contentHeight));
        if(key!=stackLayoutKey){scroll.StopMovement();stackContent.anchoredPosition=new Vector2(0,Mathf.Max(0,contentHeight-viewportHeight));stackLayoutKey=key;}
        if(stackScrollbar==null)
        {
            var track=Panel(column,"StackScrollbar",Vector2.zero,new Vector2(6,viewportHeight-16),new Color(.15f,.2f,.24f,.8f));
            track.anchorMin=track.anchorMax=track.pivot=new Vector2(1,1);track.anchoredPosition=new Vector2(-6,-48);
            stackScrollbar=CreateStackScrollbar(track,new Color(.52f,.64f,.7f,.9f),10);
            scroll.verticalScrollbar=stackScrollbar;
            scroll.verticalScrollbarVisibility=ScrollRect.ScrollbarVisibility.AutoHide;
        }
        ((RectTransform)stackScrollbar.transform).sizeDelta=new Vector2(6,viewportHeight-16);
        var barGroup=stackScrollbar.GetComponent<CanvasGroup>();if(barGroup==null)barGroup=stackScrollbar.gameObject.AddComponent<CanvasGroup>();
        barGroup.alpha=stackCollapsed?0:1;barGroup.blocksRaycasts=!stackCollapsed;
        var retained = new HashSet<string>();
        for(int i=0;i<count;i++)
        {
            var source=i<entries.Length?entries[i].source:null;
            string id=i<entries.Length?"id:"+entries[i].id:"text:"+i+":"+text[i];
            retained.Add(id);
            bool created=!stackCards.TryGetValue(id,out var item);
            bool confirmedCast=false;
            if(created && IsRedesignLayout && source?.id>0 && entries[i].kind=="spell" && !entries[i].copied
                && entries[0].id!=PendingCastId && stackCards.TryGetValue("id:"+PendingCastId,out var pending)
                && pending.source?.id==source.id && pending.entry.controllerSeat==entries[i].controllerSeat){
                // Payment completed. Keep the same row and its in-flight artwork.
                stackCards.Remove("id:"+PendingCastId);
                item=pending;stackCards.Add(id,item);
                confirmedCast=true;created=false;
            }
            if(created && IsRedesignLayout && RestoreRedesignStack(id,out item))created=false;
            float fraction=count>1?i/(float)(count-1):0;
            Vector2 position=new Vector2(spread*.5f-fraction*spread,-(1-fraction)*depth-44);
            if(created)
            {
                item=new StackCardVisual();
                item.row=Panel(stackContent,"StackEntry_"+i,Vector2.zero,new Vector2(272,rowHeight-8),Color.clear);
                item.row.GetComponent<Image>().raycastTarget=false;
                item.row.anchorMin=item.row.anchorMax=item.row.pivot=new Vector2(.5f,1);
                item.row.anchoredPosition=position;
                var shadow=Panel(item.row,"Shadow",new Vector2(3,-cardHeight*.5f-4),new Vector2(cardWidth+6,cardHeight+6),new Color(0,0,0,.48f));
                shadow.anchorMin=shadow.anchorMax=new Vector2(.5f,1);shadow.GetComponent<Image>().raycastTarget=false;
                var rim=Panel(item.row,"Rim",new Vector2(0,-cardHeight*.5f),new Vector2(cardWidth+3,cardHeight+3),Color.white);
                rim.anchorMin=rim.anchorMax=new Vector2(.5f,1);item.rim=rim.GetComponent<Image>();item.rim.raycastTarget=false;
                item.tile=Panel(item.row,"StackCard_"+i,Vector2.zero,new Vector2(cardWidth,cardHeight),Ink);
                item.tile.anchorMin=item.tile.anchorMax=item.tile.pivot=new Vector2(.5f,1);item.tile.anchoredPosition=Vector2.zero;
                item.image=item.tile.GetComponent<Image>();item.image.preserveAspect=true;
                item.fallback=Label(item.tile,"Fallback","",new Vector2(0,-cardHeight*.5f),new Vector2(cardWidth-20,cardHeight-20),18,Paper);
                item.fallback.rectTransform.anchorMin=item.fallback.rectTransform.anchorMax=new Vector2(.5f,1);
                item.fallback.raycastTarget=false;
                var button=item.tile.gameObject.AddComponent<Button>();button.targetGraphic=item.image;button.transition=Selectable.Transition.None;
                var captured=item;button.onClick.AddListener(()=>{
                    if (IsRedesignLayout) { SelectRedesignStack(captured.entry); return; }
                    if(IsTargeting && !UsesTargetWindow && captured.entry!=null){Choose(OptionIndex("stack:"+captured.entry.id),requestId);return;}
                });
                item.tile.gameObject.AddComponent<BattlefieldCardPointer>().Configure(()=>{
                    hoveredStack=captured;ShowStackHover(captured);
                },()=>{hoveredStack=null;LeaveInspectCard();},null,false);
                var border=Rect(IsRedesignLayout?item.row:item.tile,"ActiveStackGlow",Vector2.zero,Vector2.zero);
                border.anchorMin=Vector2.zero;
                border.anchorMax=Vector2.one;
                border.offsetMin=IsRedesignLayout?Vector2.one*2:Vector2.zero;
                border.offsetMax=-border.offsetMin;
                item.glow=border.gameObject.AddComponent<DuelStackGlow>();
                item.caption=Label(item.tile,"Owner","",new Vector2(0,-cardHeight-20),new Vector2(252,26),16,Paper);
                item.caption.rectTransform.anchorMin=item.caption.rectTransform.anchorMax=new Vector2(.5f,1);item.caption.raycastTarget=false;
                stackCards.Add(id,item);
            }
            item.row.name="StackEntry_"+i;item.tile.name="StackCard_"+i;
            if(IsRedesignLayout && source!=null && (created || confirmedCast || source.id!=item.source?.id)
                && i<entries.Length && entries[i].kind=="spell" && !entries[i].copied)
                (handArrivals??=new List<StackCardVisual>()).Add(item);
            item.source=source;item.entry=i<entries.Length?entries[i]:null;
            bool ability=item.entry!=null && item.entry.kind!="spell";
            item.rim.sprite=ability?AbilityShape():null;
            item.row.Find("Shadow").GetComponent<Image>().sprite=ability?AbilityShape():null;
            DuelUiMotion.On(item.row).MoveTo(position,item.row.sizeDelta,angle:fraction*angle,seconds:choosingStack?0:.26f);
            int targetOption=item.entry!=null?OptionIndex("stack:"+item.entry.id):-1;
            bool targetLegal=targetOption>=0&&!view.request.options[targetOption].disabled;
            bool targetSelected=item.entry!=null&&StackTargetSelected("stack:"+item.entry.id);
            item.tile.GetComponent<Button>().interactable=!UsesTargetWindow&&(!IsTargeting||targetLegal);
            item.rim.color=targetSelected?Gold:IsTargeting && targetLegal?new Color(.1f,.9f,1):i==0?new Color(.67f,.76f,.8f,.85f):new Color(.28f,.36f,.42f,.8f);
            string printing=source!=null && !source.faceDown?source.printingKey:"";
            string artKey=printing+"/"+source?.backFace+"/"+GamePreferences.Language;
            if(IsSpecializedFace(source))artKey+="/"+source.stateName+"/"+source.name;
            if(created || item.printing!=artKey)
            {
                item.printing=artKey;Sprite art=null;
                if(IsSpecializedFace(source))TryBattlefieldArt(source,out art);
                else if(!string.IsNullOrEmpty(printing) && catalog.TryGetValue(printing,out var definition))CardImageLibrary.TryLoadFullCard(definition,source.backFace?1:0,out art);
                item.image.sprite=art;item.image.color=art!=null?Color.white:Ink;
            }
            item.fallback.text=source?.faceDown==true?(IsRedesignLayout?RedesignStackEffect(item.entry,""):GamePreferences.T("面朝下的牌")):
                !string.IsNullOrEmpty(source?.name)?GamePreferences.CardFaceName(source.name):
                i<text.Length?GamePreferences.NativeText(text[i]):GamePreferences.T("堆叠");
            item.fallback.gameObject.SetActive(item.image.sprite==null && !ability);
            PresentAbilityFace(item.tile,source,item.entry?.description,item.entry?.kind,ability && !(IsRedesignLayout && HudTheme!=null));
            PresentSpentMana(item.row,source,new Vector2(0,-cardHeight-18),cardWidth);
            Sprite chosenArt=item.image.sprite;
            if(chosenArt==null&&HasSpellChoices(item.entry))TryBattlefieldArt(source,out chosenArt);
            PresentPreparedSpellFace(item.tile,source,new Vector2(cardWidth,cardHeight));
            PresentChosenSpellFace(item.tile,item.entry,chosenArt);
            if(!ability)PresentComponentFace(item.tile,source);
            if(HasSpellChoices(item.entry))item.fallback.gameObject.SetActive(false);
            if(item.tile.Find("PreparedSpellFace")?.gameObject.activeSelf==true)item.fallback.gameObject.SetActive(false);
            if(!IsRedesignLayout){
                item.glow.Configure(ability,!IsTargeting&&i==0);
                item.glow.transform.SetAsLastSibling();
            }
            item.caption.gameObject.SetActive(false);
            PresentSelectionGlow(item.row,item.tile,targetSelected);
            if(created && !IsRedesignLayout && !stackCollapsed && source?.id!=castingCardId)AnimateStackArrival(item,i<entries.Length?entries[i].controllerSeat:seat);
        }
        foreach(var id in stackCards.Keys.Where(id=>!retained.Contains(id)).ToArray())
        {
            var item=stackCards[id];
            if(hoveredStack==item){hoveredStack=null;Node("InspectPanel").gameObject.SetActive(false);}
            // The travelling 3D permanent takes over the stack image immediately.
            bool landing=worldTable!=null && item.entry?.kind=="spell" && !item.entry.copied && item.source!=null
                && view?.players?.Any(p=>p?.battlefield?.Any(c=>c?.id==item.source.id)==true)==true;
            if(IsRedesignLayout && view!=null && !resolvingWhileFolded && !landing)RetireRedesignStack(id,item);
            else {item.row.gameObject.SetActive(false);Destroy(item.row.gameObject);stackCards.Remove(id);}
        }
        if(hoveredStack?.source!=null&&!CardPickerCoversBattlefield)
            InspectIntegratedCore(hoveredStack.source,hoveredStack.entry?.kind=="spell",hoveredStack,focusDetail:false);
        // The first resolving object stays in front. Legal targets never change
        // drawing order. The overview handles crowded stacks and target inspection.
        foreach(var item in stackCards.Values.OrderByDescending(c=>int.Parse(c.row.name.Substring("StackEntry_".Length))))item.row.SetAsLastSibling();
        if (IsRedesignLayout)
        {
            LayoutRedesignStack(entries, count);
            if(handArrivals!=null)
                foreach(var item in handArrivals) PresentHandStackArrival(item);
            foreach(var id in handStackFlights.Keys.Where(id=>!entries.Any(e=>e.source?.id==id && e.kind=="spell" && !e.copied)).ToArray())
                FinishHandStackFlight(id);
        }
        PresentCommittedTargets(entries.FirstOrDefault());
    }

    private sealed class HandStackFlight
    {
        public RectTransform ghost;
        public CanvasGroup art;
    }
    private readonly Dictionary<int,HandStackFlight> handStackFlights=new();
    private int animatedPendingHand;

    private void FinishHandStackFlight(int id)
    {
        if(!handStackFlights.TryGetValue(id,out var flight))return;
        handStackFlights.Remove(id);
        if(flight.art!=null)flight.art.alpha=1;
        if(flight.ghost!=null){flight.ghost.gameObject.SetActive(false);Destroy(flight.ghost.gameObject);}
    }

    private void PresentHandStackArrival(StackCardVisual item)
    {
        if(!Application.isPlaying || !hasPreviousZoneView)return;
        int id=item.source.id;
        if(id<=0)return;
        bool pending=item.entry.id==PendingCastId;
        bool announced=animatedPendingHand==id && !pending;
        if(announced)animatedPendingHand=0;
        if(!handStackFlights.TryGetValue(id,out var flight))
        {
            // The pending row already received this card before payment finished.
            if(announced)return;
            Vector2 start,size;
            float angle;
            var handCard=pending?arenaCards.Values.FirstOrDefault(c=>c.card?.id==id && c.root!=null && c.root.parent==ownHand):null;
            if(castingHandPose?.card.id==id){
                start=castingHandPose.position;size=castingHandPose.size;angle=castingHandPose.angle;
            }else if(handCard!=null){
                DuelUiMotion.Pose(handCard.face,surface,out start,out size,out angle);
            }else if(zonePoses.TryGetValue(id,out var pose) && pose.zone=="Hand" && pose.size.sqrMagnitude>0){
                start=pose.position;size=pose.size;angle=pose.angle;
                if(size.x>size.y)size=new Vector2(124,172); // Concealed hand lane rather than an individual card.
            }else{
                // A hidden opponent hand supplies no object IDs. Only use the public cast event.
                var notice=view?.notices?.LastOrDefault(n=>n.kind=="cast" && (n.stackId>0?n.stackId==item.entry.id:n.sourceCard?.id==id));
                if(pending || notice?.fromZone!="Hand")return;
                var hand=item.entry.controllerSeat==DisplayedHandSeat?ownHand:otherHand;
                DuelUiMotion.Pose(hand,surface,out start,out _,out angle);
                size=new Vector2(124,172);
            }
            var ghost=Panel(surface,"HandToStack_"+id,start,size,Color.white);
            ghost.localRotation=Quaternion.Euler(0,0,angle);
            var image=ghost.GetComponent<Image>();
            var sprite=item.image.sprite;
            if(sprite==null)CardImageLibrary.TryLoadCardBack(out sprite);
            image.sprite=sprite;image.preserveAspect=true;image.raycastTarget=false;
            if(sprite==null){
                image.color=HudRaised;
                Label(ghost,"Name",item.fallback.text,Vector2.zero,size,16,HudText).raycastTarget=false;
            }
            SetOverlayLayer(ghost,ReadingLayerOffset+1);
            flight=new HandStackFlight{ghost=ghost};
            handStackFlights.Add(id,flight);
        }
        if(pending)animatedPendingHand=id;
        if(flight.art!=null)flight.art.alpha=1;
        if(!item.tile.TryGetComponent(out flight.art))flight.art=item.tile.gameObject.AddComponent<CanvasGroup>();
        flight.art.alpha=0;
        var target=stackCollapsed?(RectTransform)stackCollapseButton.transform:item.tile;
        DuelUiMotion.On(flight.ghost).Follow(target,.34f,()=>FinishHandStackFlight(id),continueFlight:true,cast:true);
    }

    private void AnimateStackArrival(StackCardVisual item,int controllerSeat)
    {
        if(item.image.sprite==null)return;
        var origin=arenaCards.Values.FirstOrDefault(c=>c.root.name=="Card_"+item.source?.id);
        var previousFace=item.source?.backFace==true?stackCards.Values.FirstOrDefault(c=>c!=item&&c.source?.id==item.source.id&&c.source.backFace==false):null;
        var from=previousFace?.tile ?? origin?.face ?? (controllerSeat==seat?ownHand:otherHand);
        var ghost=Panel(surface,"StackArrival",Vector2.zero,new Vector2(182,254),Color.white);
        var image=ghost.GetComponent<Image>();image.sprite=item.image.sprite;image.preserveAspect=true;image.raycastTarget=false;
        DuelUiMotion.Pose(from,surface,out var position,out var size,out var angle);
        ghost.anchoredPosition=position;ghost.localRotation=Quaternion.Euler(0,0,angle);
        if(origin!=null || previousFace!=null)ghost.sizeDelta=size;
        // Hide rim/shadow/caption too, otherwise an empty solid card flashes under the flying image.
        var group=item.row.GetComponent<CanvasGroup>();
        if(group==null)group=item.row.gameObject.AddComponent<CanvasGroup>();
        group.alpha=0;group.blocksRaycasts=false;
        Action arrive=()=>DuelUiMotion.On(ghost).Follow(item.tile,.38f,()=>{if(group!=null){group.alpha=1;group.blocksRaycasts=true;}Destroy(ghost.gameObject);});
        if(previousFace!=null && !IsSpecializedFace(item.source) && catalog.TryGetValue(item.source.printingKey??"",out var definition) && CardImageLibrary.TryLoadFullCard(definition,0,out var front))
            StartCoroutine(RevealStackBackFace(ghost,front,item.image.sprite,arrive));
        else arrive();
    }

    private System.Collections.IEnumerator RevealStackBackFace(RectTransform ghost,Sprite front,Sprite back,Action arrive)
    {
        var image=ghost.GetComponent<Image>();
        for(float elapsed=0;elapsed<.32f;elapsed+=Time.unscaledDeltaTime){
            if(ghost==null)yield break;
            float t=elapsed/.32f;image.sprite=t<.5f?front:back;
            // The face turns edge-on and opens to the back; text is never mirrored.
            ghost.localScale=new Vector3(Mathf.Max(.015f,Mathf.Abs(Mathf.Cos(t*Mathf.PI))),1,1);
            yield return null;
        }
        if(ghost!=null){ghost.localScale=Vector3.one;image.sprite=back;arrive();}
    }
}
