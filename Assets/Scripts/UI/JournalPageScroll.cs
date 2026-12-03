using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

// Forward wheel events from adjacent UI. Content inside the viewport still
// receives its normal ScrollRect events, including nested-scroll handoff.
public sealed class JournalPageScroll : MonoBehaviour, IScrollHandler
{
    private ScrollRect page;

    public void SetPage(ScrollRect visiblePage)
    {
        page = visiblePage;
        page.scrollSensitivity = 48f;
    }

    public static void ForwardWheel(GameObject surface, ScrollRect target)
    {
        if (!surface.TryGetComponent<JournalPageScroll>(out var relay)) {
            if (target == null) return;
            relay = surface.AddComponent<JournalPageScroll>();
        }
        relay.page = target;
        relay.enabled = target != null;
    }

    public void OnScroll(PointerEventData eventData)
    {
        if (page != null && page.isActiveAndEnabled)
            page.OnScroll(eventData);
    }
}
