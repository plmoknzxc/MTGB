using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

public sealed partial class BattlefieldController
{
    private float battlefieldZoom = 1;
    private Vector2 battlefieldPan;
    private Vector2 battlefieldDragOrigin;
    private Vector2 battlefieldPanOrigin;
    private bool draggingBattlefield;
    private float handFitScale=1, handFitOffset;
    private readonly System.Collections.Generic.List<Rect> duelCornerFootprints=new();

    private void FitFieldBetweenHands()
    {
        if(worldTable==null||cardsRoot==null)return;
        // Each quadrant already reserves the hand and seat banners in its cell geometry.
        if(IsFourPlayerScene)return;
        float lowest=0,highest=0;
        duelCornerFootprints.Clear();
        bool usesSeatColumn=false;
        float phaseLeft=surface.rect.xMin+DuelFieldFooterLeft-16;
        bool reservePhase=IsDuelTable;
        bool reservePuzzle=IsDuelTable && PuzzleToolbarHeight>0;
        float puzzleLeft=reservePuzzle?surface.rect.xMax+puzzleEditorTools.anchoredPosition.x-puzzleEditorTools.rect.width-16:0;
        void Include(float bottomEdge,float topEdge,float leftEdge,float rightEdge){
            lowest=Mathf.Min(lowest,bottomEdge);
            highest=Mathf.Max(highest,topEdge);
            if(leftEdge<surface.rect.xMin+400)usesSeatColumn=true;
            if((reservePhase&&rightEdge>=phaseLeft)||(reservePuzzle&&rightEdge>=puzzleLeft))
                duelCornerFootprints.Add(UnityEngine.Rect.MinMaxRect(leftEdge,bottomEdge,rightEdge,topEdge));
        }
        foreach(var pair in arenaCards){
            var item=pair.Value;
            if(item.root.parent!=cardsRoot || item.card?.zone!="Battlefield" || !retainedCards.Contains(pair.Key))continue;
            var footprint=FieldFootprint(item,pair.Key.StartsWith("Your",System.StringComparison.Ordinal));
            Include(item.restingPosition.y+footprint.yMin,item.restingPosition.y+footprint.yMax,
                item.restingPosition.x+footprint.xMin,item.restingPosition.x+footprint.xMax);
        }
        foreach(var lane in denseFieldRows.Values){
            if(lane==null||!lane.gameObject.activeInHierarchy)continue;
            var viewport=lane.viewport;
            var min=cardsRoot.InverseTransformPoint(viewport.TransformPoint(viewport.rect.min));
            var max=cardsRoot.InverseTransformPoint(viewport.TransformPoint(viewport.rect.max));
            Include(min.y,max.y,min.x,max.x);
        }
        // Clicking a permanent tucks the hand. The HUD changes pose over the field
        // without changing the camera or moving a permanent away from the pointer.
        float ownHeight=IsDuelTable && ownFan.slots.Count==0?0:RedesignHandTrayHeight-RedesignHandTrayLower;
        // Paged sources lift the whole hand. Reserve that space even when tucked
        // so the exposed captions clear lands without moving cards on a click.
        if(IsDuelTable&&ownHeight>0)ownHeight+=SourceLift;
        float otherHeight=IsDuelTable && opponentFan.slots.Count==0?0:RedesignOpponentHandStrip+(otherSourceTabs!=null?otherSourceTabs.rect.height:36)+8;
        float bottom=surface.rect.yMin+ownHeight+16,top=surface.rect.yMax-otherHeight-16;
        if(IsDuelTable && sidebarCollapsed && usesSeatColumn){
            void ClearSeat(RectTransform rect,bool own){
                if(rect==null || !rect.gameObject.activeInHierarchy)return;
                var edge=rect.TransformPoint(own?rect.rect.max:rect.rect.min);
                float y=surface.InverseTransformPoint(edge).y;
                if(own)bottom=Mathf.Max(bottom,y+12);else top=Mathf.Min(top,y-12);
            }
            void ReserveSeat(string name,bool own){
                var plate=(RectTransform)Node(name);
                ClearSeat(plate,own);
                var counters=plate.Find("PlayerCounters") as RectTransform;
                if(counters!=null && counters.childCount>0)ClearSeat(counters,own);
                ClearSeat(own?manaPoolRow:publicManaPoolRow,own);
            }
            ReserveSeat("PlayerPlate",true);
            ReserveSeat("OpponentPlate",false);
        }
        float scale=Mathf.Clamp((top-bottom)/Mathf.Max(1,highest-lowest),.25f,1);
        float phaseTop=surface.rect.yMin+DuelFieldFooterTop+16;
        float puzzleBottom=surface.rect.yMax-PuzzleToolbarHeight-16;
        // A card can clear a corner panel to its left or below/above it.
        // Evaluate overlap at the displayed scale before reserving its height.
        bool Fits(float size,out float min,out float max){
            min=bottom-lowest*size;max=top-highest*size;
            foreach(var rect in duelCornerFootprints){
                float right=rect.xMax*size;
                if(reservePhase&&right>=phaseLeft)min=Mathf.Max(min,phaseTop-rect.yMin*size);
                if(reservePuzzle&&right>=puzzleLeft)max=Mathf.Min(max,puzzleBottom-rect.yMax*size);
            }
            return min<=max+.01f;
        }
        if(!Fits(scale,out float minimum,out float maximum)){
            float lo=.25f,hi=scale;
            for(int i=0;i<10;i++){
                float mid=(lo+hi)*.5f;
                if(Fits(mid,out _,out _))lo=mid;else hi=mid;
            }
            scale=lo;
            Fits(scale,out minimum,out maximum);
        }
        float displacement=Mathf.Clamp(0,minimum,Mathf.Max(minimum,maximum));
        if(Mathf.Approximately(scale,handFitScale)&&Mathf.Abs(displacement-handFitOffset)<.1f)return;
        handFitScale=scale;handFitOffset=displacement;
        ApplyBattlefieldView();
    }

    private void UpdateBattlefieldViewNavigation()
    {
        if (worldTable == null || cardsRoot == null || EventSystem.current == null) return;
#if ENABLE_INPUT_SYSTEM
        var mouse = UnityEngine.InputSystem.Mouse.current;
        if (mouse == null) return;
        Vector2 pointer = mouse.position.ReadValue();
        float wheel = mouse.scroll.ReadValue().y;
        bool pressed = mouse.leftButton.wasPressedThisFrame;
        bool held = mouse.leftButton.isPressed;
#else
        Vector2 pointer = Input.mousePosition;
        float wheel = Input.mouseScrollDelta.y;
        bool pressed = Input.GetMouseButtonDown(0);
        bool held = Input.GetMouseButton(0);
#endif
        NavigateBattlefieldView(pointer, wheel, pressed, held);
    }

    internal bool FourSeatInputBlocked => IsFourPlayerScene && (GameSettingsPanel.IsOpen ||
        !viewingBattlefield && (canAct && FourCombatDecision ||
            stackList != null && stackList.gameObject.activeInHierarchy ||
            cardSelectionOverlay != null && cardSelectionOverlay.gameObject.activeInHierarchy ||
            fourCombatRoot != null && fourCombatRoot.gameObject.activeInHierarchy));

    private void NavigateBattlefieldView(Vector2 pointer, float wheel, bool pressed, bool held)
    {
        if (FourSeatInputBlocked) {
            draggingFourSeat = -1;
            draggingBattlefield = false;
            return;
        }
        if (fourPlayerScenePrepared) {
            draggingBattlefield=false;
            if(battlefieldPan!=Vector2.zero || !Mathf.Approximately(battlefieldZoom,1)){
                battlefieldPan=Vector2.zero;battlefieldZoom=1;ApplyBattlefieldView();
            }
            NavigateFourSeat(pointer,wheel,pressed,held);
            return;
        }
        draggingFourSeat=-1;
        if (GameSettingsPanel.IsOpen) {
            draggingBattlefield = false;
            return;
        }
        if (!held) draggingBattlefield = false;
        if (!RectTransformUtility.RectangleContainsScreenPoint(surface, pointer, canvas.worldCamera)) return;
        redesignPointerHits.Clear();
        EventSystem.current.RaycastAll(new PointerEventData(EventSystem.current) { position = pointer }, redesignPointerHits);
        bool overHud = false, overCard = false;
        foreach (var result in redesignPointerHits) {
            var target = result.gameObject.transform;
            if (target.IsChildOf(cardsRoot)) {
                if (target.GetComponentInParent<BattlefieldCardPointer>() != null) overCard = true;
                continue;
            }
            if (IsBattlefieldNavigationHud(target)) { overHud = true; break; }
        }
        if (wheel != 0 && !overHud) {
            float next = Mathf.Clamp(battlefieldZoom * (wheel > 0 ? 1.12f : 1 / 1.12f), .75f, 1.8f);
            if (!Mathf.Approximately(next, battlefieldZoom) && RectTransformUtility.ScreenPointToLocalPointInRectangle(surface, pointer, canvas.worldCamera, out var cursor)) {
                battlefieldPan = cursor - (cursor - battlefieldPan) * (next / battlefieldZoom);
                battlefieldZoom = next;
                ApplyBattlefieldView();
            }
        }
        // A drag beginning on a card belongs to that card, and one beginning
        // on a HUD element belongs to the HUD. Only empty stone starts a pan.
        if (pressed && !overHud && !overCard) {
            draggingBattlefield = true;
            battlefieldDragOrigin = pointer;
            battlefieldPanOrigin = battlefieldPan;
        }
        if (draggingBattlefield && held) {
            Vector2 delta = (pointer - battlefieldDragOrigin) / Mathf.Max(.01f, canvas.scaleFactor);
            battlefieldPan = battlefieldPanOrigin + delta;
            ApplyBattlefieldView();
        }
    }

    private void NavigateFourSeat(Vector2 pointer,float wheel,bool pressed,bool held)
    {
        if(!held||pressed)draggingFourSeat=-1;
        if(!pressed&&wheel==0&&draggingFourSeat<0)return;
        if(!RectTransformUtility.ScreenPointToLocalPointInRectangle(surface,pointer,canvas.worldCamera,out var local))return;
        int slot=draggingFourSeat;
        if(slot<0){
            redesignPointerHits.Clear();
            EventSystem.current.RaycastAll(new PointerEventData(EventSystem.current){position=pointer},redesignPointerHits);
            bool overCard=false;
            if(redesignPointerHits.Count>0){
                var top=redesignPointerHits[0].gameObject.transform;
                overCard=top.IsChildOf(cardsRoot);
                if(!overCard&&IsBattlefieldNavigationHud(top)||fourWindowEdges!=null&&top.IsChildOf(fourWindowEdges))return;
            }
            for(int i=0;i<fourWindowPages.Length;i++){
                var page=fourWindowPages[i];
                if(page.plate==null||page.count==0)continue;
                Rect bounds=FourSeatBounds(i);
                bounds.yMax-=page.plate.rect.height;
                if(!bounds.Contains(local))continue;
                slot=i;
                if(pressed&&!overCard){
                    draggingFourSeat=i;battlefieldDragOrigin=local;battlefieldPanOrigin=page.pan;
                }
                break;
            }
        }
        if(slot<0)return;
        var active=fourWindowPages[slot];
        var frame=FourSeatBounds(slot);
        var pan=draggingFourSeat>=0?battlefieldPanOrigin+local-battlefieldDragOrigin:active.pan;
        float zoom=active.zoom;
        if(wheel!=0){
            zoom=Mathf.Clamp(zoom*(wheel>0?1.12f:1/1.12f),.75f,1.8f);
            var cursor=local-(frame.center-Vector2.up*(active.plate.rect.height*.5f));
            pan=cursor-(cursor-pan)*(zoom/active.zoom);
        }
        var grid=new FourSeatGrid(frame,slot,active.frontCount,active.count,fourWindowMode,active.plate.rect.height,zoom);
        pan=grid.ClampPan(pan);
        if(pan==active.pan&&Mathf.Approximately(zoom,active.zoom))return;
        active.pan=pan;active.zoom=zoom;
        if(wheel!=0&&draggingFourSeat>=0){battlefieldDragOrigin=local;battlefieldPanOrigin=pan;}
        PositionFourPage(slot);
        if(assignedAttackArrows.Count>0||IsDeclaringAttack)PresentAttackSelection();
        if(blockLines.Count>0||IsBlockingChoice)PresentBlocking();
    }

    private bool IsBattlefieldNavigationHud(Transform target)
    {
        if (target == null) return false;
        if (target.GetComponentInParent<Selectable>() != null || target.GetComponentInParent<ScrollRect>() != null) return true;
        for (var node = target; node != null && node != authored; node = node.parent)
            if (node == battleSidebar || node == ownHand || node == otherHand || node == stackContent
                || node == actionRoot || node == previewRoot || node.name is "CornerCluster" or "GearBox"
                    or "InspectPanel" or "DuelChoices" or "StackColumn" or "RoomChat") return true;
        return false;
    }

    private float HorizontalPanLimit(float zoom)=>surface.rect.width*(.18f+.42f*Mathf.Max(0,zoom-1));

    private void ApplyBattlefieldView()
    {
        float x = HorizontalPanLimit(battlefieldZoom);
        float extension=Mathf.Max(ownFieldLanes.rightExtension,otherFieldLanes.rightExtension);
        float extraAtZoom=extension*Mathf.Max(0,battlefieldZoom-1);
        float y = surface.rect.height * (.18f + .42f * Mathf.Max(0, battlefieldZoom - 1));
        battlefieldPan.x = Mathf.Clamp(battlefieldPan.x, -x-extraAtZoom, x);
        battlefieldPan.y = Mathf.Clamp(battlefieldPan.y, -y, y);
        cardsRoot.localScale = Vector3.one * (battlefieldZoom*handFitScale);
        cardsRoot.anchoredPosition = battlefieldPan+Vector2.up*(handFitOffset*battlefieldZoom);
        worldTable.SetView(new Vector2(battlefieldPan.x / surface.rect.width, battlefieldPan.y / surface.rect.height), battlefieldZoom);
        if(assignedAttackArrows.Count>0||IsDeclaringAttack)PresentAttackSelection();
        if(blockLines.Count>0||IsBlockingChoice)PresentBlocking();
    }
}
