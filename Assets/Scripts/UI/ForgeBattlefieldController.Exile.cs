using System;
using System.Linq;
using UnityEngine;

public sealed partial class ForgeBattlefieldController
{
    private sealed class HandFanState {
        public readonly bool opponent;
        public HandFanState(bool opponent){this.opponent=opponent;hits=new ForgeBattlefieldCardPointer.HandHitLayout(!opponent);}
        public readonly System.Collections.Generic.Dictionary<string,RectTransform> regions=new();
        public readonly System.Collections.Generic.List<HandFanSlot> slots=new();
        public readonly ForgeBattlefieldCardPointer.HandHitLayout hits;
        public ForgeHandFanNavigation navigation;
        public UnityEngine.UI.Button previous,next;
        public string browsedSource;
        public bool browseSources;
        public RectTransform sourcePager;
        public UnityEngine.UI.Button sourcePrevious,sourceNext;
        public UnityEngine.UI.Text sourceRange;
        public float available,radius,radians,travel;
        public float headerTrimBudget,pageTrim;
        public Rect restingBounds;
    }
    private sealed class HandFanSlot {public ArenaCard item;public RectTransform region;public float x,opacity;}
    private readonly HandFanState ownFan=new(false),opponentFan=new(true);
    private ForgeHandFanNavigation handNavigation=>ownFan.navigation;
    private System.Collections.Generic.List<HandFanSlot> handFanSlots=>ownFan.slots;
    private void ApplyHandFanOffset(float offset,bool snap)=>ApplyHandFanOffset(ownFan,offset,snap);
    private void ApplyHandFanOffset(HandFanState fan,float offset,bool snap)
    {
        if (IsRedesignLayout) { ApplyRedesignHandOffset(fan, offset, snap); return; }
        // Clearing a view can destroy its cards before the next hand layout.
        // Casting cleanup must not animate those previous-view references.
        fan.slots.RemoveAll(s=>s.item.root==null||s.item.pointer==null||s.region==null);
        var handMin=new Vector2(float.PositiveInfinity,float.PositiveInfinity);var handMax=-handMin;
        foreach(var group in fan.slots.GroupBy(s=>s.region)) {
            var min=new Vector2(float.PositiveInfinity,float.PositiveInfinity);var max=-min;
            foreach(var slot in group) {
                float x=slot.x+(fan.opponent?-offset:offset);
                float theta=fan.radius>0?Mathf.Asin(Mathf.Clamp(x/fan.radius,-Mathf.Sin(18*Mathf.Deg2Rad),Mathf.Sin(18*Mathf.Deg2Rad))):0;
                float rotation=-theta*Mathf.Rad2Deg;var position=new Vector2(64+x,46+1.2f*fan.radius*(Mathf.Cos(theta)-Mathf.Cos(fan.radians)));
                // Rotate the opponent fan around the same reserved centre. Mirroring
                // the +64px inset itself shifts that fan into the player plate.
                if(fan.opponent){position=new Vector2(128-position.x,-position.y);rotation+=180;}
                slot.item.pointer.SetHandFanPose(position,rotation,snap);
                var size=slot.item.root.rect.size;float c=Mathf.Abs(Mathf.Cos(theta)),s=Mathf.Abs(Mathf.Sin(theta));
                var half=new Vector2(size.x*c+size.y*s,size.x*s+size.y*c)*.5f;
                min=Vector2.Min(min,position-half);max=Vector2.Max(max,position+half);
                float localX=fan.opponent?128-position.x:position.x;
                float edge=Mathf.Min(localX-half.x-(64-fan.available*.5f),64+fan.available*.5f-localX-half.x);
                float exposure=fan.navigation!=null&&fan.navigation.CanPan?Mathf.Clamp01(edge/24):1;
                if(slot.item.pointer.IsCastingDrag)exposure=1;
                var visibility=slot.item.root.GetComponent<CanvasGroup>();
                if(visibility==castingHandGroup)exposure=0;
                visibility.alpha=slot.opacity*exposure;visibility.blocksRaycasts=exposure>.02f;
                if(exposure>.02f){
                    handMin=Vector2.Min(handMin,position-half);handMax=Vector2.Max(handMax,position+half);
                    // Scanned faces put their dynamic fee strip above the card.
                    // Measure in the resting face's coordinates, ignoring hover
                    // scale/lift so hovering never pushes the whole fan away.
                    var turn=Quaternion.Euler(0,0,rotation);var corners=new Vector3[4];
                    foreach(var cost in slot.item.face.GetComponentsInChildren<LegacyCardCost>()) {
                        if(cost.Root==null||!cost.Root.gameObject.activeInHierarchy)continue;
                        foreach(var graphic in cost.Root.GetComponentsInChildren<UnityEngine.UI.Graphic>()) {
                            if(!graphic.enabled)continue;
                            graphic.rectTransform.GetWorldCorners(corners);
                            foreach(var corner in corners){Vector2 point=position+(Vector2)(turn*slot.item.face.InverseTransformPoint(corner));handMin=Vector2.Min(handMin,point);handMax=Vector2.Max(handMax,point);}
                        }
                    }
                }
                slot.item.pointer.SetHandFanExposure(exposure>.02f);
            }
            group.Key.anchoredPosition=(min+max)*.5f;group.Key.sizeDelta=max-min;
        }
        if(!float.IsInfinity(handMin.x))fan.restingBounds=UnityEngine.Rect.MinMaxRect(handMin.x,handMin.y,handMax.x,handMax.y);
        ReserveRestingHandSpace(fan);
        fan.hits.Invalidate();
        if(fan.navigation!=null&&fan.navigation.CanPan){fan.previous.interactable=offset<fan.travel*.5f-.1f;fan.next.interactable=offset>-fan.travel*.5f+.1f;}
    }
    // Reserve against the actual lane bounds, including two-row lands. Keep card
    // sizes and hover magnification intact; tuck only the resting fan towards its edge.
    private void ReserveRestingHandSpace(HandFanState fan)
    {
        // The redesigned trays have their own bounded expanded/tucked poses.
        // Battlefield clearance must not push an active hand choice offscreen.
        if (IsRedesignLayout) return;
        var root=fan.opponent?otherHand:ownHand;
        if(root==null||surface==null)return;
        root.anchoredPosition=new Vector2(root.anchoredPosition.x,0);
        if(fan.slots.Count==0)return;
        var low=surface.InverseTransformPoint(root.TransformPoint(fan.restingBounds.min));
        var high=surface.InverseTransformPoint(root.TransformPoint(fan.restingBounds.max));
        float shift=0;
        string prefix=fan.opponent?"Opponent":"Your";
        void Reserve(Vector3 a,Vector3 b) {
            if(b.x<low.x||a.x>high.x)return;
            shift=fan.opponent?Mathf.Max(shift,b.y+12-low.y):Mathf.Min(shift,a.y-12-high.y);
        }
        foreach(var pair in denseFieldRows) {
            if(!pair.Key.StartsWith(prefix,StringComparison.Ordinal)||pair.Value==null||!pair.Value.gameObject.activeSelf)continue;
            var corners=new Vector3[4];pair.Value.viewport.GetWorldCorners(corners);
            var a=surface.InverseTransformPoint(corners[0]);var b=surface.InverseTransformPoint(corners[2]);
            Reserve(a,b);
        }
        // Ordinary one/two-row lanes do not have a dense viewport. Use this
        // presentation's final poses, so animation and stale cards cannot move
        // the clearance boundary. Dense children are covered by their mask above.
        foreach(var pair in arenaCards) {
            var item=pair.Value;
            if(!retainedCards.Contains(pair.Key)||!pair.Key.StartsWith(prefix,StringComparison.Ordinal)
                ||item.card?.zone!="Battlefield"||!item.root.gameObject.activeSelf)continue;
            var parent=item.root.parent as RectTransform;
            if(parent==null||parent.parent!=null&&parent.parent.name.StartsWith("Dense_",StringComparison.Ordinal))continue;
            var footprint=DenseFieldViewport.LayoutFootprint(item.root,item.restingRotation);
            var center=parent.rect.center+item.restingPosition;
            Reserve(surface.InverseTransformPoint(parent.TransformPoint(center+footprint.min)),
                surface.InverseTransformPoint(parent.TransformPoint(center+footprint.max)));
        }
        var pool=fan.opponent?publicManaPoolRow:manaPoolRow;
        if(pool!=null && pool.gameObject.activeInHierarchy) {
            var corners=new Vector3[4];pool.GetWorldCorners(corners);
            var a=surface.InverseTransformPoint(corners[0]);var b=surface.InverseTransformPoint(corners[2]);
            // Include the external paging controls, not only the pool's mask.
            if(b.x+32>=low.x && a.x-32<=high.x)
                shift=fan.opponent?Mathf.Max(shift,b.y+12-low.y):Mathf.Min(shift,a.y-12-high.y);
        }
        root.anchoredPosition=new Vector2(root.anchoredPosition.x,shift);
    }
    private void LayoutPlayableHand(RectTransform parent,ForgeCardView[] cards)=>LayoutPlayableHand(parent,cards,ownFan);
    private void LayoutPlayableHand(RectTransform parent,ForgeCardView[] cards,HandFanState fan)
    {
        bool choosingHand=DirectHandSelection&&SelectionHand is ForgePlayerView selection
            &&cards.Any(c=>c.zone=="Hand"&&c.ownerSeat==selection.seat);
        if(!fan.opponent)cards=PresentHandSources(cards,choosingHand);
        else if(IsRedesignLayout)cards=PresentRedesignSources(cards,fan,choosingHand);
        // Direct selection uses the same world-rendered hand and pager. Keep
        // their drawing and hit-testing order in the hand while the hint is up.
        if(choosingHand && worldTable==null)SetOverlayLayer(parent,DecisionLayerOffset,true);
        else if(IsRedesignLayout)SetOverlayLayer(parent,HandFaceLayer,true);
        else if(parent.TryGetComponent<Canvas>(out var handCanvas))
            // An overriding canvas at the root canvas's order can render behind
            // its background. Return the fan to the parent's normal draw order.
            handCanvas.overrideSorting=false;
        if (IsRedesignLayout) { if (choosingHand && !fan.opponent) redesignHandExpanded = true; LayoutRedesignHand(parent, cards, fan, choosingHand); return; }
        foreach(var region in fan.regions.Values)region.gameObject.SetActive(false);
        fan.hits.Clear();
        fan.slots.Clear();
        string Region(ForgeCardView c)=>string.IsNullOrEmpty(c.zone)?"Hand":c.zone;
        int Order(string zone)=>zone switch {"Hand"=>0,"Graveyard"=>1,"Exile"=>2,"Command"=>3,_=>4};
        var groups=cards.GroupBy(Region).OrderBy(g=>Order(g.Key)).ThenBy(g=>g.Key).ToArray();
        if(groups.Length==0){if(fan.navigation!=null){fan.navigation.Configure(parent,0,null);fan.navigation.gameObject.SetActive(false);}return;}
        // Leave the player plate and the phase/action dock clear at both ends.
        float available=Mathf.Max(320,Mathf.Min(1240,surface.rect.width-680))-32;
        const float width=182,height=254,gap=88;
        float angle=Mathf.Min(15,(cards.Length-1)*1.8f);
        // Steeper wings need enough room for their rotated corners and edge fade.
        float inset=Mathf.Lerp(96,120,Mathf.InverseLerp(8,15,angle));
        // A few cards should show most of each face. Overflow browses horizontally
        // instead of squeezing even a small source group into a narrow strip.
        float step=Mathf.Clamp((available-inset-groups.Length*width-(groups.Length-1)*gap)/Mathf.Max(1,cards.Length-groups.Length),112,152);
        float total=groups.Sum(g=>width+(g.Count()-1)*step)+(groups.Length-1)*gap;
        float cornerOverhang=width*Mathf.Cos(angle*Mathf.Deg2Rad)+height*Mathf.Sin(angle*Mathf.Deg2Rad)-width;
        bool overflow=total+cornerOverhang>available-16;
        // The edge-fade reserve is needed while browsing, not for a small fan
        // whose full rotated footprint already fits the viewport.
        fan.available=available;fan.travel=overflow?Mathf.Max(0,total-(available-inset)):0;
        if(fan.navigation==null){
            var track=Panel(parent,"HandFanNavigation",new Vector2(64,fan.opponent?-70:70),new Vector2(available,140),Color.clear);track.SetAsFirstSibling();
            fan.navigation=track.gameObject.AddComponent<ForgeHandFanNavigation>();
            UnityEngine.UI.Button Arrow(string name,float side,int direction){
                var b=Button(track,name,"",new Vector2(side*(available*.5f-12),48),new Vector2(24,36),()=>fan.navigation.MoveBy(direction*fan.available*.65f),Ink);
                var glyph=Rect(b.transform,"Chevron",Vector2.zero,new Vector2(20,30)).gameObject.AddComponent<BattlefieldScrollChevron>();glyph.direction=-direction;glyph.color=Paper;glyph.raycastTarget=false;return b;
            }
            fan.previous=Arrow("Previous",-1,1);fan.next=Arrow("Next",1,-1);
        }
        fan.navigation.gameObject.SetActive(fan.travel>.1f);fan.navigation.Configure(parent,fan.travel,o=>ApplyHandFanOffset(fan,o,true));
        ((RectTransform)fan.navigation.transform).sizeDelta=new Vector2(available,140);
        fan.previous.GetComponent<RectTransform>().anchoredPosition=new Vector2(-available*.5f+12,fan.opponent?-48:48);fan.next.GetComponent<RectTransform>().anchoredPosition=new Vector2(available*.5f-12,fan.opponent?-48:48);
        float x=-total*.5f;int order=0;
        float spread=Mathf.Max(1,((overflow?Mathf.Min(total,available-inset):total)-width)*.5f);
        fan.radians=angle*Mathf.Deg2Rad;fan.radius=angle>0?spread/Mathf.Sin(fan.radians):0;
        foreach(var group in groups) {
            var members=group.ToArray();float span=width+(members.Length-1)*step,center=x+span*.5f;
            if(!fan.regions.TryGetValue(group.Key,out var region)) {
                region=Rect(parent,"PlayableRegion_"+group.Key,Vector2.zero,Vector2.one);fan.regions.Add(group.Key,region);
            }
            for(int i=0;i<members.Length;i++) {
                // Source gaps occupy space on the same arc; they do not restart the fan.
                float offset=i-(members.Length-1)*.5f,cardX=center+offset*step;
                var card=members[i];string key=(fan.opponent?"OtherFan:":"Hand:")+card.id;
                var initial=new Vector2(64+cardX,46);
                DrawArenaCard(parent,card,1,key,key,fan.opponent?new Vector2(128-initial.x,-initial.y):initial,new Vector2(width,height),true,fan.opponent?180:0,order++);
                if(fan.opponent){
                    var item=arenaCards[key];item.root.GetComponent<CanvasGroup>().alpha=1;
                    // A native choice in a fully revealed opponent hand owns
                    // this click. Inspection must not replace its callback.
                    if(!choosingHand){
                        item.button.onClick.RemoveAllListeners();
                        if(!card.faceDown)item.button.onClick.AddListener(()=>InspectIntegrated(card));
                    }
                    item.pointer.DisableActions();
                }
                arenaCards[key].pointer.ConfigurePlayRegion(region);
                arenaCards[key].pointer.ConfigureHandNavigation(fan.navigation);
                fan.hits.Add(arenaCards[key].pointer);
                fan.slots.Add(new HandFanSlot{item=arenaCards[key],region=region,x=cardX,opacity=arenaCards[key].root.GetComponent<CanvasGroup>().alpha});
            }
            // Drag cancellation uses the complete resting footprint of this source group.
            region.gameObject.SetActive(true);
            x+=span+gap;
        }
        ApplyHandFanOffset(fan,fan.navigation.Offset,false);
    }
    private ForgeCardView[] AvailableExileCards() => (view?.playableGraveyard??Array.Empty<ForgeCardView>()).Concat(view?.playableExile??Array.Empty<ForgeCardView>())
        .Concat((view?.playableCommand??Array.Empty<ForgeCardView>()).Where(c=>c.ownerSeat==ActionPlayerSeat))
        .Concat((view?.players??Array.Empty<ForgePlayerView>()).Where(p=>p.seat==ActionPlayerSeat)
            .SelectMany(p=>p.battlefield??Array.Empty<ForgeCardView>()).Where(HasPreparedSpell).Select(c=>c.preparedSpell.ToCard()))
        .GroupBy(c=>c.id).Select(g=>KnownExileCastingFace(g.First())).ToArray();

    private ForgeCardView KnownExileCastingFace(ForgeCardView card)
    {
        // The zone object remains face down. This recipient-only casting preview
        // uses its supplied known print, never the face-down creature's 2/2 stats.
        if(!card.faceDown || string.IsNullOrEmpty(card.knownFacePrintingKey))return card;
        catalog.TryGetValue(card.knownFacePrintingKey,out var definition);
        return new ForgeCardView {
            id=card.id,ownerSeat=card.ownerSeat,zone=card.zone,stateName="ExileCastingFace",
            name=card.knownFaceName,printingKey=card.knownFacePrintingKey,
            currentRules=card.knownFaceRules,currentType=definition?.GetTypeLine(),
            manaCost=definition?.manaCost,power=definition?.attack??0,toughness=definition?.defence??0,
            previewManaCost=card.previewManaCost,
            creature=definition?.HasType(CardType.Creature)??false,
            land=definition?.HasType(CardType.Land)??false,
            planeswalker=definition?.HasType(CardType.Planeswalker)??false,
            battle=definition?.HasType(CardType.Battle)??false
        };
    }

}
