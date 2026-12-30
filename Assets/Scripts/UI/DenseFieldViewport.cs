using UnityEngine;
using UnityEngine.UI;

// Keep scroll-boundary fragments out of dense rows, including the quantity and
// loyalty badges. Objects and their engine identities remain in the scroll content.
[DefaultExecutionOrder(200)]
public sealed class DenseFieldViewport : MonoBehaviour
{
    private ScrollRect scroll;
    private readonly Vector3[] corners=new Vector3[4];
    private static readonly string[] Adornments={"Count","DefenseCounter","CardShadow"};
    private static bool IsAdornment(Transform child)
    {
        if(!child.gameObject.activeSelf)return false;
        string name=child.name;
        return System.Array.IndexOf(Adornments,name)>=0||name.StartsWith("TemporaryExile_",System.StringComparison.Ordinal);
    }
    // Measure the final orientation, not the pointer's animated current pose.
    // Layout and clipping share the same adornments, including badge overhang.
    public static Rect LayoutFootprint(RectTransform card,float rotation)
    {
        var corners=new Vector3[4];var min=new Vector2(float.PositiveInfinity,float.PositiveInfinity);var max=-min;
        var turn=Quaternion.Euler(0,0,rotation);
        var parts=new System.Collections.Generic.List<RectTransform>{card};
        var visual=card.Find("Visual");
        // Rebuilt faces retain inactive old children until end of frame. Find()
        // may return that old namesake; measure every active direct adornment.
        if(visual!=null)foreach(Transform child in visual) {
            if(IsAdornment(child))parts.Add((RectTransform)child);
        }
        foreach(var part in parts){part.GetWorldCorners(corners);foreach(var corner in corners){Vector2 point=turn*card.InverseTransformPoint(corner);min=Vector2.Min(min,point);max=Vector2.Max(max,point);}}
        return Rect.MinMaxRect(min.x,min.y,max.x,max.y);
    }
    private void Awake(){scroll=GetComponent<ScrollRect>();}
    private void LateUpdate()
    {
        if(scroll==null||scroll.content==null||scroll.viewport==null)return;
        var content=scroll.content;
        var viewport=scroll.viewport;
        Rect bounds=viewport.rect;
        Matrix4x4 toViewport=viewport.worldToLocalMatrix;
        bool horizontal=scroll.horizontal;
        for(int i=0;i<content.childCount;i++) {
            var child=content.GetChild(i);
            if(!child.gameObject.activeSelf||!child.name.StartsWith("Card_"))continue;
            // A retiring face travels to its new pile after its old slot has
            // disappeared. Keep its last visibility and its input disabled.
            if(child.TryGetComponent<BattlefieldCardPointer>(out var pointer)&&!pointer.enabled)continue;
            var rect=(RectTransform)child;
            bool complete=FitsViewport(rect,bounds,toViewport,horizontal);
            var visual=complete?rect.Find("Visual"):null;
            if(visual!=null)
                for(int j=0;j<visual.childCount&&complete;j++){
                    var part=visual.GetChild(j);
                    if(IsAdornment(part))complete=FitsViewport((RectTransform)part,bounds,toViewport,horizontal);
                }
            var group=child.GetComponent<CanvasGroup>();
            if(group!=null){
                float alpha=complete?1:0;
                if(group.alpha!=alpha)group.alpha=alpha;
                if(group.blocksRaycasts!=complete)group.blocksRaycasts=complete;
            }
        }
    }
    private bool FitsViewport(RectTransform rect,Rect bounds,Matrix4x4 toViewport,bool horizontal)
    {
        rect.GetWorldCorners(corners);
        foreach(var corner in corners){
            Vector3 point=toViewport.MultiplyPoint3x4(corner);
            if(point.y<bounds.yMin-.5f||point.y>bounds.yMax+.5f)return false;
            if(horizontal&&(point.x<bounds.xMin-.5f||point.x>bounds.xMax+.5f))return false;
        }
        return true;
    }
}
