using System;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed class SealedPackOpening : MonoBehaviour
{
    private const float DealDelay = .075f;
    private const float RevealDelay = .19f;
    private const float FirstFlip = 1.06f;
    private const float FaceReveal = .38f;
    private const float GlowDuration = .60f;
    private sealed class Pack
    {
        internal RectTransform slot, pivot, face, back;
        internal Image shadow;
        internal SealedRevealGlow glow;
        internal CanvasGroup caption, setLabel;
        internal Vector2 destination;
        internal float fanOffset, scale;
        internal bool revealed;
    }

    private Pack[] packs;
    private float revealDelay, dealDelay;
    private Func<bool> valid;
    private Action finished;
    private float started;
    private bool settled;

    public static void Show(SealedPool pool, Action next, Func<bool> stillCurrent = null)
    {
        var canvas = ReplayWidgets.Canvas("SealedPackOpening", 750);
        canvas.GetComponent<CanvasScaler>().screenMatchMode = CanvasScaler.ScreenMatchMode.Expand;
        var opening = canvas.gameObject.AddComponent<SealedPackOpening>();
        try {
            opening.Draw(canvas, pool);
            opening.valid = stillCurrent;
            opening.finished = next;
            opening.started = Time.realtimeSinceStartup;
        } catch {
            Destroy(canvas.gameObject);
            throw;
        }
    }

    private void Draw(Canvas canvas, SealedPool pool)
    {
        var background = ReplayWidgets.Panel(canvas.transform, "Background", 0, 0, 0, 0, MenuVisualTheme.Ink);
        background.anchorMin = Vector2.zero;
        background.anchorMax = Vector2.one;
        MenuVisualTheme.Background(background, MenuThemeArtwork.Role.Deck, .19f);
        var shade = ReplayWidgets.Panel(background, "Shade", 0, 0, 0, 0, new Color(.025f,.02f,.045f,.34f));
        shade.anchorMin = Vector2.zero;
        shade.anchorMax = Vector2.one;
        var highlights = Enumerable.Range(0, SealedPool.Packs)
            .SelectMany(pack => pool.FeaturedPrintings(pack).Select(key => (pack, key))).ToArray();
        packs = new Pack[highlights.Length];
        int rows = Mathf.CeilToInt(packs.Length / 7f);
        int columns = Mathf.CeilToInt((float)packs.Length / rows);
        float scale = Mathf.Min(1f, 1760f / (columns * 267), 802f / (rows * 448));
        float headingY = rows > 1 ? 462 : 298;
        revealDelay = Mathf.Min(RevealDelay, 2f / Mathf.Max(1, packs.Length - 1));
        dealDelay = Mathf.Min(DealDelay, .64f / Mathf.Max(1, packs.Length - 1));
        var stage = ReplayWidgets.Rect(background, "Packs", 0, 0, 1770, 1000);
        MenuTypography.Scope(stage);
        // Keep every glow behind the neighboring cards as well as its own.
        var lights = ReplayWidgets.Rect(stage, "Reveal lights", 0, 0, stage.rect.width, stage.rect.height);
        var heading = ReplayWidgets.Label(stage, SealedPool.Title(pool.format, pool.boosterSets), 0, headingY, 1500, 74, 46, TextAnchor.MiddleCenter);
        MenuTypography.Use(heading, MenuTypography.Face.Heading);
        MenuTypography.OutlineOnArt(heading);
        var db = CardDatabaseRepository.LoadAll();
        CardImageLibrary.TryLoadCardBack(out var back);
        for (int i = 0; i < packs.Length; i++) {
            var (packIndex, printing) = highlights[i];
            string set = pool.SetAt(packIndex);
            var card = DeckRepository.ResolveCard(SealedPool.Entry(printing), db);
            int row = i / columns;
            int rowCount = Math.Min(columns, packs.Length - row * columns);
            var destination = new Vector2((i % columns - (rowCount - 1) * .5f) * 267 * scale,
                ((rows - 1) * .5f - row) * 448 * scale - 8);
            var slot = ReplayWidgets.Rect(stage, set, 0, -8, 246, 424);
            slot.localScale = Vector3.one * scale;
            string source = $"第 {packIndex + 1} 包";
            if (printing.StartsWith("SPG/", StringComparison.Ordinal)) source += " · 特别来宾";
            source += "\n" + SealedEditionPicker.Caption(set);
            var label = ReplayWidgets.Label(slot, source, 0, 181, 258, 56, 20, TextAnchor.MiddleCenter);
            label.resizeTextForBestFit = true;
            label.resizeTextMinSize = 14;
            label.resizeTextMaxSize = 20;
            label.color = MenuVisualTheme.Stone;
            MenuTypography.OutlineOnArt(label);
            var shadow = ReplayWidgets.Panel(slot, "Shadow", 3, -7, 218, 304, new Color(0,0,0,.32f)).GetComponent<Image>();
            var pivot = ReplayWidgets.Rect(slot, "Flip", 0, 0, 218, 304);
            var face = ReplayWidgets.Panel(pivot, "Card", 0, 0, 218, 304, Color.white);
            var art = face.GetComponent<Image>();
            if (CardImageLibrary.TryLoadFullCard(card, out var sprite)) art.sprite = sprite;
            else MainMenuController.BindTileArt(art, card);
            art.preserveAspect = true;

            var cardBack = ReplayWidgets.Panel(pivot, "Back", 0, 0, 218, 304, back ? Color.white : MenuVisualTheme.ArchivePanel);
            cardBack.GetComponent<Image>().sprite = back;
            cardBack.GetComponent<Image>().preserveAspect = true;
            var light = ReplayWidgets.Rect(lights, set, 0, 0,
                pivot.rect.width + 2 * SealedRevealGlow.Reach, pivot.rect.height + 2 * SealedRevealGlow.Reach);
            var glow = light.gameObject.AddComponent<SealedRevealGlow>();
            glow.raycastTarget = false;
            glow.color = pool.RarityOf(printing) == 'M' ? new Color(1, .45f, .19f) : new Color(1, .72f, .35f);
            var caption = ReplayWidgets.Label(slot, GamePreferences.CardName(card), 0, -202, 254, 72, 23, TextAnchor.UpperCenter);
            caption.resizeTextForBestFit = true;
            caption.resizeTextMinSize = 17;
            caption.resizeTextMaxSize = 23;
            MenuTypography.OutlineOnArt(caption);
            var pack = packs[i] = new Pack { slot = slot, destination = destination, scale = scale,
                fanOffset = Mathf.Lerp(-2.5f, 2.5f, (float)i / (packs.Length - 1)), pivot = pivot, face = face, back = cardBack,
                shadow = shadow, glow = glow, setLabel = label.gameObject.AddComponent<CanvasGroup>(),
                caption = caption.gameObject.AddComponent<CanvasGroup>() };
            Position(pack, i, 0);
            face.gameObject.SetActive(false);
        }
        var confirm = ReplayWidgets.Button(stage, "确认", 0, rows > 1 ? -465 : -320, 208, Finish, true);
        MenuVisualTheme.StyleDeckTool(confirm, true);
    }

    private void Update()
    {
        if (finished == null) return;
        if (valid != null && !valid()) { finished = null; Destroy(gameObject); return; }
        if (settled) return;
        float time = Time.realtimeSinceStartup - started;
        for (int i = 0; i < packs.Length; i++) {
            var pack = packs[i];
            Position(pack, i, time);
            if (!pack.revealed && time >= FirstFlip + i * revealDelay + FaceReveal) {
                pack.revealed = true;
                pack.back.gameObject.SetActive(false);
                pack.face.gameObject.SetActive(true);
                if (i == 0) GameAudio.Play(TableSound.Draw);
            }
        }
        settled = time >= FirstFlip + (packs.Length - 1) * revealDelay + .99f;
    }

    private void Position(Pack p, int i, float time)
    {
        float stack = p.fanOffset;
        float deal = Mathf.SmoothStep(0, 1, (time - .12f - i * dealDelay) / .62f);
        float arc = Mathf.Sin(Mathf.PI * deal);
        p.slot.anchoredPosition = Vector2.Lerp(new Vector2(stack * 4,-8 + stack * 2),p.destination,deal)
            + Vector2.up * (arc * 26);
        float t = time - FirstFlip - i * revealDelay;
        float turn = Mathf.SmoothStep(0, 1, t / .76f);
        float lift = Mathf.Sin(Mathf.PI * turn);
        float tilt = (1-deal)*stack*2.3f - Mathf.Sign(p.destination.x)*arc*5 + lift*3;
        p.pivot.localRotation = Quaternion.Euler(0,0,tilt);
        p.pivot.anchoredPosition = new Vector2(0, 36 * lift);
        p.pivot.localScale = new Vector3(Mathf.Max(.014f,Mathf.Abs(Mathf.Cos(Mathf.PI*turn)))*(1+.055f*lift), 1+.055f*lift, 1);
        p.shadow.rectTransform.localRotation = p.pivot.localRotation;
        p.shadow.rectTransform.localScale = new Vector3(p.pivot.localScale.x,1,1);
        p.shadow.rectTransform.anchoredPosition = new Vector2(3 + lift*6,-7-lift*6);
        p.setLabel.alpha = Mathf.SmoothStep(0,1,(deal-.55f)/.45f);
        p.caption.alpha = Mathf.SmoothStep(0,1,(t-.46f)/.34f);
        float progress = Mathf.Clamp01((t - FaceReveal) / GlowDuration);
        float pulse = Mathf.SmoothStep(0, 1, progress / .22f) *
                      (1 - Mathf.SmoothStep(0, 1, (progress - .22f) / .78f));
        p.glow.canvasRenderer.SetAlpha(pulse);
        if (pulse > 0) {
            var light = p.glow.rectTransform;
            light.anchoredPosition = p.slot.anchoredPosition + p.pivot.anchoredPosition * p.scale;
            light.localRotation = p.pivot.localRotation;
            float spread = Mathf.Lerp(.92f, 1.12f, progress);
            light.localScale = p.scale * new Vector3(Mathf.Lerp(.38f, 1, p.pivot.localScale.x) * spread,
                p.pivot.localScale.y * spread, 1);
        }
    }

    private void Finish()
    {
        var next = finished;
        finished = null;
        gameObject.SetActive(false);
        Destroy(gameObject);
        if (next != null && (valid == null || valid())) next();
    }
}

[RequireComponent(typeof(CanvasRenderer))]
internal sealed class SealedRevealGlow : MaskableGraphic
{
    internal const float Reach = 72f;
    internal float spread = Reach;

    protected override void OnPopulateMesh(VertexHelper mesh)
    {
        mesh.Clear();
        const int rings = 10, cornerSteps = 8, perimeter = 4 * (cornerSteps + 1);
        const float cornerRadius = 18;
        Vector2 cornerCenter = rectTransform.rect.size * .5f - Vector2.one * (spread + cornerRadius);
        Color core = Color.Lerp(color, Color.white, .74f);
        mesh.AddVert(Vector2.zero, core, Vector2.zero);
        for (int ring = 0; ring <= rings; ring++) {
            float distance = ring / (float)rings;
            float radius = cornerRadius + spread * distance;
            Color tint = Color.Lerp(core, color, Mathf.Clamp01(distance * 2));
            tint.a = Mathf.Pow(1 - distance, 2.5f);
            for (int corner = 0; corner < 4; corner++) {
                var center = new Vector2(corner == 0 || corner == 3 ? cornerCenter.x : -cornerCenter.x,
                    corner < 2 ? cornerCenter.y : -cornerCenter.y);
                for (int step = 0; step <= cornerSteps; step++) {
                    float angle = (corner + step / (float)cornerSteps) * Mathf.PI / 2;
                    var normal = new Vector2(Mathf.Cos(angle), Mathf.Sin(angle));
                    mesh.AddVert(center + normal * radius, tint, Vector2.zero);
                }
            }
            int first = 1 + ring * perimeter;
            for (int i = 0; i < perimeter; i++) {
                int a = first + i, b = first + (i + 1) % perimeter;
                if (ring == 0) mesh.AddTriangle(0, b, a);
                else {
                    mesh.AddTriangle(a - perimeter, b, a);
                    mesh.AddTriangle(a - perimeter, b - perimeter, b);
                }
            }
        }
    }
}
