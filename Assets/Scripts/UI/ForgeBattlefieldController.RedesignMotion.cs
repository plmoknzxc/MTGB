using System.Collections;
using System.Collections.Generic;
using UnityEngine;

public sealed partial class ForgeBattlefieldController
{
    readonly Dictionary<string,ArenaCard> redesignLeavingCards = new();
    readonly Dictionary<string,StackCardVisual> redesignLeavingStack = new();

    void ShowRedesignElement(RectTransform rect, Vector2 arrival, float opacity = 1, bool interactive = true, bool horizontal = true)
        => BattlefieldUiTransition.On(rect).Place(rect.anchoredPosition, rect.sizeDelta, opacity, arrival, interactive, horizontal);

    void HideRedesignElement(RectTransform rect, Vector2 departure)
    {
        if (rect != null) BattlefieldUiTransition.On(rect).Hide(departure);
    }

    bool RestoreRedesignCard(string key, out ArenaCard item)
    {
        if (!redesignLeavingCards.TryGetValue(key, out item)) return false;
        bool wasMerging = item.mergeMotion != null;
        if(wasMerging){
            StopCoroutine(item.mergeMotion);
            ReleasePileArrival(item);
        }
        if(!item.pointer.enabled){
            if(item.world!=null){item.world.SetDeathDissolve(false);item.world.SetPileMergeTarget(null,false);}
            if(wasMerging)
                item.root.GetComponent<CanvasGroup>().blocksRaycasts=true;
            else
                BattlefieldUiTransition.On(item.root).StopAtCurrentPose();
            item.pointer.enabled=true;
        }
        redesignLeavingCards.Remove(key); arenaCards.Add(key, item); return true;
    }

    void RetireRedesignCard(string key, ArenaCard item,ArenaCard mergeTarget=null)
    {
        arenaCards.Remove(key); redesignLeavingCards[key] = item;
        item.pointer.ResetHover(); item.pointer.DisableActions(); item.button.interactable = false;
        if(mergeTarget!=null){
            int quantity=0;
            foreach(var previous in previousPileSlots)
                if(previous.Value.face==item && currentPileSlots.TryGetValue(previous.Key,out var current) && current.face==mergeTarget)
                    quantity++;
            item.mergingInto=mergeTarget;
            item.mergingQuantity=Mathf.Max(1,quantity);
            mergeTarget.arrivingCards+=item.mergingQuantity;
            mergeTarget.world.SetPileCount(mergeTarget.representedCount-mergeTarget.arrivingCards);
            item.world.SetPileCount(item.mergingQuantity);
            item.world.SetPileMergeTarget(mergeTarget.face,mergeTarget.card.tapped);
            item.pointer.enabled=false;
            item.root.GetComponent<CanvasGroup>().blocksRaycasts=false;
            item.mergeMotion=StartCoroutine(FinishPileArrival(key,item,mergeTarget));
            return;
        }
        var motion=BattlefieldUiTransition.On(item.root);motion.Rebase();
        bool died=item.card.zone=="Battlefield" && dyingCreatures.Contains(item.card.id);
        if(item.card.zone=="Battlefield"&&item.root.parent!=ownHand&&item.root.parent!=otherHand){
            item.pointer.enabled=false;
            item.root.SetParent(surface,true);
            if(died && item.world!=null)item.world.SetDeathDissolve(true);
            motion.StartAtCurrentPose();
        }
        motion.Hide(died?Vector2.zero:new Vector2(0, item.root.parent == otherHand ? 8 : -8), () => {
            if (redesignLeavingCards.TryGetValue(key, out var current) && current == item) {
                redesignLeavingCards.Remove(key); if (item.root != null) Destroy(item.root.gameObject);
            }
        },died?CombatContactDelay:0,seconds:died?.24f:.13f);
    }

    IEnumerator FinishPileArrival(string key,ArenaCard item,ArenaCard destination)
    {
        // Let the world table project both poses before measuring overlap.
        yield return null;
        while(item.root!=null && destination.root!=null && item.world!=null && destination.world!=null
            && item.root.gameObject.activeInHierarchy && destination.root.gameObject.activeInHierarchy
            && destination.mergingInto==null && item.world.HasVisibleFace && destination.world.HasVisibleFace
            && !item.world.AtPile(destination.world))
            yield return null;
        ReleasePileArrival(item);
        if(redesignLeavingCards.TryGetValue(key,out var current) && current==item){
            redesignLeavingCards.Remove(key);
            if(item.root!=null){item.root.gameObject.SetActive(false);Destroy(item.root.gameObject);}
        }
    }

    static void ReleasePileArrival(ArenaCard item)
    {
        var destination=item.mergingInto;
        destination.arrivingCards-=item.mergingQuantity;
        if(destination.world!=null)destination.world.SetPileCount(destination.representedCount-destination.arrivingCards);
        item.mergingInto=null;item.mergeMotion=null;
    }

    bool RestoreRedesignStack(string key, out StackCardVisual item)
    {
        if (!redesignLeavingStack.TryGetValue(key, out item)) return false;
        redesignLeavingStack.Remove(key); stackCards.Add(key, item);
        item.row.SetParent(stackContent, true);
        BattlefieldUiTransition.On(item.row).Rebase();
        if (item.row.TryGetComponent<Canvas>(out var overlay)) overlay.overrideSorting = false;
        return true;
    }

    void RetireRedesignStack(string key, StackCardVisual item)
    {
        stackCards.Remove(key); redesignLeavingStack[key] = item;
        item.glow.enabled=false;
        // Keep a resolving row visible while the live viewport closes/reflows.
        // This visual has no native action or selectable target after removal.
        item.row.SetParent(surface, true); SetOverlayLayer(item.row, 3);
        foreach (var pointer in item.row.GetComponentsInChildren<ForgeBattlefieldCardPointer>()) {
            pointer.ResetHover(); pointer.DisableActions();
        }
        var motion = BattlefieldUiTransition.On(item.row);
        motion.Rebase();
        motion.Place(item.row.anchoredPosition, item.row.sizeDelta, 1, Vector2.zero, false);
        motion.Hide(Vector2.zero, () => {
            if (redesignLeavingStack.TryGetValue(key, out var current) && current == item) {
                redesignLeavingStack.Remove(key); if (item.row != null) Destroy(item.row.gameObject);
            }
        },seconds:.11f);
    }

    void ResetRedesignTransitions()
    {
        redesignHandExpanded=true;
        redesignOtherHandExpanded=false;
        foreach (var item in redesignLeavingCards.Values){
            if(item.mergeMotion!=null){StopCoroutine(item.mergeMotion);ReleasePileArrival(item);}
            if(item.root!=null)Destroy(item.root.gameObject);
        }
        foreach (var item in redesignLeavingStack.Values) if (item.row != null) Destroy(item.row.gameObject);
        redesignLeavingCards.Clear(); redesignLeavingStack.Clear();
    }
}
