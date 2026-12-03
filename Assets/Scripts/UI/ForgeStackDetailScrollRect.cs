using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

public sealed class ForgeStackDetailScrollRect : ScrollRect
{
    private float listTop, listBottom;
    public bool HasTargetList => listBottom > listTop;

    // Measured from the content's top, so the hit region follows the names
    // as they scroll, including the small gaps between consecutive rows.
    public void SetTargetList(float top,float bottom,bool hasNames)
    {
        listTop=top;
        listBottom=hasNames?bottom:top;
    }

    public override void OnScroll(PointerEventData data)
    {
        var camera=data.pointerCurrentRaycast.module?.eventCamera ?? data.enterEventCamera;
        if(HasTargetList && RectTransformUtility.ScreenPointToLocalPointInRectangle(content,data.position,camera,out var point)
            && content.rect.Contains(point) && -point.y>=listTop && -point.y<=listBottom) {
            base.OnScroll(data);
            return;
        }
        if(transform.parent.GetComponentInParent<ScrollRect>() is {vertical:true} stack && stack.IsActive())
            stack.OnScroll(data);
    }
}
