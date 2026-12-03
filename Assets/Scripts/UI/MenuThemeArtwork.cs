using UnityEngine;
using UnityEngine.UI;

[DisallowMultipleComponent]
[RequireComponent(typeof(RawImage))]
public sealed class MenuThemeArtwork : MonoBehaviour
{
    internal enum Role { Start, Hall, Deck, Replay }

    [SerializeField] Role role;

    internal static void Bind(RawImage image, Role artworkRole)
    {
        var artwork = image.GetComponent<MenuThemeArtwork>() ?? image.gameObject.AddComponent<MenuThemeArtwork>();
        artwork.role = artworkRole;
        artwork.Apply();
    }

    internal static void RefreshAll()
    {
        foreach (var artwork in FindObjectsByType<MenuThemeArtwork>(FindObjectsInactive.Include, FindObjectsSortMode.None))
            artwork.Apply();
    }

    internal static void RefreshStartMotion()
    {
        foreach (var artwork in FindObjectsByType<MenuThemeArtwork>(FindObjectsInactive.Include, FindObjectsSortMode.None))
            if (artwork.role == Role.Start)
                artwork.ApplyStartMotion(artwork.GetComponent<RawImage>(), MenuThemeCatalog.Current);
    }

    void ApplyStartMotion(RawImage image, MenuThemeStyle theme)
    {
        TidelightsMenuMotion.Apply(image, theme);
        ApplyMotionMaterial(image, theme);
    }

    void ApplyMotionMaterial(RawImage image, MenuThemeStyle theme)
    {
        image.material = Application.IsPlaying(gameObject) && isActiveAndEnabled && GamePreferences.MenuMotionEnabled
            ? theme.Load<Material>(theme.MenuMotionMaterial)
            : null;
    }

    void OnEnable()
    {
        if (role == Role.Start && Application.IsPlaying(gameObject) && !string.IsNullOrEmpty(MenuThemeCatalog.Current.MenuMotionMaterial))
            ApplyMotionMaterial(GetComponent<RawImage>(), MenuThemeCatalog.Current);
    }

    void OnDisable()
    {
        if (role == Role.Start && Application.IsPlaying(gameObject) && TryGetComponent<RawImage>(out var image))
            image.material = null;
    }

    void Apply()
    {
        var theme = MenuThemeCatalog.Current;
        var path = role switch
        {
            Role.Deck => theme.DeckBackdrop,
            Role.Replay => theme.ReplayBackdrop,
            _ => theme.Hall
        };
        var image = GetComponent<RawImage>();
        image.texture = theme.Load<Texture2D>(path);
        if (role == Role.Deck)
            image.material = theme.Load<Material>(theme.DeckMaterial);
        else if (role != Role.Start)
            image.material = null;
        if (TryGetComponent<AspectRatioFitter>(out var fit))
            fit.aspectRatio = image.texture != null ? (float)image.texture.width / image.texture.height : 16f / 9;
        if (role == Role.Start)
            ApplyStartMotion(image, theme);
    }
}
