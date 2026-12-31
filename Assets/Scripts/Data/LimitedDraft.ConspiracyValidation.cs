#if UNITY_EDITOR
using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;
using Random=System.Random;

// Public entry for the editor runner. Exercise the actual host state machine and
// private wire DTOs, including stale answers, reconnect and bot handoff.
public static class ConspiracyDraftValidation
{
    public static string Run() => LimitedDraft.ValidateConspiracy();
    public static string RunAutoPicks() => LimitedDraft.ValidateAutoPicks();

    public static System.Collections.IEnumerator RunPicker()
    {
        if (!Application.isPlaying || !EventSystem.current) throw new InvalidOperationException("Requires Play Mode.");
        var pool = new SealedPool {
            format = "draft", boosterSets = new[] { "CNS", "CN2", "CNS" }, draftSeats = 8,
            draftRoundSizes = new[] { 15, 15, 15 },
            opened = new[] { "CNS/1", "CNS/3", "CN2/11" }.Concat(Enumerable.Repeat("CNS/63", 42)).ToArray(),
            draftSetup = new DraftRegistration { seat = 1, notes = Array.Empty<DraftNote>() }
        };
        var lands = pool.BasicLands();
        var deck = pool.Build(Enumerable.Repeat(lands[0], 20).Concat(Enumerable.Repeat(lands[1], 15)));
        DeckDefinition submitted = null;
        var builder = SealedDeckBuilder.Show(pool, deck, "CommitAgenda", d => submitted = d);
        int clicks = 0;
        Button Find(string id) => builder.GetComponentsInChildren<Button>().Single(b => b.name == id);
        void Click(string id)
        {
            Canvas.ForceUpdateCanvases();
            var b = Find(id);
            var r = (RectTransform)b.transform;
            var click = new PointerEventData(EventSystem.current) {
                position = RectTransformUtility.WorldToScreenPoint(null, r.TransformPoint(r.rect.center)),
                button = PointerEventData.InputButton.Left
            };
            var hits = new List<RaycastResult>();
            EventSystem.current.RaycastAll(click, hits);
            if (!b.IsInteractable() || hits.Count == 0 || hits[0].gameObject.GetComponentInParent<Button>() != b)
                throw new InvalidOperationException("Blocked draft action " + id + " after " + clicks);
            ExecuteEvents.ExecuteHierarchy(hits[0].gameObject, click, ExecuteEvents.pointerClickHandler);
            clicks++;
        }
        try
        {
            foreach (string action in new[] { "DraftConspiracies", "Toggle", "Cancel", "DraftConspiracies",
                "Toggle", "Copies1", "Names0", "Copies2", "Names0", "Names1", "Apply", "DraftConspiracies",
                "Apply", "CommitAgenda" })
            {
                // The editor may resume a null yield before the new canvas has raycast geometry.
                yield return new WaitForSecondsRealtime(.18f);
                if (clicks == 3 && Find("CommitAgenda").interactable)
                    throw new InvalidOperationException("Cancel altered the minimum");
                if (action == "Names1" && Find("Apply").interactable)
                    throw new InvalidOperationException("Incomplete double agenda");
                Click(action);
            }
            if (submitted?.draftSetup?.agendas?.Length != 3 || !pool.Accepts(submitted, out _) ||
                submitted.draftSetup.agendas[1].names.Single() != "Plains" ||
                !submitted.draftSetup.agendas[2].names.SequenceEqual(new[] { "Plains", "Island" }) ||
                DraftConspiracies.Enabled(deck))
                throw new InvalidOperationException("Draft agenda UI did not commit the selected names");
            System.IO.Directory.CreateDirectory(".tools/room-browser");
            System.IO.File.WriteAllText(".tools/room-browser/agenda-picker-result.txt",
                "Passed " + clicks + " raycast clicks, cancel, minimum 35, hidden/double agenda, reopen, submit");
        }
        finally
        {
            if (builder && builder.gameObject.activeSelf) UnityEngine.Object.Destroy(builder.gameObject);
        }
    }

    internal static void CheckAgendas(string[] keys)
    {
        void Check(bool value, string detail)
        {
            if (!value) throw new InvalidOperationException("Draft agenda: " + detail);
        }
        var pool = new SealedPool {
            format = "draft", boosterSets = new[] { "CNS", "CN2", "CNS" }, draftSeats = 8,
            draftRoundSizes = new[] { 15, 15, 15 },
            opened = keys.Concat(new[] { "CNS/1", "CNS/3" }).Concat(Enumerable.Repeat("CNS/63", 18)).ToArray(),
            draftSetup = new DraftRegistration { seat = 1, notes = Array.Empty<DraftNote>() }
        };
        var lands = pool.BasicLands();
        var deck = pool.Build(Enumerable.Repeat(lands[0], 15).Concat(Enumerable.Repeat(lands[1], 15)));
        Check(deck.sideboard.Sum(e => e.count) == 18 && !pool.Accepts(deck, out _), "ordinary minimum");
        DraftConspiracy Pick(string key, params string[] names) => new() { key = key, names = names };
        var choices = new[] { Pick("CNS/1"), Pick("CNS/1"), Pick("CNS/3", "Plains"),
            Pick("CNS/3", "Island"), Pick("CN2/11", "Plains", "Island") };
        deck.draftSetup.agendas = choices;
        deck = JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(deck));
        Check(DraftConspiracies.Minimum(deck) == 30 && pool.Accepts(deck, out _), "copy limits or wire round trip");
        var other = pool.Build(Enumerable.Repeat(lands[0], 40));
        var decks = new[] { deck, other };
        string input = DraftConspiracies.Opening("{\"decks\":[{},{}]}", decks);
        var rows = Newtonsoft.Json.Linq.JObject.Parse(input)["decks"];
        Check(rows[0]["conspiracies"].Count() == 5 &&
            (string)rows[0]["conspiracyNames"][3]["names"][0] == "Island" &&
            rows[0]["conspiracyNames"][4]["names"].Count() == 2 &&
            rows[1]["conspiracies"] == null && pool.draftSetup.agendas == null, "private names and copy order");
        foreach (var bad in new[] { Pick("CNS/1"), Pick("CNS/3", "Island"), Pick("CN2/10"),
            Pick("CNS/13", "Island"), Pick("CN2/5"), Pick("CN2/1", "Mountain"), Pick("M12/1") })
        {
            deck.draftSetup.agendas = choices.Append(bad).ToArray();
            Check(!pool.Accepts(deck, out _), "forged agenda " + bad.key);
        }
        deck.draftSetup.agendas = choices.Take(4).Append(Pick("CN2/11", "Island", "Island")).ToArray();
        Check(!pool.Accepts(deck, out _), "duplicate double agenda names");
        deck.draftSetup.agendas = choices;
        deck.cards.Add(SealedPool.Entry("CNS/3"));
        Check(!pool.Accepts(deck, out _), "conspiracy in main");
        deck.cards.RemoveAt(deck.cards.Count - 1);
        deck.sideboard.Add(SealedPool.Entry("CNS/3"));
        Check(!pool.Accepts(deck, out _), "conspiracy in sideboard");
        deck.sideboard.RemoveAt(deck.sideboard.Count - 1);
        deck.draftSetup.notes = new[] { new DraftNote { name = "Animus of Predation", removed = new[] { "CNS/3", "CNS/63" } } };
        Check(DraftRegistration.ForMatch("draft", decks)[0].draftSetup.notes[0].removed.Single() == "CNS/63" &&
            deck.draftSetup.notes[0].removed.Length == 2, "removed conspiracy in main printing lookup");
        var ai = pool.Suggest();
        Check(DraftConspiracies.Enabled(ai) && pool.Accepts(ai, out _) &&
            ai.draftSetup.agendas.All(c => c.key != "CN2/10"), "AI agenda choices");
    }
}

internal sealed partial class LimitedDraft
{
    internal string[] ValidationOriginalPacks() => packs.Cast<List<string>>().SelectMany(pack=>pack).ToArray();
    internal string[] ValidationExtraCards() => addedKeys.ToArray();
    internal string[] ValidationUnclaimedCards() => unclaimed?.ToArray() ?? Array.Empty<string>();

    internal static string ValidateAutoPicks()
    {
        void Check(bool ok,string why)
        {
            if (!ok) throw new InvalidOperationException("Draft timeout: "+why);
        }
        DraftChoice Mark(DraftHand h,params int[] slots) => new() {id=h.id,revision=h.revision,slots=slots};
        foreach (var mode in new[]{"draft","pick2",Omniscience,Rochester}) {
            var draft=new LimitedDraft(mode=="pick2" ? "draft" : mode,new[]{"M12"},mode=="pick2",true,new Random(731),4);
            var seats=Enumerable.Range(0,draft.Seats).ToArray();
            var original=seats.SelectMany(s=>Enumerable.Range(0,Rounds).SelectMany(r=>draft.packs[r,s])).OrderBy(k=>k).ToArray();
            draft.SetParticipants(seats);
            var first=draft.View(0);
            var pin=Mark(first,first.pack.Length-1);
            Check(draft.CanPreview(0,Mark(first)) && draft.CanPreview(0,pin) &&
                !draft.CanPreview(0,Mark(first,0,0)) && !draft.CanPreview(0,Mark(first,first.pack.Length)) &&
                !draft.CanChoose(0,0) && !draft.AutoPick(-1) && !draft.AutoPick(draft.Seats),"eligibility "+mode);
            if (mode==Rochester) Check(!draft.AutoPick(1),"out of turn");
            if (mode=="pick2") Check(!draft.Pick(0,pin),"incomplete manual pick");
            Check(draft.AutoPick(0,pin) && !draft.AutoPick(0,pin) && !draft.Pick(0,pin),"duplicate "+mode);
            if (mode!=Rochester) {
                Check(draft.choices[0].Length==first.required && draft.choices[0].Contains(pin.slots[0]),"preferred slot "+mode);
                Check(draft.AutoPick(1,Mark(first,-1)),"invalid preview fallback");
            }
            int count=0;
            while (!draft.Finished) {
                int actor=seats.First(s=>draft.CanChoose(s));
                var hand=draft.View(actor);
                if (draft.Revision!=first.revision) Check(!draft.CanPreview(actor,pin),"stale preview");
                Check(++count<=original.Length && !hand.waiting && draft.AutoPick(actor,pin),"stalled "+mode);
            }
            Check(!draft.CanChoose(0) && !draft.AutoPick(0) && draft.Pool(0).opened.Contains(first.pack.Last()) &&
                original.SequenceEqual(seats.SelectMany(s=>draft.Pool(s).opened).OrderBy(k=>k)),"conservation "+mode);
        }

        // Two Spies prompt in succession. Honor one explicit decline and let
        // the other use the bot's nonzero answer. Do not spend a Librarian.
        var table=new LimitedDraft("draft",new[]{"CNS"},false,true,new Random(17));
        var db=CardDatabaseRepository.LoadAll();
        foreach (string key in new[]{"CNS/58","CNS/59","CNS/70"})
            table.cards[key]=DeckRepository.ResolveCard(SealedPool.Entry(key),db);
        for (int s=0;s<table.Seats;s++)
            table.packs[0,s]=new List<string>{s<2?"CNS/59":s==2?"CNS/58":"CNS/70","CNS/70","CNS/70"};
        table.SetParticipants(Enumerable.Range(0,table.Seats));
        for (int s=0;s<table.Seats;s++) Check(table.AutoPick(s,Mark(table.View(s),0)),"scripted pick");
        var decline=Mark(table.View(0));
        Check(table.CanPreview(0,decline) && !table.Pick(0,decline) && !table.AutoPick(1),"private question");
        decline.answer=1;
        var prompt=table.decision;
        Check(table.AutoPick(0,decline) && prompt.index==0 && !table.CanPreview(1,decline),"private answer");
        prompt=table.decision;
        Check(table.AutoPick(1,decline) && prompt.index==1,"bot answer");
        Check(table.View(2).extraPicks==1 && table.AutoPick(2) && table.choices[2].Length==1,"optional extra");
        return "Draft timeout passed: standard, Pick 2, Omniscience, Rochester, private answers, optional picks";
    }

    internal static string ValidateConspiracy()
    {
        void Check(bool value,string message)
        {
            if (!value) throw new InvalidOperationException("Conspiracy draft: "+message);
        }
        T Wire<T>(T value) => JsonUtility.FromJson<T>(JsonUtility.ToJson(value));
        int decisions=0,picks=0;
        var seats=Enumerable.Range(0,8).ToArray();
        var colors=new List<int>();
        int passCount=0;
        var queries=new List<string>();
        void Drain(LimitedDraft draft,int[] humans,bool scripted=false,bool handoff=false,
            Action<DraftHand,DraftChoice> act=null,bool allowUnclaimed=false)
        {
            var original=draft.packs.Cast<List<string>>().SelectMany(p=>p).OrderBy(k=>k).ToArray();
            draft.SetParticipants(humans);
            int steps=0;
            while (!draft.Finished) {
                Check(++steps<1500,"stalled");
                int actor=humans.First(s=>!draft.View(s).waiting);
                var h=Wire(draft.View(actor));
                var input=new DraftChoice {id=h.id,revision=h.revision,slots=Array.Empty<int>()};
                if (h.decidingSeat!=0) {
                    decisions++;
                    string q=h.question;
                    int other=h.tradeStage==TradeStage.Offer ? h.tradeOwner-1 : (actor+1)%8;
                    Check(h.decidingSeat==actor+1,"wrong decision seat");
                    if (h.tradeStage!=TradeStage.Result) {
                        var hidden=draft.View(other);
                        Check(hidden.waiting && hidden.options==null && hidden.question==null &&
                            hidden.optionKeys==null && hidden.pack.Length==0,"private choice leaked");
                    }
                    input.answer=h.options.Length+1;
                    Check(!draft.Pick(actor,input),"accepted out of range answer");
                    input.answer=1;
                    if (h.tradeStage!=TradeStage.Result) Check(!draft.Pick(other,input),"wrong actor");
                    input.acquire=true;
                    Check(!draft.Pick(actor,input),"acquisition smuggled into an answer");
                    input.acquire=false;
                    input.slots=new[]{0};
                    Check(!draft.Pick(actor,input),"pick smuggled into an answer");
                    input.slots=Array.Empty<int>();
                    Check(JsonUtility.ToJson(h)==JsonUtility.ToJson(Wire(draft.View(actor))),"reconnect changed prompt");
                    if (handoff && actor!=0) {
                        humans=new[]{0};
                        draft.SetParticipants(humans);
                        handoff=false;
                        continue;
                    }
                    if (scripted) {
                        queries.Add(q);
                        if (q.Contains("上城帕兰诺")) colors.Add(actor);
                        if (q.StartsWith("运河疏浚械")) passCount++;
                        if (q.Contains("齿轮探子") || q.Contains("帕兰诺城先锋")) input.answer=h.options.Length;
                        if (q.StartsWith("交易掮客") && (actor==3 || actor==4) && h.options.Length>1)
                            input.answer=q.Contains("用哪张") ? 3 : 2;
                    }
                } else {
                    picks++;
                    if (h.agents==0) {
                        input.acquire=true;
                        Check(!draft.Pick(actor,input),"acquisition without a face-up Agent");
                        input.acquire=false;
                    }
                    bool spend=h.extraPicks>0 && (!scripted || actor==0 && h.round==1 && h.step==2);
                    input.slots=Enumerable.Range(0,h.required+(spend ? 1 : 0)).ToArray();
                    if (h.informants>0 && actor==1) input.watchSeat=5;
                    if (scripted && h.round==1 && h.step==3 && actor==1)
                        Check(h.pack.Last()=="CNS/58","Librarian did not return to the pack");
                }
                act?.Invoke(h,input);
                if (input.acquire) {
                    input.slots=new[]{0};
                    Check(!draft.Pick(actor,input),"ordinary slot plus whole pack");
                    input.slots=Array.Empty<int>();
                }
                Check(draft.Pick(actor,Wire(input)),"valid input rejected");
                Check(!draft.Pick(actor,input),"repeated input accepted");
            }
            var pools=seats.Select(s=>Wire(draft.Pool(s))).ToArray();
            var kept=pools.SelectMany(p=>p.opened);
            var removed=pools.SelectMany(p=>p.draftSetup.notes.SelectMany(n=>n.removed ?? Array.Empty<string>()));
            Check(allowUnclaimed || draft.unclaimed==null,"unexpected undrafted cards");
            Check(original.Concat(draft.addedKeys).OrderBy(k=>k).SequenceEqual(
                kept.Concat(removed).Concat(draft.unclaimed ?? new List<string>()).OrderBy(k=>k)),"card loss or duplication");
            foreach (int s in seats) {
                var p=pools[s];
                Check(p.draftSetup.seat==s+1 && p.HasValidPackList(),"seat or pack count");
                if (!scripted) {
                    var deck=Wire(p.Suggest());
                    Check(draft.Pool(s).Accepts(deck,out string error),"AI build: "+error);
                }
            }
        }

        var d=new LimitedDraft("draft",new[]{"CNS","CN2","CNS"},false,true,new Random(13));
        const string filler="CNS/70";
        for (int r=0;r<Rounds;r++)
            for (int s=0;s<8;s++) d.packs[r,s]=Enumerable.Repeat(filler,r==0 ? 4 : 1).ToList();
        string[] first={"CNS/58","CN2/32","CNS/59","CNS/61","CNS/65","CN2/60","CN2/20","CNS/53"};
        string[] second={"CNS/63",filler,"CN2/52","CN2/56","CNS/60","CN2/52","CNS/60","CN2/14"};
        foreach (int s in seats) {
            d.packs[0,s][0]=first[s];
            d.packs[0,(s+7)%8][1]=second[s];
        }
        d.packs[0,7][2]="CN2/14";
        d.packs[0,7][3]="CNS/55";
        d.packs[0,6][2]="CNS/55";
        var db=CardDatabaseRepository.LoadAll();
        foreach (string k in d.packs.Cast<List<string>>().SelectMany(p=>p).Distinct())
            d.cards[k]=DeckRepository.ResolveCard(SealedPool.Entry(k),db);
        int committed=0;
        Drain(d,seats,true,act:(h,pick)=>{
            if (h.decidingSeat==0 && h.canRemoveFaceUp) {
                Check(h.viewerSeat==6,"wrong seat offered Animus");
                pick.removals=new[]{h.round==1 && h.step==2 ? DraftRemoval.FaceUp : DraftRemoval.Keep};
            }
            Check(h.question?.StartsWith("掠食原心")!=true,"second removal prompt after direct pick");
            if (h.round!=1) return;
            if (h.step==1 && h.decidingSeat==0) committed++;
            if (h.question?.Contains("上城帕兰诺")==true)
                Check(committed==8 && h.step==1 && h.pack.Length==0,"color prompt outside committed hand");
            if (h.step==2 && h.decidingSeat==0)
                Check(colors.Count==3,"pack passed before both neighbours answered");
        });
        DraftNote N(int s,string n)=>d.Pool(s).draftSetup.notes.Single(x=>x.name==n);
        Check(colors.SequenceEqual(new[]{3,4,5}) && N(4,City).colors.SequenceEqual(new[]{"W","U","B"}),"color order");
        Check(N(0,"Lurking Automaton").numbers.Single()==2 && N(0,"Custodi Peacekeeper").numbers.Single()==3 &&
            N(2,"Garbage Fire").numbers.Single()==2 && N(3,"Pyretic Hunter").numbers.Single()==2,"round counts");
        Check(N(4,Tracker).players.Single()==4 && N(7,Searcher).names.Single()=="Custodi Peacekeeper","tracker or searcher");
        Check(N(5,Animus).removed.Single()=="CN2/52" && N(5,"Garbage Fire").numbers.Single()==2,"removed card reveal");
        Check(N(6,Vanguard).types.Contains("Dog") && N(6,Vanguard).types.Contains("Construct"),"vanguard types");
        Check(passCount==8 && d.Pool(0).draftRoundSizes[0]==11,"last cards");
        Check(d.Pool(3).opened[0]=="CNS/60" && d.Pool(4).opened[1]=="CNS/61","trade");
        Check(queries.Any(q=>q.StartsWith("齿轮探子 · 4 号位") && q.Contains("CN2/56")) &&
            queries.Any(q=>q.StartsWith("虚幻信使 · 5 号位") && q.Contains("CNS/60")),"next picks");
        Check(!d.View(0).notices.Any(q=>q.StartsWith("齿轮探子 ·") || q.StartsWith("虚幻信使 ·")),"private peek leaked");

        LimitedDraft Fixture(int firstSize,int secondSize=1)
        {
            var draft=new LimitedDraft("draft",new[]{"CNS","CN2","CNS"},false,true,new Random(2026));
            for (int r=0;r<Rounds;r++)
                foreach (int s in seats) draft.packs[r,s]=Enumerable.Repeat(filler,r==0 ? firstSize : r==1 ? secondSize : 1).ToList();
            foreach (string key in new[]{filler,"CNS/53","CNS/54","CNS/55","CNS/59","CNS/60","CNS/62","CNS/63","CNS/64",
                "CNS/69","CNS/66","CN2/52","CN2/66","CNS/57","CN2/17","CN2/27","CN2/37",
                "CN2/39","CN2/45","CN2/47","CN2/60","CN2/62"}) {
                var card=DeckRepository.ResolveCard(SealedPool.Entry(key),db);
                Check(card!=null,"missing "+key);
                draft.cards[key]=card;
            }
            return draft;
        }
        int Option(DraftHand h,Func<string,bool> test)
        {
            int index=Array.FindIndex(h.options,x=>test(x));
            Check(index>=0,"option missing from "+h.question);
            return index+1;
        }

        // Simultaneous sealed offers: respond out of order, reconnect partway
        // through and let marked, unmarked and cleared decisions expire.
        foreach (int scenario in new[]{0,1,2,3,4,5}) {
            var market=Fixture(1);
            market.packs[2,0][0]="CNS/61";
            market.cards["CNS/61"]=d.cards["CNS/61"];
            market.SetParticipants(seats);
            for (int r=0;r<Rounds;r++)
                foreach (int s in seats) Check(market.AutoPick(s),"trade fixture stalled");
            DraftChoice Reply(int answer)=>new() {id=market.id,revision=market.Revision,answer=answer};
            Check(market.View(0).tradeStage==TradeStage.Reveal && !market.Finished,"trade before deck construction");
            if (scenario==0) {
                Check(market.AutoPick(0) && market.Finished,"unmarked reveal timeout");
                continue;
            }
            Check(market.AutoPick(0,Reply(4)) && market.View(0).tradeKey=="CNS/61","marked reveal timeout");
            var bid=Reply(2);
            Check(!market.CanChoose(0) && seats.Skip(1).All(s=>market.CanPreview(s,bid)),"all bidders active");
            foreach (int s in seats.Skip(2).Reverse()) {
                Check(market.Pick(s,Reply(scenario==1 ? 1 : 2)) && !market.Pick(s,bid),"duplicate bid");
                var closed=Wire(market.View(s));
                Check(closed.waiting && !(closed.options?.Length>0) && !(closed.tradeOffers?.Length>0) &&
                    !closed.notices.Any(x=>x.Contains("报价")) && market.Revision==bid.revision,"early disclosure");
            }
            var last=scenario switch { 4=>bid, 5=>Reply(0), 1=>null, _=>Reply(999) };
            Check(!market.Pick(0,bid) && market.AutoPick(1,last) && !market.Pick(1,bid),"last bid timeout");
            if (scenario!=1) {
                var board=market.View(0);
                Check(board.tradeStage==TradeStage.Select && seats.All(s=>market.View(s).tradeOffers
                    .Select(o=>o.seat).SequenceEqual(seats.Skip(scenario==4 ? 1 : 2).Select(n=>n+1))),"simultaneous reveal");
                Check(!market.Pick(0,bid) && !market.Pick(1,Reply(2)),"old bid or foreign acceptance");
                Check(scenario switch {
                    2=>market.AutoPick(0), 3=>market.Pick(0,Reply(2)),
                    4=>market.AutoPick(0,Reply(2)), _=>market.AutoPick(0,Reply(0))
                },"acceptance");
            }
            int partner=scenario==3 ? 3 : scenario==4 ? 2 : 0;
            Check(seats.All(s=>market.View(s).tradeStage==TradeStage.Result &&
                market.View(s).tradePartner==partner),"wrong outcome");
            market.SetParticipants(new[]{0});
            Check(market.AutoPick(0) && market.Finished &&
                market.Pool(partner==0 ? 0 : partner-1).opened.Contains("CNS/61"),"handoff, timeout or duplicate exchange");
        }

        // The player selects opaque positions. No identities until commitment.
        var blindDraft=Fixture(6);
        const string demon="CN2/39";
        blindDraft.cards[demon]=DeckRepository.ResolveCard(SealedPool.Entry(demon),db);
        Check(blindDraft.cards[demon]?.cardName==Archdemon,"Archdemon printing");
        blindDraft.packs[0,0][0]=demon;
        blindDraft.SetParticipants(seats);
        for (int pick=0;pick<4;pick++) {
            var privateView=Wire(blindDraft.View(0));
            if (pick!=0) {
                Check(!privateView.waiting && privateView.pack.Length==6-pick && privateView.pack.All(string.IsNullOrEmpty) && privateView.required==1 &&
                    privateView.optionKeys is not { Length: > 0 } && privateView.options is not { Length: > 0 } &&
                    privateView.randomRemaining==4-pick && privateView.picked.Length==pick,$"blind view or picked history at step {pick}");
                var forged=new DraftChoice {id=privateView.id,revision=privateView.revision,slots=new[]{privateView.pack.Length}};
                Check(!blindDraft.Pick(0,forged),"accepted out-of-range blind slot");
                forged.slots=Array.Empty<int>();
                forged.acquire=true;
                Check(!blindDraft.Pick(0,forged),"accepted blind acquisition");
                Check(JsonUtility.ToJson(privateView)==JsonUtility.ToJson(Wire(blindDraft.View(0))),"reconnect rerolled or leaked");
            }
            for (int s=0;s<8;s++) {
                var view=blindDraft.View(s);
                Check(view.pack.Length==6-pick,"other seats should see their cards");
                var mark=new DraftChoice {id=view.id,revision=view.revision,slots=new[]{0}};
                Check(blindDraft.Pick(s,mark),"blind draft stalled");
                if (s==0 && pick>0) {
                    var receipt=Wire(blindDraft.View(0));
                    Check(receipt.waiting && receipt.blindRevision==view.revision && receipt.blindCards.Single()==filler &&
                        receipt.blindSlots.Single()==0 && receipt.pack.All(string.IsNullOrEmpty) &&
                        !blindDraft.Pick(0,mark) && !(Wire(blindDraft.View(1)).blindCards?.Length>0),"blind receipt privacy");
                }
            }
        }
        var restored=blindDraft.View(0);
        Check(!restored.waiting && restored.pack.Length==2 && restored.picked.Length==4,"fourth pick still blind");
        Check(blindDraft.effects[0].demons.Count==0,"countdown not released");

        var combo=Fixture(6);
        combo.cards["CNS/58"]=DeckRepository.ResolveCard(SealedPool.Entry("CNS/58"),db);
        combo.packs[0,0][0]="CNS/58";
        combo.packs[0,7][1]="CN2/60";
        combo.packs[0,6][2]=demon;
        combo.SetParticipants(seats);
        for (int i=0;i<3;i++)
            foreach (int s in seats)
                Check(combo.Pick(s,new DraftChoice{id=combo.id,revision=combo.revision,slots=new[]{0},
                    removals=i==2 && s==0 ? new[]{DraftRemoval.Keep} : null}),"combo setup");
        var mystery=Wire(combo.View(0));
        Check(mystery.randomRemaining==3 && mystery.extraPicks==1 && !mystery.canRemoveFaceUp &&
            mystery.pack.Length==3 && mystery.pack.All(string.IsNullOrEmpty),"blind extra pick");
        var pair=new DraftChoice{id=combo.id,revision=combo.revision,slots=new[]{2,0},removals=new[]{DraftRemoval.FaceUp,DraftRemoval.Keep}};
        Check(!combo.CanPreview(0,pair) && !combo.Pick(0,pair),"premature removal");
        pair.removals=null;
        Check(combo.CanPreview(0,pair) && combo.Pick(0,pair) && Wire(combo.View(0)).blindSlots.SequenceEqual(pair.slots),"manual blind pair");
        foreach(int s in seats.Skip(1)) Check(combo.AutoPick(s),"combo partner");
        for (int i=0;i<2;i++) {
            var ask=Wire(combo.View(0));
            Check(ask.question.StartsWith("掠食原心") && ask.pack.Length==0 && string.IsNullOrEmpty(combo.View(1).question) &&
                combo.Pick(0,new DraftChoice{id=combo.id,revision=combo.revision,answer=2-i}),"blind removal "+i);
        }
        Check(combo.View(0).randomRemaining==1 && combo.effects[0].Note(Animus).removed.Length==1 &&
            combo.View(0).picked.Length==3 && combo.AutoPick(0) && combo.View(0).blindCards.Length==1,"blind timeout");

        // The host binds intent to ordered slots, even for identical copies.
        var direct=Fixture(5);
        direct.packs[0,0][0]="CN2/60";
        direct.packs[0,7][1]="CNS/58";
        direct.cards["CNS/58"]=DeckRepository.ResolveCard(SealedPool.Entry("CNS/58"),db);
        Drain(direct,seats,act:(h,pick)=>{
            Check(h.decidingSeat==0,"unexpected prompt after direct submission");
            if (h.viewerSeat!=1) return;
            bool first=h.round==1 && h.step==1;
            Check(h.canRemoveFaceUp!=first && !h.canRemoveFaceDown,"removal eligibility");
            var bad=Wire(pick);
            foreach (var mode in new[]{DraftRemoval.FaceDown,(DraftRemoval)99,DraftRemoval.FaceUp}) {
                if (!first && mode==DraftRemoval.FaceUp) continue;
                bad.removals=Enumerable.Repeat(mode,pick.slots.Length).ToArray();
                Check(!direct.CanPreview(0,bad) && !direct.Pick(0,bad),"illegal removal mode accepted");
            }
            bad.removals=new DraftRemoval[pick.slots.Length+1];
            Check(!direct.Pick(0,bad),"removal slot mismatch");
            if (first) return;
            pick.removals=new DraftRemoval[pick.slots.Length];
            if (h.round==1 && h.step==3) {
                Check(h.extraPicks==1 && pick.slots.Length==2,"missing extra pick");
                pick.removals[0]=DraftRemoval.FaceUp;
                Check(direct.CanPreview(0,Wire(pick)),"mixed preview rejected");
            }
        });
        Check(direct.effects[0].notes[Animus].removed.SequenceEqual(new[]{filler}),"mixed pick did not remove exactly one copy");

        // Play the new procedures from actual picks, then round-trip the
        // authority's registration all the way to the worker projection.
        var extra=Fixture(5,3);
        string[] newFirst={"CNS/57","CN2/17","CN2/47","CN2/37",filler,"CN2/37","CN2/27","CN2/62"};
        string[] newSecond={"CNS/66","CN2/52","CN2/45",filler,"CNS/69",filler,"CN2/52","CNS/63"};
        foreach (int s in seats) {
            extra.packs[0,s][0]=newFirst[s];
            extra.packs[0,(s+7)%8][1]=newSecond[s];
        }
        extra.packs[0,6][2]="CN2/60";
        extra.packs[0,5][3]="CNS/69";
        extra.packs[1,3][0]="CN2/37";
        extra.packs[1,3][1]="CNS/69";
        var assassins=new List<int>();
        int guesses=0,grinds=0,reveals=0;
        Drain(extra,seats,act:(h,pick)=>{
            if (h.decidingSeat==0) return;
            if (h.question.Contains("弑君")) {
                assassins.Add(h.viewerSeat);
                Check(h.options.Length==6-assassins.Count,"Regicide allowed repeated colors");
            } else if (h.question.StartsWith("高塔幻象")) {
                Check(h.step==1 && h.optionKeys.Length==(h.viewerSeat==6 ? 3 : 2) && h.viewerSeat is 4 or 6,"phantasm wrong viewer or pack");
                var predicted=h.round==1 && h.viewerSeat==4 ? "CNS/69" : filler;
                pick.answer=Option(h,x=>x.Contains(predicted));
                guesses++;
            } else if (h.question.StartsWith("贵族掌旗") || h.question.StartsWith("走私船长")) {
                Check(h.viewerSeat==2 && h.step==3 || h.viewerSeat==3 && h.step==2,"invalid note eligibility or spent copy");
                pick.answer=2;
                reveals++;
            } else if (h.viewerSeat==1 && h.round==1 && h.step is 2 or 4) {
                Check(h.options.Length==(h.step==2 ? 2 : 3),"competing removals");
                pick.answer=Option(h,x=>x.StartsWith("齿轮碾磨兽"));
                grinds++;
            }
        });
        DraftNote Memo(int s,string name)=>Wire(extra.Pool(s)).draftSetup.notes.Single(n=>n.name==name);
        Check(assassins.SequenceEqual(new[]{2,3,4}) && Memo(2,Regicide).colors.SequenceEqual(new[]{"W","U","B"}),"Regicide seats");
        Check(reveals==2 && Memo(1,Banneret).names.Single()==extra.cards[filler].cardName &&
            Memo(2,Captain).names.Single()==Regicide,"face-up card names");
        Check(guesses==3 && Memo(3,Phantasm).guessed && !Memo(5,Phantasm).guessed,"phantasm outcome or overwritten hit");
        Check(grinds==2 && Memo(0,Grinder).removed.SequenceEqual(new[]{"CNS/66","CNS/69"}) &&
            Memo(0,Grinder).names.SequenceEqual(new[]{"CNS/66","CNS/69"}.Select(k=>extra.cards[k].cardName)) &&
            !extra.View(1).notices.Any(line=>line.Contains("CNS/66")),"private Grinder removal");

        // Guess before passing, then reveal the actual pick even if it is
        // removed face down. A final Phantasm in an empty pack has no guess.
        var timing=Fixture(4);
        timing.packs[0,0][0]="CN2/37";
        timing.packs[0,0][1]="CNS/54";
        timing.packs[0,1][0]="CNS/57";
        timing.packs[0,7][2]="CN2/45";
        timing.packs[0,6][3]="CN2/37";
        int locked=0,answeredColors=0,normal=0;
        Drain(timing,seats,act:(h,pick)=>{
            if (h.decidingSeat==0) {
                if (h.round==1 && h.step==1) normal++;
                if (h.round==1 && h.step==2) {
                    Check(locked==1 && !h.notices.Any(x=>x.Contains("高塔幻象猜测")),"guess revealed before next pick");
                    Check(h.agents==0,"unearned acquisition");
                }
                if (h.round==1 && h.step>=3) Check(h.agents==0,"removed Agent still usable");
            } else if (h.question.StartsWith("高塔幻象")) {
                Check(++locked==1 && normal==8 && h.viewerSeat==1 && h.step==1,"guess not between hands");
                pick.answer=Option(h,x=>x.Contains("CNS/54"));
            } else if (h.question.Contains("弑君")) {
                Check(h.step==3 && h.viewerSeat==++answeredColors,"removed Regicide skipped colors");
            } else if (h.question.StartsWith("齿轮碾磨兽")) {
                if (h.round==1) pick.answer=2;
            }
        });
        var seen=timing.View(4).notices;
        int Index(string text)=>Array.FindIndex(seen,x=>x.Contains(text));
        Check(locked==1 && answeredColors==3 && timing.effects[0].notes[Phantasm].guessed &&
            Index("正面朝上抓取「CNS/54」")>=0 && Index("正面朝上抓取「CNS/54」")<Index("背面朝上移出轮抓") &&
            Index("本包已空")>=0 && timing.effects[1].notes[Grinder].removed.Length==3,"reveal/removal order");
        DeckDefinition BuildOne(int s,string key) {
            var pool=extra.Pool(s);
            var result=Wire(pool.Build(new[]{key}.Concat(Enumerable.Repeat(pool.BasicLands()[0],39))));
            Check(pool.Accepts(result,out _),"registration "+key);
            return result;
        }
        var grindDeck=BuildOne(0,"CNS/57");
        var guessDeck=BuildOne(3,"CN2/37");
        var projected=DraftRegistration.ForMatch("draft",new[]{grindDeck,guessDeck});
        var grinderNote=projected[0].draftSetup.notes.Single(n=>n.name==Grinder);
        Check(grinderNote.names.Length==2 && grinderNote.removed.Length==0 &&
            projected[1].draftSetup.notes.Single(n=>n.name==Phantasm).guessed,"worker note projection");
        grindDeck.draftSetup.notes.Single(n=>n.name==Grinder).names[0]="Island";
        guessDeck.draftSetup.notes.Single(n=>n.name==Phantasm).guessed=false;
        Check(!extra.Pool(0).Accepts(grindDeck,out _) && !extra.Pool(3).Accepts(guessDeck,out _),"forged draft notes");
        Check(BuildOne(6,"CN2/27").sideboard.Any(e=>e.PrintingKey=="CN2/52") &&
            BuildOne(7,"CN2/62").sideboard.Any(e=>e.PrintingKey=="CNS/63"),"missing pregame exile reserve");

        // A face-up Agent replaces a pick. Every card resolves in the chosen
        // order, including a spy, the next-card reveal and a round counter.
        var agent=Fixture(6,2);
        agent.packs[0,0][0]="CNS/54";
        agent.packs[0,7]=new List<string>{filler,"CNS/60","CNS/53","CNS/62","CNS/63","CNS/59"};
        agent.packs[1,1][1]="CNS/60";
        var order=new[]{"CNS/62","CNS/59","CNS/53","CNS/63","CNS/60"};
        int ordered=0,readOnly=0;
        bool spyRead=false,passedExtra=false,resumed=false;
        Drain(agent,seats,act:(h,pick)=>{
            if (h.decidingSeat==0) {
                if (h.viewerSeat==1 && h.round==1 && h.step==2) {
                    Check(h.agents==1,"Agent was not drafted face up");
                    pick.acquire=true;
                }
                if (h.viewerSeat==2 && h.round==1 && h.step==4) {
                    Check(h.packSet=="M12" && h.pack.SequenceEqual(agent.addedKeys),"Agent kept a card from the added booster");
                    passedExtra=true;
                }
                if (h.viewerSeat==1 && h.round==2 && h.step==1) {
                    Check(h.agents==0,"face-down Agent reused");
                    resumed=true;
                }
            } else if (h.question.StartsWith("征收密探 · 选择")) {
                Check(h.viewerSeat==1 && h.options.Length==order.Length-ordered,"wrong acquisition menu");
                int slot=Array.IndexOf(h.optionKeys,order[ordered++]);
                Check(slot>=0,"card missing from Agent order");
                pick.answer=slot+1;
            } else if (h.question.StartsWith("觅识械")) {
                Check(!h.options.Any(x=>x.StartsWith("CMM ") || x.StartsWith("UNF ")),"unsupported booster offered");
                pick.answer=Option(h,x=>x.StartsWith("M12 "));
            } else if (h.question.StartsWith("齿轮探子 · 查看")) pick.answer=2;
            else if (h.question.StartsWith("齿轮探子 · 1 号位")) {
                Check(h.optionKeys.Single()=="CNS/53","spy missed next Agent card");
                spyRead=true;
            } else if (h.question.StartsWith("征收密探 · 本轮")) {
                Check(h.viewerSeat==1 && h.options.Length==1 && h.optionKeys.Length>0,"Agent skip was not read-only");
                if (readOnly++==0) Check(h.optionKeys.SequenceEqual(agent.addedKeys),"Agent did not see new booster first");
            }
        });
        var agentPool=agent.Pool(0);
        Check(ordered==4 && readOnly>1 && spyRead && passedExtra && resumed,"Agent sequence, lock or round reset");
        Check(agentPool.draftRoundSizes[0]==6 && agentPool.PackAt(0).SequenceEqual(new[]{"CNS/54"}.Concat(order)),"Agent order");
        Check(agentPool.draftSetup.notes.Single(n=>n.name==Searcher).names.Single()=="Lurking Automaton" &&
            agentPool.draftSetup.notes.Single(n=>n.name=="Lurking Automaton").numbers.Single()==5 &&
            agentPool.draftSetup.notes.Single(n=>n.name==Tracker).players.SequenceEqual(new[]{8,2}),"Agent notes or reverse rotation");

        // Stack two Operatives on the same hand. An empty slot in the rotation
        // cannot pay off either skip. Both skips survive the change of direction.
        var ops=Fixture(3,3);
        ops.packs[0,0][0]=ops.packs[0,7][1]="CN2/66";
        ops.packs[0,6].AddRange(new[]{"CNS/63","CN2/52"});
        ops.packs[0,4].Add(filler);
        ops.packs[1,0][0]="CNS/69";
        ops.packs[1,1][1]="CNS/66";
        ops.packs[1,2][2]="CNS/60";
        int uses=0,passes=0;
        bool firstPassed=false;
        Drain(ops,seats,act:(h,pick)=>{
            if (h.decidingSeat==0) {
                if (h.round==2 && h.viewerSeat==8 && h.step==2) {
                    Check(h.pack.Length==3 && h.pack[0]=="CNS/69","first skipped booster lost a card");
                    firstPassed=true;
                }
                if (h.round==2 && h.viewerSeat==1) Check(h.step>2,"drafted during an Operative skip");
            } else if (h.question.StartsWith("列沃德的特务 · 多抓") && h.round==1 && h.step==3) {
                Check(h.viewerSeat==1 && h.optionKeys[0]=="","Operative offer was not optional");
                pick.answer=2;
                uses++;
            } else if (h.question.StartsWith("列沃德的特务 · 跳过")) {
                Check(h.viewerSeat==1 && h.round==2 && h.step==passes+1 && h.options.Length==1 &&
                    h.optionKeys[0]==(passes==0 ? "CNS/69" : "CNS/66"),"skip debt consumed by the wrong pack");
                passes++;
            }
        });
        Check(uses==2 && passes==2 && firstPassed && ops.effects[0].operatives==0 && ops.effects[0].passes==0,"Operative debt");
        Check(ops.Pool(0).PackAt(0).SequenceEqual(new[]{"CN2/66","CN2/66",filler,"CNS/63","CN2/52"}) &&
            ops.Pool(0).PackAt(1).First()=="CNS/60" && ops.effects[0].notes[Tracker].players.Single()==2,"Operative acquisition order");

        // The original booster passes immediately. The opener gets the bonus
        // before the normal incoming booster, which stays at the front of its queue.
        var lore=Fixture(4);
        lore.packs[0,0][0]="CNS/62";
        lore.packs[0,0][1]="CNS/66";
        lore.packs[0,1][0]=lore.packs[0,4][0]="CNS/64";
        lore.packs[0,2][0]="CNS/62"; // Decline this copy.
        lore.packs[0,7][1]="CNS/60";
        lore.packs[2,6][0]="CNS/69";
        int additionsSeen=0,peekTargets=0,peekReads=0,queueChecks=0;
        Drain(lore,seats,act:(h,pick)=>{
            if (h.decidingSeat!=0) {
                if (h.question.StartsWith("觅识械")) {
                    additionsSeen++;
                    if (h.viewerSeat==1) pick.answer=Option(h,x=>x.StartsWith("SPM "));
                } else if (h.question.StartsWith("嗫语窥械 · 选择")) {
                    Check(h.step==1 && h.round==1 && h.options.Length>16 && !(h.optionKeys?.Length>0),"invalid peek list");
                    pick.answer=h.viewerSeat==2 ? Option(h,x=>x.StartsWith("1 号位") && x.Contains("新包")) :
                        Option(h,x=>x.StartsWith("第 3 轮 · 7 号位"));
                    peekTargets++;
                } else if (h.question.StartsWith("嗫语窥械")) {
                    Check(h.options.Length==1 && h.required==0 && h.pack.Length==0,"peek allowed a draft");
                    if (h.viewerSeat==2) Check(h.optionKeys.SequenceEqual(lore.addedKeys),"queued extra pack peek");
                    else Check(h.viewerSeat==5 && h.optionKeys.Single()=="CNS/69","unopened booster peek");
                    string secret=h.optionKeys[0];
                    foreach (int s in seats.Where(s=>s+1!=h.viewerSeat)) {
                        var hidden=lore.View(s);
                        Check(hidden.waiting && hidden.question==null && hidden.options==null && hidden.optionKeys==null &&
                            hidden.pack.Length==0 && !JsonUtility.ToJson(hidden).Contains(secret),"peek leaked to seat "+s);
                    }
                    peekReads++;
                }
                return;
            }
            if (h.round==1 && h.step==2 && h.viewerSeat==1) {
                Check(h.packSet=="SPM" && h.pack.SequenceEqual(lore.addedKeys),"Lore did not open the selected pack first");
                queueChecks++;
            }
            if (h.round==1 && h.step==2 && h.viewerSeat==2) {
                Check(h.packSet=="CNS" && h.pack.Length==3 && h.pack[0]=="CNS/66","Lore held back the original booster");
                queueChecks++;
            }
            if (h.round==1 && h.step==3 && h.viewerSeat==1) {
                Check(h.pack.Length==3 && h.pack[0]=="CNS/60","Lore displaced the normal incoming booster");
                queueChecks++;
            }
            if (h.round==1 && h.step==3 && h.viewerSeat==2) {
                Check(h.packSet=="SPM" && h.pack.SequenceEqual(lore.addedKeys.Skip(1)),"extra booster passed in wrong order");
                queueChecks++;
            }
            if (h.round==3 && h.viewerSeat==7) Check(h.pack.Single()=="CNS/69","peek altered an unopened booster");
        });
        Check(additionsSeen==2 && queueChecks==4 && lore.extraSets.SequenceEqual(new[]{"SPM"}) &&
            lore.effects[0].notes[Tracker].players.Single()==8,"Lore decline, queue or prior passer");
        Check(peekTargets==2 && peekReads==2 && lore.effects.All(s=>s.sneaks==0),"one-shot peek");
        var bonusPool=Wire(lore.Pool(0));
        Check(bonusPool.draftExtraSets.Single()=="SPM" && bonusPool.FeaturedPrintings(0).Any(),"extra edition lost in transit");
        bonusPool.draftExtraSets[0]="CMM";
        Check(!bonusPool.HasValidPackList(),"unsupported extra edition");

        // After the first prompt the human owner leaves. AI must finish the
        // committed acquisition and the old response must be obsolete.
        var takeover=Fixture(4);
        takeover.packs[0,2][0]="CNS/54";
        takeover.packs[0,1][1]="CNS/63";
        Drain(takeover,seats,handoff:true,act:(h,pick)=>{
            if (h.viewerSeat==3 && h.agents>0) pick.acquire=true;
        });
        Check(!takeover.Human(2) && takeover.Pool(2).PackAt(0).Count()==4 &&
            takeover.Pool(2).PackAt(0).Contains("CNS/63"),"disconnect during acquisition");

        // No card may silently go to an ineligible seat if the last eligible
        // player takes an entire pack and opens a Lore Seeker booster.
        var allOut=Fixture(3);
        foreach (int s in seats) allOut.packs[0,s][0]="CNS/54";
        allOut.packs[0,7][1]="CNS/62";
        int lap=0;
        Drain(allOut,seats,allowUnclaimed:true,act:(h,pick)=>{
            if (h.agents>0) pick.acquire=true;
            if (h.question?.StartsWith("觅识械")==true) pick.answer=Option(h,x=>x.StartsWith("M12 "));
            if (h.question?.StartsWith("征收密探 · 本轮")==true) lap++;
        });
        Check(lap==8 && allOut.unclaimed.SequenceEqual(allOut.addedKeys) &&
            seats.All(s=>allOut.Pool(s).draftRoundSizes.SequenceEqual(new[]{3,1,1})),"all-Agent table stalled or drafted illegally");

        var physical=new HashSet<string>();
        var rares=new HashSet<string>();
        foreach (string set in new[]{"CNS","CN2"}) {
            var rng=new Random(17);
            for (int i=0;i<512;i++) {
                var booster=SealedPool.DrawPack(set,rng);
                Check(booster.Count==15 && !booster.Take(14).Any(k=>DraftConspiracies.IsCard(k) ||
                        k is "CNS/54" or "CNS/57" or "CNS/62" or "CNS/64" or "CN2/66" or "CN2/17" or "CN2/37" or "CN2/39" or "CN2/45" or "CN2/47"),
                    "draft procedure in an ordinary slot");
                physical.Add(booster.Last());
                rares.Add(booster[13]);
            }
        }
        Check(physical.Count==49 && new[]{"CNS/54","CNS/57","CNS/62","CNS/64","CN2/66","CN2/17","CN2/37","CN2/39","CN2/45","CN2/47"}
            .All(physical.Contains),"missing procedure on draft sheet");
        Check(new[]{"CN2/27","CN2/59","CN2/62"}.All(k=>rares.Contains(k) && !physical.Contains(k)),"pregame exile rare slots");
        var allConspiracies=physical.Where(DraftConspiracies.IsCard).OrderBy(k=>k).ToArray();
        Check(allConspiracies.Length==25,"missing conspiracies in draft slot");
        foreach (string key in allConspiracies)
            Check(DeckRepository.ResolveCard(SealedPool.Entry(key),db)!=null,"missing conspiracy printing "+key);
        ConspiracyDraftValidation.CheckAgendas(allConspiracies);

        var registered = new SealedPool {
            format="draft", boosterSets=new[]{"CN2"}, draftSeats=8, draftRoundSizes=new[]{2,2,1},
            opened=new[]{"CN2/59","CNS/63","CNS/63","CNS/63","CN2/52"},
            draftSetup=new DraftRegistration { seat=3, notes=new[]{
                new DraftNote {name=Tracker, players=new[]{7,6}},
                new DraftNote {name="Garbage Fire", numbers=new[]{3}}
            }}
        };
        var deck=registered.Build(new[]{"CN2/59"}.Concat(Enumerable.Repeat(registered.BasicLands()[0],39)));
        Check(registered.Accepts(Wire(deck),out _),"draft registration lost in transit");
        deck.draftSetup.notes[1].numbers[0]=99;
        Check(!registered.Accepts(deck,out _) && registered.draftSetup.notes[1].numbers[0]==3,"forged pick number");
        deck.draftSetup=registered.draftSetup.Copy();
        foreach(var bad in new[]{new[]{"CNS/63","CNS/63"},new[]{"CNS/63","CNS/63","CN2/52"},
                Enumerable.Repeat("CNS/63",4).ToArray()}) {
            deck.draftSetup.chimera=bad;
            Check(!registered.Accepts(deck,out _),"accepted invalid Chimera exile");
        }
        deck.draftSetup.chimera=Enumerable.Repeat("CNS/63",3).ToArray();
        Check(registered.Accepts(Wire(deck),out _),"Chimera registration");
        var otherDeck=new DeckDefinition {draftSetup=new DraftRegistration {seat=6}};
        var match=DraftRegistration.ForMatch("draft",new[]{deck,otherDeck});
        Check(match[0].draftSetup.notes[0].players.SequenceEqual(new[]{2}) &&
            deck.draftSetup.notes[0].players.SequenceEqual(new[]{7,6}),"opponent seat remapping");
        foreach (string set in new[]{"CNS","CN2"}) {
            Check(!ValidProduct(Omniscience,new[]{set}) && !ValidProduct(Rochester,new[]{set}),"product guard");
            Drain(new LimitedDraft("draft",new[]{set},false,true,new Random(43)),seats,handoff:true);
            Drain(new LimitedDraft("draft",new[]{set},false,false,new Random(42)),new[]{0});
        }
        var cube=new LimitedDraft("cube",new[]{CubePools[5].file},false,true,new Random(44));
        Drain(cube,seats);
        return $"Conspiracy draft passed: 25 conspiracies, 24 draft procedures, 3 pregame reserves, 1024 boosters, 4 booster tables, Peasant Cube, {picks} picks, {decisions} prompts";
    }
}
#endif
