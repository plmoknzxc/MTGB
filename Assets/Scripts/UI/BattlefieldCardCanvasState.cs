using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;

// Canvas attributes inherited by the world meshes from their UI anchors.
internal struct BattlefieldCardCanvasState
{
    public float opacity;
    public bool blocksRaycasts;
    public int sortingOrder;
    private Rect? handClip, fieldClip;

    internal static BattlefieldCardCanvasState Read(Transform node, Dictionary<Transform, BattlefieldCardCanvasState> batch, Vector3[] corners)
    {
        if (node == null) return new BattlefieldCardCanvasState { opacity = 1, blocksRaycasts = true };
        if (batch != null && batch.TryGetValue(node, out var cached)) return cached;
        var state = Read(node.parent, batch, corners);
        if (node.TryGetComponent<CanvasGroup>(out var group))
        {
            state.opacity *= group.alpha;
            state.blocksRaycasts &= group.blocksRaycasts;
        }
        if (node.TryGetComponent<Canvas>(out var canvas) && canvas.overrideSorting)
            state.sortingOrder = Mathf.Max(state.sortingOrder, canvas.sortingOrder);
        if (node is RectTransform rect)
        {
            bool stencil = node.TryGetComponent<Mask>(out var mask) && mask.isActiveAndEnabled;
            bool rectangular = node.TryGetComponent<RectMask2D>(out var rectMask) && rectMask.isActiveAndEnabled;
            if (stencil || rectangular)
            {
                rect.GetWorldCorners(corners);
                Rect bounds = Rect.MinMaxRect(corners[0].x, corners[0].y, corners[2].x, corners[2].y);
                state.handClip = Intersect(bounds, state.handClip);
                // A dense field row pages its cards as whole objects. Clip only to outer masks.
                if (stencil || !node.TryGetComponent<DenseFieldViewport>(out var row) || !row.isActiveAndEnabled)
                    state.fieldClip = Intersect(bounds, state.fieldClip);
            }
        }
        if (batch != null) batch.Add(node, state);
        return state;
    }

    internal Rect Clip(Rect viewport, bool hand, bool lifted) =>
        lifted ? viewport : Intersect(viewport, hand ? handClip : fieldClip);

    static Rect Intersect(Rect bounds, Rect? limit)
    {
        if (!limit.HasValue) return bounds;
        Rect other = limit.Value;
        return Rect.MinMaxRect(Mathf.Max(bounds.xMin, other.xMin), Mathf.Max(bounds.yMin, other.yMin),
            Mathf.Min(bounds.xMax, other.xMax), Mathf.Min(bounds.yMax, other.yMax));
    }
}
