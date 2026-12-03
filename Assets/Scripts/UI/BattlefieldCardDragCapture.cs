using System.Collections.Generic;
using UnityEngine;
using UnityEngine.EventSystems;

// uGUI continues to raycast for hover, scrolling and other buttons during a drag.
// Give those events a neutral hit while the original pointerDrag still receives drag/end.
public sealed class BattlefieldCardDragCapture : BaseRaycaster
{
    static BattlefieldCardDragCapture instance;
    MonoBehaviour owner;
    public static bool Active => instance != null && instance.owner != null;
    public static bool HeldBy(MonoBehaviour source) => Active && instance.owner == source;
    public override Camera eventCamera => null;
    public override int sortOrderPriority => int.MaxValue;
    public override int renderOrderPriority => int.MaxValue;

    public static bool Begin(MonoBehaviour source)
    {
        if (Active || EventSystem.current == null) return false;
        if (instance == null)
        {
            var sink = new GameObject("Battlefield card drag input");
            sink.transform.SetParent(EventSystem.current.transform, false);
            instance = sink.AddComponent<BattlefieldCardDragCapture>();
        }
        instance.owner = source;
        instance.enabled = true;
        return true;
    }

    public static void Release(MonoBehaviour source)
    {
        if (!HeldBy(source)) return;
        instance.owner = null;
        instance.enabled = false;
    }

    public override void Raycast(PointerEventData data, List<RaycastResult> results)
    {
        if (owner != null)
            results.Add(new RaycastResult { module = this, gameObject = gameObject, screenPosition = data.position, index = results.Count });
    }

    // Combat still needs the actual topmost drop destination, including intervening UI.
    public static GameObject DropHit(List<RaycastResult> hits)
    {
        foreach (var hit in hits)
            if (hit.module != instance) return hit.gameObject;
        return null;
    }
}
