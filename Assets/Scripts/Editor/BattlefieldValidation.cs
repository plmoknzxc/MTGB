#if UNITY_EDITOR
using System;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;
using UnityEngine.SceneManagement;
using UnityEngine.EventSystems;
using UnityEngine.UI;

[InitializeOnLoad]
public static class BattlefieldValidation
{
    private static OnlineMatchSession session;
    private static BattlefieldController ui;
    private static double deadline, next;
    private static long answered;
    private static int callbacks;
    private static bool combat;
    private static bool blocking, sawAttack, sawBlock, invalidTargetChecked, mulligan;
    private static readonly bool[] mulliganRequested=new bool[2], kept=new bool[2];
    private static int blockClicks;
    private static bool castCancelled, castReturned;
    private static string ResultName => mulligan ? "mulligan-result" : blocking ? "blocking-result" : combat ? "combat-result" : "result";
    private static Action pendingPointer;
    private const string Output = ".tools/sa-validation/battlefield/";
    private const string Pending = "MTGB.BattlefieldValidation.Pending";
    static BattlefieldValidation()
    {
        EditorApplication.playModeStateChanged += state => {
            if(state==PlayModeStateChange.EnteredPlayMode && SessionState.GetBool(Pending,false))
            {SessionState.SetBool(Pending,false);Start();}
            if(state==PlayModeStateChange.ExitingPlayMode) Cleanup();
        };
    }
    [MenuItem("MTGB/验证/战场/基本操作")]
    public static void Run()
    { SessionState.SetBool("MTGB.BattlefieldValidation.Mulligan",false); SessionState.SetBool("MTGB.BattlefieldValidation.Blocking",false); SessionState.SetBool("MTGB.BattlefieldValidation.Combat",false); Begin(); }
    [MenuItem("MTGB/验证/战场/攻击与伤害")]
    public static void RunCombat()
    { SessionState.SetBool("MTGB.BattlefieldValidation.Mulligan",false); SessionState.SetBool("MTGB.BattlefieldValidation.Blocking",false); SessionState.SetBool("MTGB.BattlefieldValidation.Combat",true); Begin(); }
    [MenuItem("MTGB/验证/战场/阻挡")]
    public static void RunBlocking()
    { SessionState.SetBool("MTGB.BattlefieldValidation.Mulligan",false); SessionState.SetBool("MTGB.BattlefieldValidation.Blocking",true); SessionState.SetBool("MTGB.BattlefieldValidation.Combat",true); Begin(); }
    [MenuItem("MTGB/验证/战场/起手调度")]
    public static void RunMulligan()
    { SessionState.SetBool("MTGB.BattlefieldValidation.Mulligan",true); SessionState.SetBool("MTGB.BattlefieldValidation.Blocking",false); SessionState.SetBool("MTGB.BattlefieldValidation.Combat",false); Begin(); }
    private static void Begin()
    {
        if(session!=null) throw new InvalidOperationException("Battlefield validation already running.");
        if(SceneManager.GetActiveScene().name!=BattlefieldController.SceneName)
            throw new InvalidOperationException("Open IntegratedBattlefield before this validation.");
        Directory.CreateDirectory(Output);
        string resultName=SessionState.GetBool("MTGB.BattlefieldValidation.Blocking",false)?"blocking-result":SessionState.GetBool("MTGB.BattlefieldValidation.Combat",false)?"combat-result":"result";
        if(SessionState.GetBool("MTGB.BattlefieldValidation.Mulligan",false))resultName="mulligan-result";
        File.WriteAllText(Output+resultName+".txt","RUNNING");
        if(EditorApplication.isPlaying) Start();
        else {SessionState.SetBool(Pending,true);EditorApplication.isPlaying=true;}
    }
    private static void Start()
    {
        try
        {
            combat=SessionState.GetBool("MTGB.BattlefieldValidation.Combat",false);
            mulligan=SessionState.GetBool("MTGB.BattlefieldValidation.Mulligan",false);
            Array.Clear(mulliganRequested,0,2);Array.Clear(kept,0,2);
            blocking=SessionState.GetBool("MTGB.BattlefieldValidation.Blocking",false);
            sawAttack=sawBlock=invalidTargetChecked=false; blockClicks=0;
            castCancelled=castReturned=false;
            File.WriteAllText(Output+ResultName+"-trace.jsonl","");
            if(mulligan)
            {
                // Reproduce scene entry with a cold preference binding on the hidden stack.
                // Previous tests started with this header active and missed the deferred Awake.
                var column=GameObject.Find("Canvas").transform.Find("StackColumn");column.gameObject.SetActive(false);
                var header=column.Find("Header").gameObject;
                var previous=header.GetComponent<PreferenceText>();
                if(previous!=null)UnityEngine.Object.DestroyImmediate(previous);
                header.AddComponent<PreferenceText>();
            }
            ui=UnityEngine.Object.FindFirstObjectByType<BattlefieldController>();
            if(ui==null)ui=new GameObject("BattlefieldValidation").AddComponent<BattlefieldController>();
            // The local player may delete, rename or edit the starter deck.
            // Make an independent legal 60-card fixture for every UI probe.
            var deck=DeckRepository.CreateDefaultDeck(CardDatabaseRepository.LoadAll());
            if (!mulligan)
            {
                var copies=deck.cards.SelectMany(e=>Enumerable.Repeat(e.PrintingKey,e.count)).ToList();
                foreach (var key in new[] {"10E/376", combat ? "10E/224" : "2ED/162"})
                {
                    if (!copies.Remove(key)) throw new Exception("Missing starter printing "+key);
                    deck.mainOrder.Add(key);
                }
                deck.mainOrder.AddRange(copies);
            }
            var config=new OnlineRoomConfig{formatId="none",startingLife=20,firstPlayerSeat=1,noShuffle=!mulligan};
            session=new OnlineMatchSession(Guid.NewGuid().ToString("N"),deck,deck,4,config);
            deadline=EditorApplication.timeSinceStartup+(blocking?180:90); answered=0; callbacks=0;
            EditorApplication.update+=Tick;
        }
        catch(Exception e){Fail(e);}
    }
    private static void Tick()
    {
        if(EditorApplication.timeSinceStartup<next)return;
        next=EditorApplication.timeSinceStartup+.3;
        try
        {
            if(EditorApplication.timeSinceStartup>deadline)throw new Exception("Battlefield UI validation timed out.");
            if(pendingPointer!=null) { var click=pendingPointer; pendingPointer=null; click(); return; }
            session.Poll();
            if(session.Failure!=null)throw new Exception(session.Failure);
            for(int seat=1;seat<=2;seat++)
            {
                var view=session.GetView(seat).forge;
                if(view?.players==null || view.players.Length==0)continue;
                if(view.players.Any(p=>p.seat!=seat && p.hand.Length>0))throw new Exception("Opponent hand leaked.");
                if(mulligan && view.awaitingInput && view.request?.kind=="InputPassPriority")
                {
                    if(!kept.All(k=>k) || !view.players.All(p=>p.handCount==6))throw new Exception("Mulligan opening hand count is wrong.");
                    File.WriteAllText(Output+ResultName+".txt","PASS: both seats redraw seven, click Keep before bottom selection, select and confirm one card through scene raycasts; opening hands 6/6.");
                    ScreenCapture.CaptureScreenshot(Output+"mulligan.png");Cleanup();return;
                }
                sawAttack |= view.players.Any(p=>p.battlefield.Any(c=>c.attacking));
                sawBlock |= view.players.Any(p=>p.battlefield.Any(c=>c.blocking));
                bool blockedResolved=blocking && sawAttack && sawBlock && blockClicks==3
                    && view.players.All(p=>p.life==20 && p.graveyardCards.Any(c=>c.printingKey=="10E/224"))
                    && view.players.All(p=>!p.battlefield.Any(c=>c.printingKey=="10E/224"));
                if(blockedResolved || (!blocking && view.players[1].life==(combat?19:17)))
                {
                    if(!combat && (!castCancelled || !castReturned || !invalidTargetChecked))throw new Exception("Casting cancellation was not verified before settlement.");
                    ui.Present(session.GetView(1).forge,1,false,null,null,"战场交互验证通过");
                    ScreenCapture.CaptureScreenshot(Output+(blocking?"blocking":combat?"combat":"resolved")+".png");
                    string result=blocking?"PASS: 60-card test deck; both players cast Raging Goblin; UI attack, block, remove block, reassign block; combat kills both creatures, both graveyards verified; life remains 20/20.":combat?"PASS: 60-card test deck; cast Raging Goblin, haste attack via UI, combat damage 20 -> 19.":"PASS: 60-card test deck; keep, drag land and Bolt, target player, resolve with mana and priority; duplicate submissions rejected; 20 -> 17. Invalid target candidate checked="+invalidTargetChecked;
                    File.AppendAllText(Output+ResultName+"-trace.jsonl",JsonUtility.ToJson(view)+"\n");
                    if(!combat)result+=" Cancel through the scene returns Bolt to hand with life unchanged; recast resolves normally.";
                    File.WriteAllText(Output+ResultName+".txt",result);
                    Debug.Log("MTGB battlefield UI validation passed: "+result);
                    Cleanup();return;
                }
                if(!view.awaitingInput || view.request.requestId==answered)continue;
                var req=view.request;
                File.AppendAllText(Output+ResultName+"-trace.jsonl",JsonUtility.ToJson(view)+"\n");
                if(req.kind=="InputSelectTargets" && !invalidTargetChecked)
                {
                    string before=JsonUtility.ToJson(session.GetView(seat));
                    var rejected=session.ApplyAction(new GameAction{type=GameActionType.ConfirmChoice,playerId=seat,sourceObjectId=req.requestId,optionId=req.options.Length});
                    if(rejected.accepted || before!=JsonUtility.ToJson(session.GetView(seat)))throw new Exception("Invalid target candidate changed state.");
                    invalidTargetChecked=true;
                }
                int pick=Array.FindIndex(req.options,o=>o.id==(req.kind=="InputMulligan"?"keep":"ok"));
                int FromHand(string printing)
                {
                    var hand=view.players.First(p=>p.seat==seat).hand;
                    return Array.FindIndex(req.options,o=>!o.disabled && hand.Any(c=>c.printingKey==printing && o.id=="card:"+c.id));
                }
                if(mulligan)
                {
                    if(req.kind=="InputMulligan")
                    {
                        if(view.players.First(p=>p.seat==seat).handCount!=7)throw new Exception("Keep must be offered on the full seven-card redraw.");
                        if(!mulliganRequested[seat-1]){pick=Array.FindIndex(req.options,o=>o.id=="again");mulliganRequested[seat-1]=true;}
                        else kept[seat-1]=true;
                    }
                    else if(req.kind=="InputLondonMulligan")
                    {
                        if(!kept[seat-1])throw new Exception("Bottom selection appeared before Keep.");
                        if(req.remainingCount>0)pick=Array.FindIndex(req.options,o=>o.id.StartsWith("card:") && !o.selected && !o.disabled);
                    }
                }
                else if(blocking)
                {
                    var own=view.players.First(p=>p.seat==seat);
                    if(req.kind=="InputPassPriority" && view.turnSeat==seat && view.phase.Contains("MAIN") && view.stackCount==0)
                    {
                        string wanted=!own.battlefield.Any(c=>c.land)?"10E/376":!own.battlefield.Any(c=>c.creature)?"10E/224":null;
                        int n=FromHand(wanted);if(n>=0)pick=n;
                    }
                    else if(req.kind.StartsWith("InputPayMana"))
                    {int n=Array.FindIndex(req.options,o=>o.id=="mana:R" || own.battlefield.Any(c=>c.land && !c.tapped && o.id=="card:"+c.id));if(n>=0)pick=n;}
                    else if(req.kind.Contains("Attack") && seat==1 && view.players.All(p=>p.battlefield.Any(c=>c.creature)))
                    {int n=Array.FindIndex(req.options,o=>o.id.StartsWith("attack:") && o.defenderKind=="player" && own.battlefield.Any(c=>c.creature && !c.attacking && o.attackerId==c.id));if(n>=0)pick=n;}
                    else if(req.kind.Contains("Block") && seat==2 && blockClicks<3)
                    {
                        bool assigned=own.battlefield.Any(c=>c.blocking);
                        if(assigned!=(blockClicks==1))throw new Exception("Block toggle state disagrees with prior click.");
                        int n=Array.FindIndex(req.options,o=>o.id.StartsWith("block:") && !o.disabled &&
                            own.battlefield.Any(c=>c.creature && c.id==o.defenderId));
                        if(n<0)throw new Exception("No legal blocker candidate.");pick=n;blockClicks++;
                    }
                }
                else if(seat==1)
                {
                    var own=view.players[0];
                    if(req.kind=="InputPassPriority" && view.turnSeat==seat && view.phase=="MAIN1" && view.stackCount==0)
                    {
                        if(castCancelled && !castReturned)
                        {
                            if(!own.hand.Any(c=>c.printingKey=="2ED/162") || view.players[1].life!=20 || view.stackCount!=0)
                                throw new Exception("Cancelled spell did not return to hand without changing life/stack.");
                            castReturned=true;
                        }
                        string wanted=own.battlefield.Length==0?"10E/376":combat?"10E/224":"2ED/162";
                        int n=FromHand(wanted);if(n>=0)pick=n;
                    }
                    else if(req.kind=="InputSelectTargets")
                    {
                        int n=Array.FindIndex(req.options,o=>o.id==(!castCancelled?"cancel":"player:"+view.players[1].targetId));
                        if(n>=0)pick=n;
                        if(req.options[pick].id=="cancel")castCancelled=true;
                    }
                    else if(req.kind.StartsWith("InputPayMana"))
                    {int n=Array.FindIndex(req.options,o=>o.id=="mana:R" || own.battlefield.Any(c=>!c.tapped && o.id=="card:"+c.id));if(n>=0)pick=n;}
                    else if(combat && req.kind.Contains("Attack"))
                    {int n=Array.FindIndex(req.options,o=>o.id.StartsWith("attack:") && o.defenderKind=="player" && own.battlefield.Any(c=>c.creature && !c.attacking && o.attackerId==c.id));if(n>=0)pick=n;}
                }
                if(pick<0 || req.options[pick].disabled)
                    throw new Exception($"Missing expected option in {req.kind} on seat {seat}: "+string.Join(",",req.options.Select(o=>o.id)));
                int actingSeat=seat;
                ui.Present(view,seat,true,index=>{
                    if(index!=pick)throw new Exception("UI submitted "+index+" instead of "+pick+" for "+req.kind);
                    callbacks++;
                    var result=session.ApplyAction(new GameAction{type=GameActionType.ConfirmChoice,playerId=actingSeat,sourceObjectId=req.requestId,optionId=index});
                    if(!result.accepted)throw new Exception("UI option rejected.");
                },null,"真实牌组 · 战场输入验证");
                if(view.stackCount>0 || req.kind.Contains("PayMana"))
                {
                    Directory.CreateDirectory(Output+"StackCards");
                    ScreenCapture.CaptureScreenshot(Output+"StackCards/"+(view.stackCount>0?"stack":"paying")+".png");
                }
                string id=req.options[pick].id;
                string buttonName=id.StartsWith("card:")?"Card_"+id.Substring(5):"Option_"+pick;
                if(id.StartsWith("attack:"))buttonName="Card_"+req.options[pick].attackerId;
                if(id.StartsWith("block:"))buttonName="Card_"+req.options[pick].defenderId;
                if(id=="ok")buttonName="SkipCombatButton";
                if(req.kind.Contains("Mulligan") && !id.StartsWith("card:"))buttonName="Mulligan_"+id;
                if(id=="undo-mana" && req.kind=="InputPassPriority")buttonName="UndoMana";
                if(id=="cancel" && req.kind=="InputSelectTargets")buttonName="CancelTargetChoice";
                bool attackActions=id=="ok" && req.kind=="InputAttack";
                if(attackActions)buttonName=req.options.Any(o=>o.id.StartsWith("attack-remove:"))?"Primary":"EndPhase";
                if(id.StartsWith("player:"))buttonName=view.players.First(p=>id=="player:"+p.targetId).seat==seat?"PlayerPlate":"OpponentPlate";
                var button=UnityEngine.Object.FindObjectsByType<Button>(FindObjectsSortMode.None).FirstOrDefault(b=>
                    b.name==buttonName && b.gameObject.activeInHierarchy && (!attackActions || b.transform.parent.name=="AttackBatchActions"));
                if(button==null || !button.interactable)throw new Exception("Missing actionable UI button: "+buttonName);
                // Wait for the newly created Graphics and any positioning animation.
                if(req.kind=="InputBlock" || req.kind=="InputSelectTargets")next=EditorApplication.timeSinceStartup+.7;
                pendingPointer=()=> {
                Canvas.ForceUpdateCanvases();
                if(req.kind=="InputMulligan")
                {
                    var keep=GameObject.Find("Mulligan_keep");var redraw=GameObject.Find("Mulligan_again");
                    if(keep==null || redraw==null || keep.transform.parent!=redraw.transform.parent)throw new Exception("Keep and mulligan are not grouped.");
                    if(GameObject.Find("Canvas").transform.Find("CornerCluster/ControlRow/SkipCombatButton").gameObject.activeSelf)throw new Exception("Keep remains split into the corner.");
                    ScreenCapture.CaptureScreenshot(Output+"mulligan-choices.png");
                }
                if(view.stackCount>0)
                {
                    if(view.stackItems==null || view.stackItems.Length!=view.stackCount)throw new Exception("Stack source projection missing");
                    var stackImage=GameObject.Find("StackCard_0")?.GetComponent<Image>();
                    if(stackImage==null || stackImage.sprite==null)throw new Exception("Stack card image missing");
                    var clip=(RectTransform)GameObject.Find("Canvas").transform.Find("StackColumn/Viewport");
                    var corners=new Vector3[4];stackImage.rectTransform.GetWorldCorners(corners);
                    if(corners.Any(c=>!RectTransformUtility.RectangleContainsScreenPoint(clip,RectTransformUtility.WorldToScreenPoint(null,c))))
                        throw new Exception("Stack card is clipped by its viewport");
                }
                if(req.kind.Contains("PayMana"))
                {
                    var paying=(GameObject.Find("TargetOrigin")??GameObject.Find("StackCard_0"))?.GetComponent<Image>();
                    if(paying==null || paying.sprite==null)throw new Exception("Spell image missing during payment");
                }
                var rect=(RectTransform)button.transform;
                var es=UnityEngine.EventSystems.EventSystem.current;
                var pointer=new UnityEngine.EventSystems.PointerEventData(es) {
                    position=RectTransformUtility.WorldToScreenPoint(null,rect.TransformPoint(rect.rect.center)),
                    button=UnityEngine.EventSystems.PointerEventData.InputButton.Left
                };
                var hits=new System.Collections.Generic.List<UnityEngine.EventSystems.RaycastResult>();
                pointer.pressPosition=pointer.position;
                es.RaycastAll(pointer,hits);
                if(hits.Count==0 || !hits[0].gameObject.transform.IsChildOf(button.transform))
                {
                    ScreenCapture.CaptureScreenshot(Output+ResultName+"-occluded.png");
                    var top=hits.Count==0?null:hits[0].gameObject.transform;
                    throw new Exception($"UI button {buttonName} at {pointer.position} occluded by {top?.parent?.parent?.name}/{top?.parent?.name}/{top?.name} in {req.kind} {id}.");
                }
                int before=callbacks;
                if(req.kind=="InputPassPriority" && id.StartsWith("card:") &&
                    view.players.First(p=>p.seat==seat).hand.Any(c=>id=="card:"+c.id))
                {
                    var canvas=button.GetComponentInParent<Canvas>().rootCanvas;
                    var size=new Vector2Int(Screen.width,Screen.height);
                    if(Vector2Int.RoundToInt(canvas.pixelRect.size)!=size ||
                       !Application.isBatchMode && Vector2Int.RoundToInt(Handles.GetMainGameViewSize())!=size)
                        return; // Wait for the Game view before consuming this request.
                    var hit=hits[0].gameObject;
                    pointer.pointerPressRaycast=pointer.pointerCurrentRaycast=hits[0];
                    ExecuteEvents.ExecuteHierarchy(hit,pointer,ExecuteEvents.pointerDownHandler);
                    var drag=ExecuteEvents.GetEventHandler<IDragHandler>(hit);
                    if(drag!=button.gameObject)throw new Exception("Missing hand drag source "+buttonName);
                    pointer.pointerDrag=drag;
                    // Start vertically so the first delta cannot scroll the hand.
                    pointer.position+=Vector2.up*32;
                    ExecuteEvents.Execute(drag,pointer,ExecuteEvents.beginDragHandler);
                    pointer.position=Rect.NormalizedToPoint(canvas.pixelRect,new Vector2(.5f,.70f));
                    pointer.dragging=true;
                    ExecuteEvents.Execute(drag,pointer,ExecuteEvents.dragHandler);
                    ExecuteEvents.ExecuteHierarchy(hit,pointer,ExecuteEvents.pointerUpHandler);
                    ExecuteEvents.Execute(drag,pointer,ExecuteEvents.endDragHandler);
                    ExecuteEvents.Execute(drag,pointer,ExecuteEvents.endDragHandler);
                }
                else if(id.StartsWith("attack:") || id.StartsWith("block:"))
                {
                    UnityEngine.EventSystems.ExecuteEvents.Execute(button.gameObject,pointer,UnityEngine.EventSystems.ExecuteEvents.beginDragHandler);
                    var destination=GameObject.Find(id.StartsWith("block:")?"Card_"+req.options[pick].attackerId:"OpponentPlate").transform;
                    pointer.position=RectTransformUtility.WorldToScreenPoint(null,destination.position);
                    Canvas.ForceUpdateCanvases();
                    UnityEngine.EventSystems.ExecuteEvents.Execute(button.gameObject,pointer,UnityEngine.EventSystems.ExecuteEvents.dragHandler);
                    UnityEngine.EventSystems.ExecuteEvents.Execute(button.gameObject,pointer,UnityEngine.EventSystems.ExecuteEvents.endDragHandler);
                    UnityEngine.EventSystems.ExecuteEvents.Execute(button.gameObject,pointer,UnityEngine.EventSystems.ExecuteEvents.endDragHandler);
                }
                else if(req.kind=="InputSelectTargets" && id!="cancel")
                {
                    // The redesigned HUD previews the spell on the stack. The
                    // classic HUD uses the draggable casting preview instead.
                    var origin=GameObject.Find("TargetOrigin");
                    var preview=origin??GameObject.Find("StackCard_0");
                    if(preview==null || preview.GetComponent<Image>()?.sprite==null)
                        throw new Exception("No visible spell preview while choosing a target.");
                    if(RectTransformUtility.WorldToScreenPoint(null,preview.transform.position).x<=Screen.width/2f)
                        throw new Exception("Casting preview is not on the right.");
                    // The OS pointer can be outside the Game view. Present the
                    // simulated hover first, then tick the arrow's normal fade.
                    ui.UpdateTargetingAt(pointer.position);
                    var arrow=GameObject.Find("TargetArrow")?.GetComponent<DuelTargetArrow>();
                    if(arrow==null)throw new Exception("Missing targeting arrow.");
                    arrow.SendMessage("LateUpdate",SendMessageOptions.RequireReceiver);
                    Canvas.ForceUpdateCanvases();
                    var mesh=arrow.canvasRenderer.GetMesh();
                    // Check the two actual endpoints, not a tessellation count
                    // which changes independently of what the player sees.
                    bool Reaches(RectTransform area)
                    {
                        var bounds=area.rect;
                        bounds.size+=Vector2.one*16;
                        bounds.position-=Vector2.one*8;
                        return mesh.vertices.Any(v=>bounds.Contains(area.InverseTransformPoint(arrow.transform.TransformPoint(v))));
                    }
                    if(mesh==null || mesh.vertexCount==0 || !mesh.colors32.Any(c=>c.a>0) ||
                       !Reaches((RectTransform)preview.transform) || !Reaches(rect))
                        throw new Exception($"Targeting arrow does not connect {preview.name} to {buttonName} ({mesh?.vertexCount} vertices).");
                    if(ui.TryChooseTargetAt(new Vector2(1,1),req.requestId))throw new Exception("Empty-space target accepted.");
                    if(ui.TryChooseTargetAt(pointer.position,req.requestId-1))throw new Exception("Stale drag accepted.");
                    ScreenCapture.CaptureScreenshot(Output+"target.png");
                    if(origin!=null)
                    {
                        var handle=origin.GetComponent<DuelTargetDragHandle>();
                        handle.OnBeginDrag(pointer);handle.OnDrag(pointer);handle.OnEndDrag(pointer);handle.OnEndDrag(pointer);
                    }
                    else
                    {
                        ExecuteEvents.ExecuteHierarchy(hits[0].gameObject,pointer,ExecuteEvents.pointerClickHandler);
                        ExecuteEvents.ExecuteHierarchy(hits[0].gameObject,pointer,ExecuteEvents.pointerClickHandler);
                    }
                }
                else
                {
                    UnityEngine.EventSystems.ExecuteEvents.ExecuteHierarchy(hits[0].gameObject,pointer,UnityEngine.EventSystems.ExecuteEvents.pointerClickHandler);
                    UnityEngine.EventSystems.ExecuteEvents.ExecuteHierarchy(hits[0].gameObject,pointer,UnityEngine.EventSystems.ExecuteEvents.pointerClickHandler);
                }
                if(callbacks!=before+1)
                    throw new Exception($"{req.kind} {id} expected one action, received {callbacks-before}.");
                if(session.ApplyAction(new GameAction{type=GameActionType.ConfirmChoice,playerId=actingSeat,sourceObjectId=req.requestId,optionId=pick}).accepted)
                    throw new Exception("Already submitted request accepted twice.");
                answered=req.requestId;
                };
                return;
            }
        }
        catch(Exception e){Fail(e);}
    }
    private static void Fail(Exception e)
    {Debug.LogException(e);Directory.CreateDirectory(Output);File.WriteAllText(Output+ResultName+".txt","FAIL: "+e);Cleanup();}
    private static void Cleanup(){EditorApplication.update-=Tick;pendingPointer=null;session?.Dispose();session=null;}
}
#endif
