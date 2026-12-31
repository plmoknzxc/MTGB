#if UNITY_EDITOR_WIN
using System;
using System.Diagnostics;
using System.Linq;
using System.Threading;

// Run from a Windows editor with -executeMethod SaDuelValidation.Run.
// Two human seats use the same session, serialization and reply validation as a room.
public static class SaDuelValidation
{
    public static void Run()
    {
        if (UnityEngine.Application.isPlaying) throw new InvalidOperationException("请先退出播放模式。");
        Verify("10E/376", "2ED/162", null);
        // Synthetic decks test the session after the normal legality gate.
        Verify("10E/376", "2ED/162", null, "modern", 25);
        Verify("10E/376", "10E/217", "HASTE");
        Verify("10E/364", "A25/13", "DOUBLE_STRIKE");
        Verify("10E/372", "C13/97", "FLYING DEATHTOUCH LIFELINK");
        Verify("10E/380", "10E/309", "DEFENDER");
        Verify("10E/380", "A25/163", "TRAMPLE");
        Verify("10E/364", "10E/62", "FIRST_STRIKE");
        Verify("10E/364", "RAV/243", "FIRST_STRIKE", expectedCost: "{R/W}");
        Verify("10E/376", "RAV/243", "FIRST_STRIKE", expectedCost: "{R/W}");
        Verify("10E/380", "10E/267", "REACH");
        Verify("10E/364", "10E/39", "FLYING VIGILANCE");
        Verify("10E/380", "M12/178", "HEXPROOF");
        Verify("10E/380", "UDS/103", "SHROUD");
        Verify("10E/376", "ICE/203", "LANDWALK");
        Verify("10E/372", "MOR/74", "FEAR");
        Verify("10E/372", "M14/83", "INTIMIDATE");
        Verify("10E/364", "PTK/19", "HORSEMANSHIP");
        Verify("10E/376", "RIX/105", "MENACE");
        Verify("10E/364", "ATH/6", "FLYING PROTECTION");
        Verify("10E/364", "10E/32", "FIRST_STRIKE PROTECTION");
        VerifyMixed108();
        VerifySpecialization();
        VerifyRestrictedBlock();
        VerifyMana(false);
        VerifyMana(true);
        VerifyRevealLand(5);
        VerifyRevealLand(30);
        VerifyBounceLand();
        VerifyPathway();
        VerifySacrifice();
        VerifyChosenSacrifice();
        VerifyGroupModifier(false);
        VerifyGroupModifier(true);
        VerifySliverGrants();
        VerifyGrowthOrder();
        VerifyTriggerOrder(death: true);
        VerifyNegativeCounter();
        VerifyConvoke();
        VerifyTapToken(false);
        VerifyTapToken(true);
        VerifyConditionalBoost();
        VerifyPairedLands();
        VerifyEntrySearch();
        VerifySweep("SA 旋风", "10E/380", "10E/336", "C14/224", 4, false);
        VerifySweep("SA 地面伤害", "10E/376", "10E/336", "6ED/211", 1, true);
        VerifySweep("SA 化形与激烈炮击", "10E/376", "MH1/235", "CMR/178", 3, true);
        VerifyLegendChoice();
        VerifyExiledPower();
        VerifyFilterMana();
        VerifyLandMana111();
        VerifyLandMana112();
        VerifySpellLandFaces();
        VerifySpellLandTarget();
        VerifyDualSpellLands();
        VerifySpellLandFight();
        VerifyRitual();
        VerifyAffinity();
        VerifySelfRegeneration();
        VerifyPoisonAttack("10E/380", "F12/1", "INFECT", 20);
        VerifyPoisonAttack("10E/372", "ONE/83", "TOXIC", 19);
        VerifyPoisonAttack("10E/372", "MBS/125", "INFECT", 20, manaSource: true);
        VerifyPoisonAttack("10E/372", "ONE/234", "TOXIC", 18, manaSource: true);
        VerifyDrawAndLose("5DN/55", 2, false);
        VerifyDrawAndLose("A25/89", 1, true);
        VerifyTargetChain(false);
        VerifyTargetChain(true);
        VerifyTargetActivation(false);
        VerifyTargetActivation(true);
        VerifyRecovery("2ED/123", "DCI/61", "10E/372", 1, "spell", "将目标生物牌从你坟墓场移回你手上。");
        VerifyRecovery("C17/81", "BNG/36", "10E/368", 4, "trigger", "当此生物进场时，将目标瞬间或法术牌从你的坟墓场移回你手上。");
        VerifyRecovery("SOM/19", "DCI/61", "10E/364", 1, "ability", "将目标神器牌从你的坟墓场移回你手上。");
        foreach (bool accept in new[] { true, false })
            VerifyRecovery("10E/146", "DCI/61", "10E/372", 4, "trigger", "当此生物进场时，你可以将目标生物牌从你的坟墓场移回你手上。", accept);
        VerifySliverBoost();
        VerifyDiscardActivation();
        VerifyLotusMana();
        VerifyEchoPayment(true);
        VerifyEchoPayment(false);
        VerifyPrototype();
        VerifyPhyrexianMana();
        VerifyMorphPrivacy();
        VerifyRestrictedMana();
        VerifyMixedMana();
        VerifyManaModes();
        VerifyManaCostChoice();
        VerifyAdditionalReveal();
        VerifyFabricate();
        VerifySoulshift();
        VerifyRepeatedProwess();
        VerifyAfterlife();
        VerifyExtort();
        VerifyCrew();
        VerifyAttackCompanion();
        VerifyMandatoryBlocks();
        VerifyCompetingBlocks();
        VerifyCombatTriggers();
        VerifyGraveAbilities();
        VerifyDiscardWindows();
        VerifyTeamChoices();
        VerifyDevour();
        VerifySuspend();
        VerifyTurnBoost();
        VerifyProwess();
        VerifyMentorOrder();
        VerifyEquipment();
        VerifyAura(false);
        VerifyAura(true);
        VerifyAura(false, true);
        VerifyCreatureAuras();
        VerifyCommanderModes();
        VerifyLegendaryCommander();
        VerifyTableModes();
        VerifyLimitedCombatEffects();
        VerifyComposedTargets();
        VerifyLimitedWindows();
        VerifyPickTwoEffects();
        VerifySecondPairEffects();
        VerifyThirdPairEffects();
        VerifyRochesterEffects();
        VerifyRochesterOpponents();
        VerifyClassicChoices();
        VerifyStaticScopes();
        VerifyGrantedProvoke();
        VerifyArrange(true);
        VerifyArrange(false);
        VerifyPrivateDig();
        VerifyBauble(1);
        VerifyBauble(2);
        VerifyCycling();
        VerifyDualCycling();
        VerifyCounterPayment(true);
        VerifyCounterPayment(false);
        VerifyCounterToken("C16/98", false);
        VerifyCounterToken("BLC/170", true);
        VerifyConditionalRemoval();
        VerifySeries();
        VerifyLimitedModes();
        UnityEngine.Debug.Log("SA 双席位验证通过，含三局换备、目标、取消、堆叠、录像、异能图标、搜寻牌库、循环展示、选色和撤回。");
    }

    private static DeckEntry Entry(string key, int count)
    {
        var parts = key.Split('/');
        return new DeckEntry { setCode = parts[0], collectorNumber = parts[1], count = count };
    }

    // Play Mode probe. Exercise the same buttons, paging, name choices and cancel path as local setup.
    public static void VerifyTablePicker()
    {
        if (!UnityEngine.Application.isPlaying) throw new InvalidOperationException("请先进入播放模式。");
        var canvas = ReplayWidgets.Canvas("TablePickerProbe", 20001);
        try
        {
            var root = (UnityEngine.RectTransform)canvas.transform;
            var decks = Enumerable.Range(0,2).Select(i=>new DeckDefinition {
                name="Probe "+i, cards={Entry("10E/364",30),Entry("10E/368",30)}
            }).ToArray();
            SaTableSetup saved = null;
            void Show() => new LocalTablePicker(root,decks,saved,result=>saved=result);
            void Click(string id)
            {
                var button = root.GetComponentsInChildren<UnityEngine.UI.Button>()
                    .Single(b=>b.gameObject.activeInHierarchy && b.name==id);
                if (!button.interactable) throw new InvalidOperationException("不可用按钮 "+id);
                button.onClick.Invoke();
            }
            Show();
            Click("Add0");
            Click("Apply");
            if (saved!=null) throw new InvalidOperationException("时空牌组不足 40 张却提交成功");
            Click("Fill");
            Click("Seat2");
            Click("Schemes");
            Click("Fill");
            Click("Seat1");
            Click("Vanguards");
            Click("AvailableNext");
            Click("Add1");
            Click("Add2");
            Click("Conspiracies");
            Click("Add0"); // Adriana's Valor
            Click("Name0");
            Click("Apply");
            if (saved?.Count!=62 || saved.Archenemy!=2 || saved.seats[0].Last().names.Length!=1 ||
                saved.Cards(0,SaTableSetup.Section.Vanguards).Count()!=1)
                throw new InvalidOperationException("组合变体未保存");
            Show();
            Click("Reset");
            Click("Cancel");
            if (saved?.Count!=62) throw new InvalidOperationException("取消时更改了牌组");
            Show();
            Click("Reset");
            Click("Apply");
            if (saved!=null) throw new InvalidOperationException("未清空变体");
            UnityEngine.Debug.Log("SA Table picker passed");
        }
        finally { UnityEngine.Object.Destroy(canvas.gameObject); }
    }

    // Run separately with -executeMethod SaDuelValidation.VerifyTableModes.
    // The process, both seat projections, action validation and observer are real.
    public static void VerifyTableModes()
    {
        void Check(bool ok, string why)
        {
            if (!ok) throw new InvalidOperationException("SA 变体 " + why);
        }
        var catalog = SaTableSetup.ByName;
        var expected = new[] { 173, 102, 106, 25, 23, 45 };
        for (int i = 0; i < expected.Length; i++)
            Check(catalog.Values.Count(c => (int)c.section == i) == expected[i], "辅助类型与数量");
        var decks = Enumerable.Range(0,2).Select(i => new DeckDefinition {
            format = "none", cards = { Entry(i == 0 ? "10E/364" : "10E/368",60) }
        }).ToArray();
        var config = new OnlineRoomConfig { firstPlayerSeat=1, formatId="none", planechase=true };
        bool Eligible() => OnlineMatchService.CanUseSaDuel(config,decks[0],decks[1]);
        var old = new System.Collections.Generic.HashSet<string> { "40K/270" };
        Check(!SaTableSetup.CanRoute(config,decks,old) && Eligible(), "共享时空版本检测");
        string Wire() => SaTableSetup.Opening("{\"decks\":[{},{}]}",config);
        var shared = (Newtonsoft.Json.Linq.JArray)Newtonsoft.Json.Linq.JObject.Parse(Wire())["decks"][0]["planes"];
        Check(shared.Select(c => (string)c["setCode"]+"/"+(string)c["collectorNumber"])
            .SequenceEqual(PlanarDeckBrowser.Names.Select(n => catalog[n].key)), "浏览牌表与实战不一致");
        void Play(string id, Func<DuelSeatView[],DuelRequest,string> decide)
        {
            Check(Eligible(),id+" 路由");
            using var session = new OnlineMatchSession(null,decks,819,config,"sa-table-"+id,1,
                localPractice:true);
            var clock = Stopwatch.StartNew();
            for (int step = 0; step < 80; step++)
            {
                while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 30000)
                    Thread.Sleep(1);
                Check(session.Failure == null && clock.ElapsedMilliseconds < 30000,session.Failure ?? id+" 超时");
                var views = Enumerable.Range(1,3).Select(s => session.GetView(s).forge).ToArray();
                Check(views[2].request == null,id+" 旁观请求");
                var request = views.Take(2).Single(v => v.awaitingInput).request;
                string answer = decide(views,request);
                if (answer == null) return;
                SubmitChoice(session,request,answer);
            }
            throw new InvalidOperationException(id+" 没有完成");
        }
        string Default(DuelRequest r) => r.kind == "InputMulligan" ? "keep" :
            r.options.Any(o => o.id == "ok" && !o.disabled) ? "ok" : r.options.First(o => !o.disabled).id;
        bool rolled = false;
        Play("plane", (views,r) => {
            var v = views[r.seat-1];
            if (rolled)
            {
                Check(v.planarDieCost == 1, "投骰后费用");
                return null;
            }
            if (r.kind == "InputPassPriority" && v.phase == "MAIN1" && v.stackCount == 0 && r.seat == 1)
            {
                Check(views.All(x => x.planechase && x.planarShared && x.planarCards?.Length > 0 &&
                    x.planarCards[0].printingKey == v.planarCards[0].printingKey), "时空或旁观错误");
                Check(v.planarDieId > 0 && v.planarDieCost == 0, "首掷时空骰");
                rolled = true;
                return "card:"+v.planarDieId;
            }
            return Default(r);
        });
        var table = config.localTable = new SaTableSetup(2);
        foreach (var seat in table.seats)
            foreach (var card in catalog.Values.Where(c => c.section == SaTableSetup.Section.Planes && !c.phenomenon).Take(10))
                seat.Add((card,Array.Empty<string>()));
        Check(Eligible(), "个人时空牌组");
        table.seats[1].RemoveAt(0);
        Check(!Eligible(), "末席个人时空少牌");
        config.planechase=false;
        table = config.localTable = new SaTableSetup(2);
        foreach (var card in catalog.Values.Where(c => c.section == SaTableSetup.Section.Schemes).Take(20))
            table.seats[1].Add((card,Array.Empty<string>()));
        Check(!SaTableSetup.CanRoute(config,decks,old), "旧版误送魔王");
        Play("scheme", (views,r) => {
            Check(views.All(v => v.firstPlayerSeat == 2 && v.archenemySeat == 2 && v.players[1].life == 40 &&
                v.players[0].life == 20 && v.players[1].schemeDeckCount == 20), "魔王先手、生命或邪计数量");
            return null;
        });
        config.localTable=null;
        var own=decks[0];
        own.attractions.AddRange(catalog.Values.Where(c => c.section == SaTableSetup.Section.Attractions).Take(10).Select(c => c.Entry()));
        own.contraptions.AddRange(catalog.Values.Where(c => c.section == SaTableSetup.Section.Contraptions).Take(15).Select(c => c.Entry()));
        Check(Eligible() && !SaTableSetup.CanRoute(config,decks,old), "辅助牌组版本检测");
        own.attractions.Add(Entry("UNF/200b",1));
        Check(!Eligible(),"不同灯号的同名游乐设施");
        own.attractions.RemoveAt(10);
        own.contraptions.Add(Entry("10E/364",1));
        Check(!Eligible(),"装置区误放基本地");
        own.contraptions.RemoveAt(15);
        table = config.localTable = new SaTableSetup(2);
        table.seats[0].Add((catalog["Serra"],Array.Empty<string>()));
        table.seats[0].Add((catalog["Brago's Favor"],new[]{"Plains"}));
        table.seats[0].Add((catalog["Summoner's Bond"],new[]{"Plains","Plains"}));
        Check(!Eligible(), "双重议程重复名称");
        table.seats[0].RemoveAt(2);
        bool revealed=false, opening=false;
        Play("agenda",(views,r) => {
            DuelCardView Agenda(DuelSeatView v) => v.players[0].commandCards.Single(c=>c.markerKind=="conspiracy");
            var face=Agenda(views[0]);
            if (revealed)
            {
                Check(views.All(v => !Agenda(v).faceDown && Agenda(v).printingKey=="CNS/3" &&
                    Agenda(v).namedCards.SequenceEqual(new[]{"Plains"})), "揭示后的共用信息");
                return null;
            }
            if (r.kind=="InputMulligan")
            {
                Check(views.All(v => v.players[0].commandCards.Any(c=>c.markerKind=="vanguard" && c.printingKey=="PVAN/404") &&
                    v.players[0].handCount==8 && v.players[0].life==21 && v.players[0].attractionDeckCount==10 &&
                    v.players[0].contraptionDeckCount==15), "先锋与两副辅助牌库");
                opening = true;
            }
            Check(face.faceDown && face.printingKey=="CNS/3" && face.namedCards.Single()=="Plains", "议程所有者");
            Check(views.Skip(1).All(v => Agenda(v).faceDown && string.IsNullOrEmpty(Agenda(v).printingKey) &&
                !(Agenda(v).namedCards?.Length>0) && string.IsNullOrEmpty(Agenda(v).knownFaceName) &&
                !ServerSnapshotJson.Serialize(v).Contains("CNS/3")), "对手或旁观泄露议程");
            if (r.kind=="InputPassPriority" && r.seat==1 && views[0].phase=="MAIN1")
            {
                Check(opening && views[0].playableCommand?.Any(c=>c.id==face.id)==true, "手牌栏缺少揭示议程动作");
                revealed=true;
                return "card:"+face.id;
            }
            return Default(r);
        });
        UnityEngine.Debug.Log("SA Table mode sessions passed");
    }

    // Commander in the command zone, no legendary permanent in play. The
    // eligibility check, choice text and the discover result must agree.
    public static void VerifyLegendaryCommander()
    {
        const string format = "duelcommander", spell = "MBC/34", legend = "CMR/197";
        const string mountain = "10E/376", forest = "10E/380", hit = "DCI/61";
        var deck = new DeckDefinition { format = format };
        deck.commanders.Add(Entry(spell, 1));
        deck.mainOrder.AddRange(new[] { mountain, forest, mountain, legend });
        deck.mainOrder.AddRange(Enumerable.Repeat(mountain, 6));
        deck.mainOrder.Add(hit);
        deck.mainOrder.AddRange(Enumerable.Repeat(forest, 88));
        foreach (var group in deck.mainOrder.GroupBy(k => k)) deck.cards.Add(Entry(group.Key, group.Count()));
        var opponent = new DeckDefinition { format = format };
        opponent.commanders.Add(Entry("CHK/19", 1));
        opponent.cards.Add(Entry("10E/364", 99));
        var config = new OnlineRoomConfig { formatId = format, firstPlayerSeat = 1, startingLife = 20, noShuffle = true };
        if (!OnlineMatchService.CanUseSaDuel(config, deck, opponent))
            throw new InvalidOperationException("传奇法术主将未接入 SA");
        using var session = new OnlineMatchSession(null, new[] { deck, opponent }, 819, config, "sa-legendary", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        int stage = 0;
        for (int step = 0; step < 260; ++step)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 30000) Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 30000)
                throw new InvalidOperationException(session.Failure ?? "传奇法术主将验证超时");
            var view = session.GetView(1).forge;
            var r = view.request ?? session.GetView(2).forge.request;
            var own = view.players[0];
            string pick = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                pick = r.options.First(o => !o.selected).id;
            if (r.seat == 1 && r.kind == "dialog" && stage == 2)
            {
                if (r.options.Single(o => o.id == "choice:0").label != "移回统帅区" ||
                    r.options.Single(o => o.id == "choice:1").label != "留在坟墓场" ||
                    own.exileCards.Single().printingKey != hit)
                    throw new InvalidOperationException("传奇法术结算后的倾探或主将去处错误");
                pick = "choice:0";
                stage++;
            }
            else if (r.seat == 1 && view.phase == "MAIN1" && view.stackCount == 0 && r.kind == "InputPassPriority")
            {
                if (stage == 0)
                {
                    var land = own.hand.FirstOrDefault(c => c.printingKey == (own.battlefield.Length == 1 ? forest : mountain)
                        && r.options.Any(o => o.id == "card:" + c.id));
                    if (own.battlefield.Length == 3)
                    {
                        if (r.options.Any(o => o.id == "card:" + own.commanders.Single().id))
                            throw new InvalidOperationException("没有传奇生物或鹏洛客仍可施放传奇法术");
                        pick = "card:" + own.hand.Single(c => c.printingKey == legend).id;
                        stage++;
                    }
                    else if (land != null) pick = "card:" + land.id;
                }
                else if (stage == 1 && own.battlefield.Any(c => c.printingKey == legend))
                {
                    pick = "card:" + own.commanders.Single().id;
                    stage++;
                }
                else if (stage == 3 && own.hand.Any(c => c.printingKey == hit))
                {
                    if (own.commanders.Single().printingKey != spell || own.commanderCastCounts.Single() != 1 ||
                        session.GetView(3).forge.players[0].hand?.Length > 0)
                        throw new InvalidOperationException("主将返回、施放计数或观战视角错误");
                    return;
                }
            }
            SubmitChoice(session, r, pick);
        }
        throw new InvalidOperationException("传奇法术主将未完成结算 " + stage);
    }

    // Isolated editor entry point. Each settlement test uses a new temporary profile.
    public static void VerifyNativeExpedition()
    {
        VerifyExpedition();
        VerifyExpeditionAdvanced();
        VerifyExpeditionChoices();
        VerifyExpeditionResult();
        UnityEngine.Debug.Log("SA native expedition checks passed");
    }

    public static void VerifyExpeditionResult()
    {
        void Require(bool ok, string message)
        {
            if (!ok) throw new InvalidOperationException("远征结算 " + message);
        }
        var file = System.IO.Path.Combine(UnityEngine.Application.streamingAssetsPath,"expedition-catalog.json");
        var catalog = ExpeditionFlow.LoadCatalog(file);
        var enemy = catalog.planes.Single(x=>x.plane=="Stronghold Furnace");
        var preset = catalog.commanders[0];
        var folder = System.IO.Path.Combine(System.IO.Path.GetFullPath(".tools/room-browser"),"mtgb-expedition-" + Guid.NewGuid().ToString("N"));
        using var store = new ExpeditionStore(folder, System.IO.Path.Combine(folder,"legacy"));
        var data = new ExpeditionProgress { active = new ExpeditionRun {
            id = "sa-test", preset = preset.id, commander = preset.name, status="STARTED",
            seed=829, deck=preset.deck, life=17, maxLife=20, gold=20, removals=1, basicLands=preset.basicLands,
            route = new() { new ExpeditionNode { kind="NORMAL", planeId=enemy.id, guardian=enemy.name, plane=enemy.plane },
                new ExpeditionNode { kind="CHEST", row=1 } }
        }};
        data.active.traits.AddRange(new[]{"relic_of_wealth","relic_of_regeneration","continuum_engine","restoration_chamber"});
        for (int rank=1; rank<=4; rank++)
        {
            int revive=Math.Min(rank,3);
            data.active.traitRanks = new() { new() { key="continuum_engine", count=revive }, new() { key="restoration_chamber", count=rank } };
            store.Save(data);
            var check = new ExpeditionFlow(store,file);
            check.Answer(check.Page.seq,new[]{0},false);
            var trial=check.Battle;
            Require(trial.traits.Contains($"rogue_aether_continuum_engine_{revive}.txt") &&
                trial.traits.Contains($"rogue_aether_restoration_chamber_{rank}.txt"),"等级选择");
            check.FinishBattle(trial.id,1,1,true,null);
            Require(store.Load().active.gold==20,"中止发奖");
            foreach (int winner in new[]{1,2})
            {
                store.Save(data);
                check = new ExpeditionFlow(store,file);
                check.Answer(check.Page.seq,new[]{0},false);
                trial=check.Battle;
                check.FinishBattle(trial.id,winner,1,false,null);
                check.FinishBattle(trial.id,winner,1,false,null);
                var saved=store.Load().active;
                Require(saved.gold==(winner==1 ? 43 : 23) && saved.life==(winner==1 ? 6+rank*2 : 5*revive) &&
                    saved.traits.Contains("continuum_engine")==(winner==1),"金币、回复或复活 "+rank);
            }
        }
        // A paid reroll must survive a reload without repeating the battle payout.
        data.active.traits.Add("memory_cache");
        data.active.traitRanks.Add(new ExpeditionStatistic { key="memory_cache", count=1 });
        store.Save(data);
        var rewards=new ExpeditionFlow(store,file);
        rewards.Answer(rewards.Page.seq,new[]{0},false);
        rewards.FinishBattle(rewards.Battle.id,1,20,false,null);
        rewards.Resume();
        var paid=store.Load().active;
        Require(paid.life==20 && paid.gold==43 && paid.offered.Count==4 && rewards.Page.max==2,"回复上限或额外奖励");
        rewards.Answer(rewards.Page.seq,Array.Empty<int>(),true);
        paid=store.Load().active;
        Require(paid.wins==1 && paid.gold==41 && paid.route[0].rerolls==1 && paid.rewardPicks==2,"刷新重复发奖或扣费");
        rewards=new ExpeditionFlow(store,file);
        Require(rewards.Page.max==2 && rewards.Page.rows.Length==4,"读档丢失额外奖励");
        var legacyReward=store.Load();
        legacyReward.active.rewardPicks=0; // Default when the old save lacks this field.
        store.Save(legacyReward);
        rewards=new ExpeditionFlow(store,file);
        Require(rewards.Page.max==2 && rewards.Page.rows.Length==4,"旧档奖励上限");
        rewards.Answer(rewards.Page.seq,new[]{0,0},false);
        Require(store.Load().active.pending=="reward","重复选择同一张奖励");
        rewards.Answer(rewards.Page.seq,new[]{0,1},false);
        var claimed=store.Load().active;
        Require(claimed.node==1 && claimed.removals==3 && claimed.gold==41,"旧档领取两张奖励");
        data.active.traits.Remove("memory_cache");
        data.active.traitRanks.RemoveAll(x=>x.key=="memory_cache");
        int before=data.active.deck.Cards("Main").Sum(c=>c.count);
        store.Save(data);
        var flow = new ExpeditionFlow(store,file);
        flow.Answer(flow.Page.seq,new[]{0},false);
        var battle=flow.Battle;
        Require(battle?.plane==enemy.plane && battle.enemyLife==5,"进入路线");
        // Force a short AI library to test an actual end-of-game frame.
        // Never edit the catalog's shared opponent deck or a user's save.
        battle.enemyDeck=new ExpeditionDeck { sections=new() };
        battle.enemyDeck.Cards("Commander").AddRange(enemy.deck.Cards("Commander"));
        battle.enemyDeck.Cards("Main").Add(new ExpeditionCard { name="Plains",edition="10E",collector="364",count=7 });
        var config = new OnlineRoomConfig { formatId="none", firstPlayerSeat=1, startingLife=20, bestOf=1 };
        using var session=new OnlineMatchSession(battle,null,new[]{new DeckDefinition(),new DeckDefinition()},
            battle.seed,config,"expedition",1,2,true);
        Require(session.IsSa && session.IsRogue, "未接入 SA");
        var clock=Stopwatch.StartNew();
        bool won=false;
        for(int i=0;i<120;i++)
        {
            while (!session.Poll() && session.Failure==null && clock.ElapsedMilliseconds<20000) Thread.Sleep(1);
            Require(session.Failure==null && clock.ElapsedMilliseconds<20000,session.Failure??"等待结果");
            var view=session.GetView(1);
            if(view.outcome.isFinished)
            {
                Require(view.outcome.winnerPlayerId==1 && view.forge.players[1].eliminated,"终局");
                flow.FinishBattle(battle.id,view.outcome.winnerPlayerId,view.forge.players[0].life,false,Array.Empty<string>());
                flow.FinishBattle(battle.id,1,1,false,Array.Empty<string>());
                won=true;
                break;
            }
            var r=view.forge.request;
            SubmitChoice(session,r,r.kind=="InputMulligan"?"keep":"ok");
        }
        Require(won,"未收到结算");
        var run=store.Load().active;
        Require(run.life==20 && run.wins==1 && run.gold==43 && run.pending=="reward" && run.offered.Count==3,"生命、奖励或重复发奖");
        var resume=new ExpeditionFlow(store,file);
        Require(resume.Page.layout=="cardRewards","恢复奖励");
        resume.Answer(resume.Page.seq,new[]{0},false);
        run=store.Load().active;
        Require(run.route[0].completed && run.node==1 && run.deck.Cards("Main").Sum(c=>c.count)==before+1 &&
            run.removals==2,"领取后牌组或路线错误");
        data.active.traits.Remove("continuum_engine");
        store.Save(data);
        var defeat=new ExpeditionFlow(store,file);
        defeat.Answer(defeat.Page.seq,new[]{0},false);
        var last=defeat.Battle.id;
        defeat.FinishBattle(last+"-old",2,0,false,null);
        Require(defeat.Battle?.id==last && store.Load().active!=null,"其他对局结束了本局");
        defeat.FinishBattle(last,2,0,false,null);
        defeat.FinishBattle(last,2,0,false,null);
        var ended=store.Load();
        Require(ended.active==null && ended.history.Count==1,"败北后没有正确结束远征");
    }

    // Unity Play Mode. Exercise the ordinary scene transition, human choices and the
    // parked replay worker used by the existing undo button. No campaign or puzzle save.
    public static async System.Threading.Tasks.Task VerifyPuzzleUndo()
    {
        if (!UnityEngine.Application.isPlaying)
            throw new InvalidOperationException("请在播放模式进行残局验证。");
        var service=OnlineMatchService.EnsureInstance();
        if(service.IsInMatch || service.IsOnline || service.EndReview!=null || service.CurrentPuzzle!=null)
            throw new InvalidOperationException("已有对局。");
        var puzzle=new LocalPuzzle {title="SA 残局回退验证",aiLife=3};
        puzzle.cards.Add(new PuzzleCard {name="Mountain",zone=1});
        puzzle.cards.Add(new PuzzleCard {name="Lightning Bolt",zone=1});
        puzzle.cards.Add(new PuzzleCard {name="Plains",zone=2,count=5});
        puzzle.cards.Add(new PuzzleCard {name="Island",zone=2,side=1,count=5});
        var timer=Stopwatch.StartNew();
        async System.Threading.Tasks.Task Until(Func<bool> ready, string label)
        {
            while(!ready())
            {
                if(!UnityEngine.Application.isPlaying || timer.ElapsedMilliseconds>45000 ||
                    service.PuzzleUndoMessage!=null || service.CurrentPuzzle==null)
                    throw new InvalidOperationException("残局回退验证失败 "+label+" "+service.PuzzleUndoMessage+" "+
                        service.DuelView?.forge?.request?.kind);
                await System.Threading.Tasks.Task.Delay(25);
            }
        }
        DuelSeatView Board()=>service.DuelView?.forge;
        bool Input(string kind)=>Board()?.awaitingInput==true && Board().request?.kind==kind && service.CanSubmitRuleAction;
        void Select(string option)
        {
            int pos=Array.FindIndex(Board().request.options,o=>o.id==option && !o.disabled);
            if(pos<0)throw new InvalidOperationException("缺少残局选项 "+option);
            service.SubmitDuelOption(pos);
        }
        string Card(string name)=>"card:"+Board().players[0].hand.Single(c=>c.name==name || c.originalName==name).id;
        try
        {
            service.StartLocalPuzzle(puzzle);
            await Until(()=>Input("InputPassPriority") && BattlefieldController.IsBattlefieldSceneActive,"开始");
            int revision=service.PuzzleTimelineRevision;
            Select(Card("Mountain"));
            await Until(()=>Input("InputPassPriority") && Board().players[0].battlefield.Length==1 && service.CanUndoPuzzle,"下地");
            service.UndoPuzzleStep();
            await Until(()=>service.PuzzleTimelineRevision>revision && Input("InputPassPriority"),"撤销");
            if(Board().players[0].hand.Length!=2 || Board().players[0].battlefield.Length!=0)
                throw new InvalidOperationException("撤销后未回到原局面");
            Select(Card("Mountain"));
            await Until(()=>Input("InputPassPriority") && Board().players[0].battlefield.Length==1,"重新下地");
            Select(Card("Lightning Bolt"));
            await Until(()=>Input("InputSelectTargets"),"选择目标");
            Select("player:2");
            for(int i=0;i<12 && service.EndReview==null;i++)
            {
                await Until(()=>service.EndReview!=null || Input("InputPassPriority"),"结算");
                if(service.EndReview==null)
                {
                    long id=Board().request.requestId;
                    Select("ok");
                    await Until(()=>service.EndReview!=null || Board()?.request?.requestId!=id,"让过");
                }
            }
            if(service.EndReview?.winnerSeat!=1)
                throw new InvalidOperationException("残局胜负错误");
        }
        finally
        {
            if(service?.CurrentPuzzle?.title==puzzle.title) service.LeavePuzzle(false);
        }
    }

    public static void VerifyExpeditionAdvanced()
    {
        var catalog=ExpeditionFlow.LoadCatalog(System.IO.Path.Combine(UnityEngine.Application.streamingAssetsPath,"expedition-catalog.json"));
        var deck=new ExpeditionDeck { sections=new() };
        deck.Cards("Commander").AddRange(catalog.commanders[0].deck.Cards("Commander"));
        deck.Cards("Main").Add(new ExpeditionCard { name="Memnite",edition="DCI",collector="61",count=26 });
        var battle=new ExpeditionBattle {
            ownDeck=deck, enemyDeck=catalog.planes[0].deck,
            seed=819, ownLife=17, enemyLife=33, commander="Player", opponent="AI",
            traits=new[]{"rogue_chest_relic_of_telepathy.txt","rogue_chest_sigil_of_the_molten.txt"}
        };
        var config=new OnlineRoomConfig { formatId="none", startingLife=20, firstPlayerSeat=1, bestOf=1 };
        using var session=new OnlineMatchSession(battle,null,new[]{new DeckDefinition(),new DeckDefinition()},
            battle.seed,config,"expedition",1,2,true);
        if(!session.IsSa) throw new InvalidOperationException("远征高级特质未启用");
        bool played=false, targeted=false;
        var clock=Stopwatch.StartNew();
        for(int i=0;i<64;i++)
        {
            while (!session.Poll() && session.Failure==null && clock.ElapsedMilliseconds<20000) Thread.Sleep(1);
            if(session.Failure!=null || clock.ElapsedMilliseconds>=20000)
                throw new InvalidOperationException(session.Failure??"等待远征异能超时");
            var view=session.GetView(1).forge;
            var r=view.request;
            if(targeted && view.players[1].life==32 &&
                view.players[0].battlefield.Any(c=>c.printingKey=="DCI/61")) return;
            string answer="ok";
            if(r.kind=="InputMulligan")
            {
                if(view.players[1].hand?.Length>0) throw new InvalidOperationException("调度时提前展示手牌");
                answer="keep";
            }
            else if(!played && r.kind=="InputPassPriority" && r.options.Any(o=>o.id.StartsWith("card:")))
            {
                if(view.players[1].hand?.Length!=view.players[1].handCount || view.players[1].handCount==0)
                    throw new InvalidOperationException("对手手牌未按特质展示");
                answer=r.options.First(o=>o.id.StartsWith("card:")).id;
                played=true;
            }
            else if(played && r.kind=="InputSelectTargets" && r.options.Any(o=>o.id=="player:2"))
            {
                answer="player:2";
                targeted=true;
            }
            SubmitChoice(session,r,answer);
        }
        throw new InvalidOperationException("生物进场未触发对指定对手的伤害");
    }

    public static void VerifyExpeditionChoices()
    {
        var catalog=ExpeditionFlow.LoadCatalog(System.IO.Path.Combine(UnityEngine.Application.streamingAssetsPath,"expedition-catalog.json"));
        var battle=new ExpeditionBattle {
            ownDeck=catalog.commanders[0].deck, enemyDeck=catalog.planes[0].deck,
            seed=819, ownLife=17, enemyLife=33, commander="Player", opponent="AI",
            traits=new[]{"rogue_chest_relic_of_prisms.txt","rogue_npc_henzie_connections.txt"}
        };
        var config=new OnlineRoomConfig { formatId="none", startingLife=20, firstPlayerSeat=1, bestOf=1 };
        using var session=new OnlineMatchSession(battle,null,new[]{new DeckDefinition(),new DeckDefinition()},
            battle.seed,config,"expedition",1,2,true);
        if(!session.IsSa) throw new InvalidOperationException("远征特质未启用");
        int choices=0;
        var clock=Stopwatch.StartNew();
        for(int i=0;i<64;i++)
        {
            while (!session.Poll() && session.Failure==null && clock.ElapsedMilliseconds<20000) Thread.Sleep(1);
            if(session.Failure!=null || clock.ElapsedMilliseconds>=20000)
                throw new InvalidOperationException(session.Failure??"等待特质超时");
            var view=session.GetView(1).forge;
            if(choices==2 && view.players[0].life==14 &&
                view.players[0].battlefield.Any(c=>c.power==3 && c.toughness==2)) return;
            var r=view.request;
            string answer=r.kind=="InputMulligan"?"keep":"ok";
            if(r.options.Any(o=>o.id=="choice:0"))
            {
                if(choices==0 && !r.options.Any(o=>o.label=="白色") ||
                   choices==1 && !r.options.Any(o=>o.label.Contains("变形兽")))
                    throw new InvalidOperationException("远征特质选项未本地化");
                answer=choices++==0?"choice:0":"choice:2";
            }
            SubmitChoice(session,r,answer);
        }
        throw new InvalidOperationException("特质未派出变形兽或扣除生命");
    }

    public static void VerifyExpedition()
    {
        void Require(bool ok, string error)
        {
            if (!ok) throw new InvalidOperationException("远征 " + error);
        }
        var path = System.IO.Path.Combine(UnityEngine.Application.streamingAssetsPath,"expedition-catalog.json");
        var catalog = ExpeditionFlow.LoadCatalog(path);
        CardDatabaseRepository.LoadAll();
        foreach (var preset in catalog.commanders)
            foreach (var card in preset.rewards)
                Require(OnlineMatchService.ExpeditionEntry(card) != null, "无法匹配奖励 " + card.name);
        var config = new OnlineRoomConfig { formatId="none", firstPlayerSeat=1, startingLife=20, bestOf=1 };
        // Every shipped main deck and opposing plane must work through the real
        // session constructor. No user save or campaign progression is modified.
        for (int i = 0; i < catalog.planes.Length; i++)
        {
            var enemy = catalog.planes[i];
            var own = catalog.commanders[i % catalog.commanders.Length];
            var battle = new ExpeditionBattle
            {
                ownDeck = own.deck, enemyDeck = enemy.deck, plane = enemy.plane, seed = 800 + i,
                commander = own.name, opponent = enemy.name, ownLife = 17, enemyLife = 43,
                traits = new[]{"rogue_cursed_insight.txt","rogue_chest_relic_of_wisdom.txt","rogue_npc_henzie_tomb.txt"},
                carry = new[]{ new ExpeditionCard { name="Sol Ring", edition="C19", count=1 } }, enemyExtraCards = 1
            };
            Require(OnlineMatchService.SaExpeditionDecks(battle) != null, "未匹配 " + own.name + " / " + enemy.name);
            using var session = new OnlineMatchSession(battle,null,new[]{new DeckDefinition(),new DeckDefinition()},
                battle.seed,config,"expedition",1,2,true);
            Require(session.IsSa && session.IsRogue, "引擎错误 " + enemy.name);
            var clock = Stopwatch.StartNew();
            void WaitFrame()
            {
                while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000) Thread.Sleep(1);
                Require(session.Failure == null && clock.ElapsedMilliseconds < 20000,
                    enemy.name + " " + (session.Failure ?? "等待超时"));
            }
            WaitFrame();
            var v = session.GetView(1).forge;
            Require(v.players[0].battlefield.Any(c=>c.printingKey=="TMP/315") &&
                v.players[0].commandCards.Any(c=>c.originalName=="Sol Ring" || c.name=="Sol Ring") &&
                v.players[0].commandCards.Count(c=>c.currentType=="特质")==3,"开局地、携带牌或特质错误");
            Require(v.players[0].life==17 && v.players[1].life==43 && v.players[0].hand.Length==8 &&
                v.players[1].handCount==8 && !(v.players[1].hand?.Length>0), "生命或起手错误 " + enemy.name);
            Require(v.players.All(p=>p.commanders.Length==1) && v.request.kind=="InputMulligan","主将或调度错误 " + enemy.name);
            SubmitChoice(session,v.request,"keep");
            WaitFrame();
            v=session.GetView(1).forge;
            Require(v.planechase && v.planarCards.Length==1 && v.planarCards[0].name==enemy.plane, "时空错误 " + enemy.plane);
        }
    }

    public static void VerifyArchenemyHeroStep()
    {
        var table = new SaTableSetup(4);
        var schemes = SaTableSetup.ByName.Values.Where(c => c.section == SaTableSetup.Section.Schemes).Take(10).ToArray();
        foreach (var card in schemes.Concat(schemes)) table.seats[0].Add((card,Array.Empty<string>()));
        var config = new OnlineRoomConfig { formatId="commander", localTable=table,
            firstPlayerSeat=1, startingLife=40, bestOf=1 };
        var decks = Enumerable.Range(1,4).Select(_ => new DeckDefinition { format="commander",
            commanders={Entry("CHK/19",1)}, cards={Entry("10E/364",99)} }).ToArray();
        using var session = new OnlineMatchSession(null,decks,819,config,"sa-hero-step",1,localPractice:true);
        var clock = Stopwatch.StartNew();
        void Check(bool ok,string why)
        {
            if (!ok) throw new InvalidOperationException("魔王英雄回合 " + why);
        }
        DuelSeatView Wait()
        {
            while (session.Failure == null && clock.ElapsedMilliseconds < 45000)
            {
                if (!session.Poll()) { Thread.Sleep(1); continue; }
                var actor = Enumerable.Range(1,4).Select(i => session.GetView(i).forge).SingleOrDefault(v => v.awaitingInput);
                if (actor != null) return actor;
            }
            throw new InvalidOperationException(session.Failure ?? "英雄操作超时");
        }
        bool Vote(int seat,int window,int value=1) => session.ApplyAction(new GameAction {
            type=GameActionType.SetHeroStepVote, playerId=seat, sourceObjectId=window, value=value
        }).accepted;
        DuelSeatView v = Wait();
        void Choose(string key)
        {
            SubmitChoice(session,v.request,key);
            v = Wait();
        }
        void EndStep()
        {
            int w = v.heroVoteWindow;
            Check(w > 0 && v.heroVoters == 14 && v.heroVotes == 0,"应由三名英雄重新确认 " + v.phase);
            int actor = v.seat;
            foreach(int i in new[]{2,3,4}.Where(s=>s!=actor)) Check(Vote(i,w),"队友确认");
            Check(Vote(actor,w),"当前英雄确认");
            v = Wait();
            Check(v.seat == 1 && v.heroVotes == 14 && !Vote(actor,w,0),"全员确认后魔王响应");
            Choose("ok");
        }
        for(int step=0; step<100 && !(v.phase=="MAIN1" && v.turn==2 && v.heroVoteWindow>0); step++)
        {
            if(v.heroVoteWindow>0) EndStep();
            else if (v.request.kind == "InputSelectCardsFromList" && !v.request.options.Any(o=>!o.disabled && o.id=="ok"))
                Choose(v.request.options.First(o=>!o.disabled && !o.selected && o.id.StartsWith("card:")).id);
            else Choose(v.request.options.First(o=>!o.disabled && o.id is "keep" or "ok").id);
        }
        int window = v.heroVoteWindow;
        Check(window > 0 && v.seat == 2 && !Vote(1,window),"魔王无投票权");
        foreach (int seat in new[]{3,4,2,3,4,2})
        {
            Check(DuelControlPolicy.AutomaticOption(v,v.seat,DuelControlMode.Off,false)<0,"禁止自动轮转");
            Choose("ok");
            Check(v.seat==seat && v.phase=="MAIN1" && v.heroVoteWindow==window && v.heroVotes==0,"让过不能结束阶段");
        }
        var old = v.request;
        Check(Vote(2,window),"结束阶段");
        v = Wait();
        Check(v.seat==3 && v.heroVotes==2 && session.GetView(5).forge.heroVotes==2,"确认移交及旁观投影");
        Check(!session.ApplyAction(new GameAction { type=GameActionType.ConfirmChoice, playerId=2,
            sourceObjectId=old.requestId, optionId=0 }).accepted,"旧操作失效");
        Choose("card:"+v.players[2].hand[0].id);
        Check(v.heroVotes==2 && !Vote(2,window,0),"下地后保留确认并拒绝旧窗口");
        Choose("card:"+v.players[2].commanders[0].id);
        foreach(int actor in new[]{3,4,1,2})
        {
            Check(v.stackCount==1 && v.seat==actor && v.heroVoteWindow==0,"保留响应顺序 " + actor);
            Choose("ok");
        }
        Check(v.seat==3 && v.heroVotes==2,"结算后仍跳过已确认英雄");
        Choose("ok");
        Check(v.seat==4 && Vote(2,v.heroVoteWindow,0) && session.GetView(4).forge.awaitingInput,"撤销不抢优先权");
        Choose("ok");
        Check(v.seat==2 && v.heroVotes==0,"撤销后重新获得优先权");
        Choose("card:"+v.players[1].hand[0].id);
        Check(v.players[1].battlefield.Any(c=>c.land),"撤销后允许下地");
        Choose("ok");
        Choose("ok");
        Check(v.seat==4,"末位英雄");
        EndStep();
        Check(v.phase=="COMBAT_BEGIN" && v.heroVotes==0 && v.heroVoteWindow>window,"新步骤重新确认");
        Check(Vote(3,v.heroVoteWindow) && session.ApplyAction(new GameAction {
            type=GameActionType.Concede, playerId=4 }).accepted,"非当前英雄认输");
        v=Wait();
        Check(v.heroVoters==6 && v.heroVotes==4 && v.seat==2 && !Vote(4,v.heroVoteWindow),"仅存活英雄参与确认");
        Choose("ok");
        Check(v.seat==2 && v.phase=="COMBAT_BEGIN" && v.heroVotes==4,"只剩一名未确认时轮回本人");
        Check(Vote(2,v.heroVoteWindow),"存活英雄全员确认");
        v=Wait();
        Check(v.seat==1 && v.heroVotes==6,"无需等待出局英雄");
    }

    public static void VerifyLokiVoteReplay()
    {
        var config = new OnlineRoomConfig { formatId="commander", commanderEvent=OnlineRoomConfig.Loki,
            firstPlayerSeat=4, startingLife=60, bestOf=1 };
        var decks = Enumerable.Range(1,4).Select(_ => new DeckDefinition { format="commander",
            commanders={Entry("CHK/19",1)}, cards={Entry("10E/364",99)} }).ToArray();
        using var session = new OnlineMatchSession(null,decks,819,config,"sa-votes",1);
        var clock = Stopwatch.StartNew();
        for(int step=0;step<100;step++)
        {
            while(!session.Poll() && session.Failure==null && clock.ElapsedMilliseconds<30000) Thread.Sleep(1);
            if(session.Failure!=null || clock.ElapsedMilliseconds>=30000)
                throw new InvalidOperationException(session.Failure??"洛基投票超时");
            var views=Enumerable.Range(1,4).Select(i=>session.GetView(i).forge).ToArray();
            var actor=views.Single(b=>b.awaitingInput);
            var r=actor.request;
            if(actor.heroVoteWindow>0)
            {
                int voter=views.First(b=>b.seat!=r.seat && b.seat!=actor.lokiSeat && (actor.heroVoters & (1<<(b.seat-1)))!=0).seat;
                bool Vote(int id,int window,int value) => session.ApplyAction(new GameAction {
                    type=GameActionType.SetHeroStepVote,playerId=id,sourceObjectId=window,value=value
                }).accepted;
                int w=actor.heroVoteWindow, mark=1<<(voter-1);
                if(Vote(actor.lokiSeat,w,1) || Vote(voter,w+1,1) || !Vote(voter,w,1) ||
                    views.Any(b=>session.GetView(b.seat).forge.heroVotes!=mark) || session.GetView(5).forge.heroVotes!=mark ||
                    !Vote(voter,w,0) || views.Any(b=>session.GetView(b.seat).forge.heroVotes!=0) || session.GetView(5).forge.heroVotes!=0)
                    throw new InvalidOperationException("英雄投票、撤销或旁观投影错误");
                using var recording=session.CompleteReplay(new[]{"A","B","C","D"},1,1,0,"投票回归");
                var replay=ReplayRepository.Decode(recording.Encode());
                try
                {
                    bool Marked(int offset,int votes)=>replay.Frame(replay.FrameCount-offset).views
                        .All(b=>b.heroVoteWindow==w && b.heroVotes==votes && b.awaitingInput==(b.seat==r.seat));
                    if(replay.FrameCount<3 || !Marked(3,0) || !Marked(2,mark) || !Marked(1,0))
                        throw new InvalidOperationException("录像缺少独立的投票和撤销画面");
                }
                finally { replay.ReleaseCache(); }
                return;
            }
            var options=r.options.Where(o=>!o.disabled).ToArray();
            var pick=options.FirstOrDefault(o=>o.id is "keep" or "ok" or "confirm" or "confirm-cards" or "yes")
                ?? options.FirstOrDefault(o=>!o.selected && o.label?.Contains("壮丽幻象")==true)
                ?? options.First(o=>!o.selected);
            SubmitChoice(session,r,pick.id);
        }
        throw new InvalidOperationException("没有英雄投票窗口");
    }

    public static void VerifyCommanderModes()
    {
        foreach (int seats in new[] { 4, 2 })
        {
            string format = seats == 4 ? "commander" : "duelcommander";
            var config = new OnlineRoomConfig { formatId = format, firstPlayerSeat = seats, startingLife = seats * 10 };
            var decks = Enumerable.Range(1, seats).Select(_ =>
            {
                var deck = new DeckDefinition { format = format };
                deck.commanders.Add(Entry("CHK/19", 1));
                deck.cards.Add(Entry("10E/364", 98));
                deck.cards.Add(Entry("40K/270", 1));
                return deck;
            }).ToArray();
            void Check(bool ok, string error)
            {
                if (!ok) throw new InvalidOperationException(format + " " + error);
            }
            bool Eligible() => seats == 4 ? OnlineMatchService.CanUseSaCommander(config, decks) :
                OnlineMatchService.CanStartSaDuel(config, decks[0], decks[1], null, null);
            Check(Eligible(), "合法主将未接入");
            var last = decks[seats - 1];
            last.commanders[0] = Entry("XXX/1", 1);
            Check(!Eligible(), "末席无效主将未被拒绝");
            last.commanders[0] = Entry("CHK/19", 1);
            last.cards[0].count--;
            Check(!Eligible(), "接受了少一张的牌组");
            last.cards[0].count++;
            config.commanderEvent = OnlineRoomConfig.Loki;
            Check(!Eligible(), "洛基活动不能使用常规指挥官起始生命");
            config.startingLife = 60;
            Check(Eligible() == (seats == 4), "洛基活动仅限四人六十血");
            config.startingLife = seats * 10;
            config.commanderEvent = null;
            config.skipDeckCheck = true;
            Check(Eligible(), "练习模式的主将设置与引擎能力不一致");
            config.skipDeckCheck = false;
            using var session = new OnlineMatchSession(null, decks, 819, config, "sa-command", 1,
                aiSeats: Enumerable.Range(1, seats - 1).ToArray());
            var clock = Stopwatch.StartNew();
            bool played = false, cast = false, resolved = false, redrawn = false, bottomed = false;
            for (int step = 0; step < 60; step++)
            {
                while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000)
                    Thread.Sleep(1);
                Check(session.Failure == null && clock.ElapsedMilliseconds < 20000, session.Failure ?? "等待超时");
                var view = session.GetView(seats).forge;
                var actor = view.players[seats - 1];
                Check(view.players.Length == seats && view.awaitingInput && view.request.seat == seats, "席位错误");
                Check(view.players.Take(seats - 1).All(p => !(p.hand?.Length > 0)), "泄露对手手牌");
                var spectator = session.GetView(seats + 1).forge;
                Check(spectator.request == null && spectator.players.All(p => !(p.hand?.Length > 0)), "观战泄露");
                if (step == 0) Check(view.players.All(p => p.life == config.startingLife &&
                    p.commanders.Single().printingKey == "CHK/19"), "主将或生命不符");
                var r = view.request;
                string choice = r.kind == "InputMulligan" ? "keep" : "ok";
                if (!redrawn && r.kind == "InputMulligan")
                {
                    choice = "again";
                    redrawn = true;
                }
                if (r.kind == "InputLondonMulligan")
                {
                    Check(seats == 2 && r.remainingCount + r.selectedCount == 1, "调度应置底一张");
                    if (r.remainingCount > 0) choice = r.options.First(o => o.id.StartsWith("card:")).id;
                    else bottomed = true;
                }
                if (cast && actor.battlefield.Any(c => c.commander))
                {
                    Check(actor.commanderCastCounts.Single() == 1 && actor.commanders.Length == 0, "主将税计数错误");
                    Check(spectator.players[seats - 1].battlefield.Any(c => c.commander), "观战缺少主将");
                    resolved = true;
                    break;
                }
                if (view.phase == "MAIN1" && r.kind == "InputPassPriority" && view.stackCount == 0)
                {
                    if (!played)
                    {
                        Check(redrawn && bottomed == (seats == 2) && actor.hand.Length == (seats == 4 ? 8 : 6),
                            "免费调度或先手抓牌错误");
                        choice = "card:" + actor.hand.First(c => c.printingKey == "10E/364").id;
                        played = true;
                    }
                    else if (!cast) { choice = "card:" + actor.commanders.Single().id; cast = true; }
                }
                SubmitChoice(session, r, choice);
            }
            Check(resolved, "主将未结算");
        }
    }

    // Deterministic packs, real AI picks and suggested decks. Unsupported cards must
    // stay in the pool, including those the builder left in the sideboard.
    public static string VerifyGeneratedLimitedPools(string reportPath = null, string sampleDeckPath = null, int opponentSeat = 4,
        bool rochesterSample = false, string classicSampleDirectory = null, string[] draftPrintings = null)
    {
        if (opponentSeat < 2 || opponentSeat > (rochesterSample ? 5 : 4)) throw new ArgumentOutOfRangeException(nameof(opponentSeat));
        var known = System.IO.File.ReadLines(System.IO.Path.Combine(
            System.IO.Path.GetDirectoryName(OnlineMatchService.SaWorkerPath), "printings.tsv"))
            .Skip(1).Select(row => row.Split('\t')[0]).ToHashSet();
        var result = new System.Collections.Generic.List<string>();
        var gaps = new System.Collections.Generic.List<string> { "mode\tseats\tseat\tzone\tprinting\tcopies" };
        var sets = new[] { "M12", "M13", "M14" };
        void Validate(string format, string[] products, int seats, bool doublePick = false)
        {
            var rng = new Random(819);
            bool draft = LimitedDraft.IsDraft(format);
            SealedPool[] pools;
            if (draft)
            {
                var pod = new LimitedDraft(format, products, doublePick, false, rng, seats);
                if (pod.Seats != seats) throw new InvalidOperationException("抓牌人数错误 " + format);
                pod.SetParticipants(new[] { 0 });
                for (int i = 0; i < 100 && !pod.Finished; i++)
                {
                    var hand = pod.View(0);
                    var choice = new DraftChoice { id = hand.id, revision = hand.revision,
                        slots = Enumerable.Range(0, hand.required).ToArray() };
                    if (hand.waiting || hand.required < 1 || !pod.Pick(0, choice) || pod.Pick(0, choice))
                        throw new InvalidOperationException("抓牌或重复提交检查失败 " + format);
                }
                pools = Enumerable.Range(0, seats).Select(pod.Pool).ToArray();
            }
            else
            {
                pools = Enumerable.Range(0, seats).Select(_ => new SealedPool { format = format,
                    boosterSets = products, opened = products.SelectMany(s => SealedPool.DrawPack(s, rng)).ToArray() }).ToArray();
            }
            var config = new OnlineRoomConfig { formatId = format, sealedBoosters = products,
                startingLife = 20, bestOf = 1, firstPlayerSeat = 1, draftDoublePick = doublePick, draftSeats = seats,
                minimumMainDeckSize = SealedPool.Minimum, maximumSideboardSize = OnlineMessageGuard.MaxDeckCards };
            var decks = pools.Select(pool => pool.Suggest()).ToArray();
            void WriteSample(string path, int firstSeat, int secondSeat)
            {
                // Keep the exact sample including sideboards for an offline worker replay.
                var sample = new System.Collections.Generic.List<string>();
                foreach (int seat in new[] { firstSeat, secondSeat })
                {
                    foreach (var c in decks[seat].cards) sample.Add($"{seat+1} main {c.PrintingKey} {c.count}");
                    foreach (var c in decks[seat].sideboard) sample.Add($"{seat+1} side {c.PrintingKey} {c.count}");
                }
                System.IO.File.WriteAllLines(path, sample);
            }
            bool export = (rochesterSample ? format == LimitedDraft.Rochester : doublePick) && !string.IsNullOrEmpty(sampleDeckPath);
            if (export) WriteSample(sampleDeckPath, 0, opponentSeat - 1);
            bool classic = !string.IsNullOrEmpty(classicSampleDirectory) && !doublePick && (format == "draft" || format == "sealed");
            for (int i = 0; i < seats; i++)
            {
                void Collect(string zone, System.Collections.Generic.IEnumerable<DeckEntry> entries)
                {
                    foreach (var e in entries.Where(e => !known.Contains(e.PrintingKey)))
                        gaps.Add(string.Join("\t", doublePick ? "pick2" : format, seats, i + 1, zone, e.PrintingKey, e.count));
                }
                Collect("main", decks[i].cards);
                Collect("side", decks[i].sideboard);
                if (!pools[i].HasValidPackList()) throw new InvalidOperationException("无效牌池 " + format);
                if (!pools[i].Accepts(decks[i], out string error)) throw new InvalidOperationException(format + error);
            }
            bool Covered(DeckDefinition d) => d.cards.Concat(d.sideboard).All(e => known.Contains(e.PrintingKey));
            int eligible = 0;
            for (int i = 1; i < seats; i++)
            {
                bool route = OnlineMatchService.CanStartSaDuel(config, decks[0], decks[i], pools[0], pools[i]);
                if (route != (Covered(decks[0]) && Covered(decks[i])))
                    throw new InvalidOperationException("引擎分配错误 " + format);
                if (route)
                {
                    eligible++;
                    VerifyLimitedOpening(config, decks[0], decks[i]);
                }
            }
            if (classic || (rochesterSample && format == LimitedDraft.Rochester))
            {
                int allPairs = eligible;
                for (int i = 1; i < seats; i++)
                for (int j = i + 1; j < seats; j++)
                {
                    bool route = OnlineMatchService.CanStartSaDuel(config, decks[i], decks[j], pools[i], pools[j]);
                    if (route != (Covered(decks[i]) && Covered(decks[j])))
                        throw new InvalidOperationException($"{format} 席位 {i + 1} 和 {j + 1} 的引擎分配错误");
                    if (!route) continue;
                    VerifyLimitedOpening(config, decks[i], decks[j]);
                    allPairs++;
                }
                result.Add($"{format}-pairs {allPairs}/{seats * (seats - 1) / 2}");
                if (classic)
                {
                    void ExportPairs(string folder)
                    {
                        System.IO.Directory.CreateDirectory(folder);
                        for (int i = 0; i < seats; i++)
                        for (int j = i + 1; j < seats; j++)
                            WriteSample(System.IO.Path.Combine(folder, $"{format}-{i+1}-{j+1}.txt"), i, j);
                    }
                    ExportPairs(classicSampleDirectory);
                    if (format == "draft" && draftPrintings != null)
                    {
                        // Exercise the newly supported sideboard cards without changing the drafted pools.
                        int swaps = 0;
                        for (int i = 0; i < seats; i++)
                        {
                            var deck = decks[i];
                            for (int j = 0; j < deck.sideboard.Count; j++)
                            {
                                if (!draftPrintings.Contains(deck.sideboard[j].PrintingKey)) continue;
                                int replace = deck.cards.FindIndex(c => c.count == 1 && !draftPrintings.Contains(c.PrintingKey));
                                if (replace < 0 || deck.sideboard[j].count != 1)
                                    throw new InvalidOperationException($"第 {i + 1} 席须重新选择换备样本");
                                (deck.cards[replace], deck.sideboard[j]) = (deck.sideboard[j], deck.cards[replace]);
                                swaps++;
                            }
                            if (!pools[i].Accepts(deck, out string error)) throw new InvalidOperationException(error);
                            if (i == 0) continue;
                            bool route = OnlineMatchService.CanStartSaDuel(config, decks[0], deck, pools[0], pools[i]);
                            if (route != (Covered(decks[0]) && Covered(deck))) throw new InvalidOperationException("换备后引擎分配错误");
                            if (route) VerifyLimitedOpening(config, decks[0], deck);
                        }
                        ExportPairs(System.IO.Path.Combine(classicSampleDirectory, "reserve"));
                        result.Add($"换备 {swaps}");
                    }
                }
            }
            if (export &&
                OnlineMatchService.CanStartSaDuel(config, decks[0], decks[opponentSeat - 1], pools[0], pools[opponentSeat - 1]))
            {
                // Fixed swaps for seed 819 keep the original pool and deck size.
                void Swap(int seat, string mainKey, string reserveKey)
                {
                    var d = decks[seat];
                    int mainIndex = d.cards.FindIndex(c => c.PrintingKey == mainKey && c.count == 1);
                    int reserveIndex = d.sideboard.FindIndex(c => c.PrintingKey == reserveKey && c.count == 1);
                    if (mainIndex < 0 || reserveIndex < 0)
                        throw new InvalidOperationException("实抽样本已变化，请复核换备测试");
                    (d.cards[mainIndex], d.sideboard[reserveIndex]) = (d.sideboard[reserveIndex], d.cards[mainIndex]);
                }
                if (!rochesterSample && opponentSeat != 2) Swap(0, "M12/223", "M12/140");
                int opponent = opponentSeat - 1;
                if (rochesterSample && opponentSeat == 3)
                {
                    Swap(opponent, "M13/144", "M13/211");
                    Swap(opponent, "M13/79", "M13/48");
                    Swap(opponent, "M14/43", "M14/24");
                    Swap(opponent, "M14/131", "M14/46");
                    Swap(opponent, "M12/48", "M14/139");
                }
                else if (rochesterSample && opponentSeat == 4)
                {
                    Swap(opponent, "M12/194", "M13/37");
                    Swap(opponent, "M13/198", "M14/178");
                    Swap(opponent, "M12/189", "M14/170");
                }
                else if (rochesterSample && opponentSeat == 5)
                {
                    Swap(opponent, "M13/94", "M14/120");
                    Swap(opponent, "M14/87", "M14/10");
                    Swap(opponent, "M12/87", "M14/118");
                    Swap(opponent, "M12/181", "M14/85");
                }
                else if (rochesterSample)
                {
                    Swap(0, "M12/130", "M13/55");
                    Swap(0, "M12/96", "M14/234");
                    Swap(1, "M12/75", "M14/62");
                    Swap(1, "M14/6", "M14/12");
                    Swap(1, "M12/49", "M14/60");
                    Swap(1, "M13/19", "M14/68");
                }
                else if (opponentSeat == 2)
                {
                    Swap(1, "M12/89", "M12/120");
                }
                else if (opponentSeat == 4)
                {
                    Swap(3, "M12/30", "M12/1");
                    Swap(3, "M12/31", "M12/36");
                }
                else
                {
                    // Put all five newly covered reserve cards in the main deck.
                    Swap(2, "M12/117", "M12/107");
                    Swap(2, "M12/167", "M12/164");
                    Swap(2, "M12/87", "M12/114");
                    Swap(2, "M12/220", "M12/204");
                    Swap(2, "M12/103", "M12/112");
                }
                if (!OnlineMatchService.CanStartSaDuel(config, decks[0], decks[opponent], pools[0], pools[opponent]))
                    throw new InvalidOperationException("实抽换备后引擎分配错误");
                VerifyLimitedOpening(config, decks[0], decks[opponent]);
                WriteSample(System.IO.Path.Combine(System.IO.Path.GetDirectoryName(sampleDeckPath) ?? "",
                    "side-" + System.IO.Path.GetFileName(sampleDeckPath)), 0, opponent);
            }
            var missing = pools.SelectMany(p => p.opened).Distinct().Count(k => !known.Contains(k));
            result.Add($"{(doublePick ? "pick2" : format)} {eligible}/{seats-1} 缺{missing}");
        }
        Validate("sealed", sets.Concat(sets).ToArray(), 2);
        Validate("draft", sets, 8);
        Validate("draft", new[] { "M12" }, 4, true);
        Validate("cube", new[] { LimitedDraft.CubeName }, 8);
        Validate(LimitedDraft.Rochester, sets, 5);
        Validate(LimitedDraft.RochesterCube, new[] { LimitedDraft.CubeName }, 2);
        Validate(LimitedDraft.Omniscience, new[] { "M12" }, 8);
        if (!string.IsNullOrEmpty(reportPath)) System.IO.File.WriteAllLines(reportPath, gaps);
        return string.Join(" / ", result);
    }

    // Expected sets are from the original inspector, compared as sets because
    // the catalog enumeration order is independent of the registration order.
    public static async System.Threading.Tasks.Task VerifyDeckInspections()
    {
        await DeckEditorRules.LoadAsync();
        async System.Threading.Tasks.Task Leader(string leaders, string land, int mask, string problem = "",
            string colors = "", string duplicate = null, string companion = null, string format = "commander", string exception = null)
        {
            var d = new DeckDefinition { format = format, commanderColors = colors };
            foreach (string leader in leaders.Split(',')) d.commanders.Add(Entry(leader, 1));
            if (duplicate != null) d.cards.Add(Entry(duplicate, 2));
            if (exception != null) d.cards.Add(Entry(exception, 1));
            d.cards.Add(Entry(land, 100 - d.commanders.Count - d.cards.Sum(e => e.count)));
            if (companion != null)
            {
                d.sideboard.Add(Entry(companion, 1));
                d.companion = DeckCompanion.Copy(d.sideboard[0]);
            }
            var result = await DeckCommanderInspector.Inspect(d);
            if (!result.native || result.error != null || result.identity != mask || result.problem != problem ||
                (problem != "commander" && d.commanders.Any(e => !result.legal.Contains(e.PrintingKey))))
                throw new InvalidOperationException($"主将组牌检查失败 {leaders} {land} {companion} {result.problem} {result.error}");
        }
        var database = CardDatabaseRepository.LoadAll();
        var catalog = database.Where(c => !c.customContent && !c.printingAmbiguous).ToArray();
        var missing = catalog.FirstOrDefault(c => DeckEditorRules.Get(c) == null);
        if (catalog.Length < 99220 || missing != null)
            throw new InvalidOperationException($"组牌规则表不全 {catalog.Length} {missing?.PrintingKey} {missing?.cardName}");
        var preview = new DeckDefinition { format = "commander" };
        var thrasios = DeckRepository.ResolveCard(Entry("C16/46",1),database);
        var tymna = DeckRepository.ResolveCard(Entry("C16/48",1),database);
        var pending = DeckCommanderInspector.Inspect(preview, thrasios);
        preview.commanders.Add(Entry("C16/46",1));
        var first = await pending;
        var partner = await DeckCommanderInspector.Inspect(preview, tymna);
        if (!first.native || first.problem!="missing" || first.identity!=0 || !first.legal.Contains("C16/46") ||
            !partner.native || partner.problem!="size" || partner.identity!=18 || !partner.partners.Contains("C16/48"))
            throw new InvalidOperationException("编辑过程中候选主将影响了实际牌组或搭档不匹配");
        preview.cards.Add(Entry("10E/380", 99));
        var full = await DeckCommanderInspector.Inspect(preview, tymna);
        if (full.problem!="" || full.identity!=18 || !full.partners.Contains("C16/48"))
            throw new InvalidOperationException("候选搭档计入了牌组");
        preview.sideboard.Add(Entry("10E/380", 1));
        if ((await DeckCommanderInspector.Inspect(preview)).problem!="sideboard")
            throw new InvalidOperationException("主将模式备牌校验缺失");
        preview.sideboard.Clear();
        preview.cards[0] = Entry("MTGBU/999999", 99);
        if ((await DeckCommanderInspector.Inspect(preview)).error==null)
            throw new InvalidOperationException("未知印刷版本不能通过组牌检查");
        await Leader("C16/46,C16/48", "10E/380", 23);
        await Leader("MTGBU/2", "10E/380", 20);
        await Leader("MTGBU/12", "10E/364", 27);
        await Leader("MBC/12", "10E/368", 2, exception: "MTGBU/3");
        await Leader("CMM/1", "10E/380", 0, "commander-color");
        await Leader("CHK/19", "10E/364", 1);
        await Leader("CHK/19", "10E/368", 1, "identity");
        await Leader("DCI/61", "10E/364", 0, "commander");
        await Leader("CHK/19,A25/36", "10E/364", 1, "partners");
        await Leader("NEC/32,CMR/197", "10E/364", 9);
        await Leader("CHK/19", "10E/364", 1, "copies", duplicate: "DCI/61");
        await Leader("CMM/1", "10E/380", 16, colors: "G");
        await Leader("CMM/1", "10E/380", 0, "commander-color");
        await Leader("CMM/1", "10E/380", 1, "identity", "W");
        await Leader("CHK/19", "10E/364", 1, format: "duelcommander");
        await Leader("V14/4", "10E/380", 31, companion: "IKO/222");
        await Leader("CHK/19", "10E/364", 1, "identity", companion: "IKO/222");
        await Leader("LCI/299", "10E/364", 5, companion: "IKO/226");
        await Leader("IKO/222", "10E/380", 31, "copies", companion: "IKO/222");

        await Leader("CLB/212", "10E/380", 16, "commander");
        await Leader("CLB/2,CLB/212", "10E/380", 17);
        await Leader("CLB/212,CLB/2", "10E/380", 17);
        await Leader("CHK/19,CLB/212", "10E/380", 17, "partners");
        await Leader("CLB/1", "10E/364", 1, colors: "W");
        await Leader("C18/37", "10E/364", 7);
        await Leader("ACR/68", "OGW/183", 0);
        await Leader("MBC/34", "10E/380", 24);
        await Leader("MBC/26", "10E/376", 8, exception: "M10/46");
        await Leader("MBC/26", "10E/376", 8, "identity", exception: "10E/268");
        await Leader("MBC/31", "10E/380", 16, exception: "M10/73");
        await Leader("MBC/12", "10E/380", 2);
        await Leader("MBC/59", "OGW/183", 0, exception: "AFR/1");
        await Leader("MBC/60", "10E/372", 4, exception: "ONE/157");
        await Leader("M10/58", "10E/368", 2, "commander");
        await Leader("M10/58", "10E/368", 2, format: "brawl");
        await Leader("NEC/32,CMR/197", "10E/364", 9, "invalid", format: "brawl");
        await Leader("CMM/1057", "10E/364", 0, format: "brawl");
        await Leader("CMM/1057", "10E/364", 0, "identity", format: "brawl", exception: "10E/380");
        await Leader("CMM/1057", "10E/364", 0, "identity", format: "brawl", exception: "2ED/162");
        await Leader("CHK/19", "10E/364", 1, "identity", format: "brawl", exception: "10E/368");

        int[] companions = { 221, 222, 224, 225, 226, 227, 228, 231, 232, 233 };
        var shortDeck = companions.Where(n => n != 232).ToArray();
        async System.Threading.Tasks.Task Check(string format, int lands, int[] expected, params DeckEntry[] others)
        {
            var d = new DeckDefinition { format = "none" };
            d.cards.Add(Entry("10E/364", lands));
            d.cards.AddRange(others);
            if (format == "commander") d.commanders.Add(Entry("CHK/19", 1));
            foreach (int n in companions) d.sideboard.Add(Entry("IKO/" + n, 1));
            var result = await DeckCompanionInspector.Inspect(d, format);
            if (!result.native || result.error != null || result.legal.Length != expected.Length ||
                expected.Any(n => !result.legal.Contains("IKO/" + n)))
                throw new InvalidOperationException($"行侣组牌检查失败 {format} {lands} {result.error}");
        }
        await Check("none", 60, shortDeck);
        await Check("none", 58, new[] { 222, 226, 227, 228 }, Entry("CHK/19", 1), Entry("2ED/270", 1));
        await Check("none", 58, new[] { 221, 222, 226, 231 }, Entry("DCI/61", 2));
        await Check("none", 58, new[] { 222, 226, 227, 231 }, Entry("DCI/61", 1), Entry("CHK/19", 1));
        await Check("commander", 99, new[] { 222, 226, 227, 228, 231 });
        await Check("none", 79, shortDeck);
        await Check("none", 80, companions);
        await Check("sealed", 59, shortDeck);
        await Check("sealed", 60, companions);
        await Check("draft", 60, companions);
        await Check("none", 59, new[] { 221, 222, 225, 227, 231, 233 }, Entry("MTGBU/2", 1));
        await Check("none", 59, new[] { 222, 224, 225, 227, 228, 231 }, Entry("MTGBU/12", 1));
        await Check("none", 59, new[] { 224, 225, 227, 228, 231 }, Entry("MTGBU/18", 1));
    }

    public static void VerifySavedOrder()
    {
        var order = new[] { "10E/380", "10E/381", "10E/380", "10E/381", "10E/380", "10E/381", "10E/380" };
        var deck = new DeckDefinition { format = "none", cards = { Entry("10E/380",30), Entry("10E/381",30) } };
        deck.mainOrder.AddRange(order);
        deck.mainOrder.AddRange(Enumerable.Repeat("10E/381",27));
        deck.mainOrder.AddRange(Enumerable.Repeat("10E/380",26));
        var config = new OnlineRoomConfig { formatId = "none", noShuffle = true, firstPlayerSeat = 1,
            startingLife = 20, bestOf = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, deck, deck))
            throw new InvalidOperationException("不洗牌训练局没有走 SA");
        using var session = new OnlineMatchSession(null, new[] {deck,deck}, 819, config, "sa-order", 1,
            localPractice:true);
        var clock = Stopwatch.StartNew();
        while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 30000) Thread.Sleep(1);
        if (session.Failure != null || clock.ElapsedMilliseconds >= 30000)
            throw new InvalidOperationException(session.Failure ?? "不洗牌训练局超时");
        for (int seat=1; seat<=3; seat++)
        {
            var view = session.GetView(seat).forge;
            foreach (var player in view.players)
            {
                if (player.seat == seat ? !player.hand.Select(c => c.printingKey).SequenceEqual(order) : player.hand.Length != 0)
                    throw new InvalidOperationException($"训练局手牌顺序或可见性错误 {seat}/{player.seat}");
            }
        }
    }

    public static void VerifyDraftEmblem()
    {
        const string format = LimitedDraft.Omniscience;
        var config = new OnlineRoomConfig { formatId = format, firstPlayerSeat = 1, startingLife = 20,
            bestOf = 1, minimumMainDeckSize = SealedPool.Minimum, maximumSideboardSize = OnlineMessageGuard.MaxDeckCards,
            draftSeats = 8, sealedBoosters = new[] { "SOI" } };
        var deck = new DeckDefinition { format = format };
        deck.cards.Add(Entry("SOI/44", 40)); // Deterministic Inspector, then investigate and sacrifice.
        if (!OnlineMatchService.CanUseSaDuel(config, deck, deck))
            throw new InvalidOperationException("全知全能轮抓未接入 SA");
        using var session = new OnlineMatchSession(null, new[] { deck, deck }, 819, config, "sa-omni", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        int stage = 0;
        for (int step = 0; step < 45; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000) Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 20000)
                throw new InvalidOperationException(session.Failure ?? "全知全能轮抓对局超时");
            var view = session.GetView(1).forge;
            var other = session.GetView(2).forge;
            var spectator = session.GetView(3).forge;
            if (view.players[1].hand?.Length > 0 || other.players[0].hand?.Length > 0 ||
                spectator.request != null || spectator.players.Any(p => p.hand?.Length > 0))
                throw new InvalidOperationException("全知全能轮抓泄露手牌或操作");
            var r = view.request ?? other.request ?? throw new InvalidOperationException("缺少轮抓对局请求");
            var own = view.players[0];
            string emblem = "card:" + own.emblems.Single(c => c.emblem && c.name == "全知全能徽记").id;
            string pick = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.seat == 1 && view.phase == "MAIN1" && view.stackCount == 0)
            {
                switch (stage++)
                {
                    case 0:
                        if (own.hand.Length != 3) throw new InvalidOperationException("全知全能起手错误");
                        pick = emblem;
                        break;
                    case 1:
                        if (!own.manaPool.SequenceEqual(new[] {1,1,1,1,1,0}) || r.options.Any(o => o.id == emblem))
                            throw new InvalidOperationException("徽记产费或本回合次数错误");
                        pick = "undo-mana";
                        break;
                    case 2:
                        if (own.manaPool.Sum() != 0 || !r.options.Any(o => o.id == emblem))
                            throw new InvalidOperationException("撤回没有恢复徽记");
                        pick = "card:" + own.hand[0].id;
                        break;
                    case 3:
                        pick = r.options.Single(o => o.faceKind == "alternative" && o.label.Contains("全知全能徽记")).id;
                        break;
                    case 4:
                        if (own.manaPool.Sum() != 0 || own.hand.Length != 2 || !r.options.Any(o => o.id == emblem))
                            throw new InvalidOperationException("免费施放错误消耗徽记");
                        pick = "card:" + own.battlefield.Single(c => c.token).id;
                        break;
                    case 5:
                        if (own.hand.Length != 3 || own.battlefield.Length != 1 || own.manaPool.Sum() != 3 ||
                            r.options.Any(o => o.id == emblem || o.id == "undo-mana"))
                            throw new InvalidOperationException("线索自动付费或结算错误");
                        return;
                }
            }
            SubmitChoice(session, r, pick);
        }
        throw new InvalidOperationException("全知全能轮抓未完成线索结算");
    }

    public static void VerifyLimitedModes()
    {
        VerifyDraftRegistration();
        VerifyDraftExiles();
        VerifyLimitedPools();
        VerifyDraftEmblem();
        VerifyMixedLimitedDeck();
        VerifySeries(true);
        VerifyGeneratedLimitedPools();
    }

    // Exercise real JsonUtility round trips and the same engine selection used by a pod.
    public static string VerifyDraftExiles()
    {
        foreach (var (key, reserve) in new[] { ("CN2/27", "M12/50"), ("CN2/62", "SOM/174") })
        {
            var pool = new SealedPool {
                format="draft", boosterSets=new[]{"CN2","M12","SOM"}, draftSeats=8, draftRoundSizes=new[]{4,4,4},
                opened=Enumerable.Repeat(key,11).Append(reserve).ToArray(), draftSetup=new DraftRegistration { seat=3 }
            };
            var config = new OnlineRoomConfig {formatId="draft",firstPlayerSeat=1,startingLife=20,bestOf=1,
                minimumMainDeckSize=40,maximumSideboardSize=OnlineMessageGuard.MaxDeckCards,
                sealedBoosters=pool.boosterSets,draftSeats=8};
            var other = UnityEngine.JsonUtility.FromJson<SealedPool>(UnityEngine.JsonUtility.ToJson(pool));
            other.draftSetup.seat=7;
            var decks=new[]{pool,other}.Select(p=>p.Build(p.opened.Take(11).Concat(Enumerable.Repeat(p.BasicLands()[0],29)))).ToArray();
            if (!OnlineMatchService.CanStartSaDuel(config,decks[0],decks[1],pool,other))
                throw new InvalidOperationException("未进入 SA "+key);
            using var session = new OnlineMatchSession(null,decks,819,config,"sa-reserve",1,
                aiSeats:Array.Empty<int>());
            var clock=Stopwatch.StartNew();
            var selected=new bool[2];
            for (int step=0; ; step++) {
                while (!session.Poll() && session.Failure==null && clock.ElapsedMilliseconds<20000) Thread.Sleep(1);
                if (session.Failure!=null || step>32 || clock.ElapsedMilliseconds>=20000)
                    throw new InvalidOperationException(session.Failure ?? "开局放逐超时 "+key);
                var views=new[]{session.GetView(1).forge,session.GetView(2).forge};
                if (views[0].phase=="MAIN1") {
                    for (int i=0;i<2;i++) {
                        var player=views[i].players[i];
                        if (!selected[i] || player.exileCount!=1 || player.exileCards.Single().printingKey!=reserve ||
                            player.sideboardCards?.Length>0 || views[1-i].players[i].sideboardCards?.Length>0)
                            throw new InvalidOperationException($"放逐结果错误 {key} {i} count={player.exileCount} reserve={player.sideboardCards?.Length}");
                    }
                    break;
                }
                var r=views.Single(x=>x.awaitingInput).request;
                string choice=r.kind=="InputMulligan" ? "keep" : "ok";
                if (r.kind=="InputSelectCardsFromList" && r.selectedCount>0) choice="confirm-cards";
                else if (r.kind=="InputSelectCardsFromList") {
                    choice=r.options.Single(o=>o.id.StartsWith("card:")).id;
                    selected[r.seat-1]=true;
                }
                SubmitChoice(session,r,choice);
            }
        }
        return "PASS CN2/27 and CN2/62 private sideboard choices";
    }

    public static string VerifyDraftRegistration()
    {
        foreach (bool fallback in new[] {false,true}) {
            var pool = new SealedPool {
                format="draft", boosterSets=new[]{"CN2","CNS","CN2"}, draftSeats=8, draftRoundSizes=new[]{4,4,4},
                opened=new[]{"CN2/59","CNS/63","CNS/60","CN2/60","CN2/56","CN2/14","CN2/20","CN2/32",
                    "CNS/53",fallback ? "CNS/58" : "CNS/55","CNS/59","CNS/61"},
                draftSetup=new DraftRegistration { seat=1, notes=new[]{
                    new DraftNote {name="Lurking Automaton",numbers=new[]{7}},
                    new DraftNote {name="Animus of Predation",removed=new[]{"10E/39"}}
                }}
            };
            var config = new OnlineRoomConfig {formatId="draft",firstPlayerSeat=1,startingLife=20,bestOf=1,
                minimumMainDeckSize=40,maximumSideboardSize=OnlineMessageGuard.MaxDeckCards,
                sealedBoosters=pool.boosterSets,draftSeats=8};
            var other = UnityEngine.JsonUtility.FromJson<SealedPool>(UnityEngine.JsonUtility.ToJson(pool));
            other.draftSetup.seat=7;
            var decks=new[]{pool,other}.Select(p=>{
                var deck=p.Build(new[]{"CN2/59"}.Concat(Enumerable.Repeat(p.BasicLands()[3],39)));
                deck.draftSetup.chimera=new[]{"CNS/63","CNS/60","CN2/60"};
                return UnityEngine.JsonUtility.FromJson<DeckDefinition>(UnityEngine.JsonUtility.ToJson(deck));
            }).ToArray();
            bool route=OnlineMatchService.CanStartSaDuel(config,decks[0],decks[1],pool,other);
            if (!route) throw new InvalidOperationException("轮抓记录未进入 SA");
            VerifyLimitedOpening(config,decks[0],decks[1]);
        }
        return "PASS draft registration and private zones";
    }

    private static void VerifyLimitedOpening(OnlineRoomConfig config, DeckDefinition deck, DeckDefinition opponent = null)
    {
        var decks = new[] { deck, opponent ?? deck };
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-pool", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
            Thread.Sleep(1);
        if (session.Failure != null || !session.Ready)
            throw new InvalidOperationException(session.Failure ?? "限制赛开局超时");
        for (int i = 0; i < 2; i++)
        {
            var view = session.GetView(i + 1).forge;
            var own = view.players[i];
            int exiled = decks[i].draftSetup?.chimera?.Length ?? 0;
            bool omni = config.formatId == LimitedDraft.Omniscience;
            if (view.formatId != config.formatId || own.hand.Length != (omni ? 3 : 7) ||
                (omni && view.players.Any(p => p.emblems?.Count(c => c.emblem && c.name == "全知全能徽记") != 1)) ||
                own.sideboardCards.Length != decks[i].sideboard.Sum(e => e.count) - exiled ||
                (exiled > 0 && own.exileCount != exiled) ||
                view.players[1 - i].sideboardCards?.Length > 0 ||
                view.players[1 - i].hand?.Length > 0)
                throw new InvalidOperationException("限制赛投影错误 " + config.formatId);
        }
    }

    // Keep this fixed all-supported pool separate from the random product sample.
    // Cover mixed printings in both zones, including a legal swap after registration.
    private static void VerifyMixedLimitedDeck()
    {
        int[] main = { 7, 8, 14, 15, 20, 21, 22, 26, 28, 29, 34, 38, 167, 173, 175, 177, 178, 181, 182, 190, 193, 196, 198 };
        int[] reserve = { 4, 13, 24, 31, 43, 49, 50, 70, 71, 79, 87, 89, 95, 117, 123, 141, 154, 185, 187, 194, 200, 212 };
        foreach (string format in new[] { "draft", "sealed" })
        {
            bool draft = LimitedDraft.IsDraft(format);
            var pool = new SealedPool {
                format = format, draftSeats = draft ? LimitedDraft.StandardSeats : 0,
                draftRoundSizes = draft ? new[] { 15, 15, 15 } : null,
                boosterSets = Enumerable.Repeat("M12", draft ? 1 : 6).ToArray(),
                opened = Enumerable.Repeat(main.Concat(reserve), draft ? 1 : 2)
                    .SelectMany(cards => cards).Select(n => "M12/" + n).ToArray()
            };
            var config = new OnlineRoomConfig { formatId = format, firstPlayerSeat = 1, startingLife = 20, bestOf = 1,
                minimumMainDeckSize = SealedPool.Minimum, maximumSideboardSize = OnlineMessageGuard.MaxDeckCards,
                sealedBoosters = pool.boosterSets, draftSeats = pool.draftSeats };
            var deck = new DeckDefinition { format = format };
            deck.cards.Add(Entry(pool.BasicLands()[0], 9));
            deck.cards.Add(Entry(pool.BasicLands()[4], 8));
            foreach (int n in main) deck.cards.Add(Entry("M12/" + n, 1));
            foreach (int n in reserve) deck.sideboard.Add(Entry("M12/" + n, draft ? 1 : 2));
            if (!draft) foreach (int n in main) deck.sideboard.Add(Entry("M12/" + n, 1));
            if (!OnlineMatchService.CanStartSaDuel(config, deck, deck, pool, pool))
                throw new InvalidOperationException("M12 主备牌无法进入 SA " + format);
            VerifyLimitedOpening(config, deck);
            if (!draft) continue;
            int slot = 2 + Array.IndexOf(main, 173);
            int backup = Array.IndexOf(reserve, 185);
            (deck.cards[slot], deck.sideboard[backup]) = (deck.sideboard[backup], deck.cards[slot]);
            if (!OnlineMatchService.CanStartSaDuel(config, deck, deck, pool, pool))
                throw new InvalidOperationException("换出浓雾后无法进入 SA");
            VerifyLimitedOpening(config, deck);
        }
    }

    private static void VerifyLimitedPools()
    {
        foreach (string format in new[] { "sealed", "sealed-m12", "draft", "cube", LimitedDraft.Rochester,
            LimitedDraft.RochesterCube, LimitedDraft.Omniscience })
        {
            bool draft = LimitedDraft.IsDraft(format);
            var pool = new SealedPool {
                format = format, draftSeats = !draft ? 0 : LimitedDraft.IsRochester(format) ? 5 : LimitedDraft.StandardSeats,
                draftRoundSizes = draft ? new[] { 15, 15, 15 } : null,
                boosterSets = draft ? new[] { LimitedDraft.IsCube(format) ? LimitedDraft.CubeName : "M12" }
                    : Enumerable.Repeat("M12", 6).ToArray(),
                opened = Enumerable.Repeat("M12/193", draft ? 45 : 90).ToArray()
            };
            var config = new OnlineRoomConfig { formatId = format, firstPlayerSeat = 1, startingLife = 20, bestOf = 1,
                minimumMainDeckSize = SealedPool.Minimum, maximumSideboardSize = OnlineMessageGuard.MaxDeckCards,
                sealedBoosters = pool.boosterSets, draftSeats = pool.draftSeats };
            var deck = new DeckDefinition { format = format };
            deck.cards.Add(Entry(pool.BasicLands()[4], 17));
            deck.cards.Add(Entry("M12/193", 23));
            deck.sideboard.Add(Entry("M12/193", pool.opened.Length - 23));
            bool Eligible(SealedPool other) => OnlineMatchService.CanStartSaDuel(config, deck, deck, pool, other);
            if (!Eligible(pool) || Eligible(null))
                throw new InvalidOperationException("限制赛牌池或徽记检查失败 " + format);
            VerifyLimitedOpening(config, deck);
            var other = new SealedPool { format = format, draftSeats = pool.draftSeats, opened = pool.opened,
                draftRoundSizes = pool.draftRoundSizes, boosterSets = pool.boosterSets };
            if (draft)
            {
                other.draftSeats--;
                if (Eligible(other)) throw new InvalidOperationException("轮抓席位不一致");
                other.draftSeats = pool.draftSeats;
                other.draftDoublePick = true;
                if (Eligible(other)) throw new InvalidOperationException("误用 Pick 2 牌池");
                other.draftDoublePick = false;
            }
            if (format == SealedPool.FormatId || draft)
            {
                var original = config.sealedBoosters;
                config.sealedBoosters = LimitedDraft.IsCube(format) ? new[] { LimitedDraft.CubePools[1].file } :
                    Enumerable.Repeat("M13", draft ? 1 : 6).ToArray();
                if (Eligible(other)) throw new InvalidOperationException("系列不一致 " + format);
                config.sealedBoosters = original;
            }
            config.draftPod = true;
            if (Eligible(pool)) throw new InvalidOperationException("抓牌大厅不能启动对战");
            config.draftPod = false;
            deck.sideboard[0] = Entry("M12/177", pool.opened.Length - 23);
            if (Eligible(pool)) throw new InvalidOperationException("备牌不属于原始牌池 " + format);
        }
    }

    public static void VerifyBestOfFive()
    {
        if (UnityEngine.Application.isPlaying) throw new InvalidOperationException("请先退出播放模式。");
        var series = new OnlineSeriesState();
        series.Reset(5);
        series.RecordGameResult(2);
        series.BeginGame();
        series.RecordGameResult(0);
        if (series.draws != 1 || series.nextChooserSeat != 1 || series.gameNumber != 3 || !series.betweenGames)
            throw new InvalidOperationException("BO5 平局错误地改变了先后手选择权或比分");
        series.BeginGame();
        series.RecordGameResult(2);
        if (series.finished || !series.betweenGames || series.player2Wins != 2)
            throw new InvalidOperationException("BO5 两胜提前结束");
        series.BeginGame();
        series.RecordGameResult(2);
        if (!series.finished || series.betweenGames || series.winnerSeat != 2 || series.gameNumber != 4)
            throw new InvalidOperationException("BO5 三胜未结束");
        VerifySeries(bestOf: 5);
        UnityEngine.Debug.Log("BO5 验证通过，含平局、提前结束、五局换备、先后手及各局录像。");
    }

    // Use two different Bolt printings to catch stale decks and replay identities.
    private static void VerifySeries(bool limited = false, int bestOf = 3)
    {
        const string first = "2ED/162", second = "2X2/117";
        int copies = limited ? 16 : 15;
        var pool = limited ? new SealedPool { format = "draft", boosterSets = new[] { "M12" },
            draftDoublePick = true, draftSeats = 4, draftRoundSizes = new[] { 15, 15, 15 } } : null;
        string land = limited ? pool.BasicLands()[3] : "10E/376";
        if (limited) pool.opened = Enumerable.Repeat(first, copies).Concat(Enumerable.Repeat(second, copies))
            .Concat(Enumerable.Repeat(land, 45 - 2 * copies)).ToArray();
        DeckDefinition Build(bool swapped)
        {
            var deck = new DeckDefinition { format = pool?.format ?? "none" };
            deck.cards.Add(Entry(land, limited ? 24 : 45));
            deck.cards.Add(Entry(swapped ? second : first, copies));
            deck.sideboard.Add(Entry(swapped ? first : second, copies));
            return deck;
        }
        var registered = Build(false);
        var config = new OnlineRoomConfig { bestOf = bestOf, startingLife = 3, authorizedAuxiliarySeriesPools = new DeckDefinition[2] };
        if (limited)
        {
            config.formatId = pool.format;
            config.sealedBoosters = pool.boosterSets;
            config.draftDoublePick = true;
            config.minimumMainDeckSize = SealedPool.Minimum;
            config.maximumSideboardSize = OnlineMessageGuard.MaxDeckCards;
        }
        bool Accepts(DeckDefinition deck, out string error) => limited ? pool.Accepts(deck, out error) :
            OnlineMatchService.ValidateSideboardPool(registered, deck, config, out error);
        var series = new OnlineSeriesState();
        series.Reset(config.bestOf);
        var invalid = Build(true);
        invalid.sideboard[0] = Entry("10E/380", 15);
        if (Accepts(invalid, out _))
            throw new InvalidOperationException($"BO{bestOf} 接受了注册卡池以外的牌");
        for (int game = 1; game <= bestOf; game++)
        {
            bool swap = game % 2 == 0;
            string mainKey = swap ? second : first, reserveKey = swap ? first : second;
            void Check(bool ok, string reason)
            {
                if (!ok) throw new InvalidOperationException($"SA 第{game}局 {reason}");
            }
            int leader = swap ? 2 : 1;
            Check(!series.finished && series.gameNumber == game && series.betweenGames == (game > 1), "局间状态错误");
            Check(game == 1 || series.nextChooserSeat == leader, "负方未取得先后手选择权");
            config.firstPlayerSeat = leader;
            var decks = new[] { Build(swap), Build(swap) };
            foreach (var deck in decks)
                Check(Accepts(deck, out var error), error);
            Check(OnlineMatchService.CanStartSaDuel(config, decks[0], decks[1], pool, pool), "换备后未接入");
            series.BeginGame();
            using var session = new OnlineMatchSession(null, decks, 818 + game, config, "sa-series", game,
                aiSeats: Array.Empty<int>());
            var clock = Stopwatch.StartNew();
            bool hit = false;
            while (true)
            {
                while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                    Thread.Sleep(1);
                Check(session.Failure == null && clock.ElapsedMilliseconds < 15000, session.Failure ?? "超时");
                var a = session.GetView(1);
                var b = session.GetView(2);
                foreach (var side in new[] { a.forge, b.forge })
                {
                    var own = side.players[side.seat - 1];
                    Check(side.formatId == config.formatId && side.firstPlayerSeat == leader && own.sideboardCards.Length == copies &&
                        own.sideboardCards.All(c => c.printingKey == reserveKey) &&
                        own.hand.All(c => c.land || c.printingKey == mainKey) &&
                        !(side.players[2 - side.seat].sideboardCards?.Length > 0), "先手或换备视角错误");
                }
                if (a.outcome.isFinished)
                {
                    int winner = a.outcome.winnerPlayerId;
                    Check(hit && winner == leader && b.outcome.winnerPlayerId == leader, "胜者错误");
                    using var record = session.CompleteReplay(new[] { "A", "B" }, game, bestOf, winner, "damage");
                    var replay = ReplayRepository.Decode(record.Encode());
                    try
                    {
                        Check(replay.gameNumber == game && replay.bestOf == bestOf && replay.winnerSeat == leader &&
                            replay.FrameCount > 0 && replay.Frame(0).views[0].players[0].sideboardCards.All(c => c.printingKey == reserveKey),
                            "录像局号或备牌错误");
                    }
                    finally { replay.ReleaseCache(); }
                    series.RecordGameResult(winner);
                    break;
                }
                var view = a.forge.awaitingInput ? a.forge : b.forge;
                var r = view.request;
                string choice = "ok";
                if (r.kind == "InputMulligan") choice = "keep";
                else if (r.kind == "InputPassPriority" && r.seat == leader && view.stackCount == 0)
                {
                    var card = view.players[leader-1].hand.FirstOrDefault(c => r.options.Any(o => o.id == "card:" + c.id));
                    if (card != null) choice = "card:" + card.id;
                }
                else if (r.kind == "InputSelectTargets")
                {
                    Check(r.sourceCard.printingKey == mainKey && r.seat == leader, "施放了未换入的印刷版本");
                    choice = "player:" + (3 - leader);
                    hit = true;
                }
                else if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    choice = r.options.First(o => !o.selected).id;
                int index = Array.FindIndex(r.options, o => o.id == choice);
                Check(index >= 0 && session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                    playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted, "操作失败 " + choice);
            }
        }
        if (!series.finished || series.betweenGames || series.winnerSeat != 1 ||
            series.player1Wins != bestOf / 2 + 1 || series.player2Wins != bestOf / 2)
            throw new InvalidOperationException($"BO{bestOf} 最终比分错误");
    }

    private static void VerifyArrange(bool surveil)
    {
        var a = new DeckDefinition { format = "none" };
        var b = new DeckDefinition { format = "none" };
        string land = surveil ? "MKM/264" : "10E/368";
        a.cards.Add(Entry(land, surveil ? 60 : 30));
        if (!surveil) a.cards.Add(Entry("BRC/92", 30));
        b.cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, a, b)) throw new InvalidOperationException("SA 占卜或刺探牌未接入");
        using var session = new OnlineMatchSession(null, new[] { a, b }, 819,
            config, "sa-arrange", 1, aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        int[] selected = new int[surveil ? 1 : 2];
        for (int step = 0; step < 40; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 牌库排列超时");
            var view = session.GetView(1).forge;
            var other = session.GetView(2).forge;
            var observer = session.GetView(3).forge;
            var own = view.players[0];
            var r = (view.awaitingInput ? view : other).request;
            if (new[] { other, observer }.Any(v => v.players[0].libraryCards?.Length > 0 ||
                v.players[0].libraryTop != null || v.players[0].reviewLibrary?.Length > 0))
                throw new InvalidOperationException("对手或观战者看到私有牌库位置");
            string key = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind is "Scry" or "Surveil")
            {
                if (r.seat != 1 || other.request != null || observer.request != null ||
                    r.kind != (surveil ? "Surveil" : "Scry") || r.maxCount != selected.Length ||
                    r.selectedCount + r.remainingCount != r.maxCount ||
                    (r.previewCards?.Length ?? 0) != r.selectedCount)
                    throw new InvalidOperationException("SA 排列请求或可见席位错误");
                if (r.remainingCount == 0) key = "confirm-scry";
                else
                {
                    var choice = r.options.Last(o => o.id.StartsWith("scry-bottom:", StringComparison.Ordinal));
                    if (choice.card?.zone != "Library" || choice.card.ownerSeat != 1)
                        throw new InvalidOperationException("SA 排列候选越界");
                    selected[r.selectedCount] = choice.card.id;
                    key = choice.id;
                }
            }
            else if (selected[0] != 0)
            {
                if (surveil)
                {
                    if (own.graveyardCards.Single().printingKey != land || own.libraryCount != 52 ||
                        other.players[0].graveyardCards.Single().printingKey != land ||
                        observer.players[0].graveyardCards.Single().printingKey != land)
                        throw new InvalidOperationException("SA 刺探入墓未公开");
                }
                else if (own.libraryCount != 52 || own.hand.Length != 6 ||
                    !own.libraryCards.Select(c => c.position).SequenceEqual(new[] { 51, 52 }) ||
                    !own.libraryCards.Select(c => c.card.id).SequenceEqual(selected))
                    throw new InvalidOperationException("SA 占卜置底或抓牌顺序错误");
                return;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && view.phase == "MAIN1" && view.stackCount == 0)
                key = "card:" + own.hand.First(c => c.printingKey == (own.battlefield.Length == 0 ? land : "BRC/92")).id;
            int index = Array.FindIndex(r.options, o => o.id == key);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException("SA 排列操作失败 " + key);
        }
        throw new InvalidOperationException("SA 未完成牌库排列");
    }

    public static void VerifyMixed108()
    {
        foreach (bool powder in new[]{true,false})
        {
            var own = new DeckDefinition { format = "none" };
            var other = new DeckDefinition { format = "none" };
            own.cards.Add(Entry(powder?"DST/138":"10E/380",60));
            other.cards.Add(Entry("10E/368",60));
            if(!powder)
            {
                own.sideboard.Add(Entry("IKO/222",1));
                own.companion = DeckCompanion.Copy(own.sideboard[0]);
            }
            var config = new OnlineRoomConfig {formatId="none",startingLife=20,firstPlayerSeat=1};
            if(!OnlineMatchService.CanUseSaDuel(config,own,other)) throw new InvalidOperationException("SA 入口拒绝了调度或行侣");
            using var session = new OnlineMatchSession(null,new[]{own,other},819,config,"sa-opening-108",1,
                aiSeats:Array.Empty<int>());
            var clock=Stopwatch.StartNew();
            bool used=false, done=false;
            for(int step=0;step<160;step++)
            {
                while(!session.Poll() && session.Failure==null && clock.ElapsedMilliseconds<20000) Thread.Sleep(1);
                if(session.Failure!=null || clock.ElapsedMilliseconds>=20000)
                    throw new InvalidOperationException(session.Failure??"验证调度或行侣超时");
                var view=session.GetView(1).forge;
                var opp=session.GetView(2).forge;
                var r=view.awaitingInput ? view.request : opp.request;
                var p=view.players[0];
                string key=r.kind=="InputMulligan"?"keep":"ok";
                if(powder)
                {
                    if(!used){
                        if(r.kind!="InputConfirm" || !r.message.Contains("浆液粉末") || opp.request!=null)
                            throw new InvalidOperationException("调度展示错误");
                        key="yes";
                        used=true;
                    }else{
                        if(p.exileCards.Length!=7 || p.hand.Length!=7 || opp.players[0].exileCards.Length!=7 ||
                            opp.players[0].hand?.Length>0) throw new InvalidOperationException("粉末放逐或重抓错误");
                        done=true;
                        break;
                    }
                }
                else if(used)
                {
                    if(p.commandCards.Length!=0 || !p.hand.Any(c=>c.printingKey=="IKO/222") || view.stackCount!=0)
                        throw new InvalidOperationException("行侣未直接进入手牌");
                    done=true;
                    break;
                }
                else if(r.seat==1 && r.kind=="InputPassPriority" && view.phase=="MAIN1")
                {
                    var card=p.commandCards.Single();
                    if(card.printingKey!="IKO/222" || opp.players[0].commandCards.Single().id!=card.id)
                        throw new InvalidOperationException("行侣应对双方公开");
                    if(r.options.Any(o=>o.id=="card:"+card.id)){
                        key="card:"+card.id;
                        used=true;
                    }else if(p.hand.Any(c=>r.options.Any(o=>o.id=="card:"+c.id))){
                        key="card:"+p.hand.First(c=>r.options.Any(o=>o.id=="card:"+c.id)).id;
                    }
                }
                if (r.kind=="InputSelectCardsFromList" && !r.options.Any(o=>o.id=="ok"))
                    key=r.options.First(o=>!o.selected).id;
                int index=Array.FindIndex(r.options,o=>o.id==key);
                if(index<0 || !session.ApplyAction(new GameAction{type=GameActionType.ConfirmChoice,
                    playerId=r.seat,sourceObjectId=r.requestId,optionId=index}).accepted)
                    throw new InvalidOperationException("SA 起手或行侣操作失败 "+r.kind+" "+key);
            }
            if(!done)throw new InvalidOperationException("未验证调度或行侣");
        }
    }

    public static void VerifySpecialization()
    {
        void Check(bool ok, string reason)
        {
            if (!ok) throw new InvalidOperationException(reason);
        }
        const string wilson = "HBG/19";
        var own = new DeckDefinition { format = "none" };
        var other = new DeckDefinition { format = "none" };
        own.cards.Add(Entry(wilson, 12));
        own.cards.Add(Entry("10E/380", 48));
        other.cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        Check(OnlineMatchService.CanUseSaDuel(config, own, other), "精进牌未接入 SA");
        using var session = new OnlineMatchSession(null, new[] { own, other }, 819, config, "sa-specialize", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        bool activated = false;
        int source = 0;
        for (int step = 0; step < 180; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000) Thread.Sleep(1);
            Check(session.Failure == null && clock.ElapsedMilliseconds < 20000, session.Failure ?? "精进验证超时");
            var view = session.GetView(1).forge;
            var opposite = session.GetView(2).forge;
            var r = view.awaitingInput ? view.request : opposite.request;
            var p = view.players[0];
            var host = p.battlefield.FirstOrDefault(c => c.printingKey == wilson);
            if (host?.stateName == "SpecializeG")
            {
                foreach (var side in new[] {view, opposite})
                {
                    var c = side.players[0].battlefield.Single(x => x.id == source);
                    Check(c.printingKey == wilson && c.name == "Wilson, Majestic Bear" && c.stateName=="SpecializeG" &&
                        c.power == 5 && c.toughness == 5 && c.currentRules.Contains("永久"), "精进后牌面、印刷或异能信息错误");
                }
                return;
            }
            bool Has(string id) => r.options.Any(o => o.id == id);
            string key = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputPassPriority" && r.seat == 1 && view.phase == "MAIN1" && view.stackCount == 0)
            {
                var land = p.hand.FirstOrDefault(c => c.land && Has("card:" + c.id));
                var bear = p.hand.FirstOrDefault(c => c.printingKey == wilson && Has("card:" + c.id));
                if (land != null) key = "card:" + land.id;
                else if (host == null && bear != null) key = "card:" + bear.id;
                else if (host != null && !activated && Has("card:" + host.id))
                {
                    source = host.id;
                    key = "card:" + source;
                    activated = true;
                }
            }
            if (r.kind == "InputSelectCardsFromList" && !Has("ok"))
            {
                if (activated && r.seat == 1)
                {
                    Check(r.message.Contains("精进") && opposite.request == null && !(opposite.players[0].hand?.Length > 0),
                        "弃牌候选信息错误");
                    key = "card:" + p.hand.First(c => c.land && Has("card:" + c.id)).id;
                }
                else key = r.options.First(o => !o.selected).id;
            }
            int index = Array.FindIndex(r.options, o => o.id == key);
            Check(index >= 0 && session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted, "精进操作失败 " + key);
        }
        throw new InvalidOperationException("未完成精进");
    }

    private static void VerifyRestrictedBlock()
    {
        const string rats = "5ED/146", wall = "MRD/248", thopter = "10E/336";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry("10E/372", 30));
        decks[0].cards.Add(Entry(rats, 30));
        decks[1].cards.Add(Entry("10E/380", 24));
        decks[1].cards.Add(Entry(wall, 16));
        decks[1].cards.Add(Entry(thopter, 20));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 阻挡限制测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-block-limit", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        bool blocked = false;
        for (int step = 0; step < 150; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 阻挡限制测试超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var view = left.awaitingInput ? left : right;
            var r = view.request;
            var own = view.players[r.seat - 1];
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (view.turn == 3 && view.phase == "MAIN2")
            {
                if (!blocked || left.players[1].life != 20 || right.players[1].life != 20)
                    throw new InvalidOperationException("SA 合法阻挡后仍受到战斗伤害");
                return;
            }
            if (r.kind == "InputPassPriority" && view.turn <= 2 && r.seat == view.turnSeat &&
                view.phase == "MAIN1" && view.stackCount == 0)
            {
                var keys = r.seat == 1 ? new[] { "10E/372", rats } : new[] { "10E/380", wall, thopter };
                var next = keys.FirstOrDefault(k => !own.battlefield.Any(c => c.printingKey == k));
                if (next != null) choice = "card:" + own.hand.First(c => c.printingKey == next).id;
            }
            else if (r.kind == "InputAttack" && view.turn == 3 && !r.options.Any(o => o.id == "reset-attacks"))
                choice = "attack-all";
            else if (r.kind == "InputBlock" && view.turn == 3)
            {
                var attacker = view.players[0].battlefield.Single(c => c.printingKey == rats);
                var legal = own.battlefield.Single(c => c.printingKey == thopter);
                string block = $"block:{legal.id}:{attacker.id}";
                if (!own.battlefield.Any(c => c.printingKey == wall) ||
                    r.options.Single(o => o.id.StartsWith("block:")).id != block ||
                    legal.blocking != blocked || left.players[1].battlefield.Any(c => c.blocking))
                    throw new InvalidOperationException("SA 墙的阻挡限制或阻挡预览可见范围错误");
                if (!blocked) choice = block;
                blocked = true;
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException($"SA 阻挡限制操作失败 {r.seat} {r.kind} {choice}");
        }
        throw new InvalidOperationException("SA 未完成阻挡限制测试");
    }

    private static void VerifyBauble(int copies)
    {
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry("2XM/274", 60));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-bauble", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        int activated = 0, seen = 0, maxStack = 0;
        int[] orderedSources = null;
        for (int step = 0; step < 100; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 米斯拉的饰品超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var observer = session.GetView(3).forge;
            var r = (left.awaitingInput ? left : right).request;
            var own = left.players[0];
            if (new[] { right, observer }.Any(v => v.players[1].libraryCards?.Length > 0 ||
                v.players[1].libraryTop != null || v.request?.previewCards?.Length > 0 ||
                v.players[0].hand?.Length > 0))
                throw new InvalidOperationException("SA 对手或观战席看到了私下检视结果");
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputSelectTargets")
            {
                activated++;
                choice = "player:2";
            }
            else if (r.kind == "RevealCards")
            {
                var top = left.players[1].libraryCards.Single();
                if (activated != seen + 1 || r.seat != 1 || top.publicInfo || top.position != 1 ||
                    top.card.printingKey != "10E/368" || r.previewCards.Single().id != top.card.id ||
                    own.graveyardCards.Length != activated || own.graveyardCards.Any(c => c.printingKey != "2XM/274") ||
                    own.hand.Length != 7 - activated)
                    throw new InvalidOperationException("SA 饰品检视区域或费用错误");
                seen++;
                choice = "confirm-cards";
            }
            else if (r.kind == "OrderAbilities")
            {
                var order = r.options.Where(o => o.ability != null).Select(o => o.ability).Reverse().ToArray();
                orderedSources = order.Select(a => a.source.id).ToArray();
                if (seen != copies || r.seat != 1 || order.Length != copies ||
                    orderedSources.Distinct().Count() != copies ||
                    order.Any(a => a.source.printingKey != "2XM/274" || a.description != "抓一张牌。") ||
                    !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                        playerId = r.seat, sourceObjectId = r.requestId,
                        optionId = Array.FindIndex(r.options, o => o.id == "submit-order"),
                        optionIds = order.Select(a => a.id).ToList() }).accepted)
                    throw new InvalidOperationException("SA 饰品触发排序失败");
                continue;
            }
            else if (seen == copies && left.phase == "UPKEEP")
            {
                if (left.stackCount == 0)
                {
                    if (maxStack != copies || own.hand.Length != 7)
                        throw new InvalidOperationException("SA 饰品延迟抓牌错误");
                    return;
                }
                if (left.stackItems.Any(a => a.kind != "trigger" || a.source.printingKey != "2XM/274" ||
                    a.description != "抓一张牌。") || own.hand.Length != 7 - left.stackCount ||
                    (copies > 1 && (orderedSources == null || !left.stackItems.Select(a => a.source.id)
                        .SequenceEqual(orderedSources.Skip(copies - left.stackCount)))))
                    throw new InvalidOperationException("SA 饰品延迟触发来源错误");
                maxStack = Math.Max(maxStack, left.stackCount);
            }
            else if (activated == seen && seen < copies && r.kind == "InputPassPriority" && r.seat == 1 &&
                     left.phase == "MAIN1" && left.stackCount == 0)
                choice = "card:" + (own.battlefield.Length == 0 ? own.hand[0].id : own.battlefield.Single().id);
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException($"SA 饰品操作失败 {r.seat} {r.kind} {choice}");
        }
        throw new InvalidOperationException("SA 未完成饰品验证");
    }

    private static void VerifyPrivateDig()
    {
        var a = new DeckDefinition { format = "none" };
        a.cards.Add(Entry("10E/368", 36));
        a.cards.Add(Entry("SOS/49", 24));
        var b = new DeckDefinition { format = "none" };
        b.cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        using var session = new OnlineMatchSession(null, new[] { a, b }, 819, config,
            "sa-dig", 1, aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        int picked = 0;
        string[] bottom = null;
        for (int step = 0; step < 120; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 检视牌库超时");
            var view = session.GetView(1).forge;
            var other = session.GetView(2).forge;
            var observer = session.GetView(3).forge;
            var own = view.players[0];
            var r = (view.awaitingInput ? view : other).request;
            if (new[] { other, observer }.Any(v => v.players[0].libraryCards?.Length > 0 ||
                v.players[0].hand?.Length > 0 || v.players[0].libraryTop != null ||
                v.request?.kind == "OrderCards" || v.request?.options?.Any(o => o.card?.zone == "Library") == true))
                throw new InvalidOperationException("SA 对手或观战者看到了检视结果");
            string key = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputSelectCardsFromList" && r.options.Any(o => o.card?.zone == "Library"))
            {
                if (r.seat != 1 || r.minCount != 1 || r.maxCount != 1)
                    throw new InvalidOperationException("SA 心流状态检视数量错误");
                if (picked == 0)
                {
                    if (r.options.Length != 3) throw new InvalidOperationException("未检视三张牌");
                    picked = r.options.Last().card.id;
                    key = "card:" + picked;
                }
            }
            else if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                key = r.options.First(o => !o.selected).id; // Opponent's cleanup discard
            else if (r.kind == "OrderCards")
            {
                var cards = r.options.Where(o => o.card != null).ToArray();
                if (cards.Length != 2 || cards.Any(o => o.card.id == picked) ||
                    cards.Where(o => o.selected).OrderBy(o => o.order).Where((o,i) => o.order != i+1).Any())
                    throw new InvalidOperationException("SA 置底排序错误");
                if (r.remainingCount > 0) key = cards.Last(o => !o.selected).id;
                else
                {
                    bottom = cards.OrderBy(o => o.order).Select(o => o.card.printingKey).ToArray();
                    key = "confirm-cards";
                }
            }
            else if (bottom != null)
            {
                if (own.libraryCount != 51 || own.hand.Length != 6 ||
                    !own.libraryCards.OrderByDescending(c => c.position).Select(c => c.card.printingKey).SequenceEqual(bottom))
                    throw new InvalidOperationException("SA 检视后手牌或置底顺序错误");
                return;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && view.phase == "MAIN1" && view.stackCount == 0)
            {
                var card = own.hand.FirstOrDefault(c => c.printingKey == (own.battlefield.Length < 2 ? "10E/368" : "SOS/49")
                    && r.options.Any(o => o.id == "card:" + c.id));
                if (card != null) key = "card:" + card.id;
            }
            int index = Array.FindIndex(r.options, o => o.id == key);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException($"SA 检视操作失败 {r.seat} {r.kind} {key}");
        }
        throw new InvalidOperationException("SA 未完成检视");
    }

    private static void VerifyConditionalRemoval()
    {
        const string land = "10E/372", blade = "CMD/78", machine = "DCI/61", rats = "ANB/63";
        const string rule = "消灭目标非黑色生物。";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(land, 36));
        decks[0].cards.Add(Entry(blade, 24));
        decks[1].cards.Add(Entry("2ED/286", 20));
        decks[1].cards.Add(Entry(rats, 10));
        decks[1].cards.Add(Entry(machine, 20));
        decks[1].cards.Add(Entry("10E/122", 10));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 条件去除测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-removal", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        bool cancelled = false, stacked = false;
        int victim = 0;
        for (int step = 0; step < 240; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 30000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 30000)
                throw new InvalidOperationException(session.Failure ?? "SA 条件去除测试超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var view = left.awaitingInput ? left : right;
            var r = view.request;
            var own = view.players[r.seat - 1];
            var field = view.players[1].battlefield;
            string Play(string key) => own.hand.Where(c => c.printingKey == key)
                .Select(c => "card:" + c.id).FirstOrDefault(id => r.options.Any(o => o.id == id));
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputSelectTargets")
            {
                victim = field.Single(c => c.printingKey == machine).id;
                if (r.seat != 1 || r.sourceCard?.printingKey != blade || r.abilityText != rule ||
                    r.options.Length != 2 || !r.options.Any(o => o.id == "card:" + victim))
                    throw new InvalidOperationException("SA 送终刀锋的说明或目标错误");
                choice = cancelled ? "card:" + victim : "cancel";
                cancelled = true;
            }
            else if (r.kind == "InputPassPriority")
            {
                if (victim != 0 && view.stackCount != 0)
                {
                    foreach (var seat in new[] { left, right })
                    {
                        var item = seat.stackItems.Single();
                        if (item.source.printingKey != blade || item.targets.Single().id != victim || item.description != rule)
                            throw new InvalidOperationException("SA 送终刀锋的堆叠来源、目标或说明错误");
                    }
                    stacked = true;
                }
                else if (stacked)
                {
                    foreach (var seat in new[] { left, right })
                        if (seat.players[1].graveyardCards.Single().printingKey != machine ||
                            !seat.players[1].battlefield.Any(c => c.printingKey == rats))
                            throw new InvalidOperationException("SA 送终刀锋结算错误");
                    return;
                }
                else if (view.stackCount == 0 && r.seat == view.turnSeat && view.phase == "MAIN1")
                {
                    if (r.seat == 1)
                    {
                        if (!field.Any(c => c.printingKey == machine) && Play(blade) != null)
                            throw new InvalidOperationException("SA 错误允许送终刀锋指定黑色生物");
                        choice = Play(land) ?? Play(blade) ?? "ok";
                    }
                    else
                    {
                        choice = Play("2ED/286") ?? (view.turn == 2
                            ? (field.Any(c => c.printingKey == rats) ? "ok" : Play(rats))
                            : (field.Any(c => c.printingKey == machine) ? "ok" : Play(machine)));
                    }
                }
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException("SA 条件去除操作失败 " + r.kind + " " + choice);
        }
        throw new InvalidOperationException("SA 未完成条件去除验证");
    }

    private static void VerifyCounterToken(string counter, bool treasure)
    {
        const string island = "10E/368", enchantment = "AVR/51";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        for (int i = 0; i < decks.Length; i++)
        {
            decks[i].cards.Add(Entry(island, 30));
            decks[i].cards.Add(Entry(i == 0 ? enchantment : counter, 30));
        }
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 反击派兵测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-counter-token", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        string message = treasure ? "反击目标非生物咒语。其操控者派出2个珍宝衍生物。" :
            "反击目标结界、瞬间或法术咒语。其操控者派出1个2/2蓝色鸟衍生生物，且具有飞行。";
        bool aimed = false, stacked = false;
        for (int step = 0; step < 110; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 20000)
                throw new InvalidOperationException(session.Failure ?? "SA 反击派兵超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var v = left.awaitingInput ? left : right;
            var r = v.request;
            if (aimed)
            {
                foreach (var view in new[] { left, right, session.GetView(3).forge })
                {
                    if (v.stackCount == 2)
                    {
                        var response = view.stackItems[0];
                        if (response.description != message || response.source.printingKey != counter ||
                            response.targets.Single().stackId != view.stackItems[1].id)
                            throw new InvalidOperationException("SA 反击描述或堆叠目标错误");
                        stacked = true;
                    }
                    else
                    {
                        var tokens = view.players[0].battlefield.Where(c => c.token).ToArray();
                        if (!stacked || view.stackCount != 0 || view.players[1].battlefield.Any(c => c.token) ||
                            tokens.Length != (treasure ? 2 : 1) ||
                            tokens.Any(c => c.ownerSeat != 1 || c.tokenSourcePrintingKey != counter ||
                                (treasure ? c.name != "Treasure Token" :
                                    c.power != 2 || c.toughness != 2 || !c.keywords.Contains("FLYING"))))
                            throw new InvalidOperationException("SA 被反击咒语的操控者未正确获得衍生物");
                    }
                }
                if (v.stackCount == 0) return;
            }
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputSelectTargets")
            {
                if (r.seat != 2 || r.message != message || v.stackItems.Single().source.printingKey != enchantment)
                    throw new InvalidOperationException("SA 反击派兵目标提示错误");
                choice = "stack:" + v.stackItems[0].id;
                aimed = true;
            }
            else if (r.kind == "InputPassPriority" && !aimed)
            {
                var own = v.players[r.seat - 1];
                if (v.stackCount == 1 && r.seat == 2)
                    choice = "card:" + own.hand.First(c => c.printingKey == counter).id;
                else if (v.stackCount == 0 && v.phase == "MAIN1" && v.turnSeat == r.seat)
                {
                    string key = own.battlefield.Count(c => c.land) < (v.turn + 1) / 2 ? island :
                        v.turn == 3 ? enchantment : null;
                    if (key != null) choice = "card:" + own.hand.First(c => c.printingKey == key).id;
                }
            }
            SubmitChoice(session, r, choice);
        }
        throw new InvalidOperationException("SA 反击派兵未完成");
    }

    private static void VerifyCounterPayment(bool pay)
    {
        const string white = "10E/364", creature = "M10/9", blue = "10E/368", counter = "M11/62";
        DeckDefinition Build(string land, string spell)
        {
            var deck = new DeckDefinition { format = "none" };
            deck.cards.Add(Entry(land, 36));
            deck.cards.Add(Entry(spell, 24));
            return deck;
        }
        var decks = new[] { Build(white, creature), Build(blue, counter) };
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1])) throw new InvalidOperationException("SA 反击牌未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-counter", 1,
            aiSeats: Array.Empty<int>());
        bool aimed = false, asked = false;
        var clock = Stopwatch.StartNew();
        for (int step = 0; step < 320; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 30000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 30000)
                throw new InvalidOperationException(session.Failure ?? "SA 反击测试超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var v = left.awaitingInput ? left : right;
            var r = v.request;
            var own = v.players[r.seat - 1];
            string Play(string key) => own.hand.Where(c => c.printingKey == key)
                .Select(c => "card:" + c.id).FirstOrDefault(id => r.options.Any(o => o.id == id));
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputSelectTargets")
            {
                if (r.seat != 2 || r.sourceCard?.printingKey != counter || v.stackCount != 1)
                    throw new InvalidOperationException("SA 反击来源错误");
                choice = "stack:" + v.stackItems[0].id;
                aimed = true;
            }
            else if (r.kind == "InputConfirm")
            {
                if (!aimed || asked || r.seat != 1 || !r.message.Contains("支付3点法术力") || right.request != null)
                    throw new InvalidOperationException("SA 反击付费席位或费用错误");
                choice = pay ? "yes" : "no";
                asked = true;
            }
            else if (r.kind == "InputPassPriority")
            {
                if (asked && v.stackCount == 0)
                {
                    if (left.players[0].battlefield.Any(c => c.printingKey == creature) != pay ||
                        left.players[0].battlefield.Count(c => c.tapped && c.land) != (pay ? 4 : 1) ||
                        !right.players[1].graveyardCards.Any(c => c.printingKey == counter))
                        throw new InvalidOperationException("SA 支付后咒语去向或费用错误");
                    return;
                }
                if (v.stackCount == 0 && v.turnSeat == r.seat && v.phase == "MAIN1")
                    choice = Play(r.seat == 1 ? white : blue) ??
                        (r.seat == 1 && own.battlefield.Length == 4 ? Play(creature) : "ok");
                else if (!aimed && v.stackCount == 1 && r.seat == 2) choice = Play(counter);
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            var action = new GameAction { type = GameActionType.ConfirmChoice, playerId = 3 - r.seat,
                sourceObjectId = r.requestId, optionId = index };
            if (index < 0 || session.ApplyAction(action).accepted)
                throw new InvalidOperationException("SA 反击选项缺失或允许越权 " + choice);
            action.playerId = r.seat;
            if (!session.ApplyAction(action).accepted || session.ApplyAction(action).accepted)
                throw new InvalidOperationException("SA 反击操作被拒或重复生效 " + choice);
        }
        throw new InvalidOperationException("SA 未完成反击验证");
    }

    private static void VerifyDualCycling()
    {
        const string beast = "ARB/61", mountain = "10E/376", forest = "10E/380";
        foreach (string land in new[] { mountain, forest })
        {
            string type = land == mountain ? "山脉" : "树林";
            bool searched = false, shown = false, stacked = false;
            RunScenario("双类别循环", new[] { Entry(beast, 15), Entry(mountain, 22), Entry(forest, 23) }, (views, r) =>
            {
                var view = views[0];
                var own = view.players[0];
                if (view.turn > 3 || views.Skip(1).Any(v => v.players[0].reviewLibrary?.Length > 0))
                    throw new InvalidOperationException("双类别循环超时或泄露牌库");
                if (r.kind == "InputSelectCardsFromList" && r.seat == 2 && r.selectionPurpose != "librarySearch" &&
                    !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.kind == "dialog")
                {
                    var choices = r.options.Where(o => o.faceKind == "activation").ToArray();
                    if (choices.Length != 2 || r.sourceCard?.printingKey != beast)
                        throw new InvalidOperationException("双类别循环缺少选项");
                    return choices.Single(o => o.label.Contains(type)).id;
                }
                if (view.stackCount > 0)
                {
                    if (views.Any(v => !v.stackItems.Single().description.Contains(type)))
                        throw new InvalidOperationException("双类别循环的堆叠说明与所选类别不符");
                    stacked = true;
                }
                if (r.selectionPurpose == "librarySearch")
                {
                    var picks = r.options.Where(o => o.card != null).ToArray();
                    if (!stacked || r.seat != 1 || picks.Length == 0 || picks.Any(o => o.card.printingKey != land))
                        throw new InvalidOperationException("双类别循环搜寻范围错误");
                    if (searched) return "ok";
                    searched = true;
                    return picks[0].id;
                }
                if (r.kind == "RevealCards")
                {
                    if (!searched || r.seat != 2 || r.previewCards.Single().printingKey != land ||
                        !own.hand.Any(c => c.id == r.previewCards[0].id))
                        throw new InvalidOperationException("双类别循环展示错误");
                    shown = true;
                    return "confirm-cards";
                }
                if (shown && r.kind == "InputPassPriority") return null;
                if (r.kind == "InputPassPriority" && r.seat == 1 && view.phase == "MAIN1" && view.stackCount == 0)
                {
                    if (own.battlefield.Length == 0 || (view.turn == 3 && own.battlefield.Length == 1))
                        return "card:" + own.hand.First(c => c.printingKey != beast).id;
                    if (view.turn == 3) return "card:" + own.hand.First(c => c.printingKey == beast).id;
                }
                return "ok";
            });
        }
    }

    private static void VerifyCycling()
    {
        const string land = "10E/368", spell = "LTR/60";
        var a = new DeckDefinition { format = "none" };
        var b = new DeckDefinition { format = "none" };
        a.cards.Add(Entry(land, 30));
        a.cards.Add(Entry(spell, 30));
        b.cards.Add(Entry(land, 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, a, b)) throw new InvalidOperationException("SA 海岛循环未接入");
        using var session = new OnlineMatchSession(null, new[] { a, b }, 819,
            config, "sa-cycling", 1, aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        bool cancelled = false, searched = false, shown = false;
        for (int step = 0; step < 40; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 循环超时");
            var view = session.GetView(1).forge;
            var other = session.GetView(2).forge;
            var observer = session.GetView(3).forge;
            var own = view.players[0];
            var r = (view.awaitingInput ? view : other).request;
            if (observer.request != null || new[] { other, observer }.Any(v =>
                v.players[0].hand?.Length > 0 || v.players[0].reviewLibrary?.Length > 0))
                throw new InvalidOperationException("循环泄露了手牌或牌库");
            string key = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "dialog")
            {
                if (other.request != null || r.sourceCard?.printingKey != spell || own.hand.Length != 6 ||
                    own.battlefield[0].tapped || r.options[0].faceKind != "activation")
                    throw new InvalidOperationException("SA 循环选择或取消状态错误");
                key = cancelled ? "choice:0" : "cancel";
                cancelled = true;
            }
            else if (r.kind == "InputSelectCardsFromList")
            {
                if (!cancelled || other.request != null || r.selectionPurpose != "librarySearch" ||
                    own.hand.Length != 5 || !own.battlefield[0].tapped)
                    throw new InvalidOperationException("SA 海岛循环费用或可见性错误");
                if (!searched) key = r.options.First(o => o.card?.printingKey == land).id;
                searched = true;
            }
            else if (r.kind == "RevealCards")
            {
                if (!searched || r.seat != 2 || r.previewCards?.Length != 1 || r.previewCards[0].printingKey != land ||
                    own.hand.Length != 6 || !own.hand.Any(c => c.id == r.previewCards[0].id))
                    throw new InvalidOperationException("SA 海岛循环展示错误");
                shown = true;
                key = "confirm-cards";
            }
            else if (shown && r.kind == "InputPassPriority") return;
            else if (r.kind == "InputPassPriority" && r.seat == 1 && view.phase == "MAIN1" && view.stackCount == 0)
                key = "card:" + own.hand.First(c => c.printingKey == (own.battlefield.Length == 0 ? land : spell)).id;
            int index = Array.FindIndex(r.options, o => o.id == key);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException("SA 循环操作失败 " + key);
        }
        throw new InvalidOperationException("SA 未完成循环");
    }

    private static void VerifyPathway()
    {
        const string key = "ZNR/264", front = "Riverglide Pathway", back = "Lavaglide Pathway";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(key, 60));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 河流通路未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-pathway", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        int source = 0;
        bool cancelled = false, tapped = false;
        for (int step = 0; step < 40; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 双面地超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var r = (left.awaitingInput ? left : right).request;
            var own = left.players[0];
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "dialog")
            {
                var faces = r.options.Where(o => o.castingFace != null).ToArray();
                if (right.request != null || session.GetView(3).forge.request != null ||
                    r.message != "getAbilityToPlay" || r.sourceCard?.id != source || faces.Length != 2 ||
                    faces.Any(o => o.castingFace.id != source || o.castingFace.printingKey != key ||
                        !o.castingFace.land || o.castingFace.originalName != front) ||
                    faces[0].faceKind != "mdfc-front" || faces[0].castingFace.name != front || faces[0].castingFace.backFace ||
                    faces[1].faceKind != "mdfc-back" || faces[1].castingFace.name != back || !faces[1].castingFace.backFace)
                    throw new InvalidOperationException("SA 双面地选面信息或可见范围错误");
                choice = cancelled ? faces[1].id : "cancel";
                cancelled = true;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1")
            {
                if (own.battlefield.Length == 0)
                {
                    if (source == 0) source = own.hand[0].id;
                    if (!own.hand.Any(c => c.id == source && c.name == front && !c.backFace))
                        throw new InvalidOperationException("SA 取消选面后手牌改变");
                    choice = "card:" + source;
                }
                else
                {
                    foreach (var p in new[] { own, right.players[0], session.GetView(3).forge.players[0] })
                    {
                        var land = p.battlefield.Single();
                        if (!cancelled || !land.land || !land.backFace || !land.hasCurrentLandState ||
                            land.printingKey != key || land.name != back || land.originalName != back ||
                            land.tapped != tapped || p.manaPool.Sum() != (tapped ? 1 : 0) || p.manaPool[3] != p.manaPool.Sum())
                            throw new InvalidOperationException("SA 熔流通路战场状态或红色法术力错误");
                    }
                    if (tapped) return;
                    choice = "card:" + own.battlefield.Single().id;
                    tapped = true;
                }
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException("SA 双面地操作失败 " + choice);
        }
        throw new InvalidOperationException("SA 未完成双面地验证");
    }

    public static void VerifyEquipment(Action<DuelSeatView, int, int> inspect = null)
    {
        const string plains = "10E/364", shuko = "BOK/159", thopter = "10E/336";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(plains, 20));
        decks[0].cards.Add(Entry(thopter, 24));
        decks[0].cards.Add(Entry(shuko, 16));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 武具测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-equipment", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        var sequence = new[] { plains, thopter, thopter, shuko };
        int played = 0, tool = 0, host = 0, target = 0, moved = 0;
        bool cancelled = false, stacked = false;
        for (int step = 0; step < 80; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 佩带超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var observer = session.GetView(3).forge;
            var r = (left.awaitingInput ? left : right).request;
            var own = left.players[0];
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (target != 0)
            {
                bool resolved = left.stackCount == 0;
                if (resolved && !stacked) throw new InvalidOperationException("SA 佩带未经过堆叠");
                if (resolved) host = target;
                foreach (var v in new[] { left, right, observer })
                {
                    if (!resolved)
                    {
                        var item = v.stackItems.Single();
                        if (item.kind != "ability" || item.source.id != tool || item.targets.Single().id != target)
                            throw new InvalidOperationException("SA 佩带堆叠目标错误");
                        stacked = true;
                    }
                    var field = v.players[0].battlefield;
                    var gear = field.Single(c => c.id == tool);
                    if (gear.attachedToId != host || host != 0 && gear.attachedToKind != "card")
                        throw new InvalidOperationException("SA 佩带关系更新时机错误");
                    foreach (var card in field.Where(c => c.printingKey == thopter))
                    {
                        var links = card.attachedByIds ?? Array.Empty<int>();
                        bool attached = card.id == host;
                        if (links.Length != (attached ? 1 : 0) || attached && links[0] != tool ||
                            card.power != (attached ? 1 : 0) || card.toughness != 2)
                            throw new InvalidOperationException("SA 武具改挂后的附着物或身材错误");
                    }
                }
                if (resolved)
                {
                    inspect?.Invoke(left, tool, host);
                    if (++moved == 2) return;
                    target = 0;
                    stacked = false;
                }
            }
            if (r.kind == "InputSelectTargets")
            {
                var pair = own.battlefield.Where(c => c.printingKey == thopter).ToArray();
                if (r.seat != 1 || right.request != null || observer.request != null || r.sourceCardId != tool ||
                    !r.abilityText.StartsWith("佩带{0}") || pair.Length != 2 ||
                    !pair.All(c => r.options.Any(o => o.id == "card:" + c.id)))
                    throw new InvalidOperationException("SA 佩带来源或同名目标错误");
                if (cancelled) target = host == 0 ? pair[1].id : pair.Single(c => c.id != host).id;
                choice = cancelled ? "card:" + target : "cancel";
                cancelled = true;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" && left.stackCount == 0)
            {
                if (played < sequence.Length)
                {
                    var key = sequence[played++];
                    choice = "card:" + own.hand.First(c => c.printingKey == key).id;
                }
                else
                {
                    tool = own.battlefield.Single(c => c.printingKey == shuko).id;
                    choice = "card:" + tool;
                }
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException($"SA 佩带操作失败 {r.seat} {r.kind} {choice}");
        }
        throw new InvalidOperationException("SA 未完成武具改挂测试");
    }

    public static void VerifyClassicChoices()
    {
        const string clay = "M13/210", land = "10E/376";
        foreach (int mode in new[] { 0, 1, 2 })
        {
            bool picked = false;
            RunScenario("SA 未塑型的黏土", new[] { Entry(clay, 12), Entry(land, 48) }, (views, r) =>
            {
                var v = views[0];
                var own = v.players[0];
                if (picked)
                {
                    int power = new[] { 3, 2, 1 }[mode], toughness = new[] { 3, 2, 6 }[mode];
                    foreach (var view in views)
                    {
                        var c = view.players[0].battlefield.Single(card => card.printingKey == clay);
                        if (!c.creature || c.power != power || c.toughness != toughness ||
                            (c.keywords?.Contains("FLYING") == true) != (mode == 1) ||
                            (c.keywords?.Contains("DEFENDER") == true) != (mode == 2))
                            throw new InvalidOperationException($"黏土形态 {mode} 在玩家或观战视角中不一致");
                    }
                    return null;
                }
                if (r.kind == "dialog")
                {
                    if (r.seat != 1 || r.message != "选择进场形态" || r.options.Length != 3 ||
                        !r.options.Single(o => o.id == "choice:1").label.Contains("飞行") ||
                        !r.options.Single(o => o.id == "choice:2").label.Contains("守军"))
                        throw new InvalidOperationException("进场形态的选项错误");
                    picked = true;
                    return $"choice:{mode}";
                }
                if (r.kind == "InputSelectCardsFromList" && v.phase == "CLEANUP")
                    return r.options.Any(o => o.id == "ok") ? "ok" : r.options.First(o => !o.selected).id;
                if (r.seat != 1 || v.turnSeat != 1 || v.phase != "MAIN1" || v.stackCount != 0) return "ok";
                if (own.battlefield.Count(c => c.land) < Math.Min(4, (v.turn + 1) / 2))
                    return "card:" + own.hand.First(c => c.printingKey == land).id;
                if (v.turn < 7) return "ok";
                return "card:" + own.hand.First(c => c.printingKey == clay).id;
            });
        }
    }

    public static void VerifyRochesterOpponents()
    {
        const string flames = "M14/139", mountain = "10E/376";
        int targets = 0, adjustments = 0;
        bool stacked = false;
        RunScenario("SA 分配三点伤害", new[] { Entry(flames, 12), Entry(mountain, 48) }, (views, r) =>
        {
            var v = views[0];
            var own = v.players[0];
            if (adjustments == 3)
            {
                if (v.stackCount > 0) { stacked = true; return "ok"; }
                if (!stacked || views.Any(view => view.players[0].life != 18 || view.players[1].life != 19))
                    throw new InvalidOperationException("分配伤害在玩家或观战视角中不一致");
                return null;
            }
            if (r.kind == "InputSelectCardsFromList" && v.phase == "CLEANUP")
                return r.options.Any(o => o.id == "ok") ? "ok" : r.options.First(o => !o.selected).id;
            if (r.kind == "InputSelectTargets")
                return new[] { "player:2", "player:1", "ok" }[targets++];
            if (r.kind == "AssignAmount")
            {
                if (r.selectionPurpose != "genericAmount" || r.message != "分配 · damage" ||
                    r.allocations.Length != 2 || r.maxCount != 3 || r.remainingCount != (adjustments == 1 ? 1 : 0))
                    throw new InvalidOperationException("咒语分配伤害的标题、目标数或剩余点数错误");
                if (adjustments == 1 && r.options.Any(o => o.id == "confirm-amount"))
                    throw new InvalidOperationException("伤害尚未分配完毕却可确认");
                return new[] { "amount-sub:0", "amount-add:1", "confirm-amount" }[adjustments++];
            }
            if (r.seat != 1 || v.turnSeat != 1 || v.phase != "MAIN1" || v.stackCount != 0) return "ok";
            if (own.battlefield.Count(c => c.land) < Math.Min(3, (v.turn+1)/2))
                return "card:" + own.hand.First(c => c.printingKey == mountain).id;
            if (v.turn < 5) return "ok";
            return "card:" + own.hand.First(c => c.printingKey == flames).id;
        });
    }

    public static void VerifyRochesterEffects()
    {
        const string island = "10E/368", index = "M13/55", jace = "M14/60";
        string top = null;
        RunScenario("SA 编纂索引", new[] { Entry(index, 12), Entry(island, 48) }, (views, r) =>
        {
            var v = views[0];
            var own = v.players[0];
            if (r.kind == "OrderCards")
            {
                var cards = r.options.Where(o => o.card != null).ToArray();
                if (r.seat != 1 || cards.Length != 5 || !r.message.Contains("牌库顶") ||
                    views.Skip(1).Any(x => x.request != null || x.players[0].libraryCards?.Length > 0))
                    throw new InvalidOperationException("编纂索引的检视或可见性错误");
                if (r.remainingCount > 0) return cards.Last(o => !o.selected).id;
                top = cards.Single(o => o.order == 1).card.printingKey;
                return "confirm-cards";
            }
            if (r.kind == "InputSelectCardsFromList" && v.phase == "CLEANUP")
                return r.options.Any(o => o.id == "ok") ? "ok" : r.options.First(o => !o.selected).id;
            if (r.seat != 1 || v.turnSeat != 1 || v.phase != "MAIN1" || v.stackCount != 0) return "ok";
            if (v.turn == 3)
            {
                if (top == null || own.hand.Last().printingKey != top)
                    throw new InvalidOperationException("编纂索引的牌库顶顺序错误");
                return null;
            }
            if (top != null) return "ok";
            return "card:" + own.hand.First(c => c.printingKey == (own.battlefield.Any() ? index : island)).id;
        });

        bool cancelled = false, targeted = false, stacked = false;
        int graveBefore = 0;
        RunScenario("SA 记忆专家杰斯", new[] { Entry(jace, 12), Entry(island, 48) }, (views, r) =>
        {
            var v = views[0];
            var own = v.players[0];
            if (targeted)
            {
                foreach (var view in views)
                {
                    if (view.stackCount > 0)
                    {
                        if (!view.stackItems.Single().description.Contains("十张"))
                            throw new InvalidOperationException("杰斯的磨牌堆叠说明错误");
                        stacked = true;
                    }
                    else if (!stacked || view.players[1].graveyardCards.Length != graveBefore + 10)
                        throw new InvalidOperationException("杰斯的磨牌数量错误");
                }
                return v.stackCount == 0 ? null : "ok";
            }
            if (r.kind == "InputSelectCardsFromList" && v.phase == "CLEANUP")
                return r.options.Any(o => o.id == "ok") ? "ok" : r.options.First(o => !o.selected).id;
            if (r.kind == "dialog")
            {
                if (r.seat != 1 || r.options.Count(o => o.id.StartsWith("choice:")) != 2 ||
                    !r.options.Single(o => o.id == "choice:1").label.Contains("十张"))
                    throw new InvalidOperationException("杰斯的初始忠诚异能错误");
                return cancelled ? "choice:1" : "choice:0";
            }
            if (r.kind == "InputSelectTargets")
            {
                if (!cancelled) { cancelled = true; return "cancel"; }
                graveBefore = v.players[1].graveyardCards.Length;
                targeted = true;
                return "player:2";
            }
            if (r.seat != 1 || v.turnSeat != 1 || v.phase != "MAIN1" || v.stackCount != 0) return "ok";
            if (own.battlefield.Count(c => c.land) < Math.Min(5, (v.turn+1)/2))
                return "card:" + own.hand.First(c => c.printingKey == island).id;
            if (v.turn < 9) return "ok";
            var walker = own.battlefield.SingleOrDefault(c => c.printingKey == jace);
            return "card:" + (walker ?? own.hand.First(c => c.printingKey == jace)).id;
        });
    }

    public static void VerifyThirdPairEffects()
    {
        const string source = "M12/120", swamp = "10E/372";
        bool cancelled = false, paid = false, onStack = false;
        int handBefore = 0;
        RunScenario("SA 灵俑侵扰", new[] { Entry(source, 12), Entry(swamp, 48) }, (views, r) =>
        {
            var v = views[0];
            var own = v.players[0];
            if (paid)
            {
                if (own.hand.Length != handBefore - 2)
                    throw new InvalidOperationException("灵俑侵扰弃牌数量错误");
                foreach (var view in views)
                {
                    if (view.stackCount != 0)
                    {
                        var item = view.stackItems.Single();
                        if (item.source.printingKey != source || !item.description.Contains("灵俑") ||
                            view.players[0].battlefield.Any(c => c.token))
                            throw new InvalidOperationException("灵俑侵扰的堆叠来源或说明错误");
                        onStack = true;
                        continue;
                    }
                    var zombie = view.players[0].battlefield.Single(c => c.token);
                    if (!onStack || zombie.tokenSourcePrintingKey != source || zombie.ownerSeat != 1 ||
                        zombie.power != 2 || zombie.toughness != 2 || zombie.tapped)
                        throw new InvalidOperationException("灵俑衍生物或来源印刷错误");
                }
                return v.stackCount == 0 ? null : "ok";
            }
            if (r.kind == "InputSelectCardsFromList" && v.phase == "CLEANUP")
                return r.options.Any(o => o.id == "ok") ? "ok" : r.options.First(o => !o.selected).id;
            if (r.kind == "InputSelectCardsFromList")
            {
                if (r.seat != 1 || views[1].request != null || !r.message.Contains("弃两张牌") ||
                    own.hand.Length != handBefore || r.options.Any(o => o.id == "ok") != (r.selectedCount == 2))
                    throw new InvalidOperationException("灵俑侵扰的费用选择错误");
                if (!cancelled && r.selectedCount == 1)
                {
                    cancelled = true;
                    return "cancel";
                }
                if (r.selectedCount < 2) return r.options.First(o => !o.selected && o.id.StartsWith("card:")).id;
                paid = true;
                return "ok";
            }
            if (r.kind != "InputPassPriority" || r.seat != 1 || v.turnSeat != 1 ||
                v.phase != "MAIN1" || v.stackCount != 0) return "ok";
            if (own.battlefield.Count(c => c.land) < Math.Min(2, (v.turn + 1) / 2))
                return "card:" + own.hand.First(c => c.printingKey == swamp).id;
            if (v.turn != 3) return "ok";
            var enchantment = own.battlefield.SingleOrDefault(c => c.printingKey == source);
            if (enchantment == null) return "card:" + own.hand.First(c => c.printingKey == source).id;
            if (cancelled && handBefore != own.hand.Length)
                throw new InvalidOperationException("灵俑侵扰取消后手牌变化");
            handBefore = own.hand.Length;
            return "card:" + enchantment.id;
        });
    }

    public static void VerifySecondPairEffects()
    {
        const string shift = "M12/195", forest = "10E/380";
        bool cast = false, cancelled = false, chosen = false, resolved = false;
        RunScenario("SA 变貌师", new[] { Entry(shift, 12), Entry(forest, 48) }, (views, r) =>
        {
            var v = views[0];
            var own = v.players[0];
            if (r.kind == "dialog")
            {
                if (r.seat != 1 || views[1].request != null || chosen ||
                    !r.options.Any(o => o.id == "cancel") ||
                    !new[] { "犀牛", "鸟", "植物" }.All(label =>
                        r.options.Count(o => o.id.StartsWith("choice:") && o.label.Contains(label)) == 1))
                    throw new InvalidOperationException("变貌师的形态选择错误");
                if (!cancelled)
                {
                    cancelled = true;
                    return "cancel";
                }
                chosen = true;
                return r.options.Single(o => o.label.Contains("鸟")).id;
            }
            if (chosen && v.stackCount == 0)
            {
                foreach (var view in views)
                {
                    var creature = view.players[0].battlefield.Single(c => c.printingKey == shift);
                    if (v.turn == 5)
                    {
                        if (creature.power != 2 || creature.toughness != 2 || !creature.currentType.Contains("Bird"))
                            throw new InvalidOperationException("鸟形态不同步");
                        resolved = true;
                    }
                    else if (!resolved || creature.power != 1 || creature.toughness != 1 ||
                             creature.currentType?.Contains("Bird") == true)
                        throw new InvalidOperationException("变貌师回合结束未还原");
                }
                return v.turn == 5 ? "ok" : null;
            }
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.kind != "InputPassPriority" || r.seat != 1 || v.turnSeat != 1 ||
                v.phase != "MAIN1" || v.stackCount != 0 || chosen) return "ok";
            if (own.battlefield.Count(c => c.printingKey == forest) < Math.Min(2, (v.turn + 1) / 2))
                return "card:" + own.hand.First(c => c.printingKey == forest).id;
            if (v.turn == 3 && !cast)
            {
                cast = true;
                return "card:" + own.hand.First(c => c.printingKey == shift).id;
            }
            return v.turn == 5 ? "card:" + own.battlefield.Single(c => c.printingKey == shift).id : "ok";
        });
    }

    public static void VerifyPickTwoEffects()
    {
        const string distress = "10E/136", swamp = "10E/372", island = "10E/368", memnite = "DCI/61";
        foreach (bool hit in new[] { false, true })
        {
            bool cast = false, seen = false, chosen = false, done = false;
            int handBefore = 0, graveBefore = 0;
            RunScenario("SA 苦痛", new[] { Entry(distress, 12), Entry(swamp, 48) }, (views, r) =>
            {
                var v = views[0];
                var own = v.players[0];
                if (views[2].players[1].hand?.Length > 0 || v.players[1].hand?.Length > 0)
                    throw new InvalidOperationException("展示手牌改变了常规视图");
                if (r.kind == "InputSelectTargets") return "player:2";
                if (r.kind == "RevealCards")
                {
                    if (seen || r.seat != 1 || views[1].request != null ||
                        r.previewCards.Length != v.players[1].handCount ||
                        r.previewCards.Any(c => c.printingKey == memnite) != hit)
                        throw new InvalidOperationException("苦痛展示不完整");
                    handBefore = v.players[1].handCount;
                    graveBefore = v.players[1].graveyardCards.Length;
                    seen = true;
                    return "confirm-cards";
                }
                if (r.kind == "InputSelectCardsFromList" && r.seat == 1)
                {
                    if (!seen || r.minCount != (hit ? 1 : 0) ||
                        r.options.Any(o => o.card != null && o.card.printingKey != memnite))
                        throw new InvalidOperationException("苦痛弃牌范围错误");
                    if (hit && !chosen)
                    {
                        chosen = true;
                        return r.options.First(o => o.card != null).id;
                    }
                    done = true;
                    return "ok";
                }
                if (done)
                {
                    int discarded = hit ? 1 : 0;
                    if (views.Any(view => view.players[1].graveyardCards.Length != graveBefore + discarded ||
                        view.players[1].handCount != handBefore - discarded))
                        throw new InvalidOperationException("苦痛结算不同步");
                    return null;
                }
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.kind != "InputPassPriority" || r.seat != 1 || v.turnSeat != 1 ||
                    v.phase != "MAIN1" || v.stackCount != 0 || cast) return "ok";
                if (own.battlefield.Length < (v.turn+1)/2)
                    return "card:" + own.hand.First(c => c.printingKey == swamp).id;
                if (v.turn < 3) return "ok";
                cast = true;
                return "card:" + own.hand.First(c => c.printingKey == distress).id;
            }, opponentDeck: hit ? new[] { Entry(memnite, 30), Entry(island, 30) } : new[] { Entry(island, 60) });
        }
        const string grenade = "ATH/32", goblin = "10E/224", mountain = "10E/376";
        bool aimed = false, paid = false;
        RunScenario("SA 鬼怪手榴弹", new[] { Entry(grenade, 12), Entry(goblin, 4), Entry(mountain, 44) },
            (views, r) =>
        {
            var v = views[0];
            var own = v.players[0];
            if (r.kind == "InputSelectTargets")
            {
                aimed = true;
                return "player:2";
            }
            if (r.kind == "InputSelectCardsFromList" && aimed)
            {
                if (r.selectedCount == 0) return r.options.Single(o => o.card?.printingKey == goblin).id;
                paid = true;
                return "ok";
            }
            if (paid)
            {
                if (own.battlefield.Any(c => c.printingKey == goblin))
                    throw new InvalidOperationException("牺牲费用未先支付");
                if (v.stackCount != 0) return "ok";
                if (views.Any(view => view.players[1].life != 15))
                    throw new InvalidOperationException("鬼怪手榴弹伤害错误");
                return null;
            }
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.kind != "InputPassPriority" || r.seat != 1 || v.turnSeat != 1 ||
                v.phase != "MAIN1" || v.stackCount != 0) return "ok";
            if (own.battlefield.Length == 2 && v.turn == 1) return "ok";
            string key = own.battlefield.Length == 0 ? mountain : v.turn == 1 ? goblin : grenade;
            return "card:" + own.hand.First(c => c.printingKey == key).id;
        }, opening: new[] { mountain, goblin, grenade });
    }

    public static void VerifyLimitedWindows()
    {
        const string tutor = "2ED/105", lay = "APC/81", harvest = "M10/170", tooth = "10E/346";
        const string elf = "10E/274", forest = "10E/380", swamp = "10E/372";
        foreach (var (source, land, mana) in new[] {
            (tutor, swamp, 2), (lay, forest, 1), (harvest, forest, 5), (tooth, forest, 2)
        })
        {
            bool cast = false, selected = false, revealed = false, triggered = false, accepted = false;
            int hand = 0, library = 0;
            var deck = source == tooth ? new[] { Entry(source, 12), Entry(elf, 4), Entry(land, 44) }
                                       : new[] { Entry(source, 12), Entry(land, 48) };
            RunScenario("SA 限制赛异能 " + source, deck, (views, r) =>
            {
                var v = views[0];
                var own = v.players[0];
                string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
                if (views.Skip(1).Any(view => view.players[0].libraryCards?.Length > 0 ||
                    view.players[0].libraryTop != null))
                    throw new InvalidOperationException("搜寻时泄露牌库");
                if (r.selectionPurpose == "librarySearch")
                {
                    if (!cast || r.seat != 1 || views[1].request != null || r.maxCount != 1 ||
                        r.minCount != (source == tutor ? 1 : 0) ||
                        source == tutor && !selected && (r.options.Any(o => o.id == "ok") ||
                            r.options.Count(o => o.card != null) != own.libraryCount) ||
                        source == lay && r.options.Any(o => o.card != null && o.card.printingKey != land))
                        throw new InvalidOperationException("搜寻数量、候选范围或可见性错误");
                    if (selected) return "ok";
                    selected = true;
                    return r.options.First(o => o.card?.printingKey == land).id;
                }
                if (r.kind == "RevealCards")
                {
                    if (source != lay || !selected || revealed || r.seat != 2 ||
                        r.previewCards.Single().printingKey != land || !own.hand.Any(c => c.id == r.previewCards[0].id))
                        throw new InvalidOperationException("搜寻结果展示错误");
                    revealed = true;
                    return "confirm-cards";
                }
                if (source == tooth && v.stackCount == 2)
                {
                    if (views.Any(view => !view.stackItems.Any(i => i.source.printingKey == tooth &&
                            i.description.Contains("绿色"))))
                        throw new InvalidOperationException("绿色咒语触发没有同步");
                    triggered = true;
                }
                if (r.kind == "InputConfirm")
                {
                    if (source != tooth || !triggered || accepted || r.seat != 1 || !r.message.Contains("生命"))
                        throw new InvalidOperationException("获得生命的可选触发错误");
                    accepted = true;
                    return "yes";
                }
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.kind != "InputPassPriority" || r.seat != 1 || v.turnSeat != 1 ||
                    v.stackCount != 0 || v.phase != "MAIN1") return "ok";
                if (!cast)
                {
                    int lands = own.battlefield.Count(c => c.printingKey == land);
                    if (lands < (v.turn + 1) / 2) return Play(land);
                    if (lands < mana) return "ok";
                    hand = own.handCount;
                    library = own.libraryCount;
                    cast = true;
                    return Play(source);
                }
                if (source == tooth && !accepted)
                    return v.turn == 5 ? Play(elf) : "ok";
                if (source == tutor || source == lay)
                {
                    if (!selected || revealed != (source == lay) || views.Any(view =>
                        view.players[0].handCount != hand || view.players[0].libraryCount != library - 1))
                        throw new InvalidOperationException("搜寻后区域张数错误");
                }
                else if (views.Any(view => view.players[0].life != (source == tooth ? 21 : 25)))
                    throw new InvalidOperationException("获得生命未同步");
                return null;
            });
        }
    }

    public static void VerifyComposedTargets()
    {
        const string veteran = "6ED/26", memnite = "DCI/61", myr = "A25/227", murder = "A25/98";
        const string spray = "DMR/141", mountain = "10E/376", plains = "10E/364", swamp = "10E/372";
        foreach (var (source, helper, land) in new[] {
            (veteran, memnite, plains), (myr, murder, swamp), (spray, spray, mountain)
        })
        {
            int host = 0, dialogs = 0;
            bool declared = false, targeted = false, stacked = false;
            RunScenario("SA 组合目标 " + source, new[] { Entry(source, 12), Entry(helper, 4), Entry(land, 44) },
                (views, r) =>
            {
                var v = views[0];
                var own = v.players[0];
                string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.kind == "dialog" && source == spray)
                {
                    var cycle = r.options.Single(o => o.faceKind == "activation");
                    if (!cycle.label.Contains("循环") || r.sourceCard?.printingKey != spray)
                        throw new InvalidOperationException("星火飞溅的施放与循环未区分");
                    if (++dialogs == 1) return "cancel";
                    if (dialogs == 2) return cycle.id;
                    return r.options.Single(o => o.id.StartsWith("choice:") && o != cycle).id;
                }
                if (r.kind == "InputSelectTargets")
                {
                    if (r.sourceCard?.printingKey == murder) return "card:" + host;
                    if (r.sourceCard?.printingKey != source || r.seat != 1)
                        throw new InvalidOperationException("组合目标请求来源错误");
                    if (source == myr && (r.sourceCardId == host || r.sourceCard.zone != "Graveyard" ||
                        r.sourceCardId != own.graveyardCards.Single(c => c.printingKey == myr).id ||
                        !r.abilityText.Contains("死去")))
                        throw new InvalidOperationException("死去触发没有关联墓地的新对象");
                    if (source == veteran && (!declared || r.options.Count(o => o.id.StartsWith("card:")) != 1))
                        throw new InvalidOperationException("攻击者范围错误");
                    targeted = true;
                    return source == veteran ? "card:" + host : "player:2";
                }
                if (targeted && v.stackCount > 0)
                {
                    if (views.Any(view => view.stackItems.Single().source.printingKey != source ||
                        view.stackItems.Single().targets.Length != 1))
                        throw new InvalidOperationException("目标或堆叠来源不同步");
                    stacked = true;
                }
                if (stacked && v.stackCount == 0 && (source != veteran || v.turn > 3))
                {
                    if (views.Any(view => view.players[1].life != (source == spray ? 19 : 18) ||
                        source == spray && view.players[0].graveyardCards.Count(c => c.printingKey == spray) != 2))
                        throw new InvalidOperationException("组合目标的结算结果不同步");
                    return null;
                }
                if (source == veteran && v.turn == 3 && !declared && r.kind == "InputAttack")
                {
                    declared = true;
                    return "attack:" + host + ":player:2";
                }
                if (r.kind != "InputPassPriority" || r.seat != 1 || v.turnSeat != 1 || v.stackCount != 0)
                    return "ok";
                if (declared && !targeted) return "card:" + own.battlefield.Single(c => c.printingKey == veteran).id;
                if (v.phase != "MAIN1") return "ok";
                if (own.battlefield.Count(c => c.printingKey == land) < (source == myr ? (v.turn + 1) / 2 : 1))
                    return Play(land);
                if (source == spray)
                {
                    if (dialogs < 2) return Play(spray);
                    if (own.graveyardCards.Single().printingKey != spray || own.handCount != (v.turn == 1 ? 6 : 7))
                        throw new InvalidOperationException("循环后的手牌或墓地张数错误");
                    return v.turn == 3 ? Play(spray) : "ok";
                }
                if (source == myr && v.turn == 1) return "ok";
                if (!own.battlefield.Any(c => c.printingKey == source)) return Play(source);
                if (source == veteran && !own.battlefield.Any(c => c.printingKey == memnite)) return Play(memnite);
                host = own.battlefield.Single(c => c.printingKey == (source == myr ? myr : memnite)).id;
                return source == myr && v.turn == 5 ? Play(murder) : "ok";
            }, opening: new[] { land, source, helper, land, land });
        }
    }

    public static void VerifyLimitedCombatEffects()
    {
        const string bear = "A25/69", bounce = "10E/122", mage = "C13/151", memnite = "DCI/61";
        const string pacify = "10E/31", fog = "2ED/194", forest = "10E/380";
        foreach (var (effect, creature, land) in new[] {
            (bounce, bear, "10E/368"), (pacify, memnite, "10E/364"), (fog, memnite, forest)
        })
        {
            int host = 0;
            bool cancelled = false, chosen = false, stacked = false, declared = false;
            RunScenario("SA 限制赛战斗 " + effect, new[] { Entry(effect, 12), Entry(creature, 12), Entry(land, 36) },
                (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
                if (effect == bounce && left.stackCount == 2)
                {
                    if (!cancelled || !chosen || views.Any(v => v.stackItems[0].source.printingKey != bear ||
                        !v.stackItems[0].description.Contains("牺牲") || v.stackItems[1].targets.Single().id != host))
                        throw new InvalidOperationException("幻象熊触发或堆叠顺序错误");
                    stacked = true;
                }
                if (effect == bounce && stacked && left.stackCount == 0)
                {
                    if (views.Any(v => !v.players[0].graveyardCards.Any(c => c.printingKey == bear) ||
                        !v.players[0].graveyardCards.Any(c => c.printingKey == bounce)))
                        throw new InvalidOperationException("幻象熊应已牺牲，回手咒语应失去目标");
                    return null;
                }
                if (effect == pacify && chosen && left.stackCount == 0)
                {
                    foreach (var view in views)
                    {
                        var field = view.players[0].battlefield;
                        var aura = field.Single(c => c.printingKey == pacify);
                        if (aura.attachedToId != host || field.Single(c => c.id == host).attachedByIds.Single() != aura.id)
                            throw new InvalidOperationException("和平主义的结附关系不同步");
                    }
                    if (r.kind == "InputAttack" && r.options.Any(o => o.id.StartsWith("attack:" + host + ":")))
                        throw new InvalidOperationException("被和平主义结附的生物仍能攻击");
                    if (left.turn > 3) return null;
                    return "ok";
                }
                if (r.kind == "InputSelectTargets")
                {
                    if (!cancelled) { cancelled = true; return "cancel"; }
                    chosen = true;
                    return "card:" + host;
                }
                if (effect == fog)
                {
                    if (left.turn == 3 && r.kind == "InputAttack" && !declared)
                    {
                        declared = true;
                        return "attack:" + host + ":player:2";
                    }
                    if (left.stackCount == 1 && declared)
                    {
                        if (views.Any(v => v.stackItems.Single().source.printingKey != fog ||
                            !v.stackItems.Single().description.Contains("战斗伤害")))
                            throw new InvalidOperationException("浓雾的堆叠说明不同步");
                        stacked = true;
                    }
                    if (left.turn > 3)
                    {
                        if (!stacked || views.Any(v => v.players[1].life != 20))
                            throw new InvalidOperationException("浓雾未防止战斗伤害");
                        return null;
                    }
                    if (declared && !stacked && r.seat == 1 && r.kind == "InputPassPriority") return Play(fog);
                }
                if (r.kind != "InputPassPriority" || r.seat != 1 || left.turnSeat != 1 ||
                    left.phase != "MAIN1" || left.stackCount != 0) return "ok";
                if (own.battlefield.Count(c => c.printingKey == land) < Math.Min(2, (left.turn + 1) / 2))
                    return Play(land);
                if (!own.battlefield.Any(c => c.printingKey == creature)) return Play(creature);
                host = own.battlefield.Single(c => c.printingKey == creature).id;
                return left.turn == 3 && effect != fog ? Play(effect) : "ok";
            });
        }

        int uses = 0, resolved = 0;
        RunScenario("SA 翠玉法师", new[] { Entry(mage, 8), Entry(forest, 52) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (uses > resolved && left.stackCount > 0 && views.Any(v =>
                v.stackItems.Single().source.printingKey != mage || !v.stackItems.Single().description.Contains("派出")))
                throw new InvalidOperationException("翠玉法师的异能说明不同步");
            if (uses > resolved && left.stackCount == 0)
            {
                foreach (var view in views)
                {
                    var tokens = view.players[0].battlefield.Where(c => c.token).ToArray();
                    if (tokens.Length != uses || tokens.Any(c => c.tokenSourcePrintingKey != mage ||
                        c.ownerSeat != 1 || c.power != 1 || c.toughness != 1 || c.tapped))
                        throw new InvalidOperationException("翠玉法师的腐生物数量、来源或状态不符");
                }
                if (++resolved == 2) return null;
            }
            if (r.kind != "InputPassPriority" || r.seat != 1 || left.turnSeat != 1 ||
                left.phase != "MAIN1" || left.stackCount != 0) return "ok";
            int lands = own.battlefield.Count(c => c.printingKey == forest);
            if (lands < Math.Min(3, (left.turn + 1) / 2))
                return "card:" + own.hand.First(c => c.printingKey == forest).id;
            if (lands >= 2 && !own.battlefield.Any(c => c.printingKey == mage))
                return "card:" + own.hand.First(c => c.printingKey == mage).id;
            if (left.turn != 5 + uses * 2) return "ok";
            uses++;
            return "card:" + own.battlefield.Single(c => c.printingKey == mage).id;
        });
    }

    public static void VerifyCreatureAuras()
    {
        const string island = "10E/368", thopter = "10E/336";
        const string witness = "FDN/168", frog = "ELD/47", control = "EMA/42";
        foreach (string aura in new[] { witness, frog, control })
        {
            int mana = aura == witness ? 1 : aura == frog ? 2 : 4;
            bool cancelled = false, stacked = false;
            int target = 0;
            RunScenario("SA 结附对方生物 " + aura, new[] { Entry(aura, 16), Entry(island, 44) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                var opponent = left.players[1];
                if (target != 0)
                {
                    foreach (var view in views)
                    {
                        if (left.stackCount > 0)
                        {
                            var spell = view.stackItems.Single();
                            if (spell.source.printingKey != aura || spell.targets.Single().id != target)
                                throw new InvalidOperationException("灵气堆叠目标不同步");
                            stacked = true;
                            continue;
                        }
                        var host = view.players[aura == control ? 0 : 1].battlefield.Single(c => c.id == target);
                        var enchantment = view.players[0].battlefield.Single(c => c.printingKey == aura);
                        if (!stacked || host.printingKey != thopter || host.ownerSeat != 2 ||
                            host.attachedByIds.Single() != enchantment.id || enchantment.attachedToId != target)
                            throw new InvalidOperationException("灵气附着、控制者或拥有者错误");
                        if (aura == control)
                        {
                            if (host.power != 0 || host.toughness != 2 || !host.keywords.Contains("FLYING") ||
                                view.players[1].battlefield.Any(c => c.id == target))
                                throw new InvalidOperationException("控制权转移后场地或异能错误");
                            continue;
                        }
                        if (host.power != 1 || host.toughness != 1 || !host.originalType.Contains("Thopter") ||
                            !host.currentType.Contains(aura == frog ? "Frog" : "Citizen") ||
                            host.currentType.Contains("Artifact") || host.keywords.Contains("FLYING") ||
                            !string.IsNullOrEmpty(host.currentRules) || !host.originalRules.Contains("Flying") ||
                            !host.hasColorBaseline || host.currentColors != (aura == frog ? 2 : 17) ||
                            (aura == witness && (host.originalName != "Ornithopter" || host.name != "合法商人")))
                            throw new InvalidOperationException("灵气改变牌名、类别、颜色或异能后信息不同步");
                    }
                    return left.stackCount == 0 ? null : "ok";
                }
                if (r.kind == "InputSelectTargets")
                {
                    if (r.sourceCard?.printingKey != aura || !r.abilityText.StartsWith("结附于生物。"))
                        throw new InvalidOperationException("灵气目标提示错误");
                    if (!cancelled) { cancelled = true; return "cancel"; }
                    target = opponent.battlefield.Single(c => c.printingKey == thopter).id;
                    return "card:" + target;
                }
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.kind != "InputPassPriority" || left.phase != "MAIN1" || left.stackCount != 0 ||
                    left.turnSeat != r.seat) return "ok";
                if (r.seat == 2)
                    return opponent.battlefield.Length == 0 ? "card:" + views[1].players[1].hand.First().id : "ok";
                int lands = own.battlefield.Count(c => c.printingKey == island);
                if (lands < mana && lands < (left.turn + 1) / 2)
                    return "card:" + own.hand.First(c => c.printingKey == island).id;
                if (lands < mana || opponent.battlefield.Length == 0) return "ok";
                return "card:" + own.hand.First(c => c.printingKey == aura).id;
            }, opponentCard: thopter);
        }
    }

    private static void VerifyAura(bool lethal, bool grounded = false)
    {
        const string thopter = "10E/336";
        string land = grounded ? "10E/364" : lethal ? "10E/372" : "10E/368", aura = grounded ? "RNA/21" : lethal ? "GRN/67" : "DOM/43";
        string rule = grounded ? "结附于生物。所结附的生物具有守军异能且失去飞行异能。" :
            "结附于生物。所结附的生物得" + (lethal ? "-2/-2。" : "+1/+1且具有飞行异能。");
        var sequence = new[] { land, thopter, thopter, aura };
        int played = 0, target = 0;
        bool stacked = false;
        RunScenario("SA 灵气", new[] { Entry(land, 20), Entry(thopter, 20), Entry(aura, 20) }, (views, r) =>
        {
            var left = views[0];
            string choice = "ok";
            if (target != 0)
            {
                bool resolved = left.stackCount == 0;
                if (resolved && !stacked) throw new InvalidOperationException("SA 灵气未经过堆叠");
                foreach (var v in views)
                {
                    var player = v.players[0];
                    var field = player.battlefield;
                    var other = field.Single(c => c.printingKey == thopter && c.id != target);
                    if (other.power != 0 || other.toughness != 2 || other.attachedByIds?.Length > 0)
                        throw new InvalidOperationException("SA 灵气影响了同名的另一张牌");
                    if (!resolved)
                    {
                        var item = v.stackItems.Single();
                        if (item.kind != "spell" || item.source.printingKey != aura || item.targets.Single().id != target ||
                            field.Any(c => c.printingKey == aura))
                            throw new InvalidOperationException("SA 灵气堆叠或进场时机错误");
                        stacked = true;
                    }
                    else if (lethal)
                    {
                        if (field.Length != 2 || !player.graveyardCards.Select(c => c.printingKey)
                            .ToHashSet().SetEquals(new[] { thopter, aura }))
                            throw new InvalidOperationException("SA 零防御力生物与灵气未进入坟场");
                    }
                    else
                    {
                        var host = field.Single(c => c.id == target);
                        var attached = field.Single(c => c.printingKey == aura);
                        if (attached.attachedToKind != "card" || attached.attachedToId != target ||
                            host.attachedByIds.Single() != attached.id)
                            throw new InvalidOperationException("SA 灵气附着对象错误");
                        if (grounded)
                        {
                            if (host.keywords.Single() != "DEFENDER" || host.originalKeywordDetails.Single() != "FLYING" ||
                                host.currentKeywordDetails.Single() != "DEFENDER" || host.grantedKeywords.Single() != "DEFENDER" ||
                                other.keywords.Single() != "FLYING" || host.power != 0 || host.toughness != 2)
                                throw new InvalidOperationException("SA 灵气增减异能错误");
                        }
                        else if (host.power != 1 || host.toughness != 3 || !host.hasStatBaseline ||
                            host.basePower != 0 || host.baseToughness != 2)
                            throw new InvalidOperationException("SA 灵气附着或身材错误");
                    }
                }
                if (resolved) return null;
            }
            if (r.kind == "InputSelectTargets")
            {
                if (r.sourceCard?.printingKey != aura || r.abilityText != rule || r.seat != 1)
                    throw new InvalidOperationException("SA 灵气选目标说明错误");
                target = left.players[0].battlefield.Last(c => c.printingKey == thopter).id;
                choice = "card:" + target;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" && left.stackCount == 0)
            {
                string key = sequence[played++];
                choice = "card:" + left.players[0].hand.First(c => c.printingKey == key).id;
            }
            return choice;
        });
    }

    private static void VerifyTapToken(bool optional)
    {
        const string hopper = "MOM/260";
        string land = optional ? "2ED/285" : "2ED/281";
        string source = optional ? "MOR/25" : "SCD/2";
        int cost = optional ? 3 : 2;
        bool paid = false, stacked = false, accepted = false;
        RunScenario("SA 横置派兵", new[] { Entry(land, 30), Entry(source, 15), Entry(hopper, 15) }, (views, r) =>
        {
            var left = views[0];
            string choice = "ok";
            if (paid)
            {
                foreach (var view in views)
                {
                    var field = view.players[0].battlefield;
                    if (!field.Single(c => c.printingKey == source).tapped)
                        throw new InvalidOperationException("SA 召集未横置派兵来源");
                    if (view.stackCount == 2)
                    {
                        var trigger = view.stackItems[0];
                        if (trigger.source.printingKey != source || !trigger.description.Contains("派出") ||
                            trigger.description.StartsWith("你可以") != optional || field.Any(c => c.token))
                            throw new InvalidOperationException("SA 召集触发错误");
                        stacked = true;
                    }
                    if (view.stackCount == 0)
                    {
                        var token = field.Single(c => c.token);
                        if (!stacked || optional != accepted || token.tokenSourcePrintingKey != source ||
                            token.tapped || token.attacking || token.ownerSeat != 1 || token.power != 1 ||
                            token.toughness != 1 || !field.Any(c => c.printingKey == hopper) ||
                            (!optional && !token.keywords.Contains("LIFELINK")))
                            throw new InvalidOperationException("SA 横置派兵结果错误");
                    }
                }
                if (left.stackCount == 0) return null;
            }
            if (r.kind == "InputConfirm")
            {
                if (!optional || !stacked || r.seat != 1 || !r.message.Contains("是否派出"))
                    throw new InvalidOperationException("SA 可选派兵提示错误");
                choice = "yes";
                accepted = true;
            }
            else if (r.kind == "InputSelectCardsFromList" && r.message.Contains("召集"))
            {
                if (r.selectedCount == 0) choice = r.options.Single(o => o.card?.printingKey == source).id;
                else paid = true;
            }
            else if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                choice = r.options.First(o => !o.selected).id;
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.turnSeat == 1 &&
                     left.phase == "MAIN1" && left.stackCount == 0)
            {
                var own = left.players[0];
                string key = own.battlefield.Count(c => c.land) < Math.Min(cost, (left.turn + 1) / 2) ? land :
                    left.turn == cost * 2 - 1 && !own.battlefield.Any(c => c.printingKey == source) ? source :
                    left.turn == cost * 2 + 1 ? hopper : null;
                if (key != null) choice = "card:" + own.hand.First(c => c.printingKey == key).id;
            }
            return choice;
        });
    }

    private static void VerifyConvoke()
    {
        const string forest = "10E/380", thopter = "10E/336", hopper = "MOM/260";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(forest, 20));
        decks[0].cards.Add(Entry(thopter, 26));
        decks[0].cards.Add(Entry(hopper, 14));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 召集测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-convoke", 1,
            aiSeats: Array.Empty<int>());
        var sequence = new[] { forest, thopter, thopter, hopper, hopper };
        int played = 0, selected = 0;
        bool confirmed = false, stacked = false;
        var clock = Stopwatch.StartNew();
        for (int step = 0; step < 50; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 20000)
                throw new InvalidOperationException(session.Failure ?? "SA 召集超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var r = (left.awaitingInput ? left : right).request;
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (played >= 4)
            {
                foreach (var view in new[] { left, right, session.GetView(3).forge })
                {
                    var field = view.players[0].battlefield;
                    if (field.Count(c => c.printingKey == thopter) != 2 ||
                        field.Count(c => c.printingKey == forest) != 1 ||
                        field.Any(c => c.tapped != (confirmed && c.printingKey != hopper)))
                        throw new InvalidOperationException("SA 召集选择或支付状态不同步");
                    if (confirmed && (view.stackCount == 0
                        ? !stacked || field.Single(c => c.printingKey == hopper).tapped
                        : view.stackItems.Single().source.printingKey != hopper))
                        throw new InvalidOperationException("SA 召集堆叠或结算错误");
                }
                if (confirmed && left.stackCount == 0) return;
                stacked |= confirmed;
            }
            if (r.kind == "InputSelectCardsFromList")
            {
                var options = r.options.Where(o => o.card != null).ToArray();
                var ids = left.players[0].battlefield.Where(c => c.printingKey == thopter).Select(c => c.id);
                if (r.seat != 1 || r.minCount != 0 || r.maxCount != 2 || r.selectedCount != selected ||
                    options.Length != 2 || options.Any(o => o.card.zone != "Battlefield") ||
                    !ids.OrderBy(id => id).SequenceEqual(options.Select(o => o.card.id).OrderBy(id => id)) ||
                    options.Count(o => o.selected) != selected || !r.message.Contains("召集"))
                    throw new InvalidOperationException("SA 召集支付候选错误");
                if (played == 4 && selected == 1) { choice = "cancel"; selected = 0; }
                else if (selected < 2) { choice = options.First(o => !o.selected).id; selected++; }
                else confirmed = true;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" &&
                     left.stackCount == 0 && played < sequence.Length)
            {
                string key = sequence[played++];
                choice = "card:" + left.players[0].hand.First(c => c.printingKey == key).id;
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException($"SA 召集操作失败 {r.kind} {choice}");
        }
        throw new InvalidOperationException("SA 未完成召集测试");
    }

    // These action scripts require specific cards on specific turns. Keep the
    // complete registered deck, but avoid depending on a particular RNG sequence.
    private static void SetOpening(OnlineRoomConfig config, DeckDefinition deck, params string[] opening)
    {
        var rest = deck.cards.SelectMany(c => Enumerable.Repeat(c.PrintingKey, c.count)).ToList();
        foreach (var key in opening)
            if (!rest.Remove(key)) throw new InvalidOperationException("起手设置缺少牌张 " + key);
        config.noShuffle = true;
        deck.mainOrder.Clear();
        deck.mainOrder.AddRange(opening);
        deck.mainOrder.AddRange(rest);
    }

    // Return the next option id, or null after checking the final snapshot.
    private static void RunScenario(string title, DeckEntry[] cards,
        Func<DuelSeatView[], DuelRequest, string> next, string opponentCard = "10E/368",
        DeckEntry[] opponentDeck = null, int scenarioTimeoutMs = 20000,
        string[] opening = null, string[] opponentOpening = null)
    {
        var a = new DeckDefinition { format = "none" };
        var b = new DeckDefinition { format = "none" };
        foreach (var card in cards) a.cards.Add(card);
        foreach (var card in opponentDeck ?? new[] { Entry(opponentCard, 60) }) b.cards.Add(card);
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (opening != null) SetOpening(config, a, opening);
        if (opponentOpening != null) SetOpening(config, b, opponentOpening);
        if (!OnlineMatchService.CanUseSaDuel(config, a, b))
            throw new InvalidOperationException(title + "测试牌组未接入");
        using var session = new OnlineMatchSession(null, new[] { a, b }, 819, config, "sa-scenario", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        for (int step = 0; step < 300; step++)
        {
            long deadline = Math.Min(scenarioTimeoutMs, clock.ElapsedMilliseconds + 20000);
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < deadline)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= deadline)
                throw new InvalidOperationException(session.Failure ??
                    $"{title} 第 {step + 1} 步超时，累计 {clock.ElapsedMilliseconds} ms");
            var views = new[] { session.GetView(1).forge, session.GetView(2).forge, session.GetView(3).forge };
            var r = (views[0].awaitingInput ? views[0] : views[1]).request;
            if (views[2].request != null || views[1].players[0].hand?.Length > 0 ||
                views[2].players.Any(p => p.hand?.Length > 0))
                throw new InvalidOperationException(title + "泄露了手牌或操作请求");
            string choice = r.kind == "InputMulligan" ? "keep" : next(views, r);
            if (choice == null) return;
            SubmitChoice(session, r, choice);
        }
        throw new InvalidOperationException(title + "未完成验证");
    }

    public static void VerifyStaticScopes()
    {
        const string thopter = "10E/336", plains = "10E/364", swamp = "10E/372";
        foreach (var (source, land, cost) in new[] {
            ("TMP/24", plains, 4), ("HML/14", plains, 4), ("7ED/128", swamp, 1), ("MRD/71", swamp, 3)
        })
        {
            RunScenario("SA 持续效应 " + source, new[] { Entry(source, 12), Entry(thopter, 4), Entry(land, 44) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                if (own.battlefield.Any(c => c.printingKey == source))
                {
                    foreach (var view in views)
                    {
                        var field = view.players[0].battlefield;
                        var host = field.Single(c => c.printingKey == thopter);
                        bool stripped = source == "TMP/24", flyingBonus = source == "HML/14";
                        if (host.power != (stripped || flyingBonus ? 1 : 0) ||
                            host.toughness != (stripped ? 1 : flyingBonus ? 3 : 2) ||
                            host.keywords.Contains("FLYING") == stripped ||
                            (stripped && (!string.IsNullOrEmpty(host.currentRules) || !host.originalRules.Contains("Flying"))) ||
                            (source == "7ED/128" && (!host.hasColorBaseline || host.currentColors != 4)) ||
                            (source == "MRD/71" && field.Single(c => c.printingKey == source).power != 2))
                            throw new InvalidOperationException("SA 持续效应在玩家或观战视图中错误 " + source);
                    }
                    return null;
                }
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
                string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
                int lands = own.battlefield.Count(c => c.printingKey == land);
                if (lands < (left.turn + 1) / 2) return Play(land);
                if (!own.battlefield.Any(c => c.printingKey == thopter)) return Play(thopter);
                return lands >= cost ? Play(source) : "ok";
            }, opening: new[] { land, thopter, source, land, land, land });
        }
    }

    public static void VerifyGrantedProvoke()
    {
        const string hunter = "LGN/102", metallic = "H09/1", mountain = "10E/376";
        foreach (bool accept in new[] { true, false })
        {
            int target = 0;
            bool answered = false, submitted = false;
            RunScenario("SA 获得挑衅", new[] { Entry(hunter, 12), Entry(metallic, 4), Entry(mountain, 44) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                var blockers = views[1].players[1].battlefield;
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.seat == 2 && left.turn == 2 && left.phase == "MAIN1" && left.stackCount == 0 && blockers.Length < 2)
                    return "card:" + views[1].players[1].hand[0].id;
                if (left.turn == 3 && r.kind == "InputAttack")
                    return own.battlefield.Any(c => c.attacking) ? "ok" :
                        "attack:" + own.battlefield.Single(c => c.printingKey == metallic).id + ":player:2";
                if (r.kind == "InputSelectTargets")
                {
                    if (r.seat != 1 || !r.message.Contains("挑衅") || blockers.Length != 2)
                        throw new InvalidOperationException("SA 挑衅选择目标错误");
                    target = blockers[0].id;
                    return "card:" + target;
                }
                if (r.kind == "InputConfirm")
                {
                    if (target == 0 || r.seat != 1 || !r.message.Contains("重置目标生物"))
                        throw new InvalidOperationException("SA 挑衅可选结算错误");
                    answered = true;
                    return accept ? "yes" : "no";
                }
                if (r.kind == "InputBlock")
                {
                    bool required = accept && !blockers.Any(c => c.id == target && c.blocking);
                    if (!answered || r.seat != 2 || r.options.Any(o => o.id == "ok") == required)
                        throw new InvalidOperationException("SA 挑衅未正确限制阻挡");
                    if (required) return "block:" + target + ":" + own.battlefield.Single(c => c.printingKey == metallic).id;
                    submitted = true;
                    return "ok";
                }
                if (left.turn == 3 && left.phase == "MAIN2")
                {
                    if (!submitted || views.Any(v => v.players[1].life != (accept ? 20 : 19)))
                        throw new InvalidOperationException("SA 挑衅战斗伤害错误");
                    return null;
                }
                if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
                string source = left.turn == 1 ? metallic : hunter;
                if (own.battlefield.Any(c => c.printingKey == source)) return "ok";
                string play = own.battlefield.Count(c => c.printingKey == mountain) < (left.turn + 1) / 2 ? mountain : source;
                return "card:" + own.hand.First(c => c.printingKey == play).id;
            }, "DCI/61", opening: new[] { mountain, metallic, mountain, hunter });
        }
    }

    private static void VerifySliverBoost()
    {
        const string sliver = "M14/38", automaton = "J22/803", plains = "10E/364";
        RunScenario("SA 裂片妖与化形", new[] { Entry(sliver, 12), Entry(automaton, 4), Entry(plains, 44) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (own.battlefield.Any(c => c.printingKey == sliver))
            {
                foreach (var view in views)
                {
                    var field = view.players[0].battlefield;
                    var ally = field.Single(c => c.printingKey == automaton);
                    var lord = field.Single(c => c.printingKey == sliver);
                    if (ally.power != 1 || ally.toughness != 2 || lord.power != 2 || lord.toughness != 3)
                        throw new InvalidOperationException("SA 裂片妖强化在玩家或旁观者视图中错误");
                }
                return null;
            }
            // The second seat plays no lands and must discard in cleanup.
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
            string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
            int lands = own.battlefield.Count(c => c.printingKey == plains);
            if (lands < (left.turn + 1) / 2) return Play(plains);
            if (!own.battlefield.Any(c => c.printingKey == automaton)) return Play(automaton);
            if (own.battlefield.Single(c => c.printingKey == automaton).toughness != 1)
                throw new InvalidOperationException("SA 族群强化提前生效");
            return lands >= 3 ? Play(sliver) : "ok";
        }, opening: new[] { plains, automaton, plains, plains, sliver });
    }

    private static void VerifyRecovery(string source, string sample, string land, int cost, string kind, string rule,
        bool? optionalChoice = null)
    {
        int target = 0, other = 0, before = -1;
        bool canceled = false, confirmed = false;
        RunScenario("SA 同名牌回手 " + source, new[] { Entry(source, 12), Entry(sample, 19), Entry(land, 29) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (target != 0)
            {
                if (r.kind == "InputConfirm")
                {
                    if (!optionalChoice.HasValue || confirmed || before < 0 || r.seat != 1 ||
                        !r.message.Contains("是否将目标生物牌") || !own.graveyardCards.Any(c => c.id == target))
                        throw new InvalidOperationException("SA 可选回手确认时机错误 " + source);
                    confirmed = true;
                    return optionalChoice.Value ? "yes" : "no";
                }
                if (left.stackCount > 0 && before < 0) before = own.handCount;
                foreach (var view in views)
                {
                    var p = view.players[0];
                    if (!p.graveyardCards.Any(c => c.id == other) ||
                        (kind == "ability" && !p.graveyardCards.Any(c => c.printingKey == source)))
                        throw new InvalidOperationException("SA 同名牌或牺牲费用去向错误 " + source);
                    if (view.stackCount == 0)
                    {
                        bool take = optionalChoice ?? true;
                        if (before < 0 || confirmed != optionalChoice.HasValue || p.handCount != before + (take ? 1 : 0)
                            || p.graveyardCards.Any(c => c.id == target) == take)
                            throw new InvalidOperationException("SA 回手目标或数量错误 " + source);
                        continue;
                    }
                    var item = view.stackItems.Single();
                    var dest = item.targets.Single();
                    if (item.kind != kind || item.source.printingKey != source || item.description != rule ||
                        dest.id != target || dest.ownerSeat != 1 || dest.zone != "Graveyard" ||
                        dest.card?.printingKey != sample || !p.graveyardCards.Any(c => c.id == target))
                        throw new InvalidOperationException("SA 坟墓场连线或生效时机错误 " + source);
                }
                return left.stackCount == 0 ? null : "ok";
            }
            if (r.kind == "InputSelectTargets")
            {
                var cards = own.graveyardCards.Where(c => c.printingKey == sample).ToArray();
                if (r.seat != 1 || r.sourceCard?.printingKey != source || cards.Length != 2 ||
                    r.abilityText != (kind == "ability" ? "{W}，牺牲此生物：" : "") + rule ||
                    cards.Any(c => !r.options.Any(o => o.card?.id == c.id && o.card.zone == "Graveyard")) ||
                    r.options.Any(o => o.id == "cancel") == (kind == "trigger"))
                    throw new InvalidOperationException("SA 坟墓场选项错误 " + source);
                if (kind != "trigger" && !canceled)
                {
                    canceled = true;
                    return "cancel";
                }
                other = cards[0].id;
                target = cards[1].id;
                return "card:" + target;
            }
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.seat == 1 ? "card:" + own.hand.First(c => c.printingKey == sample).id
                    : r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0 ||
                own.graveyardCards.Length < 2) return "ok";
            int lands = own.battlefield.Count(c => c.printingKey == land);
            if (lands < cost)
                return lands < (left.turn - 5) / 2 ? "card:" + own.hand.First(c => c.printingKey == land).id : "ok";
            if (kind == "ability" && own.battlefield.Any(c => c.printingKey == source))
                return own.battlefield.Any(c => c.land && !c.tapped)
                    ? "card:" + own.battlefield.Single(c => c.printingKey == source).id : "ok";
            return "card:" + own.hand.First(c => c.printingKey == source).id;
        }, opening: new[] { sample, sample, source, land, land, land, land });
    }

    private static void VerifyMandatoryBlocks()
    {
        foreach (var key in new[] { "M10/199", "DOM/162", "VIS/98" })
        {
            int needed = key == "DOM/162" ? 1 : 2;
            int cost = key == "VIS/98" ? 5 : 4;
            string land = key == "VIS/98" ? "10E/376" : "10E/380";
            bool removed = false, committed = false, damage = false;
            RunScenario("SA 强制阻挡 " + key, new[] { Entry(key, 12), Entry(land, 48) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                var blockers = views[1].players[1].battlefield;
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.kind == "InputBlock")
                {
                    int count = blockers.Count(c => c.blocking);
                    if (r.seat != 2 || blockers.Length != 2 || r.options.Any(o => o.id == "ok") != (count >= needed) ||
                        left.players[1].battlefield.Any(c => c.blocking) || views[2].players[1].battlefield.Any(c => c.blocking))
                        throw new InvalidOperationException("SA 强制阻挡确认门槛或暂选可见性错误");
                    if (count == needed && !removed)
                    {
                        removed = true;
                        return "block-remove:" + blockers.First(c => c.blocking).id;
                    }
                    if (count == needed) { committed = true; return "ok"; }
                    return "block:" + blockers.First(c => !c.blocking).id + ":" + own.battlefield.Single(c => c.printingKey == key).id;
                }
                if (committed)
                {
                    if (r.options.Any(o => o.id == "confirm-amount"))
                    {
                        damage = true;
                        return "confirm-amount";
                    }
                    if (left.phase == "MAIN2")
                    {
                        if (damage != (needed == 2) || views.Any(v => v.players[1].life != 20 || v.players[1].battlefield.Length != 1))
                            throw new InvalidOperationException("SA 强制阻挡后的伤害分配错误");
                        return null;
                    }
                    return "ok";
                }
                if (r.seat == 2 && left.turn == 2 && left.phase == "MAIN1" && left.stackCount == 0 && blockers.Length < 2)
                    return "card:" + views[1].players[1].hand[0].id;
                if (r.seat != 1 || left.turnSeat != 1) return "ok";
                if (r.kind == "InputAttack" && left.turn == 2 * cost + 1)
                    return own.battlefield.Any(c => c.attacking) ? "ok" : "attack-all";
                if (left.phase != "MAIN1" || left.stackCount != 0 || own.battlefield.Any(c => c.printingKey == key)) return "ok";
                int lands = own.battlefield.Count(c => c.printingKey == land);
                if (lands < cost && lands >= (left.turn + 1) / 2) return "ok";
                return "card:" + own.hand.First(c => c.printingKey == (lands < cost ? land : key)).id;
            }, "10E/336");
        }
    }

    private static void VerifyCompetingBlocks()
    {
        const string unicorn = "M10/199", land = "10E/380";
        const string jackal = "M10/143", mountain = "10E/376", thopter = "10E/336";
        foreach (bool restricted in new[] { false, true })
        foreach (bool split in new[] { false, true })
        {
            var defense = restricted ? new[] { Entry(jackal, 24), Entry(mountain, 36) } : new[] { Entry(thopter, 60) };
            int size = restricted ? 2 : 3;
            int combinations = restricted ? 9 : 27;
            int next = 0;
            bool committed = false, visible = false, damage = false;
            RunScenario("SA 双独角兽阻挡", new[] { Entry(unicorn, 22), Entry(land, 38) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                var defender = views[1].players[1];
                var blockers = defender.battlefield.Where(c => c.printingKey != mountain).OrderBy(c => c.id).ToArray();
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.kind == "InputBlock")
                {
                    var attackers = own.battlefield.Where(c => c.attacking).OrderBy(c => c.id).ToArray();
                    if (r.seat != 2 || blockers.Length != size || attackers.Length != 2 ||
                        r.options.Any(o => o.id == "ok") != blockers.All(c => c.blocking) ||
                        views.Where((_, i) => i != 1).Any(v => v.players[1].battlefield.Any(c =>
                            c.blocking || c.blockedAttackerIds?.Length > 0)))
                        throw new InvalidOperationException("SA 双独角兽确认门槛或暂选可见性错误");
                    // Exercise every idle/left/right combination, including direct reassignment.
                    while (next <= combinations)
                    {
                        int code = next;
                        foreach (var b in blockers)
                        {
                            int digit = next < combinations ? code % 3 : (split && b == blockers[0] ? 2 : 1);
                            code /= 3;
                            int target = digit == 0 ? 0 : attackers[digit - 1].id;
                            if ((b.blockedAttackerIds?.SingleOrDefault() ?? 0) != target)
                                return target == 0 ? "block-remove:" + b.id : "block:" + b.id + ":" + target;
                        }
                        next++;
                    }
                    committed = true;
                    return "ok";
                }
                if (committed)
                {
                    if (!visible)
                    {
                        if (views.Any(v => v.players[1].battlefield.Where(c => c.blocking)
                            .Select(c => c.blockedAttackerIds.Single()).Distinct().Count() != (split ? 2 : 1)))
                            throw new InvalidOperationException("SA 双独角兽公开阻挡目标错误");
                        visible = true;
                    }
                    if (r.options.Any(o => o.id == "confirm-amount"))
                    {
                        damage = true;
                        return "confirm-amount";
                    }
                    if (left.phase == "MAIN2")
                    {
                        int survivingAttackers = restricted ? (split ? 0 : 1) : 2;
                        int survivingBlockers = restricted ? (split ? 0 : 1) : (split ? 1 : 2);
                        if (damage != (!restricted || !split) || views.Any(v => v.players[1].life != (split ? 20 : 18) ||
                            v.players[0].battlefield.Count(c => c.printingKey == unicorn) != survivingAttackers ||
                            v.players[1].battlefield.Count(c => c.printingKey != mountain) != survivingBlockers))
                            throw new InvalidOperationException("SA 双独角兽伤害结算错误");
                        return null;
                    }
                    return "ok";
                }
                if (r.seat == 2 && left.turnSeat == 2 && left.phase == "MAIN1" && left.stackCount == 0 &&
                    blockers.Length < (restricted ? Math.Min(2, left.turn / 2) : 3))
                {
                    string key = !restricted ? thopter : defender.battlefield.Length == 0 ? mountain : jackal;
                    return "card:" + defender.hand.First(c => c.printingKey == key).id;
                }
                if (r.seat != 1 || left.turnSeat != 1) return "ok";
                if (r.kind == "InputAttack" && left.turn == 11)
                    return own.battlefield.Any(c => c.attacking) ? "ok" : "attack-all";
                if (left.phase != "MAIN1" || left.stackCount != 0) return "ok";
                int lands = own.battlefield.Count(c => c.printingKey == land);
                if (lands < 4 && lands >= (left.turn + 1) / 2 ||
                    lands == 4 && own.battlefield.Count(c => c.printingKey == unicorn) >= Math.Min(2, (left.turn - 5) / 2))
                    return "ok";
                return "card:" + own.hand.First(c => c.printingKey == (lands < 4 ? land : unicorn)).id;
            // This scenario plays 11 turns and enumerates up to 27 blocking assignments.
            // Keep the per-reply deadline and the 300-step cap for all four games.
            }, opponentDeck: defense, scenarioTimeoutMs: 60000, opening: new[] { land, land, land, land, unicorn, unicorn },
                opponentOpening: restricted ? new[] { mountain, jackal, jackal } : null);
        }
    }

    private static void VerifySuspend()
    {
        const string knight = "FUT/10", plains = "10E/364";
        foreach (bool accept in new[] { false, true })
        {
            bool answered = false, cast = false;
            var upkeeps = new System.Collections.Generic.HashSet<int>();
            RunScenario("SA 延缓", new[] { Entry(knight, 12), Entry(plains, 48) }, (views, r) =>
            {
                var v = views[0];
                var own = v.players[0];
                if (v.turn > 7) throw new InvalidOperationException("SA 延缓未完成");
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.kind == "dialog" && r.seat == 1)
                    return "choice:0";
                if (v.stackCount > 0)
                {
                    foreach (var view in views)
                    {
                        var top = view.stackItems[0];
                        if (top.source.printingKey != knight)
                            throw new InvalidOperationException("SA 延缓来源错误");
                        if (top.kind == "trigger")
                        {
                            var ex = view.players[0].exileCards.Single();
                            if (top.source.zone != "Exile" || !top.description.StartsWith("延缓") || ex.printingKey != knight)
                                throw new InvalidOperationException("SA 延缓触发来源错误");
                            if (top.description.Contains("移去"))
                            {
                                if (ex.counters.Single(c => c.kind == "TIME").count != (9 - v.turn) / 2)
                                    throw new InvalidOperationException("SA 延缓计时错误");
                                upkeeps.Add(v.turn);
                            }
                        }
                        else if (top.kind == "spell" && top.castFrom == "Exile") cast = true;
                        else throw new InvalidOperationException($"SA 延缓施放区域错误 {top.kind} / {top.castFrom} / {top.source.zone} / T{v.turn} {r.kind} seat{r.seat} view{Array.IndexOf(views, view)}");
                    }
                }
                if (r.kind == "InputConfirm")
                {
                    if (answered || r.seat != 1 || v.turn != 7 || !r.message.Contains("延缓") ||
                        !upkeeps.SetEquals(new[] { 3, 5, 7 })) throw new InvalidOperationException("SA 延缓时机错误");
                    answered = true;
                    return accept ? "yes" : "no";
                }
                if (answered && v.phase == "MAIN1" && v.stackCount == 0)
                {
                    foreach (var view in views)
                    {
                        var side = view.players[0];
                        if (cast != accept || (accept ? side.battlefield.Single(c => c.printingKey == knight).summoningSick :
                            side.exileCards.Single().printingKey != knight))
                            throw new InvalidOperationException("SA 延缓施放或拒绝结果错误");
                    }
                    return null;
                }
                if (v.turn == 1 && r.seat == 1 && v.phase == "MAIN1" && own.exileCards.Length == 0)
                    return "card:" + own.hand.First(c => c.printingKey == (own.battlefield.Length == 0 ? plains : knight)).id;
                return "ok";
            });
        }
    }

    private static void VerifyDevour()
    {
        const string elder = "ALA/117", helper = "SOM/174", mountain = "10E/376";
        foreach (bool sacrifice in new[] { false, true })
        {
            bool chosen = false;
            RunScenario("SA 吞噬", new[] { Entry(elder, 12), Entry(helper, 12), Entry(mountain, 36) }, (views, r) =>
            {
                var v = views[0];
                var own = v.players[0];
                if (v.turn > 5) throw new InvalidOperationException("SA 吞噬未完成");
                if (r.kind == "InputSelectCardsFromList" && r.message.Contains("吞噬"))
                {
                    string id = "card:" + own.battlefield.Single(c => c.printingKey == helper).id;
                    if (r.seat != 1 || !r.options.Any(o => o.id == id) || r.options.Any(o => o.id != id && o.id != "ok"))
                        throw new InvalidOperationException("SA 吞噬候选错误");
                    if (chosen) return "ok";
                    chosen = true;
                    return sacrifice ? id : "ok";
                }
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (chosen && v.stackCount == 0 && own.battlefield.Any(c => c.printingKey == elder))
                {
                    foreach (var view in views)
                    {
                        var field = view.players[0].battlefield;
                        var card = field.Single(c => c.printingKey == elder);
                        int bonus = sacrifice ? 3 : 0;
                        if (field.Any(c => c.printingKey == helper) == sacrifice ||
                            card.power != 1 + bonus || card.toughness != 1 + bonus ||
                            (card.counters?.SingleOrDefault(c => c.kind == "P1P1")?.count ?? 0) != bonus)
                            throw new InvalidOperationException("SA 吞噬牺牲或指示物同步错误");
                    }
                    return null;
                }
                if (r.seat == 1 && v.turnSeat == 1 && v.phase == "MAIN1" && v.stackCount == 0)
                {
                    int lands = own.battlefield.Count(c => c.printingKey == mountain);
                    string play = lands < (v.turn + 1) / 2 ? mountain :
                        !own.battlefield.Any(c => c.printingKey == helper) ? helper : lands == 3 ? elder : "";
                    if (play != "") return "card:" + own.hand.First(c => c.printingKey == play).id;
                }
                return "ok";
            });
        }
    }

    private static void VerifyTeamChoices()
    {
        const string helper = "SOM/174", plains = "10E/364";
        foreach (var (key, mana) in new[] { ("2ED/4", 1), ("GRN/1", 3) })
        {
            bool band = mana == 1, picked = false, assigned = false, triggered = false;
            int turn = mana * 2 + 1;
            RunScenario("SA 结合与训导 " + key, new[] { Entry(key, 12), Entry(helper, 12), Entry(plains, 36) }, (views, r) =>
            {
                var v = views[0];
                var own = v.players[0];
                var enemy = views[1].players[1];
                if (v.turn > turn) throw new InvalidOperationException("SA 未完成攻击选择");
                if (r.kind == "InputSelectCardsFromList" && r.message.Contains("结合"))
                {
                    if (!band || r.seat != 1) throw new InvalidOperationException("SA 结合席位错误");
                    if (picked) return "ok";
                    picked = true;
                    return "card:" + own.battlefield.Single(c => c.printingKey == helper).id;
                }
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.seat == 2 && band && v.turn == 2 && v.phase == "MAIN1" &&
                    v.stackCount == 0 && enemy.battlefield.Length == 0) return "card:" + enemy.hand[0].id;
                if (r.kind == "InputAttack" && v.turn == turn)
                    return r.options.Any(o => o.id == "reset-attacks") ? "ok" : "attack-all";
                if (r.kind == "InputBlock" && band)
                    return enemy.battlefield[0].blocking ? "ok" :
                        $"block:{enemy.battlefield[0].id}:{own.battlefield.Single(c => c.printingKey == helper).id}";
                if (r.kind == "AssignAmount")
                {
                    if (!picked || r.seat != 1 || r.allocations.Length != 2)
                        throw new InvalidOperationException("SA 结合伤害分配错误");
                    assigned = true;
                    return "confirm-amount";
                }
                if (!band && v.turn == turn && v.stackCount > 0)
                {
                    if (views.Any(x => x.stackItems[0].source.printingKey != key ||
                        !x.stackItems[0].description.StartsWith("训导"))) throw new InvalidOperationException("SA 训导来源错误");
                    triggered = true;
                }
                if (v.turn == turn && v.phase == "MAIN2")
                {
                    if (band ? !assigned || enemy.life != 20 :
                        !triggered || views.Any(x => x.players[0].battlefield.Single(c => c.printingKey == helper).power != 2))
                        throw new InvalidOperationException("SA 结合或训导结果错误");
                    return null;
                }
                if (r.seat == 1 && v.turn < turn && v.turnSeat == 1 && v.phase == "MAIN1" && v.stackCount == 0)
                {
                    int lands = own.battlefield.Count(c => c.printingKey == plains);
                    string play = lands < (v.turn + 1) / 2 ? plains :
                        !own.battlefield.Any(c => c.printingKey == helper) ? helper :
                        lands == mana && !own.battlefield.Any(c => c.printingKey == key) ? key : "";
                    if (play != "") return "card:" + own.hand.First(c => c.printingKey == play).id;
                }
                return "ok";
            }, band ? helper : "10E/368");
        }
    }

    private static void VerifyDiscardWindows()
    {
        const string land = "JOU/163", looter = "M10/61", imp = "MH2/89", attendant = "AKH/22", dragon = "MH2/35";
        foreach (var test in new[] { (imp, true), (imp, false), (attendant, true), (dragon, true) })
        {
            var (key, accept) = test;
            bool madness = key == imp, discarded = false, stacked = false, answered = false, cast = false;
            int lands = madness ? 3 : key == dragon ? 4 : 5;
            RunScenario("SA 弃牌后异能", new[] { Entry(key,12), Entry(looter,12), Entry(land,36) }, (views,r) =>
            {
                var v = views[0];
                var side = v.players[0];
                if (v.turn > lands * 2 - 1) throw new InvalidOperationException("未完成弃牌后异能 " + key);
                if (r.kind == "InputSelectCardsFromList")
                {
                    if (r.options.Any(o => o.id == "ok")) return "ok";
                    if (r.seat == 2) return r.options.First(o => !o.selected).id;
                    if (discarded) throw new InvalidOperationException("重复弃牌");
                    discarded = true;
                    return "card:" + side.hand.First(c => c.printingKey == key).id;
                }
                if (v.stackCount > 0)
                {
                    foreach (var view in views)
                    {
                        var top = view.stackItems[0];
                        if (top.source.printingKey == looter) continue;
                        if (top.source.printingKey != key || !discarded)
                            throw new InvalidOperationException("弃牌来源错误");
                        if (madness && top.kind == "spell")
                        {
                            if (!answered || !accept || top.castFrom != "Exile")
                                throw new InvalidOperationException("疯魔施放区域错误");
                            cast = true;
                        }
                        else
                        {
                            if (top.kind != (madness ? "trigger" : "ability") ||
                                top.source.zone != (madness ? "Exile" : "Graveyard") ||
                                !top.description.StartsWith(madness ? "疯魔" : key == dragon ? "永生" : "遗存") ||
                                view.players[0].exileCards.Single().printingKey != key)
                                throw new InvalidOperationException("弃牌后堆叠显示错误 " + key);
                            stacked = true;
                        }
                    }
                    return "ok";
                }
                if (r.kind == "InputConfirm")
                {
                    if (!madness || !stacked || answered || r.seat != 1 || !r.message.Contains("疯魔"))
                        throw new InvalidOperationException("疯魔窗口错误");
                    answered = true;
                    return accept ? "yes" : "no";
                }
                if (r.kind != "InputPassPriority" || r.seat != 1 || v.phase != "MAIN1") return "ok";
                if (stacked)
                {
                    foreach (var view in views)
                    {
                        var player = view.players[0];
                        if (madness && (!answered || cast != accept || player.exileCards.Length != 0))
                            throw new InvalidOperationException("疯魔结算错误");
                        if (!accept)
                        {
                            if (player.graveyardCards.Single().printingKey != key)
                                throw new InvalidOperationException("拒绝疯魔未进坟墓场");
                            continue;
                        }
                        var body = player.battlefield.Single(c => c.printingKey == key);
                        if (body.token == madness || (!madness && (body.tokenSourcePrintingKey != key ||
                            !body.currentType.Contains("Zombie") || !string.IsNullOrEmpty(body.manaCost) ||
                            body.currentColors != (key == dragon ? 4 : 1) || body.power != (key == dragon ? 4 : 3) ||
                            body.toughness != body.power || !body.keywords.Contains("FLYING"))))
                            throw new InvalidOperationException("弃牌后生物信息错误 " + key);
                    }
                    return null;
                }
                if (side.battlefield.Count(c => c.land) < (v.turn+1)/2)
                    return "card:" + side.hand.First(c => c.printingKey == land).id;
                if (v.turn == 3 && !side.battlefield.Any(c => c.printingKey == looter))
                    return "card:" + side.hand.First(c => c.printingKey == looter).id;
                if (v.turn == lands * 2 - 1)
                    return "card:" + (discarded ? side.graveyardCards.Single(c => c.printingKey == key) :
                        side.battlefield.Single(c => c.printingKey == looter)).id;
                return "ok";
            });
        }
    }

    private static void VerifyGraveAbilities()
    {
        const string helper = "SOM/174", swamp = "10E/372";
        foreach (string key in new[] { "RTR/222", "ALA/74" })
        {
            bool scavenge = key == "RTR/222", aimed = false, activated = false, returned = false, delayed = false;
            RunScenario("SA 坟墓场启动 " + key, new[] { Entry(key, 12), Entry(helper, 12), Entry(swamp, 36) }, (views, r) =>
            {
                var v = views[0];
                var own = v.players[0];
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.seat == 1 ? "card:" + own.hand.First(c => c.printingKey == key).id
                        : r.options.First(o => !o.selected).id;
                if (v.turn < 5) return "ok";
                if (v.turn > 5) throw new InvalidOperationException("SA 坟墓场启动未完成 " + key);
                if (r.kind == "InputSelectTargets")
                {
                    if (!scavenge || r.seat != 1 || r.sourceCard?.printingKey != key ||
                        r.sourceCard.zone != "Graveyard" || !r.abilityText.StartsWith("食腐"))
                        throw new InvalidOperationException("SA 食腐目标来源不符");
                    aimed = true;
                    return "card:" + own.battlefield.Single(c => c.printingKey == helper).id;
                }
                if (v.stackCount > 0)
                {
                    var item = v.stackItems[0];
                    if (item.kind == "spell") return "ok";
                    bool trigger = item.kind == "trigger";
                    if (views.Any(x => x.stackItems[0].source.printingKey != key ||
                        x.stackItems[0].description != item.description) ||
                        !item.description.StartsWith(scavenge ? "食腐" : "破坟") ||
                        (trigger ? !returned : item.kind != "ability" || item.source.zone != "Graveyard"))
                        throw new InvalidOperationException("SA 坟墓场异能堆叠不符 " + key);
                    if (trigger) delayed = true;
                    else activated = true;
                    return "ok";
                }
                if (activated)
                {
                    if (!scavenge && !delayed)
                    {
                        if (views.Any(x => x.players[0].battlefield.Single(c => c.printingKey == key).summoningSick))
                            throw new InvalidOperationException("SA 破坟回场后未获得敏捷");
                        returned = true;
                        return "ok";
                    }
                    if (scavenge != aimed || views.Any(x => x.players[0].exileCards.Single().printingKey != key ||
                        x.players[0].graveyardCards.Length != 0 ||
                        x.players[0].battlefield.Single(c => c.printingKey == helper).power != (scavenge ? 2 : 1)))
                        throw new InvalidOperationException("SA 放逐或指示物不符 " + key);
                    return null;
                }
                if (r.seat != 1 || v.phase != "MAIN1") return "ok";
                if (!own.battlefield.Any(c => c.printingKey == helper))
                    return "card:" + own.hand.First(c => c.printingKey == helper).id;
                if (!scavenge && !own.battlefield.Any(c => c.printingKey == swamp))
                    return "card:" + own.hand.First(c => c.printingKey == swamp).id;
                return "card:" + own.graveyardCards.Single(c => c.printingKey == key).id;
            });
        }
    }

    private static void VerifyCombatTriggers()
    {
        // Actual two-seat sessions, including public previews and the turn after combat.
        foreach (var (key, land, cost, helper, keyword, text, power, loss) in new[]
        {
            ("MBS/1", "10E/364", 2, "2ED/39", "BATTLE_CRY", "直到回合结束，其他每个攻击生物各得+1/+0。", 3, 6),
            ("VOW/185", "10E/380", 3, "10E/268", "TRAINING", "见习：在此生物上放置一个+1/+1指示物。", 1, 4),
            ("CNS/32", "10E/376", 2, "", "DETHRONE", "义勇：在此生物上放置一个+1/+1指示物。", 1, 2),
            ("CN2/26", "10E/364", 2, "2ED/39", "MELEE", "乱斗：本次战斗中每有一位受你攻击的对手，此生物便得+1/+1直到回合结束。", 1, 4),
            ("HOU/46", "10E/368", 2, "2ED/233", "AFFLICT", "折磨：防御牌手失去2点生命。", 2, 2)
        })
        {
            bool afflict = keyword == "AFFLICT";
            bool permanent = keyword == "TRAINING" || keyword == "DETHRONE";
            bool ally = helper.Length > 0 && !afflict;
            int attackTurn = 2 * cost + (ally ? 3 : 1);
            bool seen = false, prowess = false, resolved = false;
            var deck = helper.Length == 0 ? new[] { Entry(key, 20), Entry(land, 40) }
                : new[] { Entry(key, 12), Entry(helper, 12), Entry(land, 36) };
            RunScenario("SA 战斗触发 " + key, deck, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                var defending = views[1].players[1];
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.seat == 2 && afflict && left.turn == 2 && left.phase == "MAIN1" &&
                    left.stackCount == 0 && defending.battlefield.Length < 2)
                    return "card:" + defending.hand[0].id;
                if (left.turn == attackTurn && left.stackCount > 0 && left.stackItems[0].kind == "trigger")
                {
                    bool pump = afflict && left.phase == "MAIN1";
                    string expected = pump ? "直到回合结束，此生物得+1/+1。" : text;
                    if (views.Any(v => v.stackItems[0].source.printingKey != key ||
                        v.stackItems[0].description != expected || v.players[1].life != 20))
                        throw new InvalidOperationException("SA 战斗触发来源或说明错误 " + key);
                    if (pump) prowess = true;
                    else seen = true;
                }
                if (seen && left.stackCount == 0 && !resolved || left.turn > attackTurn)
                {
                    bool next = left.turn > attackTurn;
                    int bonus = permanent || !next && keyword != "BATTLE_CRY" ? 1 : 0;
                    foreach (var view in views)
                    {
                        var field = view.players[0].battlefield;
                        var host = field.Single(c => c.printingKey == key);
                        if (!seen || prowess != afflict || !host.keywords.Contains(keyword) || host.power != power + bonus ||
                            (afflict && !host.currentKeywordDetails.Contains("AFFLICT:2")) ||
                            (ally && field.Single(c => c.printingKey == helper).power != (!next && keyword == "BATTLE_CRY" ? 3 : 2)) ||
                            view.players[1].life != 20 - (next || afflict ? loss : 0))
                            throw new InvalidOperationException("SA 战斗触发、伤害或清除错误 " + key);
                    }
                    if (next) return null;
                    resolved = true;
                }
                if (r.kind == "InputBlock" && afflict)
                {
                    var blocker = defending.battlefield.FirstOrDefault(c => !c.blocking);
                    return blocker == null ? "ok" : $"block:{blocker.id}:{own.battlefield.Single(c => c.printingKey == key).id}";
                }
                if (r.options.Any(o => o.id == "confirm-amount")) return "confirm-amount";
                if (r.seat != 1 || left.turnSeat != 1) return "ok";
                if (r.kind == "InputAttack" && left.turn == attackTurn)
                    return own.battlefield.Any(c => c.attacking) ? "ok" : "attack-all";
                if (left.phase != "MAIN1" || left.stackCount != 0) return "ok";
                int lands = own.battlefield.Count(c => c.printingKey == land);
                string play = lands < Math.Min(cost, (left.turn + 1) / 2) ? land :
                    lands == cost && !own.battlefield.Any(c => c.printingKey == key) ? key :
                    left.turn == 2 * cost + 1 && !own.battlefield.Any(c => c.printingKey == helper) ? helper : "";
                return play == "" ? "ok" : "card:" + own.hand.First(c => c.printingKey == play).id;
            }, afflict ? "10E/336" : "10E/368");
        }
    }

    private static void VerifyAttackCompanion()
    {
        const string jackal = "M10/143", mate = "DCI/61", land = "10E/376";
        bool partial = false, submitted = false, blocked = false;
        RunScenario("SA 同伴进攻", new[] { Entry(jackal, 10), Entry(mate, 18), Entry(land, 32) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat == 2 && left.turn == 2 && left.phase == "MAIN1" && left.stackCount == 0 &&
                !left.players[1].battlefield.Any())
                return "card:" + views[1].players[1].hand[0].id;
            if (r.kind == "InputAttack" && left.turn == 4 && !r.options.Any(o => o.id == "reset-attacks"))
                return "attack-all";
            if (r.kind == "InputBlock" && left.turn == 4)
            {
                if (views.Skip(1).Any(v => v.players[0].battlefield.Any(c => c.blocking)) ||
                    views.Any(v => !v.players[1].battlefield.Single().attacking))
                    throw new InvalidOperationException("SA 旁观者的已确认进攻或暂选阻挡状态错误");
                var helper = own.battlefield.Single(c => c.printingKey == mate);
                if (!helper.blocking) return $"block:{helper.id}:{left.players[1].battlefield.Single().id}";
                blocked = true;
                return "ok";
            }
            if (r.seat != 1 || left.turnSeat != 1) return "ok";
            if (left.turn == 1 && left.phase == "MAIN1" && left.stackCount == 0)
            {
                foreach (var key in new[] { land, jackal, mate })
                    if (!own.battlefield.Any(c => c.printingKey == key))
                        return "card:" + own.hand.First(c => c.printingKey == key).id;
            }
            if (left.turn == 5 && r.kind == "InputAttack")
            {
                var selected = own.battlefield.Where(c => c.attacking).ToArray();
                if (views.Skip(1).Any(v => v.players[0].battlefield.Any(c => c.attacking)))
                    throw new InvalidOperationException("SA 未确认的进攻选择泄露");
                if (selected.Length == 0)
                    return "attack:" + own.battlefield.Single(c => c.printingKey == jackal).id + ":player:2";
                if (selected.Length == 1)
                {
                    if (r.options.Any(o => o.id == "ok") || selected[0].printingKey != jackal)
                        throw new InvalidOperationException("SA 允许不合法的单独进攻");
                    partial = true;
                    return "attack-all";
                }
                if (!partial || selected.Length != 2 || !r.options.Any(o => o.id == "ok"))
                    throw new InvalidOperationException("SA 同伴加入后无法确认进攻");
                submitted = true;
            }
            if (left.turn == 5 && left.phase == "MAIN2")
            {
                if (!blocked || !submitted || views.Any(v => v.players[1].life != 17))
                    throw new InvalidOperationException("SA 同伴进攻伤害错误");
                return null;
            }
            return "ok";
        }, "VIS/152"); // A 0/3 keeps both blockers alive for the next attack.
    }

    private static void VerifyCrew()
    {
        const string ship = "KLD/233", pilot = "DCI/61", land = "CMR/721";
        bool cancelled = false, paid = false, resolved = false;
        RunScenario("SA 飞空舟", new[] { Entry(ship, 10), Entry(pilot, 18), Entry(land, 32) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (r.kind == "InputSelectCardsFromList" && r.message.Contains("搭载"))
            {
                var option = r.options.Single(o => o.card?.printingKey == pilot);
                if (r.seat != 1 || r.sourceCardId != own.battlefield.Single(c => c.printingKey == ship).id ||
                    r.options.Any(o => o.id == "ok") != option.selected ||
                    views.Any(v => v.players[0].battlefield.Single(c => c.printingKey == pilot).tapped))
                    throw new InvalidOperationException("SA 搭载选择或预扣费用错误");
                if (!option.selected) return option.id;
                if (!cancelled) { cancelled = true; return "cancel"; }
                paid = true;
                return "ok";
            }
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
            string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
            int lands = own.battlefield.Count(c => c.printingKey == land);
            if (lands < 2) return lands < (left.turn + 1) / 2 ? Play(land) : "ok";
            var vehicle = own.battlefield.FirstOrDefault(c => c.printingKey == ship);
            if (vehicle == null) return Play(ship);
            if (!own.battlefield.Any(c => c.printingKey == pilot)) return Play(pilot);
            bool animated = paid && left.turn == 3;
            foreach (var view in views)
            {
                var field = view.players[0].battlefield;
                var card = field.Single(c => c.printingKey == ship);
                if (card.creature != animated || card.keywords.Contains("CREW") == animated ||
                    !card.keywords.Contains("FLYING") || field.Single(c => c.printingKey == pilot).tapped != animated ||
                    animated && (!card.summoningSick || card.power != 2 || card.toughness != 3))
                    throw new InvalidOperationException("SA 搭载结算或回合结束恢复错误");
            }
            if (!paid) return "card:" + vehicle.id;
            if (animated) resolved = true;
            return resolved && left.turn > 3 ? null : "ok";
        });
    }

    private static void VerifyAdditionalReveal()
    {
        const string soldier = "LRW/18", ally = "H1R/38", land = "10E/364";
        int chosen = -1;
        bool shown = false;
        RunScenario("SA 展示手牌支付额外费用", new[] { Entry(soldier,12), Entry(ally,19), Entry(land,29) }, (views,r) =>
        {
            var v = views[0];
            var own = v.players[0];
            if (v.turn > 1) throw new InvalidOperationException("额外费用未完成");
            if (r.kind == "dialog")
                return r.options.Single(o => o.label.Contains("展示一张洁英牌")).id;
            if (r.kind == "InputSelectCardsFromList")
            {
                if (chosen >= 0) return "ok";
                var choice = r.options.Last(o => o.card?.printingKey == ally);
                chosen = choice.card.id;
                return choice.id;
            }
            if (r.kind == "RevealCards")
            {
                if (r.seat != 2 || r.previewCards.Single().id != chosen || r.previewCards[0].printingKey != ally ||
                    !own.hand.Any(c => c.id == chosen) || views[0].request != null)
                    throw new InvalidOperationException("额外费用展示对象错误");
                shown = true;
                return "confirm-cards";
            }
            if (r.kind != "InputPassPriority" || r.seat != 1 || v.phase != "MAIN1" || v.stackCount != 0) return "ok";
            if (own.battlefield.Any(c => c.printingKey == soldier))
            {
                if (!shown || !own.hand.Any(c => c.id == chosen))
                    throw new InvalidOperationException("展示牌未留在手上");
                return null;
            }
            return "card:" + own.hand.First(c => c.printingKey == (own.battlefield.Length == 0 ? land : soldier)).id;
        });
    }

    private static void VerifyManaCostChoice()
    {
        const string altar = "5ED/349", creature = "SOM/174", land = "10E/364";
        int step = 0;
        RunScenario("SA 选择产费代价", new[] { Entry(altar,12), Entry(creature,19), Entry(land,29) }, (views,r) =>
        {
            var v = views[0];
            var side = v.players[0];
            if (v.turn > 5) throw new InvalidOperationException("未完成产费代价验证");
            if (r.kind == "dialog")
            {
                if (r.seat != 1 || !r.options.Any(o => o.id == "choice:0" && o.label.Contains("牺牲一个生物")))
                    throw new InvalidOperationException("产费方式错误");
                return "choice:0";
            }
            if (r.kind == "InputSelectCardsFromList")
            {
                if (v.phase != "MAIN1" && !r.options.Any(o => o.id == "cancel"))
                    return r.options.Any(o => o.id == "ok") ? "ok" : r.options.First(o => !o.selected).id;
                if (!r.options.Any(o => o.id == "cancel") || r.seat != 1)
                    throw new InvalidOperationException("产费代价无法取消 " + v.phase + " " + r.message);
                if (!r.options.Any(o => o.id == "ok"))
                {
                    var ids = side.battlefield.Where(c => c.printingKey == creature).Select(c => "card:" + c.id).ToArray();
                    if (ids.Length != 2 || !r.options.Where(o => o.id != "cancel").Select(o => o.id).OrderBy(x => x)
                        .SequenceEqual(ids.OrderBy(x => x)))
                        throw new InvalidOperationException("产费可选对象不匹配");
                    return ids.Last();
                }
                return step++ == 0 ? "cancel" : "ok";
            }
            if (r.kind != "InputPassPriority" || r.seat != 1 || v.phase != "MAIN1" || v.stackCount != 0) return "ok";
            string Play(string key) => "card:" + side.hand.First(c => c.printingKey == key).id;
            if (side.battlefield.Count(c => c.land) < (v.turn+1)/2) return Play(land);
            if (v.turn < 5)
                return side.battlefield.Count(c => c.printingKey == creature) < (v.turn+1)/2 ? Play(creature) : "ok";
            var src = side.battlefield.SingleOrDefault(c => c.printingKey == altar);
            if (src == null) return Play(altar);
            foreach (var view in views)
            {
                int used = step == 2 ? 1 : 0;
                var p = view.players[0];
                if (p.battlefield.Count(c => c.printingKey == creature) != 2-used ||
                    p.graveyardCards.Count(c => c.printingKey == creature) != used || p.manaPool[5] != used*2)
                    throw new InvalidOperationException("牺牲产费与撤回不一致 " + step);
            }
            if (step == 3) return null;
            if (step < 2) return "card:" + src.id;
            step++;
            return "undo-mana";
        }, opening: new[] { land, creature, land, creature, land, altar });
    }

    private static void VerifyManaModes()
    {
        const string source = "MMQ/313", land = "10E/364";
        int step = 0;
        RunScenario("SA 拉莫斯之牙", new[] { Entry(source, 12), Entry(land, 48) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.kind == "dialog" && r.message == "getAbilityToPlay")
            {
                var modes = r.options.Where(o => o.id != "cancel").ToArray();
                if (r.seat != 1 || modes.Length != (step == 0 ? 2 : 1) ||
                    modes.Any(o => !o.label.EndsWith("加{W}。")) || !modes.Last().label.StartsWith("牺牲"))
                    throw new InvalidOperationException("SA 产费方式或牺牲费用错误");
                step++;
                return modes.First().id;
            }
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
            string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
            int lands = own.battlefield.Count(c => c.printingKey == land);
            if (lands < 3) return lands < (left.turn + 1) / 2 ? Play(land) : "ok";
            var card = own.battlefield.FirstOrDefault(c => c.printingKey == source);
            if (step == 0 && card == null) return Play(source);
            int expected = step <= 2 ? step : 4 - step;
            foreach (var v in views)
            {
                var p = v.players[0];
                var item = p.battlefield.SingleOrDefault(c => c.printingKey == source);
                if ((item == null) != (step == 2) || item != null && item.tapped != (expected == 1) ||
                    p.graveyardCards.Count(c => c.printingKey == source) != (step == 2 ? 1 : 0) ||
                    p.manaPool.Sum() != expected || p.manaPool[0] != expected)
                    throw new InvalidOperationException("SA 牺牲与分步撤回结果错误 " + step);
            }
            if (step == 4) return null;
            if (step < 2) return "card:" + card.id;
            step++;
            return "undo-mana";
        });
    }

    private static void VerifyFabricate()
    {
        const string source = "KLD/34", land = "10E/364";
        foreach (bool counters in new[] { true, false })
        {
            bool stacked = false, answered = false;
            RunScenario("SA 装配2", new[] { Entry(source, 12), Entry(land, 48) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.kind == "InputConfirm")
                {
                    if (!stacked || answered || r.seat != 1 || !r.message.Contains("自动机") || !r.message.Contains("+1/+1"))
                        throw new InvalidOperationException("SA 装配选择错误");
                    answered = true;
                    return counters ? "yes" : "no";
                }
                if (left.stackCount == 1 && own.battlefield.Any(c => c.printingKey == source))
                {
                    foreach (var v in views)
                    {
                        var item = v.stackItems.Single();
                        if (item.source.printingKey != source || !item.description.StartsWith("装配2") ||
                            v.players[0].battlefield.Any(c => c.token))
                            throw new InvalidOperationException("SA 装配触发错误");
                    }
                    stacked = true;
                }
                if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
                string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
                int lands = own.battlefield.Count(c => c.printingKey == land);
                if (lands < 4) return lands < (left.turn + 1) / 2 ? Play(land) : "ok";
                if (!own.battlefield.Any(c => c.printingKey == source)) return Play(source);
                foreach (var v in views)
                {
                    var field = v.players[0].battlefield;
                    var creature = field.Single(c => c.printingKey == source);
                    var tokens = field.Where(c => c.token).ToArray();
                    if (!answered || creature.power != (counters ? 4 : 2) || creature.toughness != (counters ? 3 : 1) ||
                        tokens.Length != (counters ? 0 : 2) || tokens.Any(c => c.tokenSourcePrintingKey != source ||
                            c.ownerSeat != 1 || c.tapped || c.power != 1 || c.toughness != 1))
                        throw new InvalidOperationException("SA 装配结果错误");
                }
                return null;
            });
        }
    }

    private static void VerifySoulshift()
    {
        const string spirit = "CHK/32", wipe = "10E/61", land = "CMR/721";
        foreach (string source in new[] { "CHK/112", "BOK/125" })
        foreach (bool take in new[] { true, false })
        {
            bool twice = source == "BOK/125";
            string rule = twice ? "转生4" : "转生3";
            int selections = 0, confirmations = 0;
            int target = 0, other = 0, dead = 0, before = 0;
            bool stacked = false;
            RunScenario("SA 转生", new[] { Entry(source, 10), Entry(spirit, 10), Entry(wipe, 10), Entry(land, 30) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                if (r.kind == "InputSelectTargets")
                {
                    var cards = own.graveyardCards.Where(c => c.printingKey == spirit).ToArray();
                    dead = own.graveyardCards.Single(c => c.printingKey == source).id;
                    if (r.seat != 1 || r.sourceCardId != dead || r.sourceCard?.zone != "Graveyard" ||
                        !r.abilityText.StartsWith(rule) || cards.Length != 2 || r.options.Length != 2 ||
                        cards.Any(c => !r.options.Any(o => o.card?.id == c.id && o.card.zone == "Graveyard")))
                        throw new InvalidOperationException("SA 转生来源或同名目标错误");
                    if (++selections > 1)
                    {
                        if (!twice || selections != 2 || left.stackItems.Single().targets.Single().id != target)
                            throw new InvalidOperationException("SA 双转生的第一次选牌丢失");
                        return "card:" + other;
                    }
                    other = cards[0].id;
                    target = cards[1].id;
                    before = own.handCount;
                    return "card:" + target;
                }
                if (target != 0)
                {
                    if (r.kind == "InputConfirm")
                    {
                        if (!stacked || confirmations >= selections || r.seat != 1 || !r.message.Contains("精怪牌"))
                            throw new InvalidOperationException("SA 转生确认时机错误");
                        confirmations++;
                        return (confirmations == selections ? take : !take) ? "yes" : "no";
                    }
                    foreach (var view in views)
                    {
                        var p = view.players[0];
                        if (view.stackCount > 0)
                        {
                            if (selections != (twice ? 2 : 1) || view.stackCount != selections - confirmations)
                                throw new InvalidOperationException("SA 转生触发数量错误");
                            for (int i = 0; i < view.stackCount; i++)
                            {
                                var item = view.stackItems[i];
                                var dest = item.targets.Single();
                                if (item.source.id != dead || item.source.zone != "Graveyard" ||
                                    dest.id != (i == view.stackCount - 1 ? target : other) ||
                                    dest.zone != "Graveyard" || !item.description.StartsWith(rule))
                                    throw new InvalidOperationException("SA 转生堆叠投影错误");
                            }
                            stacked = true;
                        }
                        else if (confirmations != selections || p.handCount != before + (twice || take ? 1 : 0) ||
                                 p.graveyardCards.Any(c => c.id == other) != (!twice || take) ||
                                 p.graveyardCards.Any(c => c.id == target) == take)
                            throw new InvalidOperationException("SA 转生回手对象或数量错误");
                    }
                    return left.stackCount == 0 ? null : "ok";
                }
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
                string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
                int lands = own.battlefield.Count(c => c.printingKey == land);
                if (lands < 5 && lands < (left.turn + 1) / 2) return Play(land);
                if (own.battlefield.Count(c => c.printingKey == spirit) < 2 && left.turn >= 3 &&
                    own.battlefield.Count(c => c.printingKey == spirit) < (left.turn + 1) / 4) return Play(spirit);
                if (left.turn == 9 && !own.battlefield.Any(c => c.printingKey == source)) return Play(source);
                return left.turn == 11 ? Play(wipe) : "ok";
            }, opening: new[] { land, land, spirit, land, land, spirit, land, source, wipe });
        }
    }

    private static void VerifyRepeatedProwess()
    {
        const string source = "MSH/234", relic = "C14/278", creature = "DCI/61", land = "CMR/721";
        bool castCreature = false, castRelic = false;
        int observed = 0;
        RunScenario("SA 重复灵技", new[] { Entry(source, 10), Entry(relic, 10), Entry(creature, 10), Entry(land, 30) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (left.stackCount > 0 && castCreature)
            {
                int pending = left.stackCount - 1;
                if (pending > (castRelic ? 2 : 0)) throw new InvalidOperationException("SA 灵技触发数量错误");
                foreach (var view in views)
                {
                    var items = view.stackItems;
                    var card = view.players[0].battlefield.Single(c => c.printingKey == source);
                    int expected = castRelic ? 6 - pending : 4;
                    if (items.Last().source.printingKey != (castRelic ? relic : creature) ||
                        items.Take(pending).Any(i => i.kind != "trigger" || i.source.id != card.id ||
                            i.description != "直到回合结束，此生物得+1/+1。") ||
                        card.power != expected || card.toughness != expected)
                        throw new InvalidOperationException("SA 重复灵技堆叠或逐次结算错误");
                }
                if (castRelic) observed |= 1 << pending;
            }
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
            string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
            int lands = own.battlefield.Count(c => c.printingKey == land);
            if (lands < 5) return lands < (left.turn + 1) / 2 ? Play(land) : "ok";
            if (!own.battlefield.Any(c => c.printingKey == source)) return Play(source);
            if (!castCreature) { castCreature = true; return Play(creature); }
            if (!castRelic) { castRelic = true; return Play(relic); }
            foreach (var view in views)
            {
                var card = view.players[0].battlefield.Single(c => c.printingKey == source);
                int expected = left.turn == 9 ? 6 : 4;
                if (observed != 7 || card.power != expected || card.toughness != expected)
                    throw new InvalidOperationException("SA 重复灵技结算或回合结束恢复错误");
            }
            return left.turn == 9 ? "ok" : null;
        }, opening: new[] { land, land, land, land, land, source, creature, relic });
    }

    private static void VerifyAfterlife()
    {
        const string source = "RNA/16", wipe = "10E/61", land = "CMR/721";
        bool stacked = false;
        RunScenario("SA 往生", new[] { Entry(source, 10), Entry("CHK/32", 10), Entry(wipe, 10), Entry(land, 30) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (left.stackCount == 1 && left.stackItems[0].kind == "trigger")
            {
                foreach (var view in views)
                {
                    var item = view.stackItems.Single();
                    if (item.source.printingKey != source || item.source.zone != "Graveyard" ||
                        !item.description.StartsWith("往生2") || view.players[0].battlefield.Any(c => c.token))
                        throw new InvalidOperationException("SA 往生来源或触发时机错误");
                }
                stacked = true;
            }
            if (stacked && left.stackCount == 0)
            {
                foreach (var view in views)
                {
                    var tokens = view.players[0].battlefield.Where(c => c.token).ToArray();
                    if (tokens.Length != 2 || tokens[0].id == tokens[1].id ||
                        tokens.Any(c => c.tokenSourcePrintingKey != source || !c.keywords.Contains("FLYING") ||
                                        c.tapped || c.power != 1 || c.toughness != 1))
                        throw new InvalidOperationException("SA 往生精怪数量或异能错误");
                }
                return null;
            }
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
            string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
            int lands = own.battlefield.Count(c => c.printingKey == land);
            if (lands < 4 && lands < (left.turn + 1) / 2) return Play(land);
            if (lands == 3 && !own.battlefield.Any(c => c.printingKey == source)) return Play(source);
            return lands == 4 ? Play(wipe) : "ok";
        }, opening: new[] { land, land, land, source, land, wipe });
    }

    private static void VerifyExtort()
    {
        const string source = "C17/200", spirit = "CHK/32", land = "CMR/721";
        foreach (bool pay in new[] { true, false })
        {
            bool answered = false;
            int before = 0;
            RunScenario("SA 敲诈", new[] { Entry(source, 10), Entry(spirit, 10), Entry("10E/61", 10), Entry(land, 30) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.kind == "InputConfirm")
                {
                    if (before == 0 || answered || r.seat != 1 || !r.message.Contains("{W/B}") || !r.message.Contains("敲诈"))
                        throw new InvalidOperationException("SA 敲诈支付提示错误");
                    answered = true;
                    return pay ? "yes" : "no";
                }
                if (left.stackCount == 2)
                {
                    before = own.life;
                    foreach (var v in views)
                        if (!v.stackItems[0].description.StartsWith("敲诈") || v.stackItems[1].source.printingKey != spirit)
                            throw new InvalidOperationException("SA 敲诈触发顺序错误");
                }
                if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
                string Play(string key) => "card:" + own.hand.First(c => c.printingKey == key).id;
                int lands = own.battlefield.Count(c => c.printingKey == land);
                if (lands < 3 && lands < (left.turn + 1) / 2) return Play(land);
                if (lands < 2) return "ok";
                if (!own.battlefield.Any(c => c.printingKey == source)) return Play(source);
                if (lands < 3) return "ok";
                if (!own.battlefield.Any(c => c.printingKey == spirit)) return Play(spirit);
                foreach (var v in views)
                    if (!answered || v.players[1].life != (pay ? 19 : 20) || v.players[0].life != before ||
                        v.players[0].battlefield.Count(c => c.printingKey == land && c.tapped) != (pay ? 2 : 1))
                        throw new InvalidOperationException("SA 敲诈生命与五彩地支付错误");
                return null;
            }, opening: new[] { land, land, source, land, spirit });
        }
    }

    private static void VerifyMixedMana()
    {
        const string source = "LRW/189", land = "10E/376";
        bool cancelled = false, undo = false;
        RunScenario("SA 编烟师", new[] { Entry(source, 12), Entry(land, 48) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.kind == "dialog" && r.message == "ManaColor")
            {
                var colors = r.options.Where(o => o.id != "cancel")
                    .ToDictionary(o => BattlefieldController.ChoiceManaSymbols(o.label, r), o => o.id);
                if (colors.Count != 15 || !colors.ContainsKey("{U}{R}"))
                    throw new InvalidOperationException("SA 编烟师缺少产费组合");
                if (cancelled) return colors["{U}{R}"];
                cancelled = true;
                return "cancel";
            }
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
            int lands = own.battlefield.Count(c => c.printingKey == land);
            if (lands < 2 && lands < (left.turn + 1) / 2)
                return "card:" + own.hand.First(c => c.printingKey == land).id;
            if (lands < 2) return "ok";
            var card = own.battlefield.FirstOrDefault(c => c.printingKey == source);
            if (card == null) return "card:" + own.hand.First(c => c.printingKey == source).id;
            if (left.turn < 5) return "ok";
            foreach (var view in views)
            {
                var p = view.players[0];
                if (p.battlefield.Single(c => c.printingKey == source).tapped != card.tapped ||
                    p.manaPool.Sum() != (card.tapped ? 2 : 0) ||
                    card.tapped && (p.manaPool[1] != 1 || p.manaPool[3] != 1))
                    throw new InvalidOperationException("SA 混色产费在玩家与旁观视图中不一致");
            }
            if (undo && !card.tapped) return null;
            if (!card.tapped) return "card:" + card.id;
            undo = true;
            return "undo-mana";
        });
    }

    private static void VerifyRestrictedMana()
    {
        const string hawker = "MOM/70", island = "10E/368";
        int step = 0;
        RunScenario("SA 限定异能产费", new[] { Entry(hawker, 12), Entry(island, 48) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0) return "ok";
            foreach (string key in new[] { island, hawker })
                if (!own.battlefield.Any(c => c.printingKey == key))
                    return "card:" + own.hand.First(c => c.printingKey == key).id;
            string activate = "card:" + own.battlefield.Single(c => c.printingKey == hawker).id;
            if (left.turn == 1)
            {
                if (r.options.Any(o => o.id == activate))
                    throw new InvalidOperationException("SA 召唤失调期间可横置产费");
                return "ok";
            }
            foreach (var view in views)
            {
                var p = view.players[0];
                bool used = step == 1;
                if (p.battlefield.Single(c => c.printingKey == hawker).tapped != used ||
                    p.manaPool.Sum() != (used ? 2 : 0) || used && (p.manaPool[1] != 1 || p.manaPool[5] != 1))
                    throw new InvalidOperationException("SA 限定产费或撤回后状态不一致");
            }
            if (step == 2) return null;
            return step++ == 0 ? activate : "undo-mana";
        });
    }

    private static void VerifyMorphPrivacy()
    {
        const string card = "SCG/50", land = "10E/368";
        int hiddenId = 0;
        RunScenario("SA 变身", new[] { Entry(card, 12), Entry(land, 48) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (left.stackCount > 0)
            {
                foreach (var v in views)
                {
                    var spell = v.stackItems.Single().source;
                    if (!spell.faceDown || !string.IsNullOrEmpty(spell.printingKey) || spell.power != 2 ||
                        spell.toughness != 2 || !string.IsNullOrEmpty(spell.manaCost))
                        throw new InvalidOperationException("SA 变身咒语公开信息错误");
                }
                return "ok";
            }
            if (own.battlefield.Any(c => c.faceDown))
            {
                var face = own.battlefield.Single(c => c.faceDown);
                hiddenId = face.id;
                if (face.knownFacePrintingKey != card || string.IsNullOrEmpty(face.knownFaceRules))
                    throw new InvalidOperationException("SA 操控者无法查看变身牌");
                foreach (var v in views.Skip(1))
                {
                    var masked = v.players[0].battlefield.Single(c => c.id == hiddenId);
                    if (!masked.faceDown || !string.IsNullOrEmpty(masked.knownFaceName) ||
                        !string.IsNullOrEmpty(masked.knownFacePrintingKey) || !string.IsNullOrEmpty(masked.printingKey) ||
                        !string.IsNullOrEmpty(masked.knownFaceRules) || masked.power != 2 || masked.toughness != 2)
                        throw new InvalidOperationException("SA 对手或旁观者看到变身牌身份");
                }
            }
            else if (hiddenId != 0)
            {
                foreach (var v in views)
                {
                    var revealed = v.players[0].battlefield.Single(c => c.id == hiddenId);
                    if (revealed.printingKey != card || revealed.power != 1 || revealed.toughness != 1)
                        throw new InvalidOperationException("SA 翻面后牌面错误");
                }
                return null;
            }
            if (r.kind == "dialog") return "choice:0";
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
            if (hiddenId != 0) return left.turn >= 7 ? "card:" + hiddenId : "ok";
            int lands = own.battlefield.Count(c => c.printingKey == land);
            if (lands < (left.turn + 1) / 2) return "card:" + own.hand.First(c => c.printingKey == land).id;
            return lands >= 3 ? "card:" + own.hand.First(c => c.printingKey == card).id : "ok";
        });
    }

    private static void VerifyPhyrexianMana()
    {
        const string card = "NPH/122", land = "10E/380";
        for (int paid = 0; paid <= 2; paid++)
        {
            bool cancelled = false, stacked = false;
            RunScenario("SA 非瑞克西亚法术力", new[] { Entry(card, 12), Entry(land, 48) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                if (left.stackCount > 0 || own.battlefield.Any(c => c.printingKey == card))
                {
                    foreach (var view in views)
                    {
                        var player = view.players[0];
                        var source = left.stackCount > 0 ? view.stackItems.Single().source
                            : player.battlefield.Single(c => c.printingKey == card);
                        if (!cancelled || source.printingKey != card || source.manaCost != "{4}{G/P}{G/P}" ||
                            player.life != 20 - paid * 2 || player.battlefield.Count(c => c.tapped) != 6 - paid)
                            throw new InvalidOperationException("SA 非瑞克西亚法术力费用或双方状态错误");
                    }
                    if (left.stackCount > 0) stacked = true;
                    else if (stacked) return null;
                    else throw new InvalidOperationException("SA 支付后未经过堆叠");
                    return "ok";
                }
                if (r.kind == "dialog")
                {
                    var labels = new[] { "支付 {4}{G}{G}", "支付 {4}{G} 和 2 点生命", "支付 {4} 和 4 点生命", "取消" };
                    if (r.seat != 1 || !r.options.Select(o => o.label).SequenceEqual(labels)
                        || own.life != 20 || own.battlefield.Any(c => c.tapped))
                        throw new InvalidOperationException("SA 支付选项或取消后资源错误");
                    if (cancelled) return "choice:" + paid;
                    cancelled = true;
                    return "cancel";
                }
                if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
                int lands = own.battlefield.Count(c => c.printingKey == land);
                if (lands < 6 && lands >= (left.turn + 1) / 2) return "ok";
                return "card:" + own.hand.First(c => c.printingKey == (lands < 6 ? land : card)).id;
            });
        }
    }

    private static void VerifyPrototype()
    {
        const string card = "BRO/158", land = "10E/376";
        bool cancelled = false, stacked = false;
        RunScenario("SA 试作", new[] { Entry(card, 12), Entry(land, 48) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (left.stackCount > 0 || own.battlefield.Any(c => c.printingKey == card))
            {
                foreach (var view in views)
                {
                    var source = left.stackCount > 0 ? view.stackItems.Single().source :
                        view.players[0].battlefield.Single(c => c.printingKey == card);
                    if (!cancelled || source.printingKey != card || source.manaCost != "{2}{R}" ||
                        source.power != 3 || source.toughness != 2 || !source.keywords.Contains("HASTE"))
                        throw new InvalidOperationException("SA 试作费用、身材或关键词错误");
                }
                if (left.stackCount > 0) stacked = true;
                else if (stacked) return null;
                else throw new InvalidOperationException("SA 试作未经过堆叠");
                return "ok";
            }
            if (r.kind == "dialog")
            {
                if (!r.options.Any(o => o.id == "choice:0") || !r.options.Any(o => o.id == "cancel"))
                    throw new InvalidOperationException("SA 缺少试作或取消选项");
                if (cancelled) return "choice:0";
                cancelled = true;
                return "cancel";
            }
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
            int lands = own.battlefield.Count(c => c.printingKey == land);
            if (lands < (left.turn + 1) / 2) return "card:" + own.hand.First(c => c.printingKey == land).id;
            return lands >= 3 ? "card:" + own.hand.First(c => c.printingKey == card).id : "ok";
        });
    }

    private static void VerifyEchoPayment(bool pay)
    {
        const string patrol = "USG/193", mountain = "10E/376";
        bool asked = false, stacked = false;
        RunScenario("SA 回响" + (pay ? "支付" : "拒付"), new[] { Entry(patrol, 12), Entry(mountain, 48) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            // Seat two draws its eighth Island and must discard before our upkeep.
            if (r.seat == 2 && left.turn == 2 && r.kind == "InputSelectCardsFromList" &&
                !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (left.turn == 1 && r.seat == 1 && left.phase == "MAIN1" && left.stackCount == 0)
            {
                foreach (string card in new[] { mountain, patrol })
                    if (!own.battlefield.Any(c => c.printingKey == card))
                        return "card:" + own.hand.First(c => c.printingKey == card).id;
            }
            if (left.turn == 3 && left.phase == "UPKEEP" && left.stackCount > 0 && !asked)
            {
                foreach (var view in views)
                {
                    var item = view.stackItems.Single();
                    if (item.source.printingKey != patrol || !item.description.Contains("回响"))
                        throw new InvalidOperationException("SA 回响触发显示错误");
                }
                stacked = true;
            }
            if (r.kind == "InputConfirm")
            {
                if (!stacked || asked || r.seat != 1 || left.turn != 3 || !r.message.Contains("回响费用{R}"))
                    throw new InvalidOperationException("SA 回响支付时机或费用错误");
                asked = true;
                return pay ? "yes" : "no";
            }
            if (left.turn == 3 && left.phase == "MAIN1")
            {
                if (!asked) throw new InvalidOperationException("SA 未询问回响费用");
                foreach (var view in views)
                {
                    var player = view.players[0];
                    if (player.battlefield.Any(c => c.printingKey == patrol) != pay ||
                        player.graveyardCards.Any(c => c.printingKey == patrol) == pay ||
                        player.battlefield.Single(c => c.printingKey == mountain).tapped != pay)
                        throw new InvalidOperationException("SA 回响支付或牺牲结果错误");
                }
                return null;
            }
            return "ok";
        });
    }

    private static void VerifyLotusMana()
    {
        const string lotus = "2ED/233";
        int step = 0;
        RunScenario("SA 黑莲花牺牲与撤回", new[] { Entry(lotus, 12), Entry("DCI/61", 4), Entry("10E/364", 44) }, (views, r) =>
        {
            var left = views[0];
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0)
                return "ok";
            var own = left.players[0];
            if (step == 0)
            {
                step++;
                return "card:" + own.hand.First(c => c.printingKey == lotus).id;
            }
            foreach (var view in views)
            {
                var player = view.players[0];
                bool used = step == 5;
                if (player.battlefield.Count(c => c.printingKey == lotus) != (used ? 0 : 1) ||
                    player.graveyardCards.Count(c => c.printingKey == lotus) != (used ? 1 : 0) ||
                    player.manaPool.Sum() != (used ? 3 : 0) || player.manaPool[1] != player.manaPool.Sum())
                    throw new InvalidOperationException("黑莲花的战场、坟场或法术力池状态不正确");
            }
            switch (step++)
            {
                case 1:
                case 3: return "card:" + own.battlefield.Single(c => c.printingKey == lotus).id;
                case 2: return "cancel";
                case 4: return r.options.Single(o => o.label.Contains("牺牲") && o.label.Contains("{U}{U}{U}")).id;
                case 5: return "undo-mana";
                default: return null;
            }
        });
    }

    private static void VerifyDiscardActivation()
    {
        const string tribe = "ODY/56", plains = "10E/364", memnite = "DCI/61";
        int discard = 0;
        bool canceled = false, paid = false, stacked = false;
        RunScenario("SA 弃牌费用与取消", new[] { Entry(tribe, 12), Entry(memnite, 4), Entry(plains, 44) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (paid)
            {
                foreach (var view in views)
                {
                    var player = view.players[0];
                    var source = player.battlefield.Single(c => c.printingKey == tribe);
                    if (player.graveyardCards.Single().printingKey != memnite ||
                        source.power != 1 || source.toughness != (view.stackCount == 0 ? 5 : 1))
                        throw new InvalidOperationException("SA 弃牌与加成时机错误");
                    if (view.stackCount == 0) continue;
                    var item = view.stackItems.Single();
                    if (item.kind != "ability" || item.source.printingKey != tribe ||
                        item.description != "此生物得+0/+4直到回合结束。")
                        throw new InvalidOperationException("SA 弃牌异能堆叠说明错误");
                }
                if (left.stackCount == 0)
                {
                    if (!stacked) throw new InvalidOperationException("SA 弃牌异能未进堆叠");
                    return null;
                }
                stacked = true;
                return "ok";
            }
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0)
                return "ok";
            foreach (var key in new[] { plains, tribe })
                if (!own.battlefield.Any(c => c.printingKey == key))
                    return "card:" + own.hand.First(c => c.printingKey == key).id;
            if (discard == 0) discard = own.hand.First(c => c.printingKey == memnite).id;
            if (!own.hand.Any(c => c.id == discard) || own.graveyardCards.Length != 0)
                throw new InvalidOperationException("SA 尚未确认就丢失手牌");
            if (r.kind != "InputSelectCardsFromList")
                return "card:" + own.battlefield.Single(c => c.printingKey == tribe).id;
            if (r.minCount != 1 || r.maxCount != 1 || !r.options.Any(o => o.id == "cancel"))
                throw new InvalidOperationException("SA 弃牌费用选择模式错误");
            if (r.selectedCount == 0) return "card:" + discard;
            if (!canceled)
            {
                canceled = true;
                return "cancel";
            }
            paid = true;
            return "ok";
        }, opening: new[] { plains, tribe, memnite });
    }

    private static void VerifyTargetActivation(bool sacrifice)
    {
        const string memnite = "DCI/61";
        string source = sacrifice ? "J22/86" : "M12/18";
        string land = sacrifice ? "10E/380" : "10E/364";
        string cost = sacrifice ? "{1}{G}，牺牲此生物" : "{W}, {T}";
        string text = sacrifice ? "消灭目标神器或结界。" : "横置目标生物。";
        bool canceled = false, stacked = false;
        int target = 0;
        RunScenario("SA 起动式异能选目标与取消 " + source, new[] { Entry(source, 12), Entry(memnite, 4), Entry(land, 44) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (target != 0)
            {
                foreach (var view in views)
                {
                    var field = view.players[0].battlefield;
                    if (sacrifice)
                    {
                        var grave = view.players[0].graveyardCards;
                        bool resolved = view.stackCount == 0;
                        if (field.Any(c => c.printingKey == source) ||
                            !grave.Any(c => c.printingKey == source) ||
                            field.Count(c => c.printingKey == land && c.tapped) != 2 ||
                            field.Any(c => c.id == target) == resolved ||
                            grave.Any(c => c.printingKey == memnite) != resolved)
                            throw new InvalidOperationException("SA 牺牲费用或消灭目标的时机错误");
                    }
                    else if (!field.Single(c => c.printingKey == source).tapped ||
                        !field.Single(c => c.printingKey == land).tapped ||
                        field.Single(c => c.id == target).tapped != (view.stackCount == 0))
                        throw new InvalidOperationException("SA 横置费用或目标生效时机错误");
                    if (view.stackCount == 0)
                    {
                        if (!stacked) throw new InvalidOperationException("SA 异能未进堆叠");
                        continue;
                    }
                    var item = view.stackItems.Single();
                    if (item.kind != "ability" || item.source.printingKey != source ||
                        item.description != text || item.targets.Single().id != target)
                        throw new InvalidOperationException("SA 起动式异能说明或连线错误");
                }
                if (left.stackCount == 0) return null;
                stacked = true;
                return "ok";
            }
            if (r.kind == "InputSelectTargets")
            {
                if (r.seat != 1 || r.sourceCard?.printingKey != source ||
                    r.abilityText != cost + "：" + text || !r.options.Any(o => o.id == "cancel"))
                    throw new InvalidOperationException("SA 起动式异能提示错误");
                if (!canceled)
                {
                    canceled = true;
                    return "cancel";
                }
                target = own.battlefield.Single(c => c.printingKey == memnite).id;
                return "card:" + target;
            }
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0)
                return "ok";
            foreach (var key in new[] { memnite, land, source })
                if (!own.battlefield.Any(c => c.printingKey == key))
                    return "card:" + own.hand.First(c => c.printingKey == key).id;
            var option = "card:" + own.battlefield.Single(c => c.printingKey == source).id;
            if (left.turn == 1)
            {
                if (r.options.Any(o => o.id == option)) throw new InvalidOperationException("SA 费用不满足时开放异能");
                return "ok";
            }
            if (sacrifice && own.battlefield.Count(c => c.printingKey == land) < 2)
                return "card:" + own.hand.First(c => c.printingKey == land).id;
            if (own.battlefield.Any(c => c.tapped)) throw new InvalidOperationException("SA 取消选目标提前扣费");
            return option;
        }, opening: new[] { memnite, land, source, land });
    }

    private static void VerifyTargetChain(bool entry)
    {
        const string memnite = "DCI/61";
        string source = entry ? "AFR/2" : "10E/125";
        string land = entry ? "10E/364" : "10E/372";
        string text = entry ? "当此生物进场时，直到回合结束，目标生物得+1/+1且获得飞行异能。"
            : "目标生物得-1/-1直到回合结束。抓一张牌。";
        int cost = entry ? 4 : 3;
        int target = 0, hand = 0, library = 0;
        bool stacked = false;
        RunScenario("SA 单目标连续效果 " + source, new[] { Entry(source, 12), Entry(memnite, 4), Entry(land, 44) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (target != 0)
            {
                foreach (var v in views)
                {
                    var player = v.players[0];
                    if (v.stackCount > 0)
                    {
                        var item = v.stackItems.Single();
                        if (item.source.printingKey != source || item.kind != (entry ? "trigger" : "spell") ||
                            item.description != text || item.targets.Single().id != target ||
                            player.battlefield.Single(c => c.id == target).power != 1 || player.libraryCount != library)
                            throw new InvalidOperationException("SA 目标连线或堆叠说明错误 " + source);
                    }
                    else if (!stacked)
                        throw new InvalidOperationException("SA 缺少指定目标后的堆叠 " + source);
                    else if (entry)
                    {
                        var card = player.battlefield.Single(c => c.id == target);
                        if (card.power != 2 || card.toughness != 2 || !card.keywords.Contains("FLYING"))
                            throw new InvalidOperationException("SA 进场强化错误");
                    }
                    else if (player.handCount != hand || player.libraryCount != library - 1 ||
                        player.battlefield.Any(c => c.id == target) ||
                        !player.graveyardCards.Any(c => c.printingKey == memnite) ||
                        !player.graveyardCards.Any(c => c.printingKey == source))
                        throw new InvalidOperationException("SA 减防与抓牌错误");
                }
                if (left.stackCount == 0) return null;
                stacked = true;
                return "ok";
            }
            if (r.kind == "InputSelectTargets")
            {
                if (r.seat != 1 || r.sourceCard?.printingKey != source || r.abilityText != text ||
                    r.options.Any(o => o.id == "cancel") == entry)
                    throw new InvalidOperationException("SA 目标提示或取消权限错误 " + source);
                target = own.battlefield.Single(c => c.printingKey == memnite).id;
                return "card:" + target;
            }
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1" || left.stackCount != 0)
                return "ok";
            int lands = own.battlefield.Count(c => c.printingKey == land);
            if (!own.battlefield.Any(c => c.printingKey == memnite))
                return "card:" + own.hand.First(c => c.printingKey == memnite).id;
            if (lands < cost)
                return lands < (left.turn + 1) / 2 ? "card:" + own.hand.First(c => c.printingKey == land).id : "ok";
            hand = own.handCount;
            library = own.libraryCount;
            return "card:" + own.hand.First(c => c.printingKey == source).id;
        }, opening: new[] { memnite, land, source, land, land, land });
    }

    private static void VerifyDrawAndLose(string source, int amount, bool permanent)
    {
        const string swamp = "10E/372";
        int hand = 0, library = 0;
        bool sawSpell = false, sawEffect = false;
        RunScenario("SA 抓牌与失去生命 " + source, new[] { Entry(swamp, 30), Entry(source, 30) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (hand > 0)
            {
                foreach (var view in views)
                {
                    var player = view.players[0];
                    if (view.stackCount > 0)
                    {
                        var item = view.stackItems.Single();
                        bool trigger = item.kind == "trigger";
                        if (item.source.printingKey != source || (trigger && (!permanent || !sawSpell)) ||
                            player.life != 20 || player.handCount != hand - 1 || player.libraryCount != library)
                            throw new InvalidOperationException("SA 结算前状态错误 " + source);
                        if (trigger == permanent && item.description != (permanent
                            ? "当此生物进场时，你抓一张牌且失去1点生命。" : "你抓两张牌且失去2点生命。"))
                            throw new InvalidOperationException("SA 效果说明错误 " + item.description);
                    }
                    else if (!sawSpell || !sawEffect || player.life != 20 - amount ||
                        player.handCount != hand - 1 + amount || player.libraryCount != library - amount ||
                        !(permanent ? player.battlefield : player.graveyardCards).Any(c => c.printingKey == source))
                        throw new InvalidOperationException("SA 抓牌和生命结果错误 " + source);
                }
                if (left.stackCount == 0) return null;
                bool onTrigger = left.stackItems.Single().kind == "trigger";
                sawSpell |= !onTrigger;
                sawEffect |= onTrigger == permanent;
                return "ok";
            }
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
            if (own.battlefield.Length < (left.turn == 1 ? 1 : 2))
                return "card:" + own.hand.First(c => c.printingKey == swamp).id;
            if (left.turn == 1) return "ok";
            hand = own.hand.Length;
            library = own.libraryCount;
            return "card:" + own.hand.First(c => c.printingKey == source).id;
        });
    }

    private static void VerifyPoisonAttack(string land, string source, string keyword, int life, bool manaSource = false)
    {
        bool declared = false;
        int landCount = manaSource ? 2 : 1;
        int attackTurn = 2 * landCount + 1;
        int manaStep = 0;
        bool payLife = manaSource && keyword == "TOXIC";
        RunScenario("SA 中毒计数 " + source, new[] { Entry(land, 30), Entry(source, 30) }, (views, r) =>
        {
            var left = views[0];
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (left.turn > attackTurn)
            {
                foreach (var view in views)
                {
                    var opponent = view.players[1];
                    var card = view.players[0].battlefield.Single(c => c.printingKey == source);
                    if (!declared || manaSource && manaStep != 3 || opponent.life != life ||
                        opponent.counters?.SingleOrDefault(c => c.kind == "POISON")?.count != 1 ||
                        !card.keywords.Contains(keyword))
                        throw new InvalidOperationException("SA 关键字、中毒计数或生命错误 " + keyword);
                    if (keyword == "TOXIC" && (card.originalKeywordDetails?.Single() != "TOXIC:1" ||
                        card.currentKeywordDetails?.Single() != "TOXIC:1" ||
                        KeywordIcons.Parameter(card, keyword, out bool mana) != "1" || mana))
                        throw new InvalidOperationException("SA 下毒数值或原始异能错误");
                }
                return null;
            }
            if (r.seat != 1 || left.turnSeat != 1 || left.stackCount > 0) return "ok";
            var player = left.players[0];
            if (left.phase == "MAIN1")
            {
                int lands = player.battlefield.Count(c => c.printingKey == land);
                if (lands < landCount)
                    return lands < (left.turn + 1) / 2 ? "card:" + player.hand.First(c => c.printingKey == land).id : "ok";
                var item = player.battlefield.FirstOrDefault(c => c.printingKey == source);
                if (item == null) return "card:" + player.hand.First(c => c.printingKey == source).id;
                if (manaSource && left.turn == attackTurn && manaStep < 3)
                {
                    if (r.kind == "dialog" && payLife && manaStep == 1)
                        return r.options.Single(o => o.label.Contains("支付2点生命") && o.label.Contains("{W}")).id;
                    bool paid = manaStep == 1;
                    foreach (var v in views)
                    {
                        var owner = v.players[0];
                        if (owner.battlefield.Single(c => c.printingKey == source).tapped != paid ||
                            owner.life != (paid && payLife ? 18 : 20) || owner.manaPool.Sum() != (paid ? 1 : 0) ||
                            paid && owner.manaPool[payLife ? 0 : 5] != 1)
                            throw new InvalidOperationException("SA 产费与撤回状态错误 " + source);
                    }
                    manaStep++;
                    if (manaStep == 1) return "card:" + item.id;
                    if (manaStep == 2) return "undo-mana";
                }
            }
            if (left.turn == attackTurn && r.kind == "InputAttack" && !declared)
            {
                declared = true;
                return "attack:" + player.battlefield.Single(c => c.printingKey == source).id + ":player:2";
            }
            return "ok";
        });
    }

    private static void VerifySelfRegeneration()
    {
        const string swamp = "10E/372", wisp = "2ED/136";
        bool activated = false, seen = false;
        RunScenario("SA 自身重生", new[] { Entry(swamp, 30), Entry(wisp, 30) }, (views, r) =>
        {
            var left = views[0];
            if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
            var p = left.players[0];
            if (left.stackCount > 0)
            {
                if (activated)
                {
                    foreach (var v in views)
                    {
                        var item = v.stackItems.Single();
                        if (item.source.printingKey != wisp || item.description != "重生此生物。" ||
                            item.targets?.Length > 0 || !v.players[0].battlefield.Single(c => c.printingKey == swamp).tapped)
                            throw new InvalidOperationException("SA 自身重生堆叠或支付错误");
                    }
                    seen = true;
                }
                return "ok";
            }
            if (activated)
            {
                if (!seen || views.Any(v => v.players[0].battlefield.Single(c => c.printingKey == wisp).tapped))
                    throw new InvalidOperationException("SA 重生盾结算时不应横置生物");
                return null;
            }
            if (p.battlefield.Length < 2)
                return "card:" + p.hand.First(c => c.printingKey == (p.battlefield.Length == 0 ? swamp : wisp)).id;
            var key = "card:" + p.battlefield.Single(c => c.printingKey == wisp).id;
            if (r.options.Any(o => o.id == key) != (left.turn == 3))
                throw new InvalidOperationException("SA 自身重生费用检查错误");
            activated = left.turn == 3;
            return activated ? key : "ok";
        });
    }

    private static void VerifyAffinity()
    {
        const string island = "10E/368", artifact = "DCI/61", draw = "BRC/99";
        bool casting = false;
        RunScenario("SA 神器共鸣", new[] { Entry(island, 12), Entry(artifact, 36), Entry(draw, 12) }, (views, r) =>
        {
            var left = views[0];
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
            var p = left.players[0];
            string Play(string key) => "card:" + p.hand.First(c => c.printingKey == key).id;
            if (p.battlefield.Length == 0) return Play(island);
            int count = p.battlefield.Count(c => c.printingKey == artifact);
            if (!casting && left.stackCount == 0)
            {
                if (r.options.Any(o => o.id == Play(draw)) != (count == 4))
                    throw new InvalidOperationException("SA 神器共鸣可施放时机错误");
                if (count < 4) return Play(artifact);
                casting = true;
                return Play(draw);
            }
            if (!casting) return "ok";
            foreach (var v in views)
            {
                var player = v.players[0];
                if (!player.battlefield.Single(c => c.printingKey == island).tapped ||
                    player.battlefield.Count(c => c.printingKey == artifact && !c.tapped) != 4 ||
                    player.manaPool.Sum() != 0)
                    throw new InvalidOperationException("SA 神器共鸣支付错误");
                if (v.stackCount > 0 ? v.stackItems.Single().source.printingKey != draw || player.handCount != 1 :
                    player.graveyardCards.Single().printingKey != draw || player.handCount != 3 || player.libraryCount != 51)
                    throw new InvalidOperationException("SA 神器共鸣抓牌或堆叠错误");
            }
            return left.stackCount == 0 ? null : "ok";
        });
    }

    private static void VerifyRitual()
    {
        const string land = "10E/372", ritual = "2ED/99", creature = "10E/175";
        int step = 0;
        RunScenario("SA 黑暗祭礼", new[] { Entry(land, 20), Entry(ritual, 20), Entry(creature, 20) }, (views, r) =>
        {
            var left = views[0];
            string Play(string key) => "card:" + left.players[0].hand.First(c => c.printingKey == key).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
            if (step == 0) { step++; return Play(land); }
            if (step == 1)
            {
                if (r.options.Any(o => o.id == Play(creature)))
                    throw new InvalidOperationException("SA 祭礼结算前错误地预支了法术力");
                step++;
                return Play(ritual);
            }
            bool resolved = left.stackCount == 0;
            int expected = step == 2 && resolved ? 3 : 0;
            foreach (var view in views)
            {
                var p = view.players[0];
                if (p.manaPool.Sum() != expected || p.manaPool[2] != expected || view.players[1].manaPool.Sum() != 0 ||
                    !resolved && view.stackItems.Single().source.printingKey != (step == 2 ? ritual : creature))
                    throw new InvalidOperationException("SA 祭礼堆叠或支付错误");
                if (resolved && (p.graveyardCards.Single().printingKey != ritual ||
                    p.battlefield.Any(c => c.printingKey == creature) != (step == 3)))
                    throw new InvalidOperationException("SA 祭礼结算区域错误");
            }
            if (!resolved) return "ok";
            if (step == 3) return null;
            if (r.options.Any(o => o.id == "undo-mana"))
                throw new InvalidOperationException("SA 祭礼不应允许撤回已结算的咒语");
            step++;
            return Play(creature);
        });
    }

    private static void VerifyFilterMana()
    {
        const string filter = "BLC/336", land = "10E/380", helix = "2X2/243";
        int step = 0;
        RunScenario("SA 滤色地", new[] { Entry(filter, 23), Entry(land, 19), Entry(helix, 18) }, (views, r) =>
        {
            var left = views[0];
            var p = left.players[0];
            string Play(string key) => "card:" + p.hand.First(c => c.printingKey == key).id;
            if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
            if (step == 0)
            {
                step++;
                return Play(filter);
            }
            string tap = "card:" + p.battlefield.Single(c => c.printingKey == filter).id;
            if (step == 1)
            {
                if (r.options.Any(o => o.id == tap || o.id == Play(helix)))
                    throw new InvalidOperationException("SA 滤色地不能为自己支付启动费用");
                if (left.turn == 1) return "ok";
                step++;
                return Play(land);
            }
            foreach (var view in views)
            {
                var player = view.players[0];
                bool paid = step == 3;
                if (player.battlefield.Any(c => c.tapped != paid) || player.manaPool.Sum() != (paid ? 2 : 0) ||
                    paid && (player.manaPool[0] != 1 || player.manaPool[3] != 1))
                    throw new InvalidOperationException("SA 滤色地产费或撤回错误");
            }
            if (step == 4)
            {
                if (!r.options.Any(o => o.id == Play(helix)) || r.options.Any(o => o.id == "undo-mana"))
                    throw new InvalidOperationException("SA 滤色地撤回后可用操作错误");
                return null;
            }
            return step++ == 2 ? tap : "undo-mana";
        });
    }

    public static void VerifyLandMana111()
    {
        const string filter = "2XM/313", island = "10E/368", dig = "INV/320";
        int step = 0;
        RunScenario("SA 混血滤色地", new[] { Entry(filter, 12), Entry(island, 48) }, (views, r) =>
        {
            var left = views[0];
            var p = left.players[0];
            if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
            string Tap() => "card:" + p.battlefield.Single(c => c.printingKey == filter).id;
            if (step == 3 && left.turn == 1) return "ok";
            switch (step++)
            {
                case 0: return "card:" + p.hand.First(c => c.printingKey == filter).id;
                case 1: return Tap();
                case 2:
                    if (r.message != "getAbilityToPlay" ||
                        r.options.Single(o => o.id != "cancel").label != "{T}：加{C}。")
                        throw new InvalidOperationException("未获得外部法术力时不应显示滤色选项");
                    return "cancel";
                case 3: return "card:" + p.hand.First(c => c.printingKey == island).id;
                case 4: return Tap();
                case 5: return r.options.Single(o => o.label == "{U/R}，{T}：加{U}{R}。").id;
                default:
                    bool paid = step == 7;
                    foreach (var view in views)
                    {
                        var player = view.players[0];
                        if (player.battlefield.Length != 2 || player.battlefield.Any(c => c.tapped != paid) ||
                            player.manaPool.Sum() != (paid ? 2 : 0) ||
                            paid && (player.manaPool[1] != 1 || player.manaPool[3] != 1))
                            throw new InvalidOperationException("混血滤色地支付或撤回后视图不同步");
                    }
                    return paid ? "undo-mana" : null;
            }
        });

        step = 0;
        RunScenario("SA 牺牲地产费", new[] { Entry(dig, 60) }, (views, r) =>
        {
            if (r.seat != 1 || views[0].turnSeat != 1 || views[0].phase != "MAIN1") return "ok";
            var p = views[0].players[0];
            switch (step++)
            {
                case 0: return "card:" + p.hand.First().id;
                case 1: return "card:" + p.battlefield.Single().id;
                case 2: return r.options.Single(o => o.label == "{T}，牺牲此地：加{W}。").id;
                default:
                    bool paid = step == 4;
                    foreach (var view in views)
                    {
                        var player = view.players[0];
                        if (player.battlefield.Length != (paid ? 0 : 1) ||
                            player.graveyardCards.Any(c => c.printingKey == dig) != paid ||
                            player.manaPool.Sum() != (paid ? 1 : 0) || paid && player.manaPool[0] != 1)
                            throw new InvalidOperationException("牺牲地支付或撤回后视图不同步");
                    }
                    return paid ? "undo-mana" : null;
            }
        });
    }

    public static void VerifyLandMana112()
    {
        const string bridge = "BOK/165";
        int step = 0;
        RunScenario("SA 天户冰桥", new[] { Entry(bridge, 60) }, (views, r) =>
        {
            if (r.seat != 1 || views[0].turnSeat != 1 || views[0].phase != "MAIN1") return "ok";
            var own = views[0].players[0];
            if (step == 0)
            {
                step++;
                return "card:" + own.hand.First().id;
            }
            if (step == 2)
            {
                step++;
                return r.options.Single(o => o.label == "{T}，移去一个充电指示物：加{G}。").id;
            }
            bool paid = step == 3;
            foreach (var view in views)
            {
                var player = view.players[0];
                var land = player.battlefield.Single();
                var charge = land.counters?.SingleOrDefault(c => c.kind == "CHARGE");
                if (land.tapped != paid || (charge?.count ?? 0) != (paid ? 0 : 1) ||
                    player.manaPool.Sum() != (paid ? 1 : 0) || player.manaPool[4] != player.manaPool.Sum())
                    throw new InvalidOperationException("天户冰桥的充电指示物或法术力不同步");
            }
            if (step == 4) return null;
            step++;
            return paid ? "undo-mana" : "card:" + own.battlefield.Single().id;
        });
    }

    public static void VerifySpellLandFight()
    {
        const string spell = "MH3/249", forest = "10E/380", helper = "DCI/61";
        foreach (bool skip in new[] { false, true })
        {
            bool second = false, cancelled = false, submitted = false;
            RunScenario("SA 栈桥争斗", new[] { Entry(spell, 12), Entry(helper, 4), Entry(forest, 44) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                var enemy = views[1].players[1];
                if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (left.phase != "MAIN1" || left.stackCount > 0) return "ok";
                if (r.seat == 2 && left.turn == 2 && enemy.battlefield.Length == 0)
                    return "card:" + enemy.hand.First().id;
                if (r.seat != 1 || left.turnSeat != 1) return "ok";
                if (own.battlefield.Count(c => c.land) < Math.Min(3, (left.turn+1)/2))
                    return "card:" + own.hand.First(c => c.printingKey == forest).id;
                if (left.turn < 5) return "ok";
                if (!own.battlefield.Any(c => c.printingKey == helper))
                    return "card:" + own.hand.First(c => c.printingKey == helper).id;
                if (submitted)
                {
                    foreach (var v in views)
                    {
                        var unit = v.players[0].battlefield.Single(c => c.printingKey == helper);
                        if (unit.power != 3 || unit.toughness != 3 ||
                            v.players[1].battlefield.Any(c => c.printingKey == helper) != skip ||
                            !v.players[0].graveyardCards.Any(c => c.printingKey == spell))
                            throw new InvalidOperationException("栈桥争斗的强化或互斗结算错误");
                    }
                    return null;
                }
                if (r.kind != "InputSelectTargets")
                {
                    if (own.battlefield.Any(c => c.tapped))
                        throw new InvalidOperationException("栈桥争斗选择目标前消耗了费用");
                    return "card:" + own.hand.First(c => c.printingKey == spell).id;
                }
                string target = "card:" + (second ? enemy : own).battlefield.Single(c => c.printingKey == helper).id;
                if (r.sourceCard?.printingKey != spell || r.minCount != (second ? 0 : 1) ||
                    r.options.Single(o => o.id.StartsWith("card:")).id != target ||
                    r.options.Any(o => o.id == "ok") != second)
                    throw new InvalidOperationException("栈桥争斗选错了目标组");
                if (!second)
                {
                    second = true;
                    return target;
                }
                if (!cancelled)
                {
                    cancelled = true;
                    second = false;
                    return "cancel";
                }
                submitted = true;
                return skip ? "ok" : target;
            }, opponentCard: helper);
        }
    }

    // Replay the public and private parts of each decision through OnlineMatchSession.
    public static void VerifyLandChoices()
    {
        const string discard = "PIO/102", victim = "BNG/36", swamp = "10E/372";
        const string spirit = "NEO/276", mountain = "10E/376";
        foreach (bool channel in new[] { false, true })
        {
            string spell = channel ? spirit : discard;
            string land = channel ? mountain : swamp;
            int cost = channel ? 4 : 3;
            bool started = false, resolved = false, cancelled = false;
            RunScenario("SA 魂力与展示手牌", new[] { Entry(spell, 12), Entry(land, 48) }, (views, r) =>
            {
                var view = views[0];
                var own = view.players[0];
                if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.seat != 1 || view.turnSeat != 1 || view.phase != "MAIN1") return "ok";
                if (r.kind == "InputSelectCardsFromList")
                {
                    if (channel || !started || view.players[1].hand?.Length > 0)
                        throw new InvalidOperationException("展示手牌范围错误");
                    var cards = r.options.Where(o => o.id.StartsWith("card:")).ToArray();
                    if (cards.Length == 0 || cards.Any(o => o.card?.printingKey != victim))
                        throw new InvalidOperationException("皮拉卡猎捕缺少可选的对手手牌");
                    if (r.selectedCount == 0) return cards[0].id;
                    resolved = true;
                    return "ok";
                }
                if (view.stackCount > 0) return "ok";
                if (resolved)
                {
                    foreach (var v in views)
                        if (channel ? v.players[0].battlefield.Count(c => !c.land) != 2 ||
                                      !v.players[0].graveyardCards.Any(c => c.printingKey == spirit)
                                    : !v.players[1].graveyardCards.Any(c => c.printingKey == victim))
                            throw new InvalidOperationException("魂力或弃牌结算未同步");
                    return null;
                }
                if (own.battlefield.Count(c => c.land) < Math.Min(cost, (view.turn+1)/2))
                    return "card:" + own.hand.First(c => c.printingKey == land).id;
                if (view.turn < 2*cost-1) return "ok";
                if (channel && r.kind == "dialog")
                {
                    if (!cancelled) { cancelled = true; return "cancel"; }
                    resolved = true;
                    return "choice:1";
                }
                if (r.kind == "InputSelectTargets") return "player:2";
                started = true;
                return "card:" + own.hand.First(c => c.printingKey == spell).id;
            }, opponentCard: victim);
        }
    }

    public static void VerifyDualSpellLands()
    {
        foreach (var (key, colors) in new[] { ("MH3/254", "WB"), ("MH3/255", "RW"),
                                              ("MH3/256", "BG"), ("MH3/258", "GW") })
        {
            bool cancelled = false;
            int paid = -1, nextColor = 0;
            RunScenario("SA 双色咒语地 " + key, new[] { Entry(key, 60) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
                if (own.battlefield.Length == 0) return "card:" + own.hand.First().id;
                foreach (var view in views)
                {
                    var player = view.players[0];
                    var land = player.battlefield.Single();
                    if (land.printingKey != key || !land.backFace || !land.land ||
                        land.tapped != (left.turn == 1 || paid >= 0) ||
                        player.manaPool.Sum() != (paid >= 0 ? 1 : 0) ||
                        (paid >= 0 && player.manaPool[paid] != 1))
                        throw new InvalidOperationException(key + " 地面或法术力状态不同步");
                }
                if (left.turn == 1) return "ok";
                if (paid >= 0)
                {
                    paid = -1;
                    return "undo-mana";
                }
                if (nextColor == colors.Length) return null;
                if (r.kind != "dialog") return "card:" + own.battlefield.Single().id;
                if (r.message != "ManaColor" || r.options.Length != 3 ||
                    !colors.All(c => r.options.Any(o => o.label == "{" + c + "}")))
                    throw new InvalidOperationException(key + " 产费选色不正确");
                if (!cancelled)
                {
                    cancelled = true;
                    return "cancel";
                }
                char symbol = colors[nextColor++];
                paid = "WUBRGC".IndexOf(symbol);
                return r.options.Single(o => o.label == "{" + symbol + "}").id;
            });
        }
    }

    public static void VerifySpellLandTarget()
    {
        const string spell = "ZNR/216", forest = "10E/380", helper = "DCI/61";
        bool front = false, targeted = false;
        RunScenario("SA 广林护体", new[] { Entry(spell, 12), Entry(helper, 4), Entry(forest, 44) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
            if (left.turn == 1)
            {
                if (own.battlefield.Length == 0) return "card:" + own.hand.First(c => c.printingKey == forest).id;
                if (own.battlefield.Length == 1 && !left.stackItems.Any())
                    return "card:" + own.hand.First(c => c.printingKey == helper).id;
                return "ok";
            }
            if (r.kind == "dialog")
            {
                if (!r.options.Any(o => o.castingFace?.backFace == true && o.label == "广林灌丛"))
                    throw new InvalidOperationException("广林护体缺少地面选项");
                front = true;
                return r.options.Single(o => o.castingFace?.backFace == false && o.label == "广林护体").id;
            }
            if (r.kind == "InputSelectTargets")
            {
                if (!front || !r.message.Contains("目标生物"))
                    throw new InvalidOperationException("广林护体选面或选择目标提示不正确");
                targeted = true;
                return "card:" + own.battlefield.Single(c => c.printingKey == helper).id;
            }
            if (!front) return "card:" + own.hand.First(c => c.printingKey == spell).id;
            if (!own.graveyardCards.Any(c => c.printingKey == spell)) return "ok";
            foreach (var view in views)
            {
                var unit = view.players[0].battlefield.Single(c => c.printingKey == helper);
                if (!targeted || unit.power != 2 || unit.toughness != 2 ||
                    unit.counters.Single(c => c.kind == "P1P1").count != 1)
                    throw new InvalidOperationException("广林护体结算或同步错误");
            }
            return null;
        }, opening: new[] { forest, helper, spell });
    }

    public static void VerifySpellLandFaces()
    {
        const string crystal = "ZNR/211", forest = "10E/380";
        foreach (bool land in new[] { false, true })
        {
            bool chosen = false, cancelled = false;
            RunScenario("SA 杂生花晶石", new[] { Entry(crystal, 12), Entry(forest, 48) }, (views, r) =>
            {
                var left = views[0];
                var own = left.players[0];
                if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                    return r.options.First(o => !o.selected).id;
                if (r.seat != 1 || left.turnSeat != 1 || left.phase != "MAIN1") return "ok";
                if (left.turn < 5)
                {
                    if (own.battlefield.Length > left.turn / 2) return "ok";
                    return "card:" + own.hand.First(c => c.printingKey == forest).id;
                }
                if (r.kind == "dialog")
                {
                    if (r.message != "getAbilityToPlay" || r.options.Count(o => o.castingFace != null) != 2)
                        throw new InvalidOperationException("咒语地没有显示两面");
                    if (!cancelled)
                    {
                        cancelled = true;
                        return "cancel";
                    }
                    chosen = true;
                    return r.options.Single(o => o.castingFace != null && o.castingFace.backFace == land &&
                        o.label == (land ? "缠结林谷" : "杂生花晶石")).id;
                }
                if (!chosen) return "card:" + own.hand.First(c => c.printingKey == crystal).id;
                if (own.battlefield.Length < 3) return "ok";
                foreach (var view in views)
                {
                    var field = view.players[0].battlefield;
                    var card = field.Single(c => c.printingKey == crystal);
                    if (card.backFace != land || card.land != land || card.creature == land || card.tapped != land ||
                        card.name != (land ? "Tangled Vale" : "Tangled Florahedron") ||
                        field.Count(c => c.printingKey == forest && c.tapped) != (land ? 0 : 2))
                        throw new InvalidOperationException("咒语地选面、支付或进场状态错误");
                }
                return null;
            });
        }
    }

    private static void VerifyExiledPower()
    {
        const string land = "10E/364", lion = "2ED/39", spell = "2ED/41";
        const string rule = "放逐目标生物。其操控者获得等同于该生物力量的生命。";
        int played = 0, target = 0;
        bool stacked = false;
        RunScenario("SA 化剑为犁", new[] { Entry(land, 25), Entry(lion, 15), Entry(spell, 20) }, (views, r) =>
        {
            var left = views[0];
            var p = left.players[0];
            if (target != 0)
            {
                foreach (var view in views)
                {
                    var player = view.players[0];
                    if (view.stackCount != 0)
                    {
                        var item = view.stackItems.Single();
                        if (player.life != 20 || item.source.printingKey != spell ||
                            item.targets.Single().id != target || item.description != rule)
                            throw new InvalidOperationException("SA 化剑为犁堆叠对象或时机错误");
                    }
                    else if (!stacked || player.life != 22 || view.players[1].life != 20 ||
                        player.exileCards.Single().printingKey != lion || player.graveyardCards.Single().printingKey != spell)
                        throw new InvalidOperationException("SA 化剑为犁生命或放逐区域错误");
                }
                if (left.stackCount == 0) return null;
                stacked = true;
            }
            else if (r.kind == "InputSelectTargets")
            {
                if (r.seat != 1 || r.abilityText != rule || r.sourceCard?.printingKey != spell)
                    throw new InvalidOperationException("SA 化剑为犁目标提示错误");
                target = p.battlefield.Single(c => c.printingKey == lion).id;
                return "card:" + target;
            }
            else if (played < 3 && r.kind == "InputPassPriority" && r.seat == 1 &&
                left.stackCount == 0 && left.phase == "MAIN1" && left.turn == (played < 2 ? 1 : 3))
            {
                string key = played == 0 ? land : played == 1 ? lion : spell;
                played++;
                return "card:" + p.hand.First(c => c.printingKey == key).id;
            }
            if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            return "ok";
        });
    }

    private static void VerifyLegendChoice()
    {
        const string land = "10E/364", dog = "CHK/19";
        int played = 0, original = 0;
        bool confirmed = false;
        RunScenario("SA 传奇规则", new[] { Entry(land, 30), Entry(dog, 30) }, (views, r) =>
        {
            var left = views[0];
            var p = left.players[0];
            if (confirmed)
            {
                foreach (var view in views)
                {
                    var player = view.players[0];
                    var kept = player.battlefield.Single(c => c.printingKey == dog);
                    if (kept.id != original || kept.summoningSick ||
                        player.graveyardCards.Single().printingKey != dog)
                        throw new InvalidOperationException("SA 保留的传奇生物或进坟场的副本错误");
                }
                return null;
            }
            if (played == 3 && left.stackCount == 0)
            {
                if (r.seat != 1 || r.kind != "InputSelectCardsFromList" || !r.message.Contains("传奇"))
                    throw new InvalidOperationException("SA 传奇规则选择缺失");
                if (r.selectedCount == 0)
                {
                    if (r.options.Length != 2 || r.options.Any(o => o.card.printingKey != dog) ||
                        !r.options.Select(o => o.card.id).ToHashSet().SetEquals(
                            p.battlefield.Where(c => c.printingKey == dog).Select(c => c.id)))
                        throw new InvalidOperationException("SA 传奇规则候选对象错误");
                    return r.options.Single(o => o.card.id == original).id;
                }
                confirmed = true;
            }
            else if (played < 3 && r.kind == "InputPassPriority" && r.seat == 1 &&
                left.stackCount == 0 && left.phase == "MAIN1" && left.turn == (played < 2 ? 1 : 3))
            {
                if (played == 2) original = p.battlefield.Single(c => c.printingKey == dog).id;
                string key = played++ == 0 ? land : dog;
                return "card:" + p.hand.First(c => c.printingKey == key).id;
            }
            if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            return "ok";
        });
    }

    private static void VerifySweep(string title, string land, string specimen, string spell,
        int landCount, bool specimenSurvives)
    {
        const string control = "SOM/174";
        string survivor = specimenSurvives ? specimen : control, victim = specimenSurvives ? control : specimen;
        var sequence = new[] { land, specimen, control }
            .Concat(Enumerable.Repeat(land, landCount - 1)).Append(spell).ToArray();
        int played = 0;
        bool stacked = false;
        RunScenario(title, new[] { Entry(land, 29), Entry(specimen, 3), Entry(control, 17), Entry(spell, 11) },
            (views, r) =>
        {
            var left = views[0];
            if (played == sequence.Length)
            {
                foreach (var view in views)
                {
                    var p = view.players[0];
                    if (view.players.Any(x => x.life != 20) || !p.battlefield.Any(c => c.printingKey == survivor && c.damage == 0) ||
                        p.battlefield.Any(c => c.printingKey == victim) != (view.stackCount > 0))
                        throw new InvalidOperationException(title + "范围或时机错误");
                    if (view.stackCount > 0)
                    {
                        var top = view.stackItems.Single();
                        if (top.source.printingKey != spell || top.targets?.Length > 0)
                            throw new InvalidOperationException(title + "堆叠错误");
                    }
                    else if (!stacked || !p.graveyardCards.Select(c => c.printingKey).ToHashSet()
                        .SetEquals(new[] { victim, spell }))
                        throw new InvalidOperationException(title + "结算后区域错误");
                }
                if (left.stackCount == 0) return null;
                stacked = true;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.stackCount == 0 &&
                left.phase == "MAIN1" && left.turn == (played < 3 ? 1 : 2 * Math.Min(played - 1, landCount) - 1))
            {
                string key = sequence[played++];
                return "card:" + left.players[0].hand.First(c => c.printingKey == key).id;
            }
            if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            return "ok";
        }, opening: sequence);
    }

    private static void VerifyEntrySearch()
    {
        const string land = "10E/380", ranger = "C14/216";
        int played = 0;
        bool asked = false, selected = false, shown = false;
        RunScenario("SA 森林巡守", new[] { Entry(land, 35), Entry(ranger, 25) }, (views, r) =>
        {
            var left = views[0];
            var own = left.players[0];
            if (r.kind == "InputConfirm")
            {
                if (asked || r.seat != 1 || !r.message.Contains("搜寻一张基本地牌"))
                    throw new InvalidOperationException("SA 进场搜寻确认错误");
                asked = true;
                return "yes";
            }
            if (r.selectionPurpose == "librarySearch")
            {
                if (!asked || r.seat != 1 || views[1].request != null ||
                    r.options.Any(o => o.card != null && o.card.printingKey != land))
                    throw new InvalidOperationException("SA 进场搜寻范围错误");
                if (selected) return "ok";
                selected = true;
                return r.options.First(o => o.card?.printingKey == land).id;
            }
            if (r.kind == "RevealCards")
            {
                if (shown || !selected || r.seat != 2 || r.previewCards.Single().printingKey != land ||
                    !own.hand.Any(c => c.id == r.previewCards[0].id))
                    throw new InvalidOperationException("SA 进场搜寻展示错误");
                shown = true;
                return "confirm-cards";
            }
            if (shown && r.kind == "InputPassPriority") return null;
            if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" &&
                left.stackCount == 0 && played < 3 && left.turn == (played == 0 ? 1 : 3))
            {
                string key = played++ == 2 ? ranger : land;
                return "card:" + own.hand.First(c => c.printingKey == key).id;
            }
            if (r.seat == 2 && r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            return "ok";
        });
    }

    private static void VerifyPairedLands()
    {
        const string cat = "ALA/152", forest = "10E/380", plateau = "2ED/280";
        int played = 0;
        RunScenario("SA 野群拿卡地", new[] { Entry(forest, 20), Entry(cat, 15), Entry(plateau, 25) }, (views, r) =>
        {
            var left = views[0];
            if (played >= 2 && left.stackCount == 0)
            {
                int expected = played == 3 ? 3 : 1;
                foreach (var v in views)
                {
                    var c = v.players[0].battlefield.Single(x => x.printingKey == cat);
                    if (c.power != expected || c.toughness != expected || c.hasStatBaseline != (played == 3) ||
                        c.hasStatBaseline && (c.basePower != 1 || c.baseToughness != 1))
                        throw new InvalidOperationException("SA 野群拿卡地数值或原始状态错误");
                }
                if (played == 3) return null;
            }
            if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" &&
                left.stackCount == 0 && left.turn == (played < 2 ? 1 : 3))
            {
                string key = played == 0 ? forest : played == 1 ? cat : plateau;
                played++;
                return "card:" + left.players[0].hand.First(c => c.printingKey == key).id;
            }
            if (r.kind == "InputSelectCardsFromList" && !r.options.Any(o => o.id == "ok"))
                return r.options.First(o => !o.selected).id;
            return "ok";
        });
    }

    private static void VerifyConditionalBoost()
    {
        const string land = "10E/376", raider = "LCI/151", crypt = "C14/278";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(land, 10));
        decks[0].cards.Add(Entry(crypt, 36));
        decks[0].cards.Add(Entry(raider, 14));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 持续强化测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-conditional-boost", 1,
            aiSeats: Array.Empty<int>());
        var sequence = new[] { land, raider, crypt };
        int played = 0, targets = 0;
        bool sacrificedOnStack = false;
        var clock = Stopwatch.StartNew();
        for (int step = 0; step < 50; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 20000)
                throw new InvalidOperationException(session.Failure ?? "SA 持续强化超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var r = (left.awaitingInput ? left : right).request;
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (played == 3 || played == 2 && left.stackCount == 0)
            {
                bool active = played == 3 && targets < 2 && left.stackCount == 0;
                foreach (var view in new[] { left, right, session.GetView(3).forge })
                {
                    var field = view.players[0].battlefield;
                    var card = field.Single(c => c.printingKey == raider);
                    if (field.Any(c => c.printingKey == crypt) != active ||
                        card.power != (active ? 2 : 1) || card.toughness != 2 ||
                        !card.hasSicknessState || card.summoningSick == active ||
                        (card.keywords?.Contains("HASTE") == true) != active ||
                        (card.grantedKeywords?.Contains("HASTE") == true) != active ||
                        card.hasStatBaseline != active || active && (card.basePower != 1 || card.baseToughness != 2))
                        throw new InvalidOperationException("SA 神器进出战场后力量或敏捷不同步");
                }
                if (targets == 2)
                {
                    if (left.stackCount == 1) sacrificedOnStack = true;
                    else if (left.stackCount == 0 && sacrificedOnStack) return;
                    else throw new InvalidOperationException("SA 牺牲费用或堆叠时序错误");
                }
            }
            if (r.kind == "InputSelectTargets")
                choice = targets++ == 0 ? "cancel" : "player:1";
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" &&
                     left.stackCount == 0 && targets < 2)
            {
                var player = left.players[0];
                string key = played < 3 ? sequence[played++] : null;
                choice = "card:" + (key == null ? player.battlefield.Single(c => c.printingKey == crypt)
                    : player.hand.First(c => c.printingKey == key)).id;
            }
            SubmitChoice(session, r, choice);
        }
        throw new InvalidOperationException("SA 未完成持续强化测试");
    }

    private static void VerifyProwess()
    {
        const string land = "10E/376", monk = "KTK/118", crypt = "C14/278";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(land, 10));
        decks[0].cards.Add(Entry(crypt, 36));
        decks[0].cards.Add(Entry(monk, 14));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 灵技测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-prowess", 1,
            aiSeats: Array.Empty<int>());
        var sequence = new[] { land, monk, crypt };
        int played = 0, previous = 3;
        var clock = Stopwatch.StartNew();
        for (int step = 0; step < 90; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 20000)
                throw new InvalidOperationException(session.Failure ?? "SA 灵技测试超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var r = (left.awaitingInput ? left : right).request;
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (played == sequence.Length)
            {
                if (left.stackCount > 2 || left.stackCount > previous || left.stackCount < previous - 1)
                    throw new InvalidOperationException("SA 灵技和咒语未逐一结算");
                bool active = left.turn == 1 && left.stackCount < 2 && left.phase != "CLEANUP";
                foreach (var view in new[] { left, right, session.GetView(3).forge })
                {
                    var card = view.players[0].battlefield.Single(c => c.printingKey == monk);
                    if (view.stackCount != left.stackCount || card.summoningSick ||
                        !card.keywords.Contains("PROWESS") || !card.keywords.Contains("HASTE") ||
                        card.power != (active ? 2 : 1) || card.toughness != (active ? 3 : 2) ||
                        card.hasStatBaseline != active || active && (card.basePower != 1 || card.baseToughness != 2))
                        throw new InvalidOperationException("SA 灵技加成或关键字不同步");
                    if (view.stackCount == 2 && (view.stackItems[0].kind != "trigger" ||
                        view.stackItems[0].source.id != card.id ||
                        view.stackItems[0].description != "直到回合结束，此生物得+1/+1。") ||
                        view.stackCount > 0 && view.stackItems.Last().source.printingKey != crypt)
                        throw new InvalidOperationException("SA 灵技堆叠次序或说明不一致");
                }
                previous = left.stackCount;
                if (left.turn == 2 && previous == 0) return;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" && left.stackCount == 0)
            {
                string key = sequence[played++];
                choice = "card:" + left.players[0].hand.First(c => c.printingKey == key).id;
            }
            SubmitChoice(session, r, choice);
        }
        throw new InvalidOperationException("SA 未完成灵技测试");
    }

    private static void VerifyMentorOrder()
    {
        const string land = "10E/364", mentor = "FRF/20", crypt = "C14/278";
        const string boost = "直到回合结束，此生物得+1/+1。", create = "派出1个1/1白色修行僧衍生生物，且具有灵技。";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(land, 29));
        decks[0].cards.Add(Entry(crypt, 25));
        decks[0].cards.Add(Entry(mentor, 6));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        var sequence = new[] { land, land, land, mentor, crypt, crypt };
        SetOpening(config, decks[0], sequence);
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 导师测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-mentor", 1,
            aiSeats: Array.Empty<int>());
        var turns = new[] { 1, 3, 5, 5, 5, 5 };
        int played = 0, casts = 0, oldMonk = 0;
        var clock = Stopwatch.StartNew();
        for (int step = 0; step < 180; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 20000)
                throw new InvalidOperationException(session.Failure ?? "SA 导师测试超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var r = (left.awaitingInput ? left : right).request;
            if (r.kind == "OrderAbilities")
            {
                casts++;
                var order = r.options.Where(o => o.ability != null).Select(o => o.ability)
                    .OrderBy(a => a.source.token ? 1 : a.description == boost ? 0 : 2).ToArray();
                if (r.seat != 1 || order.Length != casts + 1 || order.Select(a => a.id).Distinct().Count() != order.Length ||
                    order[0].source.printingKey != mentor || order[0].source.id != order.Last().source.id ||
                    order[0].description != boost || order.Last().description != create ||
                    casts == 2 && (order[1].source.id != oldMonk || order[1].description != boost) ||
                    !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice, playerId = 1,
                        sourceObjectId = r.requestId, optionId = Array.FindIndex(r.options, o => o.id == "submit-order"),
                        optionIds = order.Select(a => a.id).ToList() }).accepted)
                    throw new InvalidOperationException("SA 同一来源的触发未分开排序");
                continue;
            }
            if (casts > 0)
            {
                foreach (var view in new[] { left, right, session.GetView(3).forge })
                {
                    var field = view.players[0].battlefield;
                    var host = field.Single(c => c.printingKey == mentor);
                    var monks = field.Where(c => c.token).ToArray();
                    int size = view.stackCount;
                    if (size != left.stackCount || host.power != 2 + casts - (size == casts + 2 ? 1 : 0) ||
                        monks.Length != casts - (size > 1 ? 1 : 0) ||
                        monks.Any(c => c.tokenSourcePrintingKey != mentor || !c.keywords.Contains("PROWESS") ||
                            c.power != (casts == 2 && c.id == oldMonk && size <= 2 ? 2 : 1)) ||
                        size >= 2 && (view.stackItems[size - 2].description != create ||
                            view.stackItems[size - 2].source.id != host.id) ||
                        size >= 3 && (view.stackItems[0].description != boost ||
                            view.stackItems[0].source.id != (size == 3 && casts == 2 ? oldMonk : host.id)))
                        throw new InvalidOperationException("SA 导师与修行僧的堆叠或加成不同步");
                    if (casts == 1 && size == 0) oldMonk = monks.Single().id;
                }
                if (casts == 2 && left.stackCount == 0) return;
            }
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputSelectCardsFromList" && left.phase == "CLEANUP" && !r.options.Any(o => o.id == "ok"))
                choice = r.options.First(o => !o.selected && o.card?.zone == "Hand" && o.card.ownerSeat == r.seat).id;
            else if (played < sequence.Length && left.turn == turns[played] && r.kind == "InputPassPriority" &&
                r.seat == 1 && left.phase == "MAIN1" && left.stackCount == 0)
            {
                string key = sequence[played++];
                choice = "card:" + left.players[0].hand.First(c => c.printingKey == key).id;
            }
            SubmitChoice(session, r, choice);
        }
        throw new InvalidOperationException("SA 未完成导师与修行僧排序测试");
    }

    private static void SubmitChoice(OnlineMatchSession session, DuelRequest request, string choice)
    {
        int index = Array.FindIndex(request.options, o => o.id == choice);
        if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
            playerId = request.seat, sourceObjectId = request.requestId, optionId = index }).accepted)
            throw new InvalidOperationException($"SA 操作失败 席位 {request.seat} {request.kind} {choice} 可选项 " +
                string.Join(", ", request.options.Select(o => o.id + (o.disabled ? "(禁用)" : ""))));
    }

    private static void VerifyTurnBoost()
    {
        const string land = "10E/364", mesa = "ZNR/28", pouncing = "WAR/25";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        foreach (string key in new[] { land, mesa, pouncing }) decks[0].cards.Add(Entry(key, 20));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 回合强化测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-turn-boost", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        var plays = new[] { (1, land), (3, land), (3, mesa), (5, pouncing) };
        int played = 0;
        int observed = 4;
        for (int step = 0; step < 240; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 20000)
                throw new InvalidOperationException(session.Failure ?? "SA 回合强化测试超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var r = (left.awaitingInput ? left : right).request;
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputPassPriority" && r.seat == left.turnSeat &&
                left.phase == "MAIN1" && left.stackCount == 0)
            {
                if (r.seat == 1 && played < plays.Length && left.turn == plays[played].Item1)
                {
                    string next = plays[played++].Item2;
                    choice = "card:" + left.players[0].hand.First(c => c.printingKey == next).id;
                }
                if (left.turn == observed + 1 && choice == "ok")
                {
                    bool own = left.turn != 6;
                    foreach (var view in new[] { left, right, session.GetView(3).forge })
                    {
                        var field = view.players[0].battlefield;
                        var a = field.Single(c => c.printingKey == mesa);
                        var b = field.Single(c => c.printingKey == pouncing);
                        if (a.toughness != (own ? 1 : 3) || a.hasStatBaseline == own ||
                            !own && a.baseToughness != 1 || (b.keywords?.Contains("FIRST_STRIKE") == true) != own ||
                            (b.grantedKeywords?.Contains("FIRST_STRIKE") == true) != own)
                            throw new InvalidOperationException($"SA 第 {left.turn} 回合防御力或先攻不同步");
                    }
                    if (++observed == 7) return;
                }
            }
            else if (r.kind == "InputSelectCardsFromList" && left.phase == "CLEANUP" &&
                     !r.options.Any(o => o.id == "ok"))
                choice = r.options.First(o => !o.selected).id;
            SubmitChoice(session, r, choice);
        }
        throw new InvalidOperationException("SA 未完成回合强化测试");
    }

    private static void VerifyNegativeCounter()
    {
        const string land = "10E/372", thopter = "10E/336", ammit = "AKH/79";
        const string text = "在目标由你操控的生物上放置1个-1/-1指示物。";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(land, 30));
        decks[0].cards.Add(Entry(ammit, 15));
        decks[0].cards.Add(Entry(thopter, 15));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 负指示物测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-counter-target", 1,
            aiSeats: Array.Empty<int>());
        var sequence = new[] { land, thopter, land, land, ammit };
        var turns = new[] { 1, 1, 3, 5, 5 };
        int played = 0, target = 0;
        bool stacked = false;
        var clock = Stopwatch.StartNew();
        for (int step = 0; step < 180; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 20000)
                throw new InvalidOperationException(session.Failure ?? "SA 负指示物超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var r = (left.awaitingInput ? left : right).request;
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (target != 0)
            {
                foreach (var view in new[] { left, right, session.GetView(3).forge })
                {
                    var card = view.players[0].battlefield.Single(c => c.id == target);
                    if (left.stackCount != 0)
                    {
                        var item = view.stackItems.Single();
                        if (item.kind != "trigger" || item.description != text || item.targets.Single().id != target ||
                            item.source.printingKey != ammit || card.power != 0 || card.toughness != 2)
                            throw new InvalidOperationException("SA 负指示物触发或目标错误");
                        stacked = true;
                    }
                    else if (!stacked || card.counters?.SingleOrDefault(c => c.kind == "M1M1")?.count != 1 ||
                        card.power != -1 || card.toughness != 1 || !card.hasStatBaseline ||
                        card.basePower != 0 || card.baseToughness != 2)
                        throw new InvalidOperationException("SA 负指示物或原始身材错误");
                }
                if (left.stackCount == 0) return;
            }
            if (r.kind == "InputSelectTargets")
            {
                if (r.sourceCard?.printingKey != ammit || r.abilityText != text || r.seat != 1)
                    throw new InvalidOperationException("SA 负指示物选目标说明错误");
                target = left.players[0].battlefield.Single(c => c.printingKey == thopter).id;
                choice = "card:" + target;
            }
            else if (r.kind == "InputSelectCardsFromList" && left.phase == "CLEANUP" && !r.options.Any(o => o.id == "ok"))
                choice = r.options.First(o => o.card?.zone == "Hand" && o.card.ownerSeat == r.seat).id;
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" &&
                left.stackCount == 0 && played < sequence.Length && left.turn == turns[played])
            {
                string key = sequence[played++];
                choice = "card:" + left.players[0].hand.First(c => c.printingKey == key).id;
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException($"SA 负指示物操作失败 {r.seat} {r.kind} {choice}");
        }
        throw new InvalidOperationException("SA 未完成负指示物测试");
    }

    private static void VerifyGrowthOrder() => VerifyTriggerOrder(death: false);

    private static void VerifyTriggerOrder(bool death)
    {
        const string plains = "10E/364", cat = "C13/3", nectar = "7ED/37";
        const string traveler = "2X2/9", garrison = "IKO/14", wrath = "10E/61";
        string Description(string key) => key switch
        {
            traveler => "派出1个1/1白色精怪衍生生物，且具有飞行。",
            garrison => "派出1个1/1白色人类／士兵衍生生物。",
            cat => "在此生物上放置1个+1/+1指示物。",
            _ => throw new InvalidOperationException("SA 触发来源错误 " + key)
        };
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        if (death)
        {
            decks[0].cards.Add(Entry(plains, 30));
            decks[0].cards.Add(Entry(traveler, 3));
            decks[0].cards.Add(Entry(garrison, 12));
            decks[0].cards.Add(Entry(wrath, 15));
        }
        else
        {
            decks[0].cards.Add(Entry(plains, 28));
            decks[0].cards.Add(Entry(cat, 19));
            decks[0].cards.Add(Entry(nectar, 13));
        }
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        var sequence = death ? new[] { plains, traveler, plains, garrison, plains, plains, wrath }
                             : new[] { plains, plains, cat, cat, nectar };
        SetOpening(config, decks[0], sequence);
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 触发排序测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, death ? "sa-death" : "sa-growth", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        int[] sources = null;
        string[] keys = null;
        int played = 0, resolved = 0;
        var turns = death ? new[] { 1, 1, 3, 3, 5, 7, 7 } : new[] { 1, 3, 3, 5, 7 };
        for (int step = 0; step < 240; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 20000)
                throw new InvalidOperationException(session.Failure ?? "SA 触发排序测试超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var r = (left.awaitingInput ? left : right).request;
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "OrderAbilities")
            {
                var order = r.options.Where(o => o.ability != null).Select(o => o.ability).Reverse().ToArray();
                sources = order.Select(a => a.source.id).ToArray();
                keys = order.Select(a => a.source.printingKey).ToArray();
                if (r.seat != 1 || order.Length != 2 || sources.Distinct().Count() != 2 ||
                    (death ? !keys.ToHashSet().SetEquals(new[] { traveler, garrison }) : keys.Any(k => k != cat)) ||
                    order.Any(a => a.description != Description(a.source.printingKey)) ||
                    !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice, playerId = 1,
                        sourceObjectId = r.requestId, optionId = Array.FindIndex(r.options, o => o.id == "submit-order"),
                        optionIds = order.Select(a => a.id).ToList() }).accepted)
                    throw new InvalidOperationException("SA 生物触发排序失败");
                continue;
            }
            if (sources != null)
            {
                int done = 2 - left.stackCount;
                if (done < resolved || done > resolved + 1)
                    throw new InvalidOperationException("SA 触发未逐个结算");
                resolved = done;
                foreach (var view in new[] { left, right, session.GetView(3).forge })
                {
                    if (view.players[0].life != (death ? 20 : 24) || view.stackCount != left.stackCount ||
                        view.stackCount > 0 && (!view.stackItems.Select(a => a.source.id).SequenceEqual(sources.Skip(done)) ||
                            !view.stackItems.Select(a => a.source.printingKey).SequenceEqual(keys.Skip(done)) ||
                            view.stackItems.Any(a => a.kind != "trigger" || a.description != Description(a.source.printingKey))))
                        throw new InvalidOperationException("SA 生命或触发顺序错误");
                    if (death)
                    {
                        var field = view.players[0].battlefield;
                        var tokens = field.Where(c => c.token).ToArray();
                        if (field.Any(c => sources.Contains(c.id)) || tokens.Length != done ||
                            !tokens.Select(c => c.tokenSourcePrintingKey).ToHashSet().SetEquals(keys.Take(done)) ||
                            tokens.Any(c => c.power != 1 || c.toughness != 1 ||
                                c.name != (c.tokenSourcePrintingKey == traveler ? "Spirit Token" : "Human Soldier Token")))
                            throw new InvalidOperationException("SA 死亡触发衍生物数量或来源错误");
                        continue;
                    }
                    for (int i = 0; i < 2; i++)
                    {
                        var card = view.players[0].battlefield.Single(c => c.id == sources[i]);
                        int bonus = i < done ? 1 : 0;
                        if (card.power != 2 + bonus || card.toughness != 2 + bonus ||
                            (card.counters?.SingleOrDefault(c => c.kind == "P1P1")?.count ?? 0) != bonus)
                            throw new InvalidOperationException("SA 指示物来源或数量错误");
                    }
                }
                if (done == 2) return;
            }
            if (r.kind == "InputSelectCardsFromList" && left.phase == "CLEANUP" && !r.options.Any(o => o.id == "ok"))
                choice = r.options.First(o => o.card?.zone == "Hand" && o.card.ownerSeat == r.seat).id;
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" &&
                left.stackCount == 0 && played < sequence.Length && left.turn == turns[played])
            {
                string key = sequence[played++];
                choice = "card:" + left.players[0].hand.First(c => c.printingKey == key).id;
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException($"SA 触发排序操作失败 {r.seat} {r.kind} {choice}");
        }
        throw new InvalidOperationException("SA 未完成触发排序测试");
    }

    private static void VerifySliverGrants()
    {
        const string wing = "CMM/860", strike = "CMM/882", island = "10E/368", mountain = "10E/376";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(island, 28));
        decks[0].cards.Add(Entry(wing, 16));
        decks[0].cards.Add(Entry("10E/70", 16));
        decks[1].cards.Add(Entry(mountain, 30));
        decks[1].cards.Add(Entry(strike, 30));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 裂片妖测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-slivers", 1,
            aiSeats: Array.Empty<int>());
        var moves = new[] { (1, island), (2, mountain), (2, strike), (3, island), (3, wing), (4, strike) };
        int played = 0;
        var clock = Stopwatch.StartNew();
        for (int step = 0; step < 180; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 20000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 20000)
                throw new InvalidOperationException(session.Failure ?? "SA 裂片妖测试超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var r = (left.awaitingInput ? left : right).request;
            if (played >= 3 && left.stackCount == 0)
            {
                foreach (var view in new[] { left, right, session.GetView(3).forge })
                {
                    var flyers = view.players[0].battlefield.Where(c => c.printingKey == wing).ToArray();
                    var strikers = view.players[1].battlefield.Where(c => c.printingKey == strike).ToArray();
                    var expected = played < 5 ? new[] { "FIRST_STRIKE" } : new[] { "FIRST_STRIKE", "FLYING" };
                    if (flyers.Length != (played >= 5 ? 1 : 0) || strikers.Length != (played == 6 ? 2 : 1) ||
                        flyers.Any(c => c.keywords.Single() != "FLYING" || c.grantedKeywords.Single() != "FLYING") ||
                        strikers.Any(c => !c.keywords.OrderBy(k => k).SequenceEqual(expected) ||
                            !c.grantedKeywords.OrderBy(k => k).SequenceEqual(expected)))
                        throw new InvalidOperationException("SA 裂片妖异能重复或作用范围错误");
                }
                if (played == moves.Length) return;
            }
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (played < moves.Length && left.turn == moves[played].Item1 && left.phase == "MAIN1" &&
                r.kind == "InputPassPriority" && r.seat == (left.turn % 2 == 1 ? 1 : 2) && left.stackCount == 0)
            {
                string key = moves[played++].Item2;
                var hand = (r.seat == 1 ? left : right).players[r.seat - 1].hand;
                choice = "card:" + hand.First(c => c.printingKey == key).id;
            }
            SubmitChoice(session, r, choice);
        }
        throw new InvalidOperationException("SA 未完成裂片妖测试");
    }

    private static void VerifyGroupModifier(bool continuous)
    {
        const string thopter = "10E/336";
        string land = continuous ? "10E/368" : "10E/364";
        string spell = continuous ? "AVR/51" : "DOM/10";
        string description = continuous ? "眷顾之风" : "直到回合结束，由你操控的所有生物得+1/+1。";
        int castTurn = continuous ? 3 : 1;
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(land, continuous ? 24 : 20));
        decks[0].cards.Add(Entry(thopter, continuous ? 20 : 24));
        decks[0].cards.Add(Entry(spell, 16));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        using var session = new OnlineMatchSession(null, decks, 819, config, continuous ? "sa-anthem" : "sa-charge", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        int played = 0, first = 0;
        bool stacked = false, compared = false;
        var sequence = continuous ? new[] { land, thopter, land, spell, thopter } : new[] { land, thopter, spell, thopter };
        for (int step = 0; step < 120; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? $"SA {spell} 测试超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var r = (left.awaitingInput ? left : right).request;
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputSelectCardsFromList" && left.phase == "CLEANUP" && !r.options.Any(o => o.id == "ok"))
                choice = r.options.First(o => o.card?.zone == "Hand" && o.card.ownerSeat == r.seat).id;
            if (played >= sequence.Length - 1)
            {
                bool pending = played == sequence.Length - 1 && left.stackCount > 0;
                foreach (var view in new[] { left, right, session.GetView(3).forge })
                {
                    if (pending)
                    {
                        var item = view.stackItems.Single();
                        if (item.source.printingKey != spell || item.targets?.Length > 0 || item.description != description)
                            throw new InvalidOperationException($"SA {spell} 堆叠文字或目标错误");
                        stacked = true;
                    }
                    var cards = view.players[0].battlefield.Where(c => c.printingKey == thopter).ToArray();
                    if (cards.Length != (played == sequence.Length && left.stackCount == 0 ? 2 : 1) || !cards.Any(c => c.id == first))
                        throw new InvalidOperationException($"SA {spell} 生物数量错误");
                    foreach (var card in cards)
                    {
                        int bonus = !pending && (continuous || left.turn == 1 && card.id == first) ? 1 : 0;
                        if (card.power != bonus || card.toughness != 2 + bonus ||
                            bonus > 0 && (!card.hasStatBaseline || card.basePower != 0 || card.baseToughness != 2))
                            throw new InvalidOperationException($"SA {spell} 生效范围或原始身材错误");
                    }
                }
                if (played == sequence.Length && left.stackCount == 0 && left.turn == castTurn) compared = true;
                if (left.turn == castTurn + 1 && stacked && compared) return;
            }
            if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" &&
                left.stackCount == 0 && played < sequence.Length && (played < 2 || left.turn == castTurn))
            {
                var own = left.players[0];
                if (played == 2) first = own.battlefield.Single(c => c.printingKey == thopter).id;
                string key = sequence[played++];
                choice = "card:" + own.hand.First(c => c.printingKey == key).id;
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException($"SA {spell} 操作失败 {r.seat} {r.kind} {choice}");
        }
        throw new InvalidOperationException($"SA 未完成 {spell} 测试");
    }

    // A Play Mode probe can submit the same choices through the existing picker.
    public static void VerifyChosenSacrifice(Func<DuelSeatView, string, int> pick = null)
    {
        const string land = "10E/380", claws = "PLST/USG-290";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(land, 30));
        decks[0].cards.Add(Entry(claws, 30));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 牺牲费用测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-choose-sacrifice", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        int source = 0;
        bool cancelled = false, paid = false, stacked = false;
        for (int step = 0; step < 60; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 牺牲费用超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var observer = session.GetView(3).forge;
            var r = (left.awaitingInput ? left : right).request;
            var own = left.players[0];
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (paid)
            {
                foreach (var view in new[] { left, right, observer })
                {
                    var player = view.players[0];
                    if (player.battlefield.Single().id != source || player.graveyardCards.Single().printingKey != land ||
                        player.manaPool.Sum() != 0 || player.life != (left.stackCount == 0 ? 21 : 20))
                        throw new InvalidOperationException("SA 牺牲费用和获得生命的时序错误");
                    if (left.stackCount == 0) continue;
                    var item = view.stackItems.Single();
                    if (item.kind != "ability" || item.source.id != source || item.source.printingKey != claws ||
                        item.description != "你获得1点生命。")
                        throw new InvalidOperationException("SA 牺牲异能来源或描述错误");
                    stacked = true;
                }
                if (left.stackCount == 0)
                {
                    if (!stacked || r.seat != 1 || r.options.Any(o => o.id == "card:" + source))
                        throw new InvalidOperationException("SA 牺牲异能堆叠或支付限制错误");
                    return;
                }
            }
            else if (r.kind == "InputSelectCardsFromList")
            {
                var forest = own.battlefield.Single(c => c.printingKey == land);
                var candidates = r.options.Where(o => o.card?.id > 0).ToArray();
                // A full choice retains only the selected card for deselection.
                bool correctPool = r.selectedCount == 0
                    ? candidates.Length == 2 && own.battlefield.All(c => candidates.Any(o => o.card.id == c.id))
                    : r.selectedCount == 1 && candidates.Length == 1 && candidates[0].selected && candidates[0].card.id == forest.id;
                if (right.request != null || observer.request != null || r.seat != 1 ||
                    r.sourceCardId != source || r.sourceCard?.printingKey != claws ||
                    !r.message.Contains("{1}，牺牲一个永久物") || forest.tapped || own.graveyardCards.Length != 0 ||
                    r.minCount != 1 || r.maxCount != 1 || !correctPool)
                    throw new InvalidOperationException($"SA 牺牲候选或费用预览错误 {r.message} {r.sourceCardId}/{source} " +
                        $"{r.sourceCard?.printingKey} {r.minCount}/{r.maxCount} {r.selectedCount} " +
                        string.Join(",", r.options.Select(o => o.id + "/" + o.card?.id)));
                paid = r.selectedCount == 1;
                choice = !cancelled ? "cancel" : paid ? "ok" : "card:" + forest.id;
                cancelled = true;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" && left.stackCount == 0)
            {
                if (own.battlefield.Length < 2)
                    choice = "card:" + own.hand.First(c => c.printingKey == (own.battlefield.Length == 0 ? land : claws)).id;
                else
                {
                    source = own.battlefield.Single(c => c.printingKey == claws).id;
                    if (own.battlefield.Any(c => c.tapped) || own.graveyardCards.Length != 0)
                        throw new InvalidOperationException("SA 取消后仍扣除费用");
                    choice = "card:" + source;
                }
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || (pick != null && r.kind == "InputSelectCardsFromList" && pick(left, choice) != index) ||
                !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException($"SA 牺牲操作失败 {r.seat} {r.kind} {choice}");
        }
        throw new InvalidOperationException("SA 未完成选择牺牲费用测试");
    }

    private static void VerifySacrifice()
    {
        const string key = "C14/278", rule = "放逐目标牌手的坟墓场。";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        decks[0].cards.Add(Entry(key, 60));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 托玛墓穴未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-crypt", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        int source = 0, grave = 0;
        bool cancelled = false, targeted = false;
        for (int step = 0; step < 60; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 托玛墓穴超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var observer = session.GetView(3).forge;
            var r = (left.awaitingInput ? left : right).request;
            var own = left.players[0];
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.kind == "InputSelectTargets")
            {
                if (right.request != null || observer.request != null || r.seat != 1 ||
                    r.sourceCard?.id != source || r.abilityKind != "ability" ||
                    r.abilityText != "{T}，牺牲此神器：" + rule || own.battlefield.Single().tapped ||
                    !r.options.Any(o => o.id == "player:2") || own.graveyardCards.Length != 0)
                    throw new InvalidOperationException("SA 托玛墓穴选择目标或费用预览错误");
                choice = cancelled ? "player:1" : "cancel";
                targeted = cancelled;
                cancelled = true;
            }
            else if (targeted)
            {
                foreach (var view in new[] { left, right, observer })
                {
                    var player = view.players[0];
                    if (player.battlefield.Length != 0 || view.players[1].exileCount != 0)
                        throw new InvalidOperationException("SA 托玛墓穴费用或放逐区域错误");
                    if (left.stackCount != 0)
                    {
                        var item = view.stackItems.Single();
                        var moved = player.graveyardCards.Single();
                        if (item.kind != "ability" || item.source.id != source || item.source.printingKey != key ||
                            item.description != rule || item.targets.Single().playerSeat != 1 ||
                            moved.id == source || moved.printingKey != key || grave != 0 && moved.id != grave)
                            throw new InvalidOperationException("SA 托玛墓穴来源或目标不一致");
                        grave = moved.id;
                    }
                    else if (grave == 0 || player.graveyardCards.Length != 0 ||
                        player.exileCards.Single().printingKey != key || player.exileCards.Single().id == grave)
                        throw new InvalidOperationException("SA 托玛墓穴结算时遗漏了自身");
                }
                if (left.stackCount == 0) return;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" && left.stackCount == 0)
            {
                if (own.battlefield.Length == 0) choice = "card:" + own.hand[0].id;
                else
                {
                    var crypt = own.battlefield.Single();
                    if (crypt.tapped || cancelled && crypt.id != source)
                        throw new InvalidOperationException("SA 取消选择后托玛墓穴状态改变");
                    source = crypt.id;
                    choice = "card:" + source;
                }
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException("SA 托玛墓穴操作失败 " + choice);
        }
        throw new InvalidOperationException("SA 未完成托玛墓穴验证");
    }

    public static void VerifyBounceLand(Func<DuelSeatView, string, int> pick = null)
    {
        const string forest = "10E/380", court = "2X2/318";
        var decks = new[] { new DeckDefinition { format = "none" }, new DeckDefinition { format = "none" } };
        foreach (string key in new[] { forest, "10E/335", court }) decks[0].cards.Add(Entry(key, 20));
        decks[1].cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, decks[0], decks[1]))
            throw new InvalidOperationException("SA 回手地测试牌组未接入");
        using var session = new OnlineMatchSession(null, decks, 819, config, "sa-return-land", 1,
            aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        bool played = false, returned = false, tapped = false, undo = false;
        for (int step = 0; step < 180; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 回手地验证超时");
            var left = session.GetView(1).forge;
            var right = session.GetView(2).forge;
            var observer = session.GetView(3).forge;
            var r = (left.awaitingInput ? left : right).request;
            var own = left.players[0];
            string choice = r.kind == "InputMulligan" ? "keep" : "ok";
            bool chooseLand = r.kind == "InputSelectCardsFromList" && left.turn == 3 && left.phase == "MAIN1";
            if (r.kind == "InputSelectCardsFromList" && left.phase == "CLEANUP" && !r.options.Any(o => o.id == "ok"))
                choice = r.options.First(o => o.card?.zone == "Hand" && o.card.ownerSeat == r.seat).id;
            else if (chooseLand)
            {
                var cards = r.options.Where(o => o.card != null).ToArray();
                if (r.seat != 1 || right.request != null || observer.request != null ||
                    r.selectionPurpose == "librarySearch" || r.sourceCard?.printingKey != court ||
                    !r.sourceCard.tapped || r.minCount != 1 || r.maxCount != 1 ||
                    cards.Any(o => o.card.zone != "Battlefield" || o.card.ownerSeat != 1) ||
                    !r.message.Contains("将一块由你操控的地移回其拥有者手上"))
                    throw new InvalidOperationException("SA 回手地选牌区域或可见席位错误");
                if (r.selectedCount == 0)
                {
                    if (cards.Length != 2 || r.options.Any(o => o.id == "ok" || o.id == "cancel"))
                        throw new InvalidOperationException("SA 回手地必须选择一块地");
                    choice = cards.Single(o => o.card.printingKey == forest).id;
                }
                else returned = true;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && left.phase == "MAIN1" && left.stackCount == 0)
            {
                if (left.turn == 1 && own.battlefield.Length == 0)
                    choice = "card:" + own.hand.First(c => c.printingKey == forest).id;
                if (left.turn == 3 && !played)
                {
                    choice = "card:" + own.hand.First(c => c.printingKey == court).id;
                    played = true;
                }
                else if (left.turn == 5)
                {
                    bool used = tapped && !undo;
                    foreach (var v in new[] { left, right, observer })
                    {
                        var p = v.players[0];
                        var land = p.battlefield.Single();
                        if (!returned || land.printingKey != court || land.tapped != used ||
                            p.manaPool.Sum() != (used ? 2 : 0) || used && (p.manaPool[0] != 1 || p.manaPool[1] != 1))
                            throw new InvalidOperationException("SA 回手地的产费或撤回结果不一致");
                    }
                    if (undo) return;
                    choice = tapped ? "undo-mana" : "card:" + own.battlefield.Single().id;
                    undo = tapped;
                    tapped = true;
                }
            }
            int index = Array.FindIndex(r.options, o => o.id == choice);
            if (index < 0 || (pick != null && chooseLand && pick(left, choice) != index) ||
                !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException($"SA 回手地操作失败 {left.turn} {left.phase} {r.seat} {r.kind} {choice}");
        }
        throw new InvalidOperationException("SA 未完成回手地测试");
    }

    private static void VerifyRevealLand(int forests)
    {
        const string village = "SCD/301", forest = "10E/380";
        int chosen = 0;
        bool shown = false;
        RunScenario("SA 筑防村庄", new[] { Entry(village, 60 - forests), Entry(forest, forests) }, (views, r) =>
        {
            var view = views[0];
            var own = view.players[0];
            string key = "ok";
            if (r.kind == "InputConfirm")
            {
                if (r.seat != 1 || !r.message.Contains("树林或平原"))
                    throw new InvalidOperationException("SA 筑防村庄展示条件错误");
                if (forests == 5) chosen = own.hand.Single(c => c.printingKey == forest).id;
                key = "yes";
            }
            else if (r.kind == "InputSelectCardsFromList")
            {
                if (r.seat != 1 || forests == 5 || r.options.Any(o => o.id != "ok" && o.card?.printingKey != forest))
                    throw new InvalidOperationException("SA 筑防村庄展示选项错误");
                if (r.selectedCount == 0)
                {
                    chosen = r.options.Last().card.id;
                    key = "card:" + chosen;
                }
            }
            else if (r.kind == "RevealCards")
            {
                if (shown || r.seat != 2 || r.previewCards.Single().id != chosen || own.hand.Length != 6 ||
                    !own.hand.Any(c => c.id == chosen && c.printingKey == forest))
                    throw new InvalidOperationException("SA 筑防村庄展示内容错误");
                shown = true;
                key = "confirm-cards";
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && view.phase == "MAIN1")
            {
                if (shown)
                {
                    foreach (var snapshot in views)
                        if (snapshot.players[0].battlefield.Single().tapped)
                            throw new InvalidOperationException("SA 展示后地仍横置");
                    return null;
                }
                key = "card:" + own.hand.First(c => c.printingKey == village).id;
            }
            return key;
        }, opening: forests == 5 ? new[] { village, forest } : new[] { village, forest, forest, forest });
    }

    private static void VerifyMana(bool fetch)
    {
        var a = new DeckDefinition { format = "none" };
        var b = new DeckDefinition { format = "none" };
        if (fetch)
        {
            a.cards.Add(Entry("KTK/233", 22));
            a.cards.Add(Entry("10E/364", 10));
            a.cards.Add(Entry("10E/368", 10));
            a.cards.Add(Entry("DIS/172", 10));
            a.cards.Add(Entry("10E/380", 8));
        }
        else a.cards.Add(Entry("DIS/172", 60));
        b.cards.Add(Entry("10E/368", 60));
        var config = new OnlineRoomConfig { formatId = "none", startingLife = 20, firstPlayerSeat = 1 };
        if (!OnlineMatchService.CanUseSaDuel(config, a, b)) throw new InvalidOperationException("SA 滋生之池未接入");
        using var session = new OnlineMatchSession(null, new[] { a, b }, 819,
            config, "sa-mana", 1, aiSeats: Array.Empty<int>());
        var clock = Stopwatch.StartNew();
        bool cancelled = false, choseBlue = false, undo = false, searched = false;
        for (int step = 0; step < 40; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            if (session.Failure != null || clock.ElapsedMilliseconds >= 15000)
                throw new InvalidOperationException(session.Failure ?? "SA 产费超时");
            var view = session.GetView(1).forge;
            var other = session.GetView(2).forge;
            var r = (view.awaitingInput ? view : other).request;
            var own = view.players[0];
            string key = r.kind == "InputMulligan" ? "keep" : "ok";
            if (r.selectionPurpose == "librarySearch")
            {
                var observer = session.GetView(3).forge;
                if (!fetch || r.seat != 1 || other.request != null || observer.request != null ||
                    new[] { other, observer }.Any(v => v.players.Any(p =>
                        p.libraryCards?.Length > 0 || p.reviewLibrary?.Length > 0 || p.libraryTop != null)) ||
                    r.options.Any(o => o.id != "ok" && (o.card?.zone != "Library" || o.card.ownerSeat != 1 ||
                        o.card.printingKey is not ("DIS/172" or "10E/364" or "10E/368"))))
                    throw new InvalidOperationException("SA 牌库候选或可见席位错误");
                key = r.selectedCount == 0 ? r.options.First(o => o.card?.printingKey == "DIS/172").id : "ok";
                searched = true;
            }
            else if (r.kind == "InputConfirm" && r.seat == 1 && r.message.Contains("滋生之池"))
                key = "yes";
            else if (r.kind == "dialog" && r.message == "ManaColor" && r.seat == 1)
            {
                var blue = r.options.Single(o => BattlefieldController.ChoiceManaSymbols(o.label, r) == "{U}");
                key = cancelled ? blue.id : "cancel";
                choseBlue = cancelled;
                cancelled = true;
            }
            else if (r.kind == "InputPassPriority" && r.seat == 1 && view.phase == "MAIN1" && view.stackCount == 0)
            {
                var land = own.battlefield.SingleOrDefault();
                if (land == null) key = "card:" + own.hand.First(c => c.printingKey == (fetch ? "KTK/233" : "DIS/172")).id;
                else if (fetch && land.printingKey == "KTK/233") key = "card:" + land.id;
                else
                {
                    int blue = choseBlue && !undo ? 1 : 0;
                    foreach (var p in new[] { own, other.players[0] })
                    {
                        if (searched != fetch || p.life != (fetch ? 17 : 18) || p.libraryCount != (fetch ? 52 : 53) ||
                            p.battlefield.Single().printingKey != "DIS/172" || p.battlefield.Single().tapped != (blue == 1) ||
                            p.manaPool.Sum() != blue || p.manaPool[1] != blue ||
                            p.manaPoolEntries.Length != blue || p.manaPoolEntries.Any(e => e.symbol != "U" || e.count != 1))
                            throw new InvalidOperationException("SA 产费或撤回状态错误");
                    }
                    if (undo) return;
                    key = choseBlue ? "undo-mana" : "card:" + land.id;
                    undo = choseBlue;
                }
            }
            int index = Array.FindIndex(r.options, o => o.id == key);
            if (index < 0 || !session.ApplyAction(new GameAction { type = GameActionType.ConfirmChoice,
                playerId = r.seat, sourceObjectId = r.requestId, optionId = index }).accepted)
                throw new InvalidOperationException("SA 产费操作失败 " + key);
        }
        throw new InvalidOperationException("SA 未完成产费及撤回");
    }

    private static void Verify(string land, string card, string expected, string format = "none", int life = 20,
        string expectedCost = null)
    {
        void Check(bool ok, string reason)
        {
            if (!ok) throw new InvalidOperationException($"SA {card} {reason}");
        }
        bool bolt = expected == null;
        var own = new DeckDefinition { format = "none" };
        own.cards.Add(Entry(land, bolt ? 27 : 30));
        own.cards.Add(Entry(card, bolt ? 33 : 30));
        var other = new DeckDefinition { format = "none" };
        other.cards.Add(Entry("10E/368", bolt ? 27 : 60));
        if (bolt) other.cards.Add(Entry("2ED/55", 33));
        var config = new OnlineRoomConfig { formatId = format, startingLife = life, firstPlayerSeat = 1 };
        bool Eligible() => OnlineMatchService.CanUseSaDuel(config, own, other);
        Check(Eligible(), "路由错误");
        foreach (var excluded in new[] { "brawl", "commander", "duelcommander", "sealed", "draft", "unknown" })
        {
            config.formatId = excluded;
            Check(!Eligible(), excluded + " 不应接入");
        }
        config.formatId = format;
        config.planechase = true;
        Check(Eligible(), "共享时空牌组未接入");
        config.twoHeadedGiant = true;
        Check(!Eligible(), "双头巨人时空竞逐未回退");
        config.twoHeadedGiant = false;
        config.planechase = false;
        own.sideboard.Add(Entry("ZZZ/0", 1));
        Check(!Eligible(), "未接入的备牌未拒绝");
        own.sideboard.Clear();
        own.sideboard.Add(Entry("10E/380", 15));
        Check(Eligible(), "15 张备牌未接入");
        own.sideboard.Add(Entry("10E/381", 1));
        Check(!Eligible(), "备牌上限失效");
        own.sideboard.Clear();
        if (bolt)
        {
            own.sideboard.Add(Entry("10E/380", 2));
            own.sideboard.Add(Entry("10E/381", 1));
            other.sideboard.Add(Entry("10E/364", 1));
            other.companion = other.sideboard[0];
            Check(!Eligible(), "行侣不应接入");
            other.companion = null;
            config.bestOf = 3;
            Check(Eligible(), "BO3 未接入");
            config.authorizedAuxiliarySeriesPools = new[] { own, null };
            Check(!Eligible(), "已更改的注册卡池不应接入");
            config.authorizedAuxiliarySeriesPools = null;
            config.bestOf = 5;
            Check(Eligible(), "BO5 未接入");
            config.bestOf = 4;
            Check(!Eligible(), "未知局数不应接入");
            config.bestOf = 1;
            Check(Eligible(), "双席位备牌未接入");
        }
        void VerifyBoards(DuelSeatView first, DuelSeatView second)
        {
            var mine = first.players[0].sideboardCards;
            var theirs = second.players[1].sideboardCards;
            Check(mine != null && mine.Select(c => c.printingKey).SequenceEqual(new[] { "10E/380", "10E/380", "10E/381" })
                && theirs?.Single().printingKey == "10E/364", "备牌印刷版本错误");
            Check(mine.Concat(theirs).All(c => c.zone == "Sideboard")
                && mine.Concat(theirs).Select(c => c.id).Distinct().Count() == 4, "备牌区域或编号错误");
            Check(!(first.players[1].sideboardCards?.Length > 0) && !(second.players[0].sideboardCards?.Length > 0),
                "对手备牌泄漏");
        }
        using var session = new OnlineMatchSession(null, new[] { own, other }, bolt ? -812 : 819,
            config, "sa-verify", 1, aiSeats: Array.Empty<int>());
        bool cancelled = false, stacked = false, conceded = false;
        int source = 0;
        var clock = Stopwatch.StartNew();
        for (int step = 0; step < 400; step++)
        {
            while (!session.Poll() && session.Failure == null && clock.ElapsedMilliseconds < 15000)
                Thread.Sleep(1);
            Check(session.Failure == null && clock.ElapsedMilliseconds < 15000, session.Failure ?? "超时");
            var a = session.GetView(1);
            var b = session.GetView(2);
            Check(a.forge.formatId == format && b.forge.formatId == format, "赛制错误");
            Check(!(a.forge.players[1].hand?.Length > 0) && !(b.forge.players[0].hand?.Length > 0), "手牌泄漏");
            if (bolt)
            {
                VerifyBoards(a.forge, b.forge);
                var observer = session.GetView(3).forge;
                Check(observer.players.All(p => !(p.sideboardCards?.Length > 0) && !(p.hand?.Length > 0)),
                    "观战席能看到手牌或备牌");
            }
            if (a.outcome.isFinished)
            {
                Check(conceded && stacked && cancelled && a.outcome.winnerPlayerId == 1, "结算错误");
                using var record = session.CompleteReplay(new[] { "A", "B" }, 1, 1, 1, "concede");
                var replay = ReplayRepository.Decode(record.Encode());
                try
                {
                    Check(replay.FrameCount > 0, "录像为空");
                    for (int i = 0; i < replay.FrameCount; i++)
                    {
                        var sides = replay.Frame(i).views;
                        VerifyBoards(sides[0], sides[1]);
                    }
                }
                finally { replay.ReleaseCache(); }
                return;
            }
            var found = a.forge.players[0].battlefield.FirstOrDefault(c => c.creature);
            if (!bolt && found != null)
            {
                var second = b.forge.players[0].battlefield.Single(c => c.id == found.id);
                if (expectedCost != null)
                    Check(found.manaCost == expectedCost && second.manaCost == expectedCost &&
                        CardSymbolText.Format(expectedCost).Length == 1, "混血费用未匹配原有单个图标");
                Check(found.printingKey == card && found.keywords.OrderBy(k => k).SequenceEqual(expected.Split(' ').OrderBy(k => k))
                    && found.keywords.SequenceEqual(second.keywords), "异能不一致");
                foreach (var key in found.keywords)
                    Check(KeywordIcons.TryLoad(key, out var sprite) && sprite != null, "图标缺失 " + key);
                return;
            }
            Check(a.forge.awaitingInput != b.forge.awaitingInput, "行动席位错误");
            var view = a.forge.awaitingInput ? a.forge : b.forge;
            var request = view.request;
            int seat = request.seat;
            string choice = "ok";
            if (request.kind == "InputMulligan") choice = "keep";
            else if (request.kind == "InputSelectTargets")
            {
                Check(bolt && seat == 1 && request.sourceCard.printingKey == card, "目标来源错误");
                if (cancelled) Check(source == request.sourceCardId, "取消后牌张标识丢失");
                source = request.sourceCardId;
                choice = cancelled ? "player:2" : "cancel";
                cancelled = true;
            }
            else if (request.kind == "InputPassPriority")
            {
                if (bolt && view.stackCount > 0)
                {
                    var item = view.stackItems[0];
                    Check(item.source.id == source && item.targets.Single().playerSeat == 2, "堆叠目标错误");
                    stacked = true;
                }
                else if (stacked)
                {
                    Check(a.forge.players[1].life == life - 3 && seat == 1, "伤害或优先权错误");
                    conceded = session.ApplyAction(new GameAction { type = GameActionType.Concede, playerId = 2 }).accepted;
                    Check(conceded, "非行动席位认输失败");
                    continue;
                }
                else if (view.stackCount == 0 && seat == 1)
                {
                    foreach (var c in view.players[0].hand)
                    {
                        if (!request.options.Any(o => o.id == "card:" + c.id)) continue;
                        choice = "card:" + c.id;
                        if (c.land) break;
                    }
                }
            }
            else if (request.kind == "InputSelectCardsFromList" && !request.options.Any(o => o.id == "ok"))
                choice = request.options.First(o => !o.selected).id;
            int index = Array.FindIndex(request.options, o => o.id == choice);
            Check(index >= 0, "缺少操作 " + choice);
            var action = new GameAction { type = GameActionType.ConfirmChoice, playerId = 3 - seat,
                sourceObjectId = request.requestId, optionId = index };
            Check(!session.ApplyAction(action).accepted, "对手越权");
            action.playerId = seat;
            Check(session.ApplyAction(action).accepted && !session.ApplyAction(action).accepted, "操作被拒或重复生效");
        }
        throw new InvalidOperationException($"SA {card} 未达到验证场景");
    }
}
#endif
