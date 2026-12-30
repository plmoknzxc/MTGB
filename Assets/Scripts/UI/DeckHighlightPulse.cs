using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

// Pulse inside ControlFill, below the caption. Keep Button's built-in pointer tints.
[DisallowMultipleComponent]
public sealed class DeckHighlightPulse : MonoBehaviour, IPointerEnterHandler, IPointerExitHandler
{
    const float Period = 1.8f;
    const float Interval = 1f / 15f;
    Button button;
    Image glow;
    float nextSample;
    bool hovered;

    internal static void Set(Button target, bool active, Color bright)
    {
        if (!target.TryGetComponent<DeckHighlightPulse>(out var pulse)) {
            if (!active) return;
            pulse = target.gameObject.AddComponent<DeckHighlightPulse>();
        }
        if (active) {
            var fill = target.image;
            if (pulse.glow == null) {
                var layer = MenuVisualTheme.Detail(fill.transform, "StatusGlow", bright);
                layer.sprite = fill.sprite;
                layer.type = fill.type;
                layer.rectTransform.anchorMin = Vector2.zero;
                layer.rectTransform.anchorMax = Vector2.one;
                layer.rectTransform.offsetMin = layer.rectTransform.offsetMax = Vector2.zero;
                pulse.glow = layer;
                pulse.button = target;
                layer.canvasRenderer.SetAlpha(0);
            }
            pulse.glow.color = bright;
        }
        pulse.enabled = active;
        if (pulse.glow != null) pulse.glow.gameObject.SetActive(active);
    }

    void OnEnable() => nextSample = 0;

    public void OnPointerEnter(PointerEventData data) { hovered = true; Restore(); }
    public void OnPointerExit(PointerEventData data) => hovered = false;

    void Update()
    {
        float now = Time.unscaledTime;
        if (hovered || now < nextSample) return;
        nextSample = now + Interval;
        if (!Application.isFocused || DesktopFramePacing.IsMinimized || glow.canvasRenderer.cull ||
            !button.isActiveAndEnabled || !button.IsInteractable()) {
            Restore();
            return;
        }
        // Renderer tint avoids dirtying the Image mesh or rebuilding layout.
        glow.canvasRenderer.SetAlpha(.42f + .42f * Mathf.Cos(now * (2f * Mathf.PI / Period)));
    }

    void Restore()
    {
        if (glow != null && glow.canvasRenderer.GetAlpha() > 0) glow.canvasRenderer.SetAlpha(0);
    }

    void OnDisable() { hovered = false; Restore(); }
}
