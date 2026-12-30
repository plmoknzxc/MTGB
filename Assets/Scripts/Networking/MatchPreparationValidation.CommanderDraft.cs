#if UNITY_EDITOR
using System.Collections;
using System.IO;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MatchPreparationValidation
{
    // Run in Play mode from an idle main menu with the current SA worker.
    public static void RunLocalCommanderDraft()
    {
        if (running) return;
        var match = OnlineMatchService.EnsureInstance();
        if (!Application.isPlaying || match.IsOnline || match.IsInMatch || match.EndReview != null ||
            match.LocalPracticePool != null || GameObject.Find("DraftPicker") != null)
            throw new System.InvalidOperationException("请先在主菜单启动独立的本地轮抽测试。");
        Directory.CreateDirectory(".tools/room-browser");
        var runner = new GameObject("Local commander draft validation").AddComponent<MatchPreparationValidation>();
        runner.resultPath = ".tools/room-browser/commander-draft-local.txt";
        File.WriteAllText(runner.resultPath, "RUNNING");
        running = true;
        DontDestroyOnLoad(runner);
        runner.service = match;
        runner.StartCoroutine(runner.Guard(runner.ValidateLocalCommanderDraft()));
    }

    private IEnumerator ValidateLocalCommanderDraft()
    {
        IsolateMatches();
        CardDatabaseRepository.LoadAll();
        var canvas = ReplayWidgets.Canvas("CommanderDraftSettingsTest");
        try {
            var heading = ReplayWidgets.Rect(canvas.transform,"Heading",0,225,756,50);
            var setup = new DraftSetup(canvas.transform,heading,false);
            var variant = setup.Root.Find("DraftVariant").GetComponent<Dropdown>();
            variant.value = variant.options.FindIndex(o => o.text=="指挥官轮抽");
            Check(setup.Format==LimitedDraft.Commander && setup.Seats==4 && setup.Complete,"Commander draft defaults");
            var buttons = setup.Root.Find("DraftSeats").GetComponentsInChildren<Button>();
            foreach (int expected in new[]{8,4}) {
                var active = buttons.Single(b=>b.interactable);
                active.onClick.Invoke();
                Check(setup.Seats==expected,"Unexpected Commander draft seat count");
            }
            foreach (string set in CommanderDraft.Sets)
            foreach (int seats in new[]{4,8}) {
                setup.RestoreMode(LimitedDraft.Commander,true,seats,new[]{set});
                Check(setup.DoublePick && setup.Seats==seats && setup.Products.SequenceEqual(new[]{set}),"Restore mode");
                var draft=new LimitedDraft(setup.Format,setup.Products,setup.DoublePick,false,new System.Random(731),setup.Seats);
                int picks=0;
                while (!draft.Finished) {
                    var hand=draft.View(0);
                    Check(hand.required==2 && hand.pack.Length==20-2*(picks%10) && !hand.timed && hand.pickSeconds==0,
                        set+" local hand "+picks);
                    if (picks==0 && seats==4) {
                        DraftPicker.Show(()=>hand,_=>{},()=>{},()=>true);
                        var picker=GameObject.Find("DraftPicker");
                        try {
                            Check(picker.GetComponentsInChildren<DraftCardButton>().Length==20,"Not all 20 cards are visible");
                        } finally {
                            picker.SetActive(false);
                            Destroy(picker);
                        }
                    }
                    Check(draft.Pick(0,TakeFirst(hand)) && ++picks<=30,"Invalid local pick");
                }
                Check(picks==30 && Enumerable.Range(0,seats).All(i=>draft.Pool(i).opened.Length==60),"Pick count");
                service.PrepareLocalDraft(draft);
                var registration=service.PracticeDeck;
                Check(service.LocalPracticePool.Accepts(registration,out var error),error);
                var decks=Enumerable.Range(0,4).Select(i=>CommanderDraft.BattleDeck(draft.Pool(i).Suggest())).ToArray();
                var config=OnlineMatchService.CommanderDraftBattleConfig(1);
                Check(OnlineMatchService.CanUseSaFour(config,decks),set+" SA four-seat route");
                config.commanderDraft=false;
                Check(!OnlineMatchService.CanUseSaFour(config,decks),"Constructed Commander accepted 60 cards");
                File.AppendAllText(resultPath,$"\nPASS {set} seats={seats} picks={picks}, registrations, SA route");
            }
        } finally {
            Destroy(canvas.gameObject);
        }
        var pool=service.LocalPracticePool;
        string previous=null;
        for (int game=0;game<2;game++) {
            if (game==1) {
                string extra=CommanderDraft.Fallback(pool.SetAt(0));
                var edited=CommanderDraft.Suggest(pool,new[]{extra,extra},"WU");
                service.SetPracticeDeck(edited);
            }
            string saved=JsonUtility.ToJson(service.PracticeDeck);
            service.StartLocalSealed(pool,service.PracticeDeck);
            yield return Wait(()=>service.DuelView?.forge?.awaitingInput==true || service.EndReview!=null,65);
            var board=service.DuelView?.forge;
            Check(service.IsInMatch && service.MatchId!=previous && board?.awaitingInput==true &&
                board.players.Length==4 && board.players.All(p=>p.life==40) && service.IsSealedPlayer &&
                service.LobbyState.players.Count(p=>p.isAi)==3,service.EndReview?.reason ?? "Local four-seat opening");
            CheckWorker(service.MatchId);
            previous=service.MatchId;
            service.Concede();
            yield return Wait(()=>GameObject.Find("LocalSealedRoom")!=null && service.EndReview==null,65);
            Check(GameObject.Find("LocalSealedRoom")!=null && service.LocalPracticePool==pool &&
                saved==JsonUtility.ToJson(service.PracticeDeck),"Lost pool, reserve or commander registration on return");
            File.AppendAllText(resultPath,$"\nPASS game {game+1}, four seats, 40 life, three AI, automatic return");
        }
        service.LeavePracticeRoom();
        File.AppendAllText(resultPath,"\nPASS local commander draft");
    }
}
#endif
