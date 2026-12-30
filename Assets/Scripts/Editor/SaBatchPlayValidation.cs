#if UNITY_EDITOR_WIN
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

// Run in a dedicated session. Never attach to a game already in progress.
[InitializeOnLoad]
public static class SaBatchPlayValidation
{
    const string Pending = "MTGB.SA.PlayPending";
    static string Folder => SessionState.GetString(Pending, "");
    [Serializable] sealed class Frame {
        public int seq;
        public string name;
        public Projection result;
    }
    [Serializable] sealed class Projection {
        public string error, key, operation, option;
        public DuelSeatView view;
    }
    [Serializable] sealed class Receipt {
        public int seq, index = -1, calls, layoutRetries;
        public int[] order;
        public string name, key, error;
    }
    static StreamReader input;
    static StreamWriter output;
    static BattlefieldController board;
    static Frame frame;
    static Receipt receipt;
    static int wait, count, retries;
    static int readyFrame;
    static double startupDeadline;
    static bool collapsedForTarget, collapsePending;
    static double viewportWaitStarted, denseWaitStarted;
    static string scenarioName;
    static SaBatchPlayValidation()
    {
        EditorApplication.playModeStateChanged += OnPlay;
    }
    public static void RunOpen(string folder)
    {
        if (EditorApplication.isPlayingOrWillChangePlaymode || EditorApplication.isCompiling ||
            UnityEngine.SceneManagement.SceneManager.GetActiveScene().isDirty ||
            !File.Exists(Path.Combine(folder,"frames.jsonl"))) throw new InvalidOperationException("Editor busy or missing frames");
        SessionState.SetString(Pending, folder);
        SessionState.SetString(Pending+"Scene", AssetDatabase.GetAssetPath(EditorSceneManager.playModeStartScene) ?? "");
        EditorSceneManager.playModeStartScene=AssetDatabase.LoadAssetAtPath<SceneAsset>("Assets/Scenes/IntegratedBattlefield.unity");
        EditorApplication.EnterPlaymode();
    }
    static void Restore()
    {
        if (Application.isBatchMode) return;
        string path=SessionState.GetString(Pending+"Scene","");
        EditorSceneManager.playModeStartScene=string.IsNullOrEmpty(path) ? null : AssetDatabase.LoadAssetAtPath<SceneAsset>(path);
        SessionState.EraseString(Pending+"Scene");
    }
    public static void Run()
    {
        if (!Application.isBatchMode || EditorApplication.isPlaying) throw new InvalidOperationException("Requires isolated editor.");
        var args = Environment.GetCommandLineArgs();
        int flag = Array.IndexOf(args, "-saPlayFolder");
        if (flag < 0 || !File.Exists(Path.Combine(args[flag+1], "frames.jsonl"))) throw new InvalidDataException("Missing frames");
        EditorSceneManager.OpenScene("Assets/Scenes/IntegratedBattlefield.unity");
        SessionState.SetString(Pending, args[flag+1]);
        EditorApplication.EnterPlaymode();
    }
    static void OnPlay(PlayModeStateChange state)
    {
        if (Folder.Length == 0) return;
        if (state==PlayModeStateChange.EnteredEditMode) {
            EditorApplication.update -= Tick;
            input?.Dispose(); output?.Dispose();
            Restore();
            SessionState.EraseString(Pending);
            return;
        }
        if (state != PlayModeStateChange.EnteredPlayMode) return;
        count=0; frame=null; receipt=null;
        readyFrame=-1;
        startupDeadline=EditorApplication.timeSinceStartup+60;
        input = File.OpenText(Path.Combine(Folder, "frames.jsonl"));
        output = new StreamWriter(Path.Combine(Folder, "unity.jsonl"), false) { AutoFlush = true };
        wait = 12;
        EditorApplication.update += Tick;
    }
    static void Exit(int code)
    {
        EditorApplication.update -= Tick;
        input?.Dispose();
        output?.Dispose();
        Restore();
        SessionState.EraseString(Pending);
        Debug.Log("SA batch clicks " + count);
        if(Application.isBatchMode) EditorApplication.Exit(code);
        else EditorApplication.ExitPlaymode();
    }
    static int scenarioRevision;
    static void Tick()
    {
        if (wait-- > 0 || !EditorApplication.isPlaying) return;
        try {
            // The offline scene presents its demo hand after localization is
            // ready. Editor updates are not player frames. Let Start finish
            // before binding the first input so it cannot replace that hand.
            if (count==0 && frame==null) {
                if (EditorApplication.timeSinceStartup>startupDeadline)
                    throw new TimeoutException("Battlefield preview did not initialize");
                if (!GamePreferences.Ready) { readyFrame=-1; return; }
                if (readyFrame<0) readyFrame=Time.frameCount;
                if (Time.frameCount-readyFrame<2) return;
            }
            if (frame == null) {
                string line = input.ReadLine();
                if (line == null) { Exit(count > 0 ? 0 : 1); return; }
                frame = JsonUtility.FromJson<Frame>(line);
                retries=0;
                collapsedForTarget=collapsePending=false;
                receipt = new Receipt { seq=frame.seq, name=frame.name, key=frame.result.key };
                if (!string.IsNullOrEmpty(frame.result.error)) throw new Exception(frame.result.error);
                if (!board) {
                    board = UnityEngine.Object.FindFirstObjectByType<BattlefieldController>();
                    if (!board) board = new GameObject("PlayVerifier").AddComponent<BattlefieldController>();
                    if (!EventSystem.current) new GameObject("PlayEvents").AddComponent<EventSystem>();
                    foreach (var module in EventSystem.current.GetComponents<BaseInputModule>()) module.enabled=false;
                    board.enabled=false;
                }
                var r = receipt;
                viewportWaitStarted=denseWaitStarted=-1;
                // Adjacent scenarios reuse object ids but are unrelated games.
                // Activation fixtures can start on the battlefield before the cast probe.
                if (frame.result.operation=="cast" || count==0 || frame.name!=scenarioName)
                    scenarioRevision=frame.seq;
                scenarioName=frame.name;
                frame.result.view.restartRevision=scenarioRevision;
                board.Present(frame.result.view, 1, true, i => { r.calls++; r.index=i; }, null, "",
                    (i, ids) => { r.calls++; r.index=i; r.order=ids; });
                wait = count==0 ? 12 : frame.result.operation=="cast" ? 1 : 0;
                return;
            }
            Canvas.ForceUpdateCanvases();
            if (!string.IsNullOrEmpty(frame.result.operation) && frame.result.operation != "cast") {
                if (!ClickChoice()) return;
            } else if (!DragCard()) return;
            if (receipt.calls == 0 && RetryLayout()) return;
            if (receipt.calls != 1) throw new Exception("submit count " + receipt.calls);
        } catch (Exception ex) {
            if (receipt==null) { Debug.LogException(ex); Exit(2); return; }
            receipt.error=ex.Message;
            if (count<3) Debug.LogException(ex);
        }
        receipt.layoutRetries=retries;
        output.WriteLine(JsonUtility.ToJson(receipt));
        frame=null;
        receipt=null;
        count++;
    }

    // The hand strip also presents spells playable from other zones.
    static DuelCardView FindDragSource(string option)
    {
        var player=frame.result.view.players[0];
        return (player.hand??Array.Empty<DuelCardView>())
            .Concat(player.graveyardCards??Array.Empty<DuelCardView>())
            .Concat(player.exileCards??Array.Empty<DuelCardView>())
            .SingleOrDefault(c=>"card:"+c.id==option);
    }

    // The battlefield raycaster tests a tilted moving card, not its 2D layout
    // anchor. Look up the actual face and use the same camera as the player.
    static bool TryFieldFace(RectTransform rect, out Camera camera, out BoxCollider face)
    {
        camera=null;
        face=null;
        if (!rect.name.StartsWith("Card_",StringComparison.Ordinal)) return false;
        var card=UnityEngine.Object.FindObjectsByType<BattlefieldWorldCard>(FindObjectsSortMode.None)
            .FirstOrDefault(c=>c.Anchor==rect && !c.UsesHudCamera);
        if (!card || !card.TryGetComponent(out face)) return false;
        var table=UnityEngine.Object.FindObjectsByType<BattlefieldWorldTable>(FindObjectsSortMode.None)
            .FirstOrDefault(t=>t.CardsRoot==card.transform.parent);
        camera=table ? table.TableCamera : null;
        return camera!=null;
    }

    // Present runs on a disabled board, so its normal Update cannot submit
    // completed one-card choices. Drive the real automatic control twice and
    // require the expected callback exactly once. Other actions still raycast.
    static bool CompleteSingleChoice(int expected)
    {
        var state=frame.result.view;
        const BindingFlags hidden=BindingFlags.NonPublic;
        var type=typeof(BattlefieldController);
        int automatic=(int)type.GetMethod("CompletedSingleCardOption",hidden|BindingFlags.Static)
            .Invoke(null,new object[]{state.request});
        if(automatic<0) return false;
        if(automatic!=expected) throw new Exception("wrong automatic option " + automatic);
        var service=OnlineMatchService.EnsureInstance();
        if(service.IsConnected || service.IsInMatch || service.DuelView!=null)
            throw new InvalidOperationException("Expected an isolated match service");
        var binding=type.GetField("service",hidden|BindingFlags.Instance);
        var original=binding.GetValue(board);
        var update=type.GetMethod("UpdateAutomaticControl",hidden|BindingFlags.Instance);
        var view=typeof(OnlineMatchService).GetProperty(nameof(OnlineMatchService.DuelView));
        try {
            view.SetValue(service,new OnlinePlayerViewState{forge=state});
            binding.SetValue(board,service);
            update.Invoke(board,null);
            update.Invoke(board,null);
            if(receipt.calls!=1 || receipt.index!=expected)
                throw new Exception($"automatic submission {receipt.index}, calls {receipt.calls}");
            return true;
        } finally {
            binding.SetValue(board,original);
            view.SetValue(service,null);
        }
    }

    static bool ClickChoice()
    {
        var option=frame.result.option;
        int index=Array.FindIndex(frame.result.view.request.options,o=>o.id==option);
        if (index<0 || receipt.calls!=0) throw new Exception("missing option or premature submission " + option);
        if (option=="ok" && CompleteSingleChoice(index)) return true;
        // An activation in the hand or the playable graveyard uses the same
        // drag gesture as a spell. A plain click opens inspection instead.
        if (option.StartsWith("card:") && frame.result.view.request.kind=="InputPassPriority") {
            var source=FindDragSource(option);
            if (source!=null) return DragCard(source);
        }
        var names=new HashSet<string>{"Option_"+index,"GenericOption_"+index,"ValueOption_"+index,
            "SelectionAction_"+index,"Select_"+option,"StackListChoice_"+index,"HandAction_"+index};
        if (frame.result.view.request.kind is "InputMulligan" or "InputLondonMulligan")
            names.Add("Mulligan_"+option);
        if(option=="ok") names.UnionWith(new[]{"NextTargetChoice","ConfirmTarget","SkipCombatButton","Confirm"});
        if(option=="confirm-amount") names.Add("Confirm");
        if(option=="submit-order") names.Add("ConfirmOrder");
        if(option.StartsWith("player:")) names.Add(option=="player:1" ? "PlayerPlate" : "OpponentPlate");
        if(option.StartsWith("stack:")) names.Add("StackListTarget_"+option.Substring(6));
        string tile=null;
        if(option.StartsWith("card:")) {
            tile="ChoiceCard_"+option.Substring(5);
            if (frame.result.operation=="target" || frame.result.view.request.options[index].card?.zone=="Hand")
                names.Add("Card_"+option.Substring(5));
            names.Add(tile);
        }
        // Dungeon previews have independent display IDs. The action still
        // uses the server's choice index. Exercise the actual map tile/room.
        var request=frame.result.view.request;
        if (request.selectionPurpose=="dungeon" && option.StartsWith("choice:")) {
            var map=request.options[index].card ?? throw new Exception("Missing dungeon preview");
            tile="ChoiceCard_"+map.id;
            names.Clear();
            names.Add(tile);
        } else if (request.selectionPurpose=="dungeonRoom" && option.StartsWith("choice:")) {
            names.Clear();
            names.Add("DungeonRoom_"+index);
        }
        var buttons=UnityEngine.Object.FindObjectsByType<Button>(FindObjectsSortMode.None)
            .Where(b=>b.isActiveAndEnabled && b.IsInteractable()).ToList();
        // The local numeric dock submits only on confirmation. Navigate by
        // the displayed number so a layout retry or a nonzero minimum is safe.
        bool stepping=false;
        if (frame.result.view.request.selectionPurpose=="cardName" && option.StartsWith("choice:")) {
            // Select a name, then confirm through the actual picker. Both use the
            // same pointer and raycast checks as every other dialog action.
            names.Clear();
            stepping=!buttons.Any(b=>b.name=="NameConfirm");
            names.Add(stepping ? "NameOption_"+index : "NameConfirm");
        }
        // A library search can put the chosen physical copy on a later page.
        // Turn the real page, then raycast again against the new tiles.
        if(tile!=null && !buttons.Any(b=>b.name==tile || b.transform.parent?.name==tile)
            && buttons.Any(b=>b.name=="NextPage" && b.transform.parent.Find("Page"))) {
            stepping=true;
            tile=null;
            names.Clear();
            names.Add("NextPage");
            buttons.RemoveAll(b=>!b.transform.parent.Find("Page"));
        }
        if(option.StartsWith("choice:") && int.TryParse(frame.result.view.request.options[index].label,out var wanted)) {
            var dock=buttons.FirstOrDefault(b=>b.name=="Increase" || b.name=="Decrease" || b.name=="ConfirmValue")
                ?.transform.parent;
            var value=dock?.Find("NumericValue")?.GetComponent<Text>();
            if(value && int.TryParse(value.text,out var shown)) {
                stepping=shown!=wanted;
                names.Clear();
                names.Add(stepping ? (shown<wanted ? "Increase" : "Decrease") : "ConfirmValue");
                buttons.RemoveAll(b=>b.transform.parent!=dock);
            }
        }
        string blocked="";
        bool behindStack=false;
        if (collapsePending) {
            stepping=true;
            tile=null;
            names.Clear();
            names.Add("CollapseStack");
        }
        foreach(var button in buttons.Where(b=>names.Contains(b.name) ||
            (tile!=null && b.transform.parent?.name==tile && b.name=="Artwork"))) {
            var rect=(RectTransform)button.transform;
            var canvas=button.GetComponentInParent<Canvas>().rootCanvas;
            var cam=canvas.renderMode==RenderMode.ScreenSpaceOverlay ? null : canvas.worldCamera;
            var projected=TryFieldFace(rect,out var fieldCamera,out var face);
            // Still require the real EventSystem to hit this exact live button.
            foreach (var offset in new[]{Vector2.zero,Vector2.left,Vector2.right,Vector2.up,Vector2.down}) {
            var local=rect.rect.center+Vector2.Scale(offset,rect.rect.size)*.32f;
            var point=projected
                ? (Vector2)fieldCamera.WorldToScreenPoint(face.transform.TransformPoint(
                    face.center+Vector3.Scale((Vector3)offset,face.size)*.32f))
                : RectTransformUtility.WorldToScreenPoint(cam,rect.TransformPoint(local));
            var pointer=new PointerEventData(EventSystem.current){position=point,pressPosition=point,button=PointerEventData.InputButton.Left};
            var hits=new List<RaycastResult>();
            EventSystem.current.RaycastAll(pointer,hits);
            if (hits.Count==0 || hits[0].gameObject.GetComponentInParent<Button>()!=button) {
                if (hits.Count>0 && button.name.StartsWith("Card_") &&
                    hits[0].gameObject.GetComponentsInParent<Transform>().Any(t=>t.name=="StackColumn"))
                    behindStack=true;
                if(offset==Vector2.zero) blocked+=button.name+(projected?" face":" rect")+"@"+point+"->"+(hits.Count>0?hits[0].gameObject.name:"none")+" ";
                continue;
            }
            pointer.pointerPressRaycast=pointer.pointerCurrentRaycast=hits[0];
            var hit=hits[0].gameObject;
            ExecuteEvents.ExecuteHierarchy(hit,pointer,ExecuteEvents.pointerDownHandler);
            ExecuteEvents.ExecuteHierarchy(hit,pointer,ExecuteEvents.pointerUpHandler);
            ExecuteEvents.ExecuteHierarchy(hit,pointer,ExecuteEvents.pointerClickHandler);
            if(stepping) {
                if (collapsePending) { collapsePending=false; collapsedForTarget=true; }
                if(receipt.calls!=0) throw new Exception("navigation submitted " + option);
                return false;
            }
            return true;
            }
        }
        if (behindStack && !collapsedForTarget && buttons.Any(b=>b.name=="CollapseStack")) {
            collapsePending=true;
            return false;
        }
        // Off-screen alternatives and target cards must be scrolled into view
        // before repeating the same pointer and raycast checks.
        if (wait >= -24 && -wait % 5 == 1) {
            foreach (var button in buttons.Where(b=>names.Contains(b.name))) {
                var scroll=button.GetComponentInParent<ScrollRect>();
                if (!scroll || !scroll.horizontal || !scroll.content) continue;
                var viewport=scroll.viewport ? scroll.viewport : (RectTransform)scroll.transform;
                var rect=(RectTransform)button.transform;
                var center=viewport.InverseTransformPoint(rect.TransformPoint(rect.rect.center));
                if (Mathf.Abs(center.x-viewport.rect.center.x)<1f) continue;
                var canvas=scroll.GetComponentInParent<Canvas>().rootCanvas;
                var camera=canvas.renderMode==RenderMode.ScreenSpaceOverlay ? null : canvas.worldCamera;
                Vector2 Point(float offset) => RectTransformUtility.WorldToScreenPoint(camera,
                    viewport.TransformPoint(viewport.rect.center+Vector2.right*offset));
                var down=Point(0);
                var drag=new PointerEventData(EventSystem.current) {
                    position=down, pressPosition=down, button=PointerEventData.InputButton.Left
                };
                scroll.OnBeginDrag(drag);
                drag.position=Point(viewport.rect.center.x-center.x);
                drag.delta=drag.position-down;
                scroll.OnDrag(drag);
                scroll.OnEndDrag(drag);
                scroll.StopMovement();
                return false;
            }
        }
        if (wait > -25) return false;
        // Editor updates can outrun the game camera and card entrance animation.
        // Keep raycasting the same surface before restarting the layout.
        if (blocked.Contains("->Dense_")) {
            if (denseWaitStarted<0) denseWaitStarted=EditorApplication.timeSinceStartup;
            if (EditorApplication.timeSinceStartup-denseWaitStarted<1.25) return false;
            denseWaitStarted=-1;
        }
        if (RetryLayout()) return false;
        throw new Exception(option+" blocked "+blocked+string.Join(",",buttons.Select(b=>b.name).Distinct().Take(55)));
    }

    static bool RetryLayout()
    {
        if (receipt.calls != 0 || retries >= 2) return false;
        retries++;
        var r=receipt;
        frame.result.view.restartRevision+=100000;
        board.Present(frame.result.view,1,true,i=>{r.calls++;r.index=i;},null,"",
            (i, ids) => { r.calls++; r.index=i; r.order=ids; });
        wait=6*retries;
        return true;
    }

    static void TraceDrag(string message)
    {
        File.AppendAllText(Path.Combine(Folder,"drag.log"),
            $"{frame.seq} {frame.name} try={retries+1} frame={Time.frameCount} {message}\n");
    }

    // EditorApplication.update can see another editor window's Screen dimensions.
    // OnEndDrag uses Screen for its board gate, so wait for the same coordinate
    // space as the hand before pressing. No input or layout retry is spent here.
    static bool TryBoardDrop(Canvas canvas, out Vector2 drop)
    {
        var screen=new Vector2Int(Screen.width,Screen.height);
        var game=Application.isBatchMode ? screen : Vector2Int.RoundToInt(Handles.GetMainGameViewSize());
        var viewport=canvas.pixelRect;
        if (screen==game && screen.x>0 && screen.y>0 && Vector2Int.RoundToInt(viewport.size)==screen) {
            viewportWaitStarted=-1;
            drop=Rect.NormalizedToPoint(viewport,new Vector2(.5f,.70f));
            return true;
        }
        drop=default;
        if (viewportWaitStarted<0) {
            viewportWaitStarted=EditorApplication.timeSinceStartup;
            TraceDrag($"waiting for Game view: screen={screen} game={game} canvas={viewport}");
        }
        if (EditorApplication.timeSinceStartup-viewportWaitStarted>5)
            throw new Exception($"Game view mismatch: screen={screen} game={game} canvas={viewport}");
        wait++; // Undo Tick's decrement without resetting the raycast timeout.
        return false;
    }

    static bool DragCard(DuelCardView source=null)
    {
            // Legacy projections contain one card. For a complete hand, resolve
            // the instance, since several copies may share the same printing.
            var hand=frame.result.view.players[0].hand;
            var option=frame.result.option;
            var card=source ?? (string.IsNullOrEmpty(option) && hand?.Length==1 ? hand[0] : FindDragSource(option));
            if (card==null) throw new Exception("missing playable card " + option);
            var dict=(System.Collections.IDictionary)typeof(BattlefieldController)
                .GetField("arenaCards", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(board);
            var item=dict["Hand:"+card.id];
            if (item==null && retries < 3 && receipt.calls==0) {
                // Scene bootstrap can rebuild the table during the first frame.
                TraceDrag("missing hand binding");
                retries++;
                var r=receipt;
                frame.result.view.restartRevision++;
                board.Present(frame.result.view, 1, true, i=>{r.calls++;r.index=i;}, null, "");
                wait=4;
                return false;
            }
            if (item==null) throw new Exception("missing hand binding");
            var bound=(DuelCardView)item.GetType().GetField("card").GetValue(item);
            if (bound.printingKey!=card.printingKey) {
                // On scene bootstrap the demo hand may reuse the first fixture's object id.
                // Re-present before dispatching any pointer event, then verify the new binding.
                if (count==0 && RetryLayout()) return false;
                throw new Exception("stale printing");
            }
            var root = ((RectTransform)item.GetType().GetField("root").GetValue(item)).gameObject;
            if (!root || !root.TryGetComponent<Button>(out var button) || !button.IsInteractable())
                throw new Exception("hand button missing or disabled " + card.id);
            var rect = (RectTransform)root.transform;
            var canvas = root.GetComponentInParent<Canvas>().rootCanvas;
            if (!TryBoardDrop(canvas,out var drop)) return false;
            var cam = canvas.renderMode == RenderMode.ScreenSpaceOverlay ? null : canvas.worldCamera;
            var point = RectTransformUtility.WorldToScreenPoint(cam, rect.TransformPoint(rect.rect.center));
            var pointer = new PointerEventData(EventSystem.current) { position=point, button=PointerEventData.InputButton.Left };
            var hits = new List<RaycastResult>();
            EventSystem.current.RaycastAll(pointer, hits);
            if (hits.Count==0 || hits[0].gameObject.GetComponentInParent<Button>() != button)
            {
                if (wait > -10) return false;
                throw new Exception("hand blocked " + (hits.Count>0?hits[0].gameObject.name:"no hit") + " " + point);
            }
            var hit = hits[0].gameObject;
            pointer.pressPosition=point;
            pointer.pointerPressRaycast=hits[0];
            ExecuteEvents.ExecuteHierarchy(hit, pointer, ExecuteEvents.pointerDownHandler);
            var drag=ExecuteEvents.GetEventHandler<IDragHandler>(hit);
            if (drag==null || drag!=root) throw new Exception("wrong drag handler");
            pointer.pointerDrag=drag;
            // Claim a vertical gesture before moving toward the board. A diagonal
            // first delta can start horizontal hand browsing instead.
            pointer.position=point+Vector2.up*32;
            var handler=root.GetComponent<BattlefieldCardPointer>();
            bool occupied=BattlefieldCardDragCapture.Active;
            ExecuteEvents.Execute(drag,pointer,ExecuteEvents.beginDragHandler);
            bool began=handler.IsCastingDrag;
            pointer.position=drop;
            pointer.dragging=true;
            ExecuteEvents.Execute(drag,pointer,ExecuteEvents.dragHandler);
            ExecuteEvents.ExecuteHierarchy(hit, pointer, ExecuteEvents.pointerUpHandler);
            ExecuteEvents.Execute(drag,pointer,ExecuteEvents.endDragHandler);
            if (receipt.calls!=1)
                TraceDrag($"calls={receipt.calls} screen={Screen.width}x{Screen.height} canvas={canvas.pixelRect} start={point} end={drop} occupied={occupied} began={began}");
            return true;
    }
}
#endif
