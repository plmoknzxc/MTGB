#if UNITY_EDITOR
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEngine;

public sealed partial class MatchPreparationValidation
{
    public static void RunDraft()
    {
        if(running)return;
        running=true;
        Directory.CreateDirectory(".tools/room-browser");
        var runner=new GameObject("Draft validation").AddComponent<MatchPreparationValidation>();
        runner.resultPath=".tools/room-browser/draft-result.txt";
        File.WriteAllText(runner.resultPath,"Draft validation");
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ValidateDraft()));
    }
    private static DraftChoice TakeFirst(DraftHand hand) => new DraftChoice {
        id=hand.id,revision=hand.revision,slots=Enumerable.Range(0,hand.required).ToArray()
    };

    public static void RunOnlineDraft(string address, ushort port, bool localAuthority, string scenario = null)
    {
        string[] scenarios = { "sealed", "draft-ai", "draft-human", "cube-human" };
        if (scenario != null && !scenarios.Contains(scenario))
            throw new System.ArgumentException("Unknown limited-room test", nameof(scenario));
        if(running)return;
        running=true;
        Directory.CreateDirectory(".tools/room-browser");
        var runner=new GameObject("Online draft validation").AddComponent<MatchPreparationValidation>();
        runner.resultPath=".tools/room-browser/draft-"+(localAuthority?"dedicated":"remote")+
            (scenario == null ? "" : "-"+scenario)+"-result.txt";
        File.WriteAllText(runner.resultPath,"RUNNING "+address+" "+port);
        DontDestroyOnLoad(runner);
        runner.StartCoroutine(runner.Guard(runner.ValidateOnlineDraft(address,port,localAuthority,scenario == null ? scenarios : new[] { scenario })));
    }

    private IEnumerator ValidateOnlineDraft(string address, ushort port, bool localAuthority, string[] scenarios)
    {
        service=OnlineMatchService.EnsureInstance();
        if(localAuthority)Check(service.StartDedicatedServer(port),"Dedicated server start");
        foreach(string mode in scenarios){
            bool ai=mode=="draft-ai", drafting=mode!="sealed";
            string room="qa-"+System.Guid.NewGuid().ToString("N").Substring(0,12);
            bool cube = mode == "cube-human";
            var config=new OnlineRoomConfig{formatId=cube?"cube":drafting?"draft":SealedPool.FormatId,
                draftDoublePick=ai,sealedBoosters=cube?new[]{LimitedDraft.CubeName}:drafting?new[]{"M12"}:Enumerable.Repeat("M12",6).ToArray()};
            var a=Connect("test A","create",config,port:port,address:address,roomId:room);
            yield return Wait(()=>a.welcome!=null || a.error!=null,30);
            Check(a.welcome?.seat==1,"Create "+mode+" "+a.error);
            Probe b=null;
            if(ai)a.Send(OnlineProtocol.ConfigureAi,new OnlineAiMessage{seat=2});
            else{
                b=Connect("test B","join",config,port:port,address:address,roomId:room);
                yield return Wait(()=>b.welcome!=null || b.error!=null,30);
                Check(b.welcome?.seat==2,"Join "+b.error);
            }
            if(drafting){
                yield return Wait(()=>a.draft?.hand!=null && (ai || b.draft?.hand!=null),20);
                Check(a.draft?.hand!=null && (ai || b.draft?.hand!=null),"Missing private hands "+a.error);
                var picked=new List<string>();var guestPicked=new List<string>();
                int steps=0;
                while(!a.draft.hand.finished){
                    var h=a.draft.hand;var pick=TakeFirst(h);
                    picked.AddRange(pick.slots.Select(i=>h.pack[i]));
                    a.Send(OnlineProtocol.DraftPick,pick);
                    if(!ai){var g=b.draft.hand;var gc=TakeFirst(g);guestPicked.AddRange(gc.slots.Select(i=>g.pack[i]));b.Send(OnlineProtocol.DraftPick,gc);}
                    yield return Wait(()=>a.draft.hand.revision>h.revision && (ai || b.draft.hand.revision>h.revision),10);
                    Check(a.draft.hand.revision>h.revision && (ai || b.draft.hand.revision>h.revision),"Pass "+steps);
                    steps++;
                }
                Check(steps==(ai?24:45) && picked.OrderBy(x=>x).SequenceEqual(a.draft.pool.opened.OrderBy(x=>x)) &&
                    (ai || guestPicked.OrderBy(x=>x).SequenceEqual(b.draft.pool.opened.OrderBy(x=>x))),"Wrong pick or assigned pool");
            }
            var pool=drafting?a.draft.pool:a.welcome.sealedPool;
            string old=null;
            for(int game=0;game<2;game++){
                var deck=pool.Build(Enumerable.Repeat(pool.BasicLands()[game],40));
                a.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=deck});
                if(!ai)b.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=(drafting?b.draft.pool:b.welcome.sealedPool).Suggest()});
                a.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
                if(!ai)b.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
                yield return Wait(()=>a.lobby.players.Count(p=>p.ready && p.hasDeck)==2);
                Check(a.lobby.players.Count(p=>p.ready && p.hasDeck)==2,"Deck registration "+a.error);
                a.Send<object>(OnlineProtocol.RequestStartMatch,null);
                var land=DeckRepository.ResolveCard(deck.cards.Single(),CardDatabaseRepository.LoadAll());
                yield return Wait(()=>a.view?.matchId!=old && HoldsOpeningHand(a,land.cardName) ||
                    a.ended!=null && a.ended.matchId!=old,65);
                Check(a.view?.matchId!=old && HoldsOpeningHand(a,land.cardName),"Edited starting deck "+a.error);
                old=a.view.matchId;
                a.Send(OnlineProtocol.SubmitAction,new OnlineActionMessage{matchId=old,requestId=game+1,
                    action=new GameAction{type=GameActionType.Concede,playerId=1}});
                yield return Wait(()=>a.ended?.matchId==old && (ai || b.ended?.matchId==old),30);
                Check(a.ended?.matchId==old && a.ended.series.finished && a.ended.winnerSeat==2 &&
                    (ai || b.ended?.matchId==old && b.net.IsConnectedClient),"Result "+a.rejection+" "+b?.net.DisconnectReason);
                a.Send<object>(OnlineProtocol.LeaveReview,null);
                if(!ai)b.Send<object>(OnlineProtocol.LeaveReview,null);
                yield return Wait(()=>a.lobby.players.Any(p=>p.seat==1 && !p.ready));
                Check(a.lobby.players.Any(p=>p.seat==1 && !p.ready),"Player did not return to preparation");
            }
            File.AppendAllText(resultPath,"\nPASS "+mode+" two duels, changed opening hand, same room and pool");
            a.net.Shutdown();b?.net.Shutdown();
            yield return new WaitForSecondsRealtime(1);
        }
        File.AppendAllText(resultPath,"\nPASS");
    }
    private IEnumerator VerifyDraftReturn(string roomName)
    {
        bool Shown() => UnityEngine.Object.FindObjectsByType<UnityEngine.UI.Button>(FindObjectsSortMode.None)
            .Any(b=>b.GetComponentInChildren<UnityEngine.UI.Text>()?.text=="返回"+roomName);
        yield return Wait(Shown, 3);
        if (!Shown()) throw new System.Exception("Missing result button: 返回"+roomName);
    }
    private IEnumerator ValidateDraft()
    {
        service=OnlineMatchService.EnsureInstance();
        var db=CardDatabaseRepository.LoadAll();
        foreach(var cube in LimitedDraft.CubePools) {
            var keys=LimitedDraft.LoadCube(cube.file,db);
            Check(keys.Count==cube.size,"Wrong preview size for "+cube.file);
            var remaining=keys.GroupBy(k=>k).ToDictionary(g=>g.Key,g=>g.Count());
            var pod=new LimitedDraft("cube",new[]{cube.file},false,false,new System.Random(731));
            while(!pod.Finished) {
                var hand=pod.View(0);
                if(hand.step==1) for(int seat=0;seat<LimitedDraft.Seats;seat++) {
                    var pack=pod.View(seat).pack;
                    Check(pack.Length==15 && pack.All(k=>remaining.ContainsKey(k) && --remaining[k]>=0),"Wrong cards dealt for "+cube.file);
                }
                Check(pod.Pick(0,TakeFirst(hand)),"Cube pick failed");
            }
        }
        File.AppendAllText(resultPath,"\nPASS all "+LimitedDraft.CubePools.Length+" cubes: preview counts and all 24 dealt packs");
        foreach(string scenario in new[]{"draft","cube","chaos",LimitedDraft.Omniscience}) {
            bool mixed=scenario=="chaos";
            string format=mixed ? "draft" : scenario;
            var product=format!="cube"?"M12":"MTGO Vintage Cube 2026-10";
            var recipe=mixed ? new[]{"M12","DSK","M14"} : new[]{product};
            var cubeKeys=format=="cube" ? new HashSet<string>(LimitedDraft.LoadCube(product,db)) : null;
            var table=new LimitedDraft(format,recipe,false,false,new System.Random(731));
            Check(SealedPool.Title(format,recipe,true).Contains("Pick 2")==(format!=LimitedDraft.Omniscience) && SealedPool.Title(format,recipe).Contains("混沌")==mixed,"Draft label");
            var opened=new List<string>();
            int takes=0;
            while(!table.Finished){
                var hand=table.View(0);
                if(mixed)Check(Enumerable.Range(0,8).All(s=>table.View(s).packSet==recipe[hand.round-1]),"Wrong local pack edition");
                if(hand.step==1) for(int s=0;s<8;s++) opened.AddRange(table.View(s).pack);
                var adjacent=table.View(hand.round==2?1:7).pack;
                Check(hand.required==1 && table.Pick(0,TakeFirst(hand)),"Single pick");
                if(hand.pack.Length>1 && !mixed)Check(table.View(0).pack.All(adjacent.Contains),"Wrong pass direction");
                takes++;
            }
            var drafted=Enumerable.Range(0,8).Select(table.Pool).ToArray();
            Check((mixed || takes==45) && opened.OrderBy(k=>k).SequenceEqual(drafted.SelectMany(p=>p.opened).OrderBy(k=>k)), "Pod failed to conserve cards");
            Check(drafted.All(p=>p.HasValidPackList() && p.Accepts(p.Suggest(),out _)),"Invalid drafted deck");
            service.PrepareDraftRoom(drafted[0],drafted[4]);
            service.StartLocalSealed(drafted[0],service.PracticeDeck);
            yield return Wait(()=>service.ForgeView?.forge?.awaitingInput==true,65);
            Check(service.IsInMatch && service.ForgeView?.forge?.awaitingInput==true,"Local draft match did not start");
            if(format==LimitedDraft.Omniscience) Check(service.ForgeView.forge.formatId==format && service.ForgeView.forge.players.All(p=>p.handCount==3),"Local Omniscience opening hand");
            service.Concede();
            string expectedRoom=format==LimitedDraft.Omniscience ? "全知全能轮抓房间" : scenario=="cube" ? "Cube 轮抓房间" : mixed ? "混沌轮抓房间" : "轮抓房间";
            yield return VerifyDraftReturn(expectedRoom);
            yield return Wait(()=>GameObject.Find("LocalSealedRoom")!=null,65);
            Check(GameObject.Find("LocalSealedRoom").GetComponentsInChildren<UnityEngine.UI.Text>().Any(t => t.text=="本地"+expectedRoom),"Wrong local room title");
            Check(service.LocalPracticePool==drafted[0],"Lost drafted pool after match");
            service.LeavePracticeRoom();
            File.AppendAllText(resultPath,"\nPASS local "+scenario+" eight seats, three packs, left/right/left, exact card conservation, Forge duel");
            bool pickTwo=format=="draft";
            var config=new OnlineRoomConfig{formatId=format,sealedBoosters=recipe,draftDoublePick=pickTwo};
            Check(service.StartLanHost(18795,"Draft host","draft-test","spectator-test",config),"LAN start");
            yield return Wait(()=>service.HasJoinedLobby);
            Check(service.LocalSealedPool==null && service.LocalDraftHand==null,"Unexpected early pool");
            var guest=Connect("Draft guest","join",config,port:18795);
            yield return Wait(()=>guest.draft!=null && service.LocalDraftHand!=null);
            Check(guest.draft!=null && service.LocalDraftHand!=null,"Guest draft handshake "+guest.error+" / "+service.StatusCode);
            var hostPicks=new List<string>();
            var guestPicks=new List<string>();
            int steps=0;
            while(!service.LocalDraftHand.finished) {
                var h=service.LocalDraftHand;
                var g=guest.draft.hand;
                if(cubeKeys!=null)Check(h.products.SequenceEqual(recipe) && g.products.SequenceEqual(recipe)
                    && h.pack.All(cubeKeys.Contains) && g.pack.All(cubeKeys.Contains),"Wrong LAN Cube pool");
                if(mixed)Check(h.packSet==recipe[h.round-1] && g.packSet==recipe[h.round-1],"Wrong LAN pack edition");
                Check(g.revision==h.revision && h.required==System.Math.Min(pickTwo ? 2 : 1,h.pack.Length) &&
                    g.required==System.Math.Min(pickTwo ? 2 : 1,g.pack.Length) && h.doublePick==pickTwo && g.doublePick==pickTwo,"Double pick turn");
                var hc=TakeFirst(h);var gc=TakeFirst(g);
                hostPicks.AddRange(hc.slots.Select(i=>h.pack[i]));
                guestPicks.AddRange(gc.slots.Select(i=>g.pack[i]));
                if(steps==0){
                    service.SubmitDraftPick(new DraftChoice{id=h.id,revision=h.revision,slots=new[]{0,0}});
                    yield return null;
                    Check(!service.LocalDraftHand.waiting,"Accepted duplicate slot");
                }
                if(steps==0 && scenario=="draft") {
                    DraftPicker.ShowLan(service,()=>{},()=>true);
                    var picker=Object.FindFirstObjectByType<DraftPicker>();
                    yield return Wait(()=>picker.GetComponentsInChildren<CanvasGroup>().Any(group=>group.name=="Cards" && group.blocksRaycasts));
                    foreach(var tile in picker.GetComponentsInChildren<DraftCardButton>().Take(h.required))
                        tile.onClick.Invoke();
                    var buttons=picker.GetComponentsInChildren<UnityEngine.UI.Button>();
                    var confirm=buttons.First(b=>b.GetComponentInChildren<UnityEngine.UI.Text>()?.text=="确认取牌");
                    Check(confirm.interactable,"Pick 2 selection unavailable");
                    string token=guest.welcome.reconnectToken;
                    guest.net.Shutdown();
                    yield return Wait(()=>!confirm.interactable);
                    Check(!confirm.interactable && picker.GetComponentsInChildren<UnityEngine.UI.Text>()
                        .Any(t=>t.text=="等待另一位玩家重新连接…"),"Missing paused draft controls");
                    guest=Connect("Draft guest","join",config,token,18795);
                    yield return Wait(()=>guest.draft!=null && confirm.interactable);
                    Check(confirm.interactable && guest.draft?.hand?.revision==h.revision,"Reconnect lost pending selection");
                    confirm.onClick.Invoke();
                    buttons.First(b=>b.GetComponentInChildren<UnityEngine.UI.Text>()?.text=="返回房间").onClick.Invoke();
                }
                else if(!h.waiting)service.SubmitDraftPick(hc);
                if(!g.waiting){
                    yield return Wait(()=>service.LocalDraftHand.waiting);
                    Check(service.LocalDraftHand.revision==g.revision,"Advanced before guest");
                }
                if(steps==0){
                    string token=guest.welcome.reconnectToken;
                    guest.net.Shutdown();
                    yield return Wait(()=>service.LobbyState.players.Any(p=>p.seat==2 && !p.connected));
                    guest=Connect("Draft guest","join",config,token,18795);
                    yield return Wait(()=>guest.draft!=null);
                    Check(guest.draft?.hand?.revision==g.revision && guest.draft.hand.pack.SequenceEqual(g.pack) && service.LocalDraftHand.waiting,"Reconnect changed hand");
                }
                if(!g.waiting)guest.Send(OnlineProtocol.DraftPick,gc);
                yield return Wait(()=>service.LocalDraftHand.revision>h.revision && guest.draft.hand.revision>g.revision);
                Check(service.LocalDraftHand.revision>h.revision,"Did not pass");
                steps++;
            }
            Check(mixed || steps==(pickTwo ? 24 : 45),"Expected 24 passes");
            Check(hostPicks.OrderBy(k=>k).SequenceEqual(service.LocalSealedPool.opened.OrderBy(k=>k)) &&
                guestPicks.OrderBy(k=>k).SequenceEqual(guest.draft.pool.opened.OrderBy(k=>k)),"Wrong private pool");
            service.SubmitDeck(service.LocalSealedPool.Suggest());
            guest.Send(OnlineProtocol.SubmitDeck,new OnlineDeckMessage{deck=guest.draft.pool.Suggest()});
            service.SetReady(true);
            guest.Send(OnlineProtocol.SetReady,new OnlineReadyMessage{ready=true});
            yield return Wait(()=>guest.lobby.players.Count(p=>p.ready)==2);
            service.RequestStartMatch();
            yield return Wait(()=>service.ForgeView?.forge?.players?.Length==2 && guest.view?.forge?.players?.Length==2,65);
            Check(service.IsInMatch && guest.view?.forge?.players?.Length==2,"LAN draft duel failed "+guest.error);
            if(format==LimitedDraft.Omniscience) Check(guest.view.forge.formatId==format && guest.view.forge.players.All(p=>p.handCount==3),"LAN Omniscience opening hand");
            service.Concede();
            yield return VerifyDraftReturn(!pickTwo ? expectedRoom : expectedRoom.Replace("轮抓","Pick 2 轮抓").Replace("混沌Pick","混沌 Pick"));
            yield return Wait(()=>service.HasJoinedLobby && !service.IsInMatch && service.EndReview==null,65);
            service.TryLeaveRoom();
            yield return Wait(()=>!service.IsOnline && !service.IsDisconnecting);
            File.AppendAllText(resultPath,"\nPASS LAN "+scenario+(pickTwo ? " double pick" : " single pick")+", private pools, reconnect, human duel");
        }
        File.AppendAllText(resultPath,"\nPASS");
    }
}
#endif
