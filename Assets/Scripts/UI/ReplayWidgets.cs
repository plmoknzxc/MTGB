using System;
using UnityEngine;
using UnityEngine.UI;

public static class ReplayWidgets
{
    public static Canvas Canvas(string name, int order = 450)
    {
        var go = new GameObject(name, typeof(RectTransform), typeof(Canvas), typeof(CanvasScaler), typeof(GraphicRaycaster));
        var canvas = go.GetComponent<Canvas>(); canvas.renderMode = RenderMode.ScreenSpaceOverlay; canvas.sortingOrder = order;
        var scaler = go.GetComponent<CanvasScaler>(); scaler.uiScaleMode = CanvasScaler.ScaleMode.ScaleWithScreenSize;
        scaler.referenceResolution = new Vector2(1920, 1080); scaler.matchWidthOrHeight = .5f;
        return canvas;
    }
    public static RectTransform Rect(Transform parent, string name, float x, float y, float width, float height)
    {
        var go = new GameObject(name, typeof(RectTransform)); go.transform.SetParent(parent, false);
        var r = (RectTransform)go.transform; r.anchorMin = r.anchorMax = r.pivot = new Vector2(.5f, .5f);
        r.anchoredPosition = new Vector2(x, y); r.sizeDelta = new Vector2(width, height); return r;
    }
    public static RectTransform Panel(Transform parent, string name, float x, float y, float w, float h, Color color)
    {
        var rect = Rect(parent, name, x, y, w, h); rect.gameObject.AddComponent<Image>().color = color; return rect;
    }
    public static Text Label(Transform parent, string value, float x, float y, float w, float h, int size = 22,
        TextAnchor alignment = TextAnchor.MiddleLeft)
    {
        var r = Rect(parent, "Label", x, y, w, h);
        var text = r.gameObject.AddComponent<Text>(); text.font = GamePreferences.Font ?? Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf");
        text.text = value; text.fontSize = size; text.color = MenuVisualTheme.Paper; text.alignment = alignment;
        text.raycastTarget = false; text.supportRichText = false;
        r.gameObject.AddComponent<PreferenceText>().SetBaseSize(size);
        return text;
    }
    public static Button Button(Transform parent, string value, float x, float y, float w, Action action, bool primary = false)
    {
        var rect = Panel(parent, value, x, y, w, 52, primary ? MenuVisualTheme.Primary : MenuVisualTheme.Raised);
        var button = rect.gameObject.AddComponent<Button>(); button.targetGraphic = rect.GetComponent<Image>();
        button.onClick.AddListener(() => action?.Invoke());
        var label = Label(rect, value, 0, 0, w - 16, 48, 20, TextAnchor.MiddleCenter);
        label.resizeTextForBestFit = true; label.resizeTextMinSize = 14; label.resizeTextMaxSize = 26;
        label.horizontalOverflow = HorizontalWrapMode.Overflow;
        IntegratedUiUtility.StyleButton(button,primary ? MenuVisualTheme.Primary : MenuVisualTheme.Raised);
        return button;
    }
    public static InputField Input(Transform parent, string value, float x, float y, float w)
    {
        var r = Panel(parent, "NameInput", x, y, w, 52, MenuVisualTheme.Ink);
        var input = r.gameObject.AddComponent<InputField>();
        var labelRect = Rect(r, "InputText", 0, 0, w - 24, 46);
        var label = labelRect.gameObject.AddComponent<Text>();
        label.font = GamePreferences.Font ?? Resources.GetBuiltinResource<Font>("LegacyRuntime.ttf");
        label.fontSize = 22; label.color = MenuVisualTheme.Paper; label.supportRichText = false;
        label.alignment = TextAnchor.MiddleLeft;
        input.textComponent = label; input.text = value; input.characterLimit = 120;
        input.customCaretColor = true; input.caretColor = Color.white; input.caretWidth = 3;
        input.caretBlinkRate = .85f;
        input.selectionColor = new Color(.3f, .55f, .9f, .65f);
        label.gameObject.AddComponent<PreferenceText>().SetBaseSize(22);
        return input;
    }
    public static Toggle AutoSaveToggle(Transform parent)
    {
        var toggle = PreferenceToggle(parent, "AutoSaveReplays", "自动保存所有录像",
            GamePreferences.AutoSaveReplays, GamePreferences.SetAutoSaveReplays);
        toggle.gameObject.AddComponent<ReplayPreferenceToggle>();
        return toggle;
    }

    internal static Toggle PreferenceToggle(Transform parent, string name, string caption, bool value,
        UnityEngine.Events.UnityAction<bool> changed)
    {
        var row = Rect(parent, name, 0, 0, 680, 44);
        row.gameObject.AddComponent<Image>().color = Color.clear;
        row.gameObject.AddComponent<LayoutElement>().preferredHeight = 46;
        var toggle = row.gameObject.AddComponent<Toggle>();
        var box = Panel(row, "Box", 0, 0, 28, 28, MenuVisualTheme.Raised);
        box.anchorMin = box.anchorMax = new Vector2(0, .5f); box.anchoredPosition = new Vector2(18, 0);
        var check = Panel(box, "Check", 0, 0, 16, 16, MenuVisualTheme.Accent);
        var label = Label(row, caption, 0, 0, 550, 44, 19);
        label.rectTransform.anchorMin = new Vector2(0, 0); label.rectTransform.anchorMax = Vector2.one;
        label.rectTransform.offsetMin = new Vector2(46, 0); label.rectTransform.offsetMax = Vector2.zero;
        toggle.targetGraphic = box.GetComponent<Image>(); toggle.graphic = check.GetComponent<Image>();
        toggle.SetIsOnWithoutNotify(value);
        toggle.onValueChanged.AddListener(changed);
        return toggle;
    }
    internal static ScrollRect VerticalScroll(Transform parent, string name, float x, float y, float width, float height, out RectTransform content)
    {
        var root = ReplayWidgets.Rect(parent,name,x,y,width,height);
        var viewport = ReplayWidgets.Panel(root,"Viewport",0,0,0,0,MenuVisualTheme.Recess);
        viewport.anchorMin = Vector2.zero; viewport.anchorMax = Vector2.one;
        viewport.gameObject.AddComponent<RectMask2D>();
        var scroll = root.gameObject.AddComponent<ScrollRect>();
        content = ReplayWidgets.Rect(viewport,"Content",0,0,width,height);
        content.anchorMin = Vector2.up; content.anchorMax = Vector2.one; content.pivot = new Vector2(.5f,1);
        scroll.viewport = viewport; scroll.content = content; scroll.horizontal = false;
        scroll.movementType = ScrollRect.MovementType.Clamped; scroll.scrollSensitivity = 46;
        var track = ReplayWidgets.Panel(root,"Scrollbar",0,0,20,height,Color.clear);
        var bar = track.gameObject.AddComponent<Scrollbar>();
        var handle = ReplayWidgets.Panel(track,"Handle",0,0,0,0,Color.white);
        handle.anchorMin = Vector2.zero; handle.anchorMax = Vector2.one;
        bar.handleRect = handle;
        bar.direction = Scrollbar.Direction.BottomToTop;
        scroll.verticalScrollbar = bar;
        MenuVisualTheme.StyleDeckScrollbar(scroll);
        return scroll;
    }

    public static string TimeText(double seconds)
    {
        var span=TimeSpan.FromSeconds(Math.Max(0,seconds));
        return seconds>=3600?$"{(long)span.TotalHours:00}:{span.Minutes:00}:{span.Seconds:00}":span.ToString(@"mm\:ss");
    }
}

public sealed class ReplayPreferenceToggle : MonoBehaviour
{
    private void OnEnable() { GamePreferences.ReplayAutoSaveChanged += Refresh; Refresh(); }
    private void OnDisable() { GamePreferences.ReplayAutoSaveChanged -= Refresh; }
    private void Refresh() { GetComponent<Toggle>().SetIsOnWithoutNotify(GamePreferences.AutoSaveReplays); }
}
