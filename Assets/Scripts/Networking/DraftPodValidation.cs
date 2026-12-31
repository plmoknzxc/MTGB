#if UNITY_EDITOR
using System;
using System.IO;
using System.Collections;
using System.Linq;
using System.Threading.Tasks;
using UnityEngine;

public sealed partial class MatchPreparationValidation
{
    public static void VerifyMatchCapacity()
    {
        string dir=Path.Combine(Path.GetTempPath(),"mtgb-capacity-"+Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(Path.Combine(dir,"self"));
        Directory.CreateDirectory(Path.Combine(dir,"unit"));
        void Write(string name,string value)=>File.WriteAllText(Path.Combine(dir,name),value);
        try
        {
            Write("self/cgroup","0::/unit");
            Write("meminfo","MemAvailable:    720000 kB");
            Write("unit/memory.high",(750L<<20).ToString());
            Write("unit/memory.max",(900L<<20).ToString());
            Write("unit/memory.current",(380L<<20).ToString());
            Write("unit/cpu.max","125000 100000");
            Write("unit/cpu.stat","usage_usec 0");
            var cap=new MatchCapacity(dir,dir);
            Check(cap.Allows(0,12,false),"artificial table limit");
            Write("unit/cpu.stat","usage_usec 1300000");
            Check(!cap.Allows(1,12,false),"CPU pressure ignored");
            Write("unit/cpu.stat","usage_usec 1400000");
            Check(cap.Allows(2,12,false),"CPU recovery");
            Write("unit/cpu.stat","usage_usec 2050000");
            cap.SampleCpu(2.5);
            Write("unit/cpu.stat","usage_usec 2700000");
            cap.SampleCpu(3);
            Check(!cap.Allows(3.05,1,false),"busy CPU when queue was empty");
            Write("unit/memory.current",(700L<<20).ToString());
            cap.SampleCpu(3.5);
            Check(!cap.Allows(3.5,2,false),"memory pressure ignored");
            Write("unit/memory.current",(400L<<20).ToString());
            Write("unit/pids.max","256");
            Write("unit/pids.current","249");
            Check(!cap.Allows(4,2,false),"process limit ignored");
            Write("unit/pids.current","80");
            Write("meminfo","MemAvailable: 185000 kB");
            Check(!cap.Allows(5,2,false),"host pressure ignored");
            Write("meminfo","MemAvailable: 810000 kB");
            Check(cap.Allows(6,2,false),"capacity recovery");
        }
        finally { Directory.Delete(dir,true); }
    }

    public static void RunPod() => RunPodAt("127.0.0.1",18869,false);

    // Explicit editor-only entry point. Never target a public host from the default suite.
    public static void RunPublicPod(string address,ushort port) => RunPodAt(address,port,true);
    public static void RunRemotePodChat(string address,ushort port) => RunPodAt(address,port,true,chatOnly:true);

    // The public-host suite keeps its one-duel cap. Extra load is restricted
    // to an isolated server started explicitly on the loopback interface.
    public static void RunLoopbackParallelPod(ushort port) => RunPodAt("127.0.0.1",port,true,true);

    // A longer run reaches the cleanup/discard step on each independent table.
    public static void RunLoopbackEndurancePod(ushort port,int stopTurn) =>
        RunPodAt("127.0.0.1",port,true,true,stopTurn);

    // Multiple independent eight-seat rooms on the same local dedicated host.
    public static void RunLoopbackPods(ushort port, int rooms, int stopTurn)
    {
        if (rooms < 2 || rooms > 4 || stopTurn < 3 || stopTurn > 40) throw new ArgumentOutOfRangeException();
        if (running || !Application.isPlaying || OnlineMatchService.Instance?.IsOnline==true) return;
        running=true;
        Directory.CreateDirectory(".tools/room-browser");
        var runner=new GameObject("Parallel draft tests").AddComponent<MatchPreparationValidation>();
        runner.resultPath=".tools/room-browser/loopback-pods-result.txt";
        File.WriteAllText(runner.resultPath,"START");
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ParallelPods(port,rooms,stopTurn)));
    }

    // Deliberately separate from local CI. A monitoring process must maintain
    // a short lease, so dropping the monitor stops the load on the remote host.
    private const string CapacityLease = ".tools/room-browser/remote-capacity.lease";
    private int capacityRooms, capacityReady, registeredRooms;
    private bool HasLease() => File.Exists(CapacityLease) &&
        (DateTime.UtcNow - File.GetLastWriteTimeUtc(CapacityLease)).TotalSeconds < 12;

    private bool legacySnapshots;
    public static void RunMonitoredPods(string address,ushort port,int rooms,int stopTurn,bool legacy=false)
    {
        if (rooms < 1 || rooms > 8 || stopTurn < 3 || stopTurn > 10 || string.IsNullOrWhiteSpace(address))
            throw new ArgumentOutOfRangeException();
        Check(!running && Application.isPlaying && OnlineMatchService.Instance?.IsOnline!=true,"busy");
        var runner=new GameObject("Monitored draft tests").AddComponent<MatchPreparationValidation>();
        if (!runner.HasLease()) { Destroy(runner.gameObject); throw new InvalidOperationException("No monitor"); }
        runner.capacityRooms=rooms;
        runner.legacySnapshots=legacy;
        runner.resultPath=".tools/room-browser/remote-capacity.txt";
        File.WriteAllText(runner.resultPath,"START");
        running=true;
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ParallelPods(port,rooms,stopTurn,address)));
    }

    IEnumerator ParallelPods(ushort port,int rooms,int stopTurn,string address="127.0.0.1")
    {
        int completed=0;
        Exception failure=null;
        IEnumerator Room()
        {
            var steps=ValidatePod(address,port,true,true,stopTurn);
            while(failure==null)
            {
                object step;
                try { if(!steps.MoveNext())break; step=steps.Current; }
                catch(Exception e){failure=e;break;}
                yield return step;
            }
            completed++;
        }
        for(int i=0;i<rooms && failure==null;i++)
        {
            StartCoroutine(Room());
            if (capacityRooms>0) yield return new WaitForSecondsRealtime(.4f);
        }
        double monitorAt=0;
        while(completed<rooms && failure==null)
        {
            if (capacityRooms>0 && Time.realtimeSinceStartupAsDouble>=monitorAt)
            {
                monitorAt=Time.realtimeSinceStartupAsDouble+.5;
                if (!HasLease()) failure=new Exception("monitor stopped");
            }
            yield return null;
        }
        if(failure!=null)throw failure;
        ReportPod(rooms+" rooms PASS");
    }

    static void RunPodAt(string address,ushort port,bool remote,bool parallel=false,int stopTurn=3,bool chatOnly=false)
    {
        if (stopTurn < 3 || stopTurn > 40 || (stopTurn != 3 && (!parallel || address != "127.0.0.1")))
            throw new ArgumentOutOfRangeException(nameof(stopTurn));
        if(running || !Application.isPlaying || OnlineMatchService.Instance?.IsOnline==true)return;
        running=true;
        Directory.CreateDirectory(".tools/room-browser");
        var runner=new GameObject("Draft pod test").AddComponent<MatchPreparationValidation>();
        runner.resultPath=parallel?".tools/room-browser/loopback-parallel-pod-result.txt":remote?".tools/room-browser/public-pod-result.txt":".tools/room-browser/pod-result.txt";
        if (chatOnly) runner.resultPath = ".tools/room-browser/remote-pod-chat.txt";
        File.WriteAllText(runner.resultPath,"START");
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ValidatePod(address,port,remote,parallel,stopTurn,chatOnly)));
    }

    static void Table(Probe p,string action,int id=0) =>
        p.Send(OnlineProtocol.DraftTable,new DraftTableCommand{action=action,id=id,revision=p.lobby.pod.revision});

    void ReportPod(string line)=>File.AppendAllText(resultPath,"\n"+line);

    public static void RunDraftClock()
    {
        if(running || !Application.isPlaying || OnlineMatchService.Instance?.IsOnline==true)return;
        running=true;
        Directory.CreateDirectory(".tools/room-browser");
        var runner=new GameObject("Draft clock test").AddComponent<MatchPreparationValidation>();
        runner.resultPath=".tools/room-browser/draft-clock-result.txt";
        File.WriteAllText(runner.resultPath,"START");
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ValidateDraftClock()));
    }

    // Only shorten the authority's deadline. The usual Update, private messages,
    // seat recovery and end-of-draft pool publication must do all the work.
    IEnumerator ValidateDraftClock()
    {
        ReportPod(ConspiracyDraftValidation.RunAutoPicks());
        ReportPod(ConspiracyDraftValidation.Run());
        if (UnityEngine.EventSystems.EventSystem.current) {
            var picker=ValidatePickClockUi();
            while(picker.MoveNext()) yield return picker.Current;
        }
        const ushort port=18873;
        service=OnlineMatchService.EnsureInstance();
        IsolateMatches();
        service.validationLoopback=true;
        try { Check(service.StartDedicatedServer(port),"clock test server"); }
        finally { service.validationLoopback=false; }
        var registry=(OnlineRoomRegistry)typeof(OnlineMatchService).GetField("roomRegistry",
            System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic).GetValue(service);
        bool Timed(DraftHand h)=>h.timed && h.pickSeconds>0 && h.remainingMs>0 && h.remainingMs<=1000*h.pickSeconds;
        // Two-player rooms outside a pod also run a clock on a dedicated server.
        {
            const string id="clock-pair";
            var config=new OnlineRoomConfig{formatId="draft",draftDoublePick=true,sealedBoosters=new[]{"M12"}};
            var a=Connect("A","create",config,port:port,roomId:id);
            yield return Wait(()=>a.lobby!=null || a.error!=null,30);
            Check(a.lobby!=null && a.draft==null,"pair before join "+a.error);
            var b=Connect("B","join",config,port:port,roomId:id);
            yield return Wait(()=>a.draft!=null && b.draft!=null || b.error!=null);
            Check(a.draft!=null && b.draft!=null && Timed(a.draft.hand) && Timed(b.draft.hand),"pair first hand "+b.error);
            Check(registry.TryGet(id,out var room) && room.pod==null,"missing pair room");
            var ah=a.draft.hand;
            var bh=b.draft.hand;
            var token=b.welcome.reconnectToken;
            var cutoff=room.draftClock.deadline;
            b.Send(OnlineProtocol.DraftPreview,new DraftChoice{id=bh.id,revision=bh.revision,slots=new[]{bh.pack.Length-1}});
            yield return Wait(()=>room.draftClock.preferred[room.draft.GuestSeat]!=null);
            Check(room.draftClock.preferred[room.draft.GuestSeat]!=null,"pair preview");
            b.net.Shutdown();
            yield return Wait(()=>!room.members[2].connected);
            Check(!room.members[2].connected,"pair disconnect");
            a.Send(OnlineProtocol.DraftPick,TakeFirst(ah));
            yield return Wait(()=>a.draft.hand!=ah);
            Check(a.draft.hand.waiting && room.draftClock.deadline==cutoff,"disconnect blocked the other picker or extended the clock");
            room.draftClock.deadline=Time.realtimeSinceStartupAsDouble;
            yield return Wait(()=>a.draft.hand.revision>ah.revision,5);
            Check(a.draft.hand.revision==ah.revision+1 && Timed(a.draft.hand) &&
                a.draft.hand.picked.OrderBy(k=>k).SequenceEqual(ah.pack.Take(2).OrderBy(k=>k)),"pair timer stalled or changed confirmed cards");
            double nextCutoff=room.draftClock.deadline;
            b=Connect("B","join",config,token,port,roomId:id);
            yield return Wait(()=>b.draft!=null || b.error!=null);
            Check(b.draft!=null && b.welcome.seat==2 && b.draft.hand.viewerSeat==bh.viewerSeat &&
                b.draft.hand.revision==ah.revision+1 && b.draft.hand.picked.Length==2 && b.draft.hand.picked.Contains(bh.pack.Last()) &&
                Timed(b.draft.hand) && room.draftClock.deadline==nextCutoff,"pair reconnect lost the preview or restarted the timer "+b.error);
            a.net.Shutdown();
            b.net.Shutdown();
            ReportPod("Timed pair disconnect, partial preview, automatic pick and seat recovery PASS");
        }
        foreach(bool open in new[]{false,true}) {
            string id=open?"clock-snake":"clock-pick2";
            var config=new OnlineRoomConfig{draftPod=true,formatId=open?LimitedDraft.Rochester:"draft",
                draftDoublePick=!open,draftSeats=open?2:4,sealedBoosters=new[]{"M12"}};
            var a=Connect("A","create",config,port:port,roomId:id);
            yield return Wait(()=>a.lobby!=null || a.error!=null,30);
            Check(a.lobby?.pod?.seat==1,id+" host "+a.error);
            var b=Connect("B","join",config,port:port,roomId:id);
            yield return Wait(()=>b.lobby!=null || b.error!=null,30);
            Check(b.lobby?.pod?.seat==2 && a.draft==null && b.draft==null,id+" before begin "+b.error);
            Check(registry.TryGet(id,out var room),id+" missing room");
            Table(a,"begin");
            yield return Wait(()=>a.draft!=null && b.draft!=null);
            Check(a.draft!=null && b.draft!=null && Timed(a.draft.hand) && a.draft.hand.pickSeconds==(open?25:40),id+" first hand");
            if(!open) {
                var ah=a.draft.hand;
                var bh=b.draft.hand;
                Check(ah.required==2 && bh.required==2 && Timed(bh),"simultaneous clocks");
                var preview=new DraftChoice{id=bh.id,revision=bh.revision,slots=new[]{bh.pack.Length-1}};
                b.Send(OnlineProtocol.DraftPreview,preview);
                // A partial choice is a valid preview but must not confirm a Pick 2.
                b.Send(OnlineProtocol.DraftPick,preview);
                yield return Wait(()=>b.draft.hand!=bh);
                Check(!b.draft.hand.waiting && b.draft.hand.preferred?.slots?.SequenceEqual(preview.slots)==true,"partial preview");
                room.draftClock.deadline-=2;
                double cutoff=room.draftClock.deadline;
                string token=b.welcome.reconnectToken;
                b.net.Shutdown();
                yield return Wait(()=>!room.members[2].connected);
                Check(!room.members[2].connected,"disconnect");
                b=Connect("B","join",config,token,port,roomId:id);
                yield return Wait(()=>b.draft!=null || b.error!=null);
                Check(b.draft?.hand?.preferred?.slots?.SequenceEqual(preview.slots)==true &&
                    b.draft.hand.revision==bh.revision && Timed(b.draft.hand) && b.draft.hand.remainingMs<bh.remainingMs &&
                    room.draftClock.deadline==cutoff,"rejoin changed choice or clock "+b.error);
                Check(a.draft.hand.preferred?.slots?.Length is not >0,"private preview leaked");
                a.Send(OnlineProtocol.DraftPick,TakeFirst(ah));
                yield return Wait(()=>a.draft.hand.waiting);
                Check(a.draft.hand.waiting && a.draft.hand.remainingMs==0 && room.draftClock.deadline==cutoff,"confirmed seat");
                room.draftClock.deadline=Time.realtimeSinceStartupAsDouble;
                yield return Wait(()=>a.draft.hand.revision>ah.revision && b.draft.hand.revision>bh.revision);
                var next=a.draft.hand;
                Check(next.revision==ah.revision+1 && next.pickSeconds==35 && b.draft.hand.pack.SequenceEqual(ah.pack.Skip(2))
                    && next.picked.OrderBy(k=>k).SequenceEqual(ah.pack.Take(2).OrderBy(k=>k))
                    && b.draft.hand.picked.Length==2 && b.draft.hand.picked.Contains(bh.pack.Last()),"timeout lost manual or partial choice");
                a.Send(OnlineProtocol.DraftPick,TakeFirst(ah));
                yield return Wait(()=>a.draft.hand!=next);
                Check(a.draft.hand!=next && a.draft.hand.revision==next.revision && !a.draft.hand.waiting &&
                    Timed(a.draft.hand) && b.draft.hand.preferred?.slots?.Length is not >0,"stale pick or preview crossed hands");
                ReportPod("Pick 2 reconnect, private preview, confirmation and old revision PASS");
                var held=b.draft.hand;
                var keep=TakeFirst(held);
                b.Send(OnlineProtocol.DraftPreview,keep);
                yield return Wait(()=>room.draftClock.preferred[1]!=null);
                Check(room.draftClock.preferred[1]?.slots?.SequenceEqual(keep.slots)==true,"missing second preview");
                token=b.welcome.reconnectToken;
                b.net.Shutdown();
                yield return Wait(()=>!room.members[2].connected);
                room.members[2].reconnectWindow.Begin(Time.realtimeSinceStartupAsDouble-31);
                yield return Wait(()=>!room.members[2].reconnectWindow.IsActive);
                Check(room.draft.Revision==next.revision && room.draft.View(1).waiting,"handoff ignored preview");
                a.Send(OnlineProtocol.DraftPick,TakeFirst(next));
                yield return Wait(()=>a.draft.hand.revision>next.revision);
                b=Connect("B","join",config,token,port,roomId:id);
                yield return Wait(()=>b.draft!=null || b.error!=null);
                Check(b.draft!=null && b.draft.hand.revision==next.revision+1 &&
                    b.draft.hand.picked.Skip(2).OrderBy(k=>k).SequenceEqual(held.pack.Take(2).OrderBy(k=>k)),"AI lost preview");
                ReportPod("Expired reconnect window preserved the current selection PASS");
            }
            int steps=0;
            while(!a.draft.hand.finished) {
                var left=a.draft.hand;
                var right=b.draft.hand;
                Check(++steps<=100 && left.revision==right.revision,id+" stalled");
                if(open) {
                    var active=left.waiting?right:left;
                    Check(left.waiting!=right.waiting && left.activeSeat==active.viewerSeat && Timed(active)
                        && active.pickSeconds==(active.step==1?25:5*active.required)
                        && (left.waiting?left:right).remainingMs==0,"Rochester inactive clock");
                }
                room.draftClock.deadline=Time.realtimeSinceStartupAsDouble;
                yield return Wait(()=>a.draft.hand.revision>left.revision && b.draft.hand.revision>right.revision,5);
                Check(a.draft.hand.revision>left.revision && b.draft.hand.revision>right.revision,id+" timed out at "+left.revision);
                if(open) Check(a.draft.hand.records.Length==left.records.Length+(left.waiting?right:left).required &&
                    a.draft.hand.records.Skip(left.records.Length).All(r=>r.seat==left.activeSeat),"Rochester pick order");
            }
            foreach(var p in new[]{a,b})
                Check(p.draft.hand.finished && p.draft.hand.remainingMs==0 && p.draft.pool?.opened?.Length==45 &&
                    p.draft.pool.opened.SequenceEqual(p.draft.hand.picked),id+" automatic pool");
            ReportPod(id+" "+steps+" timed advances, two private pools PASS");
        }
        ReportPod("ALL PASS");
    }

    IEnumerator ValidatePickClockUi()
    {
        var draft=new LimitedDraft("draft",new[]{"M12"},true,false,new System.Random(37));
        var hand=draft.View(0);
        hand.pickSeconds=40;
        hand.remainingMs=40000;
        hand.receivedAt=Time.realtimeSinceStartupAsDouble;
        DraftChoice preview=null,confirmed=null;
        DraftPicker.Show(()=>hand,choice=>confirmed=choice,()=>{},()=>true,()=>true,choice=>preview=choice);
        var picker=FindFirstObjectByType<DraftPicker>();
        try {
            yield return new WaitForSecondsRealtime(.6f);
            Canvas.ForceUpdateCanvases();
            var bar=picker.transform.Find("Backdrop/Table/PickClock/TimeLeft");
            Check(bar && bar.gameObject.activeInHierarchy,"clock missing");
            float width=bar.localScale.x;
            var tile=picker.GetComponentsInChildren<DraftCardButton>().First();
            var rect=(RectTransform)tile.transform;
            var events=UnityEngine.EventSystems.EventSystem.current;
            var pointer=new UnityEngine.EventSystems.PointerEventData(events) {
                position=RectTransformUtility.WorldToScreenPoint(null,rect.TransformPoint(rect.rect.center))
            };
            var hits=new System.Collections.Generic.List<UnityEngine.EventSystems.RaycastResult>();
            events.RaycastAll(pointer,hits);
            Check(hits.Count>0 && hits[0].gameObject.GetComponentInParent<DraftCardButton>()==tile,"draft tile blocked");
            UnityEngine.EventSystems.ExecuteEvents.ExecuteHierarchy(hits[0].gameObject,pointer,UnityEngine.EventSystems.ExecuteEvents.pointerClickHandler);
            Check(preview?.slots?.Length==1 && confirmed==null,"preview auto-confirmed");
            var refreshed=draft.View(0);
            refreshed.pickSeconds=40;
            refreshed.remainingMs=4500;
            refreshed.receivedAt=Time.realtimeSinceStartupAsDouble;
            hand=refreshed;
            yield return null;
            yield return null;
            Check(width>bar.localScale.x && bar.localScale.x<=.12f &&
                bar.GetComponent<UnityEngine.UI.Image>().color==MenuVisualTheme.Warning,"clock warning");
            Check(draft.AutoPick(0,preview),"automatic pick");
            hand=draft.View(0);
            yield return new WaitForSecondsRealtime(.8f);
            Check(confirmed==null && hand.picked.Length==2 && !bar.gameObject.activeInHierarchy,"untimed hand");
            ReportPod("UI pick raycast, partial preview, warning, automatic pass and untimed hand PASS");
        } finally { if(picker) Destroy(picker.gameObject); }
    }

    static void CheckAllocation()
    {
        for(int run=0;run<100;run++) {
            using var pod=new DraftPod();
            var people=Enumerable.Range(1,8).Select(i=>new OnlineRoomMember{seat=i,connected=true,deck=new DeckDefinition()}).ToArray();
            var first=pod.Reserve(people[0],new DraftTableCommand{action="create"});
            Parallel.For(1,8,i=>pod.Reserve(people[i],new DraftTableCommand{action=i==1?"auto":"join",id=first.id}));
            Check(first.guest!=null && people.Count(p=>pod.Busy(p))<=3,"race double booking");
            Parallel.For(0,16,i=>pod.Reserve(people[i%8],new DraftTableCommand{action="auto"}));
            Check(people.All(pod.Busy) && Enumerable.Range(1,4).All(i=>pod.Find(i)?.guest!=null) && pod.Find(5)==null,"four simultaneous tables");
        }
    }

    // Exercise independent priorities on real transports. One outstanding
    // choice per match, including when two snapshots arrive on different frames.
    IEnumerator PlayParallelTables(Probe[] group, long[] sequences, int stopTurn)
    {
        var matches = group.GroupBy(p => p.view.matchId).Select(g => g.OrderBy(p => p.lobby.tableSeat).ToArray()).ToArray();
        Check(matches.Length == 4 && matches.All(m => m.Length == 2 && m[0].lobby.tableSeat == 1 && m[1].lobby.tableSeat == 2),
              "four separate seat pairs");
        var last = new long[matches.Length];
        var kept = new bool[group.Length];
        var lands = new int[group.Length];
        var actions = new int[matches.Length];
        var discards = new int[matches.Length];
        var sent = new double[matches.Length];
        var prior = new long[matches.Length];
        var samples = new System.Collections.Generic.List<int>();
        float deadline = Time.realtimeSinceStartup + Math.Max(capacityRooms > 0 ? 160 : 90, stopTurn * 10);
        while (true)
        {
            Check(Time.realtimeSinceStartup < deadline, "parallel turn timeout: " + string.Join(",", last));
            int complete = 0;
            for (int n = 0; n < matches.Length; n++)
            {
                var pair = matches[n];
                Check(pair.All(p => p.rejection == null && p.net.IsConnectedClient), "rejected parallel action: " +
                    string.Join(" ",pair.Select(p => p.rejection)));
                Check(pair[0].view.matchId == pair[1].view.matchId, "cross-table snapshot");
                if (pair[0].view.appliedSequence != pair[1].view.appliedSequence) continue;
                if (sent[n] > 0 && pair[0].view.appliedSequence > prior[n])
                {
                    samples.Add((int)Math.Round((Time.realtimeSinceStartupAsDouble - sent[n])*1000));
                    sent[n]=0;
                }
                foreach (var p in pair)
                {
                    int seat = p.lobby.tableSeat;
                    var v = p.view.forge;
                    Check(p.view.viewerSeat == seat && v.players.Length == 2 &&
                          v.players.All(x => x.seat == seat ? x.hand.Length == x.handCount : x.hand.Length == 0),
                          "mixed private hands");
                }
                if (pair.All(p => p.view.forge.turn >= stopTurn))
                {
                    Check(pair.All(p => p.view.HasValidHash()), "invalid final view hash");
                    complete++;
                    continue;
                }
                var actors = pair.Where(p => p.view.forge.awaitingInput).ToArray();
                if (actors.Length == 0) continue;
                Check(actors.Length == 1, "two priority owners at one table");
                var actor = actors[0];
                int i = Array.IndexOf(group, actor);
                var view = actor.view.forge;
                var r = view.request;
                Check(r != null && r.seat == actor.lobby.tableSeat, "wrong duel seat");
                if (r.requestId == last[n]) continue;
                Check(pair.All(p => p.view.HasValidHash()), "invalid view hash");
                last[n] = r.requestId;
                string choice = r.kind == "InputMulligan" ? "keep" : "ok";
                if (r.kind == "InputMulligan") kept[i] = true;
                var own = view.players.Single(p => p.seat == r.seat);
                if (r.kind == "InputPassPriority" && view.turnSeat == r.seat && view.phase == "MAIN1" && lands[i] == 0)
                {
                    var land = own.hand.FirstOrDefault(c => c.land &&
                        (c.name is "Forest" or "Plains" or "Island" or "Mountain" or "Swamp") &&
                        r.options.Any(o => !o.disabled && o.id == "card:" + c.id));
                    if (land != null) { lands[i] = land.id; choice = "card:" + land.id; }
                }
                int option = Array.FindIndex(r.options, o => !o.disabled && o.id == choice);
                // SA presents the cleanup discard as a card-list selection.
                // Do not answer unrelated prompts just because they list cards.
                bool cleanup = view.phase == "CLEANUP" && view.turnSeat == r.seat &&
                    (r.kind == "InputSelectCardsFromList" || r.kind.Contains("Discard"));
                if (option < 0 && cleanup)
                {
                    option = Array.FindIndex(r.options, o => !o.disabled && !o.selected &&
                        own.hand.Any(c => o.id == "card:" + c.id));
                    if (option >= 0) discards[n]++;
                }
                Check(option >= 0, "unexpected parallel choice " + view.phase + " " + r.kind + " " +
                    string.Join(",",r.options.Select(o => o.id)));
                actions[n]++;
                sent[n]=Time.realtimeSinceStartupAsDouble;
                prior[n]=actor.view.appliedSequence;
                actor.Send(OnlineProtocol.SubmitAction, new OnlineActionMessage {
                    matchId = actor.view.matchId, requestId = ++sequences[i],
                    action = new GameAction { type = GameActionType.ConfirmChoice, playerId = r.seat,
                                              sourceObjectId = r.requestId, optionId = option } });
            }
            if (complete == matches.Length) break;
            yield return null;
        }
        if (capacityRooms>0) ReportPod("ack-ms "+string.Join(",",samples));
        for (int i=0; i<group.Length; i++)
            Check(group[i].receipt==sequences[i], "missing choice receipt");
        ReportPod($"updates full={group.Sum(p=>p.fullViews)} delta={group.Sum(p=>p.patches)} bytes={group.Sum(p=>p.traffic)}");
        Check(kept.All(k => k), "eight opening decisions");
        for (int i = 0; i < group.Length; i++)
        {
            if (lands[i] == 0) continue;
            var owner = group[i];
            Check(group.Where(p => p.view.matchId == owner.view.matchId).All(p =>
                  p.view.forge.players.Single(x => x.seat == owner.lobby.tableSeat).battlefield.Any(c => c.land)),
                  "land not visible on both sides");
        }
        if (stopTurn >= 10)
            Check(discards.All(n => n > 0), "missing discard requests on a long run: " + string.Join(",", discards));
        ReportPod("independent turn " + stopTurn + " on four tables, eight keeps, " + lands.Count(x => x != 0) + " land plays PASS");
        ReportPod("per-table actions " + string.Join(",", actions) + " (discard decisions " + string.Join(",", discards) + ")");
    }

    IEnumerator ValidatePod(string address,ushort port,bool remote,bool parallel,int stopTurn,bool chatOnly=false)
    {
        if(!remote) {
        CheckAllocation();
        ReportPod("100 parallel auto/manual races PASS");
        var archive=new OnlineRoomState{pod=new DraftPod(),draft=new LimitedDraft("draft",new[]{"M12"},false,true)};
        var a=new OnlineRoomMember{seat=1,connected=true,deck=new DeckDefinition()};
        var b=new OnlineRoomMember{seat=2,connected=true,deck=new DeckDefinition()};
        for(int i=0;i<105;i++){
            var t=archive.pod.Reserve(a,new DraftTableCommand{action="create",revision=a.podRevision});
            var join=new DraftTableCommand{action="join",revision=b.podRevision,id=t.id};
            Check(archive.pod.Reserve(b,join)==t,"join");
            archive.pod.Close(t,1,true);
            Check(archive.pod.Reserve(b,join)==null,"stale join");
        }
        a.historyPage=int.MaxValue;
        var history=archive.pod.View(archive,a);
        Check(history.wins==105 && history.pages==34 && history.history.Length==1,"history pagination");
        archive.Dispose();
        ReportPod("history 105 results, 100 retained PASS");
        for(int count=2;count<=8;count++) {
            var draft=new LimitedDraft(LimitedDraft.Rochester,new[]{"M12"},false,true,new System.Random(count),count);
            draft.SetParticipants(Enumerable.Range(0,count));
            int steps=0;
            while(!draft.Finished && steps++<400) {
                int s=draft.View(0).activeSeat-1;
                var pick=TakeFirst(draft.View(s));
                Check(!draft.Pick((s+1)%count,pick) && draft.Pick(s,pick) && !draft.Pick(s,pick),"snake authority");
            }
            Check(draft.Finished && Enumerable.Range(0,count).All(s=>draft.Pool(s).opened.Length==45),"Rochester "+count);
        }
        ReportPod("Rochester 2..8 PASS");
        var autoDraft=new LimitedDraft("draft",new[]{"M12"},false,true);
        autoDraft.SetParticipants(new[]{0,1,2});
        var first=TakeFirst(autoDraft.View(1));
        Check(autoDraft.Pick(1,first),"early pick");
        autoDraft.SetParticipants(new[]{0});
        Check(autoDraft.Pick(0,TakeFirst(autoDraft.View(0))) && autoDraft.View(1).picked.Length==1,"temporary bot blocked");
        autoDraft.SetParticipants(new[]{0,1});
        Check(autoDraft.Pick(0,TakeFirst(autoDraft.View(0))) && autoDraft.View(0).waiting &&
            autoDraft.Pick(1,TakeFirst(autoDraft.View(1))) && autoDraft.View(1).picked.Length==2,"seat recovery");
        ReportPod("temporary AI and player recovery PASS");
        service=OnlineMatchService.EnsureInstance();
        IsolateMatches();
        Check(service.StartDedicatedServer(port),"test server");
        }
        foreach(int count in remote ? new[]{8} : new[]{8,4,3,5,6,7}) {
            var config=new OnlineRoomConfig{draftPod=true,formatId=count switch {
                3=>LimitedDraft.Rochester, 5=>LimitedDraft.Omniscience, 7=>"cube", _=>"draft"
            },draftDoublePick=count==4,
                draftSeats=count,sealedBoosters=new[]{count==7?LimitedDraft.CubeName:"M12"}};
            string room=remote?"qa-pod-"+Guid.NewGuid().ToString("N").Substring(0,6):"pod"+count;
            ReportPod(room);
            int humans=count==3?1:count is 5 or 6 or 7?2:count;
            var group=new Probe[humans];
            bool retryTransport = capacityRooms > 0 || chatOnly;
            for(int i=0;i<humans;i++) {
                Probe p=null;
                for(int attempt=0;attempt<(retryTransport?4:1);attempt++) {
                    p=group[i]=Connect("pod-"+i,i==0?"create":"join",config,port:port,address:address,roomId:room);
                    yield return Wait(()=>p.lobby!=null || p.error!=null,retryTransport?6:30);
                    // Retry only an unanswered transport handshake, never a rejected or joined seat.
                    if(!retryTransport || p.welcome!=null || p.error!=null || p.net.IsConnectedClient ||
                        !string.IsNullOrEmpty(p.reason) || attempt == 3) break;
                    ReportPod("transport retry "+room+" seat "+(i+1));
                    p.net.Shutdown();
                    yield return Wait(()=>!p.net.ShutdownInProgress);
                    yield return new WaitForSecondsRealtime(.5f);
                }
                Check(p.welcome?.playerCapacity==count && p.lobby?.pod?.seat==i+1,"seat "+i+" "+p.error+" connected "+p.net.IsConnectedClient);
                if(retryTransport) yield return new WaitForSecondsRealtime(.15f);
            }
            // A reconnect during play welcomes the client at its duel seat (1 or 2).
            // Keep the original draft seats independently to verify the return to the pod.
            var draftSeats=group.Select(p=>p.welcome.seat).ToArray();
            bool BackInPod() => group.Select((p,i)=>p.lobby?.pod?.seat==draftSeats[i] &&
                p.lobby.tableSeat==0 && p.lobby.pod.tables.Length==0).All(ok=>ok);
            var host=group[0];
            if(count==8 && capacityRooms==0) {
                if (remote && !parallel) {
                    var chat = VerifyChatRouting(group, Array.Empty<Probe>(), "draft lobby");
                    while (chat.MoveNext()) yield return chat.Current;
                }
                var extra=Connect("extra","join",config,port:port,address:address,roomId:room);
                yield return Wait(()=>extra.error!=null || !extra.net.IsListening,5);
                Check(extra.welcome==null && host.lobby.players.Count==8,"extra seat");
                extra.net.Shutdown();
            }
            if(count==3 || count is 5 or 6 or 7) {
                host.Send(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=1});
                yield return Wait(()=>host.lobby.config.PlayerCapacity==count+1);
                Check(host.lobby.config.PlayerCapacity==count+1,"grow "+count);
                host.Send(OnlineProtocol.AdjustDraftSeats,new DraftSeatChange{delta=-1});
                yield return Wait(()=>host.lobby.config.PlayerCapacity==count);
                Check(host.lobby.config.PlayerCapacity==count,"shrink "+count);
            }
            Table(host,"begin");
            yield return Wait(()=>group.All(p=>p.draft?.hand!=null));
            Check(group.All(p=>p.draft?.hand?.draftSeats==count) && host.lobby.players.Count(p=>p.isAi)==count-humans,"AI seats");
            if(count==4){
                var firstHost=host;
                firstHost.net.Shutdown();
                yield return Wait(()=>group[1].lobby.hostSeat==2);
                Check(group[1].lobby.hostSeat==2,"online host transfer");
                host=group[0]=Connect("host-back","join",config,firstHost.welcome.reconnectToken,port,address:address,roomId:room);
                yield return Wait(()=>host.draft!=null);
                Check(host.draft?.hand?.viewerSeat==1 && host.draft.hand.pack.SequenceEqual(firstHost.draft.hand.pack),"host hand changed");
                ReportPod("host transfer and mid draft rejoin PASS");
            }
            ReportPod("seating PASS");
            int steps=0;
            while(group.Any(p=>p.draft.hand.finished==false) && steps++<100){
                int rev=host.draft.hand.revision;
                foreach(var p in group) {
                    var h=p.draft.hand;
                    Check(h.viewerSeat==p.welcome.seat && !h.waiting,"private hand");
                    p.Send(OnlineProtocol.DraftPick,TakeFirst(h));
                }
                yield return Wait(()=>group.All(p=>p.draft.hand.revision>rev),6);
                Check(group.All(p=>p.draft.hand.revision>rev),"round "+rev+" "+host.error);
            }
            Check(group.All(p=>p.draft.pool.opened.Length==45 && p.draft.pool.opened.SequenceEqual(p.draft.hand.picked)),"pool");
            foreach(var p in group)p.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=p.draft.pool.Suggest()});
            yield return Wait(()=>group.All(p=>p.lobby.players.Count(x=>x.hasDeck)==humans));
            Check(group.All(p=>p.lobby.players.Count(x=>x.hasDeck)==humans),"registration "+host.error);
            ReportPod(count+" seats "+humans+" clients private pools PASS");
            if (capacityRooms>0)
            {
                // Measure a full draft and a single simultaneous round. The separate
                // regression suite also covers observers, reconnects and rematches.
                registeredRooms++;
                yield return Wait(()=>registeredRooms==capacityRooms,90);
                Check(registeredRooms==capacityRooms,"registrations incomplete");
                foreach(var p in group) Table(p,"auto");
                yield return Wait(()=>group.All(p=>p.Synced) || group.Any(p=>p.error!=null && !p.error.Contains("正在等待服务器资源")),75);
                Check(group.All(p=>p.Synced),"capacity admission "+string.Join(" ",group.Select(p=>p.error)));
                capacityReady++;
                ReportPod("ready "+capacityReady);
                yield return Wait(()=>capacityReady==capacityRooms,75);
                Check(capacityReady==capacityRooms,"capacity queue");
                var sequences=new long[group.Length];
                var turns=PlayParallelTables(group,sequences,stopTurn);
                while(turns.MoveNext())yield return turns.Current;
                foreach(var p in group.Where(p=>p.lobby.tableSeat==1))
                    p.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=p.view.matchId,requestId=++sequences[Array.IndexOf(group,p)],action=new GameAction{type=GameActionType.Concede,playerId=1}});
                yield return Wait(()=>group.All(p=>p.ended?.matchId==p.view?.matchId),30);
                Check(group.All(p=>p.ended?.matchId==p.view?.matchId && p.ended.winnerSeat==2),"capacity results");
                foreach(var p in group)p.Send<object>(OnlineProtocol.LeaveReview,null);
                yield return Wait(BackInPod);
                Check(BackInPod() && group.Sum(p=>p.lobby.pod.wins)==4 && group.Sum(p=>p.lobby.pod.losses)==4,"capacity scores");
                ReportPod("scores PASS "+room);
                foreach(var p in group)p.net.Shutdown();
                yield return Wait(()=>group.All(p=>!p.net.ShutdownInProgress));
                continue;
            }
            if(count==8){
                var gone=group[7];
                gone.net.Shutdown();
                bool SeatReleased() => host.lobby.players.Any(x=>x.seat==8 && !x.connected);
                // A lost UDP disconnect is detected by the server's 15 s lobby lease.
                yield return Wait(SeatReleased,30);
                Check(SeatReleased(),"draft seat not released by server");
                var back=group[7]=Connect("back","join",config,gone.welcome.reconnectToken,port,address:address,roomId:room);
                yield return Wait(()=>back.lobby!=null || back.error!=null);
                Check(back.welcome?.seat==8 && back.welcome.sealedPool.opened.SequenceEqual(gone.draft.pool.opened) &&
                    back.lobby.players.Single(p=>p.seat==8).hasDeck,"rejoin "+back.error);
                foreach(var p in group)Table(p,"create");
                yield return Wait(()=>group.All(p=>p.lobby.pod.tables.Length==8));
                Check(host.lobby.pod.tables.Length==8,"eight waiting tables");
                foreach(var p in group.Skip(1)) Table(p,"cancel",p.lobby.pod.tables.Single(x=>x.host==p.welcome.seat).id);
                yield return Wait(()=>group.All(p=>p.lobby.pod.tables.Length==1));
                int id=host.lobby.pod.tables.Single().id;
                foreach(var p in group.Skip(1)) {
                    p.error=null;
                    Table(p,"join",id);
                }
                yield return Wait(()=>group.Count(p=>p.lobby.tableSeat>0)==2 && group.Count(p=>p.error!=null)==6);
                Check(group.Count(p=>p.lobby.tableSeat>0)==2 && group.Count(p=>p.error!=null)==6,"seven join race");
                ReportPod("rejoin, 8 tables, 7 way race PASS");
                var spectators=group.Where(p=>p.lobby.tableSeat==0).ToArray();
                Check(spectators.Length==6 && spectators.All(p=>p.error?.Contains("draft-table")==true),
                      "lost join must report a table conflict");
                // Mirror the enabled Watch button. The seat assignment can arrive
                // before the table has finished starting and published its match.
                foreach(var observer in spectators.Take(2)) {
                    observer.error=null;
                    bool CanWatch() => host.view?.matchId!=null &&
                        observer.lobby.pod?.tables?.Any(t=>t.id==id && t.playing)==true;
                    yield return Wait(CanWatch,90);
                    Check(CanWatch(),"table not published for spectators: "+id);
                    Table(observer,"watch",id);
                    bool Joined() => observer.lobby.tableSeat>2 && observer.view?.matchId==host.view.matchId &&
                        observer.view.viewerSeat==observer.lobby.tableSeat;
                    yield return Wait(()=>Joined() || observer.error!=null || !observer.net.IsConnectedClient,30);
                    Check(Joined() && observer.net.IsConnectedClient && observer.error==null,
                          $"watch table {id}, seat {observer.lobby.tableSeat}, connected {observer.net.IsConnectedClient}: {observer.error}");
                    // StartMatch can carry an empty "Starting SA" snapshot. Check
                    // it too, then wait for an actual two-player public frame.
                    bool PublicView() => observer.view.HasValidHash() && observer.view.forge!=null &&
                        !observer.view.forge.awaitingInput &&
                        observer.view.forge.players?.All(p=>p.hand==null || p.hand.Length==0)==true;
                    Check(PublicView(),"invalid initial spectator view");
                    yield return Wait(()=>observer.view?.forge?.players?.Length==2 ||
                        observer.error!=null || !observer.net.IsConnectedClient,90);
                    Check(Joined() && observer.net.IsConnectedClient && observer.error==null &&
                          observer.view.forge?.players?.Length==2,"no live spectator frame: "+observer.error);
                    Check(PublicView(),"invalid live spectator view");
                    if (!remote || !parallel) {
                        string channel = observer.lobby.chatChannel;
                        Check(!string.IsNullOrEmpty(channel) && channel==host.lobby.chatChannel, "observer channel");
                        string notice = "观战 " + observer.welcome.seat;
                        observer.Send(OnlineProtocol.SendChat, new OnlineChatMessage {channel=channel, body=notice});
                        bool Heard(Probe p) => p.chat.Any(m => m.body==notice && m.spectator);
                        yield return Wait(() => group.Where(p => p.lobby.tableSeat>0).All(Heard));
                        Check(group.All(p => Heard(p)==(p.lobby.tableSeat>0)), "observer leaked to draft lobby");
                        ReportPod("PASS watcher chat confined to current game");
                    }
                    if(observer!=spectators[0])continue;
                    observer.Send<object>(OnlineProtocol.LeaveReview,null);
                    yield return Wait(()=>observer.lobby.pod?.seat>0);
                    Check(observer.net.IsConnectedClient && observer.lobby.pod?.tables.Single().playing==true,"spectator left lobby");
                    ReportPod("leave spectator while match continues PASS");
                }
                ReportPod("two spectators joined in turn, both views public PASS");
                if (remote && !parallel) {
                    var game = group.Where(p => p.lobby.tableSeat > 0).OrderBy(p => p.lobby.tableSeat).ToArray();
                    var lobby = group.Where(p => p.lobby.tableSeat == 0).ToArray();
                    Check(game.Length == 3 && lobby.Length == 5, "draft chat roster");
                    var chat = VerifyChatRouting(game, lobby, "game with spectator vs draft lobby");
                    while (chat.MoveNext()) yield return chat.Current;
                }
            }
            else if(humans>1) foreach(var p in group)Table(p,"auto");
            else Table(host,"ai");
            int tables=count==4?2:1;
            bool SyncedPlayers() => group.Count(p=>p.lobby.tableSeat is 1 or 2 && p.Synced)==(humans==1?1:tables*2);
            yield return Wait(SyncedPlayers,90);
            Check(SyncedPlayers(),"missing initial scene confirmation");
            var duels=group.Where(p=>p.lobby.tableSeat==1).ToArray();
            Check(duels.Length==tables && duels.Select(p=>p.view.matchId).Distinct().Count()==tables,"separate matches "+host.error);
            foreach(var p in duels) {
                if (!remote) CheckWorker(p.view.matchId);
                p.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=p.view.matchId,requestId=1,
                    action=new GameAction{type=GameActionType.Concede,playerId=1}});
            }
            yield return Wait(()=>group.All(p=>p.lobby.tableSeat==0 || p.ended!=null),30);
            Check(duels.All(p=>p.ended?.winnerSeat==2),"result "+duels.First().rejection);
            foreach(var p in group.Where(p=>p.lobby.tableSeat!=0))p.Send<object>(OnlineProtocol.LeaveReview,null);
            yield return Wait(()=>group.All(p=>p.lobby.pod?.seat>0 && p.lobby.pod.tables.Length==0));
            Check(duels.All(p=>p.lobby.pod.losses==1 && p.lobby.pod.tables.Length==0) &&
                group.Sum(p=>p.lobby.pod.wins)==(humans==1?0:tables),"results and cleanup");
            ReportPod(count+" seats "+tables+" duels PASS");
            if (chatOnly) {
                var returned = VerifyChatRouting(group, Array.Empty<Probe>(), "return to draft lobby");
                while (returned.MoveNext()) yield return returned.Current;
                var playing = group.Take(4).ToArray();
                foreach (var player in playing) {
                    player.view = null;
                    player.ended = null;
                    Table(player, "auto");
                }
                yield return Wait(() => playing.All(p => p.Synced && p.lobby.tableSeat > 0), 60);
                Check(playing.All(p => p.Synced), "chat rematch sync");
                var pairs = playing.GroupBy(p => p.view.matchId).Select(g => g.ToArray()).ToArray();
                Check(pairs.Length == 2 && pairs.All(g => g.Length == 2), "chat rematch roster");
                var dual = VerifyChatRouting(pairs[0], pairs[1], "two duels plus lobby", waiting:group.Skip(4).ToArray());
                while (dual.MoveNext()) yield return dual.Current;
                foreach (var player in playing.Where(p => p.lobby.tableSeat == 1))
                    player.Send(OnlineProtocol.SubmitAction, new OnlineActionMessage {matchId=player.view.matchId, requestId=1,
                        action=new GameAction {type=GameActionType.Concede,playerId=1}});
                yield return Wait(() => playing.All(p => p.ended?.matchId == p.view.matchId), 30);
                Check(playing.All(p => p.ended?.winnerSeat == 2), "chat rematch results");
                foreach (var player in playing) player.Send<object>(OnlineProtocol.LeaveReview,null);
                yield return Wait(BackInPod);
                Check(BackInPod(), "chat rematch return");
            }
            else if(count==8) {
                var previous=group.Select(p=>p.view?.matchId).ToArray();
                int rev=host.lobby.pod.revision;
                host.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=host.draft.pool.Build(Enumerable.Repeat(host.draft.pool.BasicLands()[0],40))});
                yield return Wait(()=>host.lobby.pod.revision>rev);
                Check(host.lobby.pod.revision>rev,"edit deck");
                if(remote && !parallel) {
                    var pending=group.ToList();
                    var ids=new System.Collections.Generic.HashSet<string>();
                    while(pending.Count>0) {
                        foreach(var p in pending) {
                            p.view=null; p.ended=null; p.error=null;
                            Table(p,"auto"); Table(p,"auto");
                        }
                        yield return Wait(()=>pending.Count(p=>p.Synced)>=2,90);
                        var pair=pending.Where(p=>p.lobby.tableSeat>0).OrderBy(p=>p.lobby.tableSeat).ToArray();
                        Check(pair.Length==2 && pair[0].lobby.tableSeat==1 && pair[1].lobby.tableSeat==2 &&
                            pair[0].view?.matchId!=null && pair[0].view.matchId==pair[1].view?.matchId && ids.Add(pair[0].view.matchId),
                            "one live duel "+string.Join(" ",pending.Select(p=>p.error)));
                        yield return Wait(()=>pending.All(p=>pair.Contains(p) || p.error!=null));
                        Check(pending.All(p=>pair.Contains(p) || (p.lobby.pod.tables.Length==1 && p.error?.Contains("已达上限")==true)),
                            "capacity notification or phantom table "+string.Join(" ",pending.Select(p=>p.error)));
                        ReportPod("auto x"+pending.Count+" twice, active 1, remaining in lobby "+(pending.Count-2));
                        if(ids.Count==1) {
                            var old=pair[0];
                            old.net.Shutdown();
                            yield return new WaitForSecondsRealtime(2);
                            var reconnected=Connect("restored","join",config,old.welcome.reconnectToken,port,address,room);
                            yield return Wait(()=>reconnected.Synced || reconnected.error!=null,30);
                            Check(reconnected.welcome?.resumingMatch==true && reconnected.view?.matchId==old.view.matchId,
                                  "resume "+reconnected.error);
                            group[Array.IndexOf(group,old)]=pending[pending.IndexOf(old)]=pair[0]=reconnected;
                            ReportPod("battle rejoin PASS, draft seat "+(Array.IndexOf(group,reconnected)+1)+", duel seat "+reconnected.welcome.seat);
                        }
                        yield return new WaitForSecondsRealtime(3);
                        pair[0].Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=pair[0].view.matchId,requestId=2,
                            action=new GameAction{type=GameActionType.Concede,playerId=1}});
                        yield return Wait(()=>pair.All(p=>p.ended!=null),30);
                        Check(pair.All(p=>p.ended?.matchId==p.view.matchId && p.ended.winnerSeat==2),"rematch result");
                        foreach(var p in pair){p.Send<object>(OnlineProtocol.LeaveReview,null); pending.Remove(p);}
                        yield return Wait(BackInPod);
                        Check(BackInPod() && group.Sum(p=>p.lobby.pod.wins)==ids.Count+1 &&
                            group.Sum(p=>p.lobby.pod.losses)==ids.Count+1,"seats, scores, table cleanup "+
                            string.Join(" ",group.Select(p=>$"{p.lobby.pod?.seat}/{p.lobby.pod?.tables?.Length}/{p.lobby.pod?.wins}")));
                    }
                    Check(ids.Count==4,"four separate matches");
                    ReportPod("4 serial rematches PASS");
                } else {
                foreach(var p in group){p.rejection=null; Table(p,"auto");Table(p,"auto");}
                bool RematchesReady() => group.Select((p,i)=>p.Synced && p.view.matchId!=previous[i]).All(x=>x);
                yield return Wait(RematchesReady,100);
                Check(RematchesReady(),"missing rematch scene confirmation "+string.Join(" ",group.Where(p=>!p.Synced).Select(p=>p.error)));
                Check(group.GroupBy(p=>p.view?.matchId).Count(g=>g.Key!=null && g.Count()==2)==4,"four rematches");
                long[] sequences=Enumerable.Repeat(1L,group.Length).ToArray();
                if(parallel) {
                    var turns=PlayParallelTables(group,sequences,stopTurn);
                    while(turns.MoveNext())yield return turns.Current;
                }
                var one=group.First(p=>p.lobby.tableSeat==1);
                int idx=Array.IndexOf(group,one);
                one.net.Shutdown();
                yield return new WaitForSecondsRealtime(1);
                var restored=group[idx]=Connect("restored","join",config,one.welcome.reconnectToken,port,address:address,roomId:room);
                yield return Wait(()=>restored.Synced || restored.error!=null);
                Check(restored.Synced && restored.welcome?.resumingMatch==true && restored.view?.matchId==one.view.matchId,"battle resume "+restored.error);
                if(parallel) {
                    Check(restored.welcome.lastRequestId==sequences[idx] && restored.view.HasValidHash() &&
                          restored.view.appliedSequence==one.view.appliedSequence && restored.view.viewHash==one.view.viewHash,
                          "changed private view on reconnect");
                }
                foreach(var p in group.Where(p=>p.lobby.tableSeat==1))
                    p.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=p.view.matchId,requestId=++sequences[Array.IndexOf(group,p)],action=new GameAction{type=GameActionType.Concede,playerId=1}});
                yield return Wait(()=>group.All(p=>p.ended?.matchId==p.view?.matchId),30);
                Check(group.All(p=>p.ended?.matchId==p.view?.matchId && p.ended.winnerSeat==2),"rematch result");
                foreach(var p in group)p.Send<object>(OnlineProtocol.LeaveReview,null);
                yield return Wait(BackInPod);
                Check(BackInPod() &&
                    group.Sum(p=>p.lobby.pod.wins)==5 && group.Sum(p=>p.lobby.pod.losses)==5,"return seats and scores");
                ReportPod("edited deck, duplicate auto x8, four simultaneous duels, battle resume and scores PASS");
                }
            }
            foreach(var p in group)p.net.Shutdown();
            yield return Wait(()=>group.All(p=>!p.net.ShutdownInProgress));
            yield return new WaitForSecondsRealtime(remote?2f:.5f);
            var stale=Connect("expired","join",config,host.welcome.reconnectToken,port,address:address,roomId:room);
            string reason=null;
            stale.net.OnClientDisconnectCallback+=_=>reason=stale.net.DisconnectReason;
            yield return Wait(()=>stale.error!=null || stale.welcome!=null || reason!=null,8);
            Check(stale.welcome==null && (stale.error?.Contains("reconnect-rejected")==true ||
                reason?.Contains("令牌已失效")==true),"expired token: "+stale.welcome?.seat+" "+stale.error+" "+reason);
            stale.net.Shutdown();
            if(remote) {
                var fresh=Connect("fresh","create",config,port:port,address:address,roomId:room);
                yield return Wait(()=>fresh.lobby!=null || fresh.error!=null);
                Check(fresh.lobby?.pod?.seat==1 && !fresh.lobby.pod.started && fresh.lobby.pod.tables.Length==0 &&
                    fresh.lobby.pod.wins==0 && fresh.lobby.pod.losses==0,"recreate "+fresh.error);
                ReportPod("expired token, fresh room with same name PASS");
                fresh.net.Shutdown();
            }
        }
        ReportPod("ALL PASS");
    }
}
#endif
