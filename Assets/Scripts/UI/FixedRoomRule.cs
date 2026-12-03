using UnityEngine;
using UnityEngine.UI;

// Present rule-controlled values as read-only fields. The original selectable
// retains its value, keyboard navigation and normal styling when unlocked.
public sealed class FixedRoomRule : MonoBehaviour
{
    private Text value, marker;

    public static void Refresh(Selectable field)
    {
        var existing = field.transform.Find("FixedRoomRule");
        if (field.interactable)
        {
            if (existing != null) existing.gameObject.SetActive(false);
            return;
        }

        var view = existing != null ? existing.GetComponent<FixedRoomRule>() : Create(field);
        view.gameObject.SetActive(true);
        var source = field is Dropdown dropdown ? dropdown.captionText : ((InputField)field).textComponent;
        view.value.text = field is InputField input ? input.text : source.text;
        view.value.resizeTextMaxSize = source.fontSize;
        view.value.resizeTextMinSize = Mathf.Min(15, source.fontSize);
        view.marker.text = DeckCompanion.Text("锁定", "Locked", "固定");
        float reserved = Mathf.Ceil(view.marker.preferredWidth) + 14;
        view.value.rectTransform.offsetMax = new Vector2(-reserved - 12, 0);
        view.marker.rectTransform.sizeDelta = new Vector2(reserved, 0);
    }

    private static FixedRoomRule Create(Selectable field)
    {
        var face = MenuVisualTheme.Detail(field.transform, "FixedRoomRule", MenuVisualTheme.Recess);
        var rect = face.rectTransform;
        rect.anchorMin = Vector2.zero;
        rect.anchorMax = Vector2.one;
        rect.offsetMin = rect.offsetMax = Vector2.zero;
        // Opaque even in translucent themes: the original caption and arrow
        // must not shine through the read-only presentation.
        var fill = Color.Lerp(MenuVisualTheme.Recess, MenuVisualTheme.ArchivePanel, .52f);
        fill.a = 1;
        face.color = fill;
        var rule = MenuVisualTheme.Detail(rect, "Baseline", MenuVisualTheme.Etching).rectTransform;
        rule.anchorMin = Vector2.zero;
        rule.anchorMax = Vector2.right;
        rule.offsetMin = Vector2.zero;
        rule.offsetMax = Vector2.up;

        var view = rect.gameObject.AddComponent<FixedRoomRule>();
        view.value = ReplayWidgets.Label(rect, "", 0, 0, 0, 0, 19);
        view.value.name = "FixedValue";
        view.value.GetComponent<PreferenceText>().Literal = true;
        view.value.resizeTextForBestFit = true;
        view.value.color = Color.Lerp(MenuVisualTheme.Stone, MenuVisualTheme.ArchivePaper, .45f);
        var valueRect = view.value.rectTransform;
        valueRect.anchorMin = Vector2.zero;
        valueRect.anchorMax = Vector2.one;
        valueRect.offsetMin = new Vector2(12, 0);
        view.marker = ReplayWidgets.Label(rect, "", 0, 0, 0, 0, 16, TextAnchor.MiddleRight);
        view.marker.name = "LockLabel";
        view.marker.GetComponent<PreferenceText>().Literal = true;
        view.marker.color = MenuVisualTheme.Stone;
        var markerRect = view.marker.rectTransform;
        markerRect.anchorMin = Vector2.right;
        markerRect.anchorMax = Vector2.one;
        markerRect.pivot = new Vector2(1, .5f);
        markerRect.anchoredPosition = new Vector2(-12, 0);
        return view;
    }
}
