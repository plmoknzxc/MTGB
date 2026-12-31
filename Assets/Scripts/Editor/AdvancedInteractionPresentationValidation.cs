#if UNITY_EDITOR
using System;
using System.Collections;
using System.IO;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

// Replays authenticated snapshots from the real engine acceptance tests through the actual UI.
public static class AdvancedInteractionPresentationValidation
{
    const string Output=".tools/advanced-interactions";
    static void Check(bool condition,string message){if(!condition)throw new Exception(message);}
    static DuelSeatView Read(string relative)=>JsonUtility.FromJson<DuelSeatView>(File.ReadAllText("Tools/Validation/Reports/"+relative+".json"));
    public static void Run()
    {
        Check(Application.isPlaying,"Enter IntegratedBattlefield Play Mode first.");
        var ui=UnityEngine.Object.FindFirstObjectByType<BattlefieldController>();
        if(ui==null)ui=new GameObject("AdvancedPresentationValidation").AddComponent<BattlefieldController>();
        Directory.CreateDirectory(Output);File.WriteAllText(Output+"/presentation-result.txt","RUNNING");
        ui.StartCoroutine(Validate(ui));
    }
    static IEnumerator Validate(BattlefieldController ui)
    {
        int submitted=-1,calls=0;
        Action<DuelSeatView> show=v=>ui.Present(v,v.seat,true,i=>{submitted=i;calls++;},null,"");
        var damage=Read("AdvancedInteractions/damage-assign");show(damage);
        yield return new WaitForSecondsRealtime(.5f);
        var panel=GameObject.Find("DamageAllocation");Check(panel!=null,"Allocation UI missing.");
        Check(panel.GetComponentsInChildren<Text>().Count(t=>t.name=="Amount"&&t.text=="2")==3,"Damage amounts not displayed.");
        var recipient=panel.GetComponentsInChildren<RectTransform>().First(t=>t.name=="Recipient_0");
        Check(!recipient.Find("Plus").GetComponent<Button>().interactable,"Illegal damage increase is enabled.");
        ScreenCapture.CaptureScreenshot(Output+"/damage.png");yield return new WaitForEndOfFrame();
        recipient.Find("Minus").GetComponent<Button>().onClick.Invoke();
        Check(damage.request.options[submitted].id=="amount-sub:0"&&calls==1,"Allocation option mapping failed.");
        damage.request.requestId++;show(damage);yield return null;
        Check(GameObject.Find("DamageAllocation")==panel&&recipient!=null,"Allocation redraw replaced the current controls.");

        var blocking=Read("AdvancedInteractions/damage-blocking");show(blocking);yield return new WaitForSecondsRealtime(.4f);
        Check(GameObject.Find("DuelChoices")==null,"Generic choice panel covers blocking.");
        var block=blocking.request.options.First(o=>o.id.StartsWith("block:")&&!o.selected);
        var blocker=GameObject.Find("Card_"+block.defenderId).GetComponent<Button>();
        blocker.onClick.Invoke();yield return null;
        Check(GameObject.Find("BlockHint")==null,"Direct blocking should not add a cancel button.");
        Check(GameObject.Find("SkipCombatButton")!=null,"Selecting a blocker hid the phase action.");
        Check(GameObject.Find("PriorityPill")==null,"Old priority bar overlaps combat controls.");
        Check(ui.TryCancelPresentedChoice()&&calls==1,"Right-click should clear the aim without submitting a block.");
        blocker.onClick.Invoke();blocker.onClick.Invoke();
        Check(calls==1&&!ui.TryCancelPresentedChoice(),"Clicking the selected blocker again should deselect it.");
        blocker.onClick.Invoke();yield return null;
        ScreenCapture.CaptureScreenshot(Output+"/blocking.png");yield return new WaitForEndOfFrame();
        GameObject.Find("Card_"+block.attackerId).GetComponent<Button>().onClick.Invoke();
        Check(blocking.request.options[submitted].id==block.id&&calls==2,"Blocker-to-attacker click mapped to wrong pair.");
        blocking.request.requestId++;show(blocking);yield return null;
        var assigned=blocking.request.options.First(o=>o.id.StartsWith("block:")&&o.selected);
        GameObject.Find("Card_"+assigned.defenderId).GetComponent<Button>().onClick.Invoke();
        Check(calls==3&&blocking.request.options[submitted].id=="block-remove:"+assigned.defenderId,
            "Clicking an assigned blocker should immediately remove its block.");
        calls--;

        var startOrder=Read("StackInteractions/triggers-order-start");show(startOrder);yield return new WaitForSecondsRealtime(.4f);
        var firstOrderOption=startOrder.request.options.First(o=>o.id.StartsWith("order:"));
        var firstOrderCard=GameObject.Find("OrderedAbility_"+firstOrderOption.ability.id);
        firstOrderCard.GetComponent<Button>().onClick.Invoke();
        Check(startOrder.request.options[submitted].id==firstOrderOption.id,"Order selection mapping failed.");calls--;
        var order=Read("StackInteractions/triggers-order");show(order);yield return new WaitForSecondsRealtime(.5f);
        panel=GameObject.Find("AbilityOrder");Check(panel!=null,"Ability ordering UI missing.");
        Check(GameObject.Find(firstOrderCard.name)==firstOrderCard,"Ordering replaces unchanged card objects.");
        // The queue shows resolution order by position, with no numbered labels.
        var tiles=panel.GetComponentsInChildren<RectTransform>().Where(t=>t.name.StartsWith("OrderedAbility_"))
            .OrderBy(t=>t.anchoredPosition.x).ToArray();
        Check(tiles.Length==2&&tiles[0].anchoredPosition.x<tiles[1].anchoredPosition.x&&
            tiles.Select(t=>t.name).SequenceEqual(order.request.orderedAbilities.Select(a=>"OrderedAbility_"+a.id)),
            "Ability cards do not follow the requested resolution order.");
        ScreenCapture.CaptureScreenshot(Output+"/order.png");yield return new WaitForEndOfFrame();
        panel.transform.Find("ResetOrder").GetComponent<Button>().onClick.Invoke();
        Check(order.request.options[submitted].id=="reset-order"&&calls==3,"Order reset mapping failed.");

        var target=Read("StackInteractions/triggers-target-2");show(target);yield return new WaitForSecondsRealtime(.5f);
        var stack=GameObject.Find("StackList");Check(stack!=null,"Stack target list missing.");
        var confirm=stack.transform.Find("Confirm").GetComponent<Button>();
        Check(confirm.gameObject.activeInHierarchy&&confirm.interactable,"Selected stack target cannot be confirmed.");
        var reselect=stack.transform.Find("Reset").GetComponent<Button>();
        Check(reselect.gameObject.activeInHierarchy&&reselect.interactable,"Selected stack target cannot be reselected.");
        ScreenCapture.CaptureScreenshot(Output+"/stack-target.png");yield return new WaitForEndOfFrame();
        confirm.onClick.Invoke();Check(target.request.options[submitted].id=="ok"&&calls==4,"Stack target confirmation mapping failed.");

        show(Read("AdvancedInteractions/storm-copies"));yield return new WaitForSecondsRealtime(.5f);
        ScreenCapture.CaptureScreenshot(Output+"/storm.png");yield return new WaitForEndOfFrame();
        show(Read("AdvancedInteractions/battle-front-trigger"));yield return new WaitForSecondsRealtime(.5f);
        var backStack=Read("AdvancedInteractions/battle-back-stack");show(backStack);yield return new WaitForSecondsRealtime(.06f);
        if(UnityEngine.Object.FindFirstObjectByType<BattlefieldRedesignLayout>()!=null)
        {
            var source=backStack.stackItems.Single(item=>item.source?.backFace==true).source;
            var column=GameObject.Find("StackColumn");
            Check(column!=null&&column.GetComponentsInChildren<Text>().Any(t=>t.name=="CompactTitle"&&
                t.text==GamePreferences.CardFaceName(source.name)),"Stack does not show the transformed spell.");
        }
        else
        {
            var flip=GameObject.Find("StackArrival");Check(flip!=null&&flip.transform.localScale.x<1,"Transformed spell does not reveal its back face.");
        }
        yield return new WaitForSecondsRealtime(.8f);
        ScreenCapture.CaptureScreenshot(Output+"/battle-back-stack.png");yield return new WaitForEndOfFrame();
        var back=Read("AdvancedInteractions/battle-backface");show(back);yield return new WaitForSecondsRealtime(.5f);
        var transformed=back.players.SelectMany(p=>p.battlefield).First(c=>c.backFace);
        var root=GameObject.Find("Card_"+transformed.id);
        string expected=transformed.power+"/"+transformed.toughness;
        var worldStats=GameObject.Find("World card "+transformed.id)?.transform.Find("Stats")?.GetComponent<TMPro.TMP_Text>();
        Check(root!=null&&(worldStats!=null ? worldStats.isActiveAndEnabled&&worldStats.text==expected :
            root.GetComponentsInChildren<Text>().Any(t=>t.name=="Value"&&t.text==expected)),
            "Transformed battle lacks creature stats.");
        ScreenCapture.CaptureScreenshot(Output+"/battle-backface.png");yield return new WaitForEndOfFrame();
        File.WriteAllText(Output+"/presentation-result.txt","PASS: real-engine snapshots rendered; legal allocation controls and stable instances; blocker/destination clicks; ordered ability cards/reset; stack target confirm/reset; storm copies; transformed battle creature stats. Screenshots verify presentation, not video animation equivalence.");
        Debug.Log("AdvancedInteractionPresentationValidation PASS");
    }
}
#endif
