#if UNITY_EDITOR
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

// Start this coroutine on a persistent Play Mode host with the normal menu
// loaded. It submits only to an in-memory callback, never to a live room.
public static class CommanderDraftDeckValidation
{
    public static IEnumerator Run()
    {
        const string result = ".tools/sa-validation/commander-draft-builder.txt";
        Directory.CreateDirectory(Path.GetDirectoryName(result));
        File.WriteAllText(result, "RUNNING\n");
        if (!Application.isPlaying || !EventSystem.current || GameObject.Find("SealedDeckBuilder") ||
            GameObject.Find("CommanderColor") || GameObject.Find("DraftPicker") || GameObject.Find("GiantRulesDialog"))
            throw new InvalidOperationException("Open the menu in Play Mode, outside a draft, deck or rules dialog.");
        int clicks = 0;
        string stage = "start";
        bool passed = false;
        SealedDeckBuilder builder = null;
        GameObject colorSheet = null, picker = null, rules = null;
        var previous = EventSystem.current.currentSelectedGameObject;
        void Check(bool condition, string reason)
        {
            if (!condition) throw new InvalidOperationException(stage + " " + reason);
        }
        Button Find(string id)
        {
            var owner = colorSheet && colorSheet.activeInHierarchy ? colorSheet : builder.gameObject;
            var button = owner.GetComponentsInChildren<Button>().SingleOrDefault(b => b.name == id);
            Check(button, "missing " + id);
            return button;
        }
        void Click(Button button)
        {
            var rect = (RectTransform)button.transform;
            var click = new PointerEventData(EventSystem.current) {
                position = RectTransformUtility.WorldToScreenPoint(null, rect.TransformPoint(rect.rect.center)),
                button = PointerEventData.InputButton.Left
            };
            var hits = new List<RaycastResult>();
            EventSystem.current.RaycastAll(click, hits);
            Check(button.IsInteractable() && hits.Count > 0 && hits[0].gameObject.GetComponentInParent<Button>() == button,
                "blocked " + button.name + " by " + hits.FirstOrDefault().gameObject);
            ExecuteEvents.ExecuteHierarchy(hits[0].gameObject, click, ExecuteEvents.pointerClickHandler);
            clicks++;
            colorSheet = GameObject.Find("CommanderColor");
        }
        try {
            var ordinary = new LimitedDraft("draft", new[] { "M12" }, false, false, new System.Random(419));
            for (int i = 0; !ordinary.Finished && i < 90; ++i) Check(ordinary.AutoPick(0), "draft auto-pick");
            foreach (var source in new[] { SealedPool.Open("sealed-m12"), ordinary.Pool(0) }) {
                stage = source.format + " clear main";
                var initial = source.Suggest();
                string snapshot = JsonUtility.ToJson(initial);
                DeckDefinition resultDeck = null;
                builder = SealedDeckBuilder.Show(source, initial, "CommitLimited", d => resultDeck = d);
                yield return new WaitForSecondsRealtime(.4f);
                Click(Find("清空主牌"));
                yield return new WaitForSecondsRealtime(.2f);
                Check(!Find("CommitLimited").interactable && builder.GetComponentsInChildren<Text>()
                    .Any(t => t.text == $"备牌  {source.opened.Length}"), "pool count after clear");
                Click(Find("清空主牌"));
                yield return new WaitForSecondsRealtime(.2f);
                Click(Find("CommitLimited"));
                Check(resultDeck != null && source.Accepts(resultDeck, out _) && JsonUtility.ToJson(resultDeck) == snapshot,
                    "undo changed registration");
                yield return null;
                File.AppendAllText(result, stage + " and undo OK\n");
            }
            foreach (string set in new[] { "CMR", "CLB", "CMM" }) {
                stage = set + " draft";
                var draft = new LimitedDraft(LimitedDraft.Commander, new[] { set }, true, false, new System.Random(419),
                    set == "CLB" ? 4 : 8);
                if (set == "CMR") {
                    stage = "timed commander pick";
                    DraftHand TimedView() {
                        var view = draft.View(0);
                        view.timed = true;
                        view.pickSeconds = 40;
                        view.remainingMs = 40000;
                        view.receivedAt = Time.realtimeSinceStartupAsDouble;
                        return view;
                    }
                    var hand = TimedView();
                    DraftPicker.Show(() => hand, _ => { }, () => { }, () => true);
                    picker = GameObject.Find("DraftPicker");
                    yield return new WaitForSecondsRealtime(.5f);
                    Check(picker.GetComponentsInChildren<DraftCardButton>().Length == 20, "full pack visible");
                    Click(picker.GetComponentsInChildren<Button>().Single(b => b.name == "玩法规则"));
                    rules = GameObject.Find("GiantRulesDialog");
                    hand = TimedView();
                    yield return null;
                    yield return null;
                    Check(rules && rules.activeInHierarchy, "same-revision sync dismissed rules");
                    Check(draft.AutoPick(0), "timeout");
                    hand = TimedView();
                    yield return null;
                    yield return null;
                    Check(!rules || !rules.activeInHierarchy, "rules obscured the next timed pick");
                    UnityEngine.Object.Destroy(picker);
                    yield return null;
                    File.AppendAllText(result, "Timed Commander pack and rules resync OK\n");
                }
                for (int i = 0; !draft.Finished && i < 40; ++i) Check(draft.AutoPick(0), "auto-pick");
                var pool = draft.Pool(0);
                string fallback = CommanderDraft.Fallback(set);
                string[] pair = { fallback, fallback };
                if (set == "CMM") {
                    var options = CommanderDraft.Candidates(pool).Where(k => k != fallback).Distinct().ToArray();
                    pair = (from a in options from b in options
                            where a != b && CommanderDraft.CanLead(set, a) && CommanderDraft.CanPair(set, a, b)
                                && !CommanderDraft.InIdentity(a, 0)
                            select new[] { a, b }).FirstOrDefault() ?? pair;
                }
                var actions = new List<string> { "DraftChooseCommanders" };
                for (int i = 0; i < pair.Length; i++) {
                    actions.Add("DraftLeader_" + pair[i].Replace('/', '_'));
                    if (pair[i] == fallback) {
                        actions.Add(i == 0 ? "CircleW" : "CircleU");
                        actions.Add("确认选色");
                    }
                }
                actions.AddRange(new[] { "DraftLeaderApply", "自动组牌", "清空主牌", "撤销清空",
                    "CommitCommanderDraft", "Reopen", "DraftChooseCommanders" });
                if (pair[0] == fallback)
                    actions.AddRange(new[] { "DraftLeader_" + fallback.Replace('/', '_'), "CircleG", "确认选色" });
                actions.AddRange(new[] { "DraftLeaderRemove", "DraftLeaderCancel", "CommitCommanderDraft" });
                DeckDefinition submitted = null;
                builder = SealedDeckBuilder.Show(pool, null, "CommitCommanderDraft", d => submitted = d);
                foreach (string id in actions) {
                    stage = set + " " + id;
                    yield return new WaitForSecondsRealtime(.16f);
                    if (id == "Reopen") {
                        Check(submitted != null && pool.Accepts(submitted, out _), "first submission");
                        var initial = JsonUtility.FromJson<DeckDefinition>(JsonUtility.ToJson(submitted));
                        pool = JsonUtility.FromJson<SealedPool>(JsonUtility.ToJson(pool));
                        Check(pool.Accepts(initial, out _), "reconstructed pool and registration");
                        submitted = null;
                        builder = SealedDeckBuilder.Show(pool, initial, "CommitCommanderDraft", d => submitted = d);
                        continue;
                    }
                    if (id == "自动组牌") Check(!Find("CommitCommanderDraft").interactable, "undersized deck");
                    var button = Find(id == "撤销清空" ? "清空主牌" : id);
                    // Scroll a late candidate onto the visible page before using its actual screen center.
                    if (button.GetComponentInParent<ScrollRect>() is ScrollRect scroll) {
                        Canvas.ForceUpdateCanvases();
                        float travel = scroll.content.rect.height - scroll.viewport.rect.height;
                        if (travel > 0) {
                            float center = -scroll.content.InverseTransformPoint(button.transform.position).y;
                            scroll.verticalNormalizedPosition = 1 - Mathf.Clamp01((center - scroll.viewport.rect.height / 2) / travel);
                            yield return new WaitForSecondsRealtime(.12f);
                        }
                    }
                    Click(button);
                    if (id is "清空主牌" or "撤销清空") {
                        bool cleared = id == "清空主牌";
                        Check(button.GetComponentInChildren<Text>().text == (cleared ? "撤销清空" : "清空主牌"), "clear label");
                        Check(Find("CommitCommanderDraft").interactable != cleared, "clear/undo submission state");
                        Check(Find("DraftChooseCommanders").GetComponentInChildren<Text>().text == "更换主将", "lost leaders");
                    }
                }
                Check(submitted != null && pool.Accepts(submitted, out _), "resubmission");
                Check(submitted.commanders.Select(e => e.PrintingKey).SequenceEqual(pair), "commander copies");
                Check(submitted.commanderColors == (pair[0] == fallback ? "WU" : ""), "commander colors");
                Check(submitted.cards.Sum(e => e.count) + submitted.commanders.Count >= CommanderDraft.Minimum, "minimum");
                File.AppendAllText(result, set + " " + pool.draftSeats + " seats " + string.Join(" + ", pair)
                    + " " + submitted.commanderColors + " OK\n");
            }
            passed = true;
        } finally {
            if (builder) UnityEngine.Object.Destroy(builder.gameObject);
            if (colorSheet) UnityEngine.Object.Destroy(colorSheet);
            if (rules) UnityEngine.Object.Destroy(rules);
            if (picker) UnityEngine.Object.Destroy(picker);
            if (EventSystem.current) EventSystem.current.SetSelectedGameObject(previous);
            File.AppendAllText(result, (passed ? "PASS" : "FAIL at " + stage) + " clicks=" + clicks + "\n");
        }
    }
}
#endif
