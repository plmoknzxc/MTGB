using System;
using System.Collections.Generic;
using System.IO;
using UnityEngine;

public static partial class CardImageLibrary
{
    public const string FolderName = "CardImages";
    public const string AlternateFolderName = "卡图";
    private static readonly string[] Extensions = { ".png", ".jpg", ".jpeg" };
    private static readonly Dictionary<string, CacheEntry> Cache = new Dictionary<string, CacheEntry>(StringComparer.OrdinalIgnoreCase);
    private static readonly HashSet<string> FailedFiles = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
    private static Sprite cardBackSprite;
    private static readonly Dictionary<string,Sprite> DisplayedFullCards = new Dictionary<string,Sprite>();
    private static readonly Dictionary<string,int> DisplayedFrames = new Dictionary<string,int>();

    internal static void InvalidateDisplayedArtwork()
    {
        DisplayedFrames.Clear();
        DisplayedFullCards.Clear();
        InvalidateMissingImages();
    }

    internal static Sprite LoadLocalArtworkPreview(string path) => LoadSprite(path, true);

    internal static bool TryLoadPlanarArt(string name,out Sprite sprite) => TryLoadReferenceArt("PlanarArt",name,false,out sprite);
    internal static bool TryLoadExpeditionTrait(string id,out Sprite sprite) => TryLoadReferenceArt("ExpeditionTraits",id,false,out sprite);
    internal static bool TryLoadExpeditionPortrait(string name,bool thumbnail,out Sprite sprite) => TryLoadReferenceArt("ExpeditionPortraits",name,thumbnail,out sprite);
    private static bool TryLoadReferenceArt(string folder,string name,bool thumbnail,out Sprite sprite)
    {
        sprite=null;
        if(string.IsNullOrWhiteSpace(name)||name.IndexOfAny(Path.GetInvalidFileNameChars())>=0)return false;
        string root=Path.Combine(Application.streamingAssetsPath,folder);
        string path=Path.Combine(root,name+".jpg");
        if(GamePreferences.Language=="zh-CN"){
            string localized=Path.Combine(root,"zh-CN",name+".jpg");
            if(File.Exists(localized))path=localized;
        }
        if(File.Exists(path))sprite=LoadSprite(path,thumbnail);
        return sprite!=null;
    }

    private sealed class CacheEntry
    {
        public Sprite Sprite;
        public long LastWriteTicks;
        public long Length;
        public long Bytes,LastUse;
    }

    public static string ExternalRoot => Path.Combine(PrintingKeyUtility.ApplicationRoot, FolderName);
    public static string AlternateExternalRoot => Path.Combine(PrintingKeyUtility.ApplicationRoot, AlternateFolderName);
    public static string PersistentRoot => Path.Combine(Application.persistentDataPath, FolderName);
    public static string OfficialPackRoot => Path.GetFullPath(Path.Combine(Application.persistentDataPath, "OfficialCardImages"));

    private static IEnumerable<string> InstalledSetFolders(string root, string set)
    {
        if (string.Equals(set, "CON", StringComparison.OrdinalIgnoreCase) &&
            ImageDirectoryExists(Path.Combine(root, "_CON"))) yield return "_CON";
        if (ImageDirectoryExists(Path.Combine(root,set))) yield return set;
    }

    // Preserve the selected local printing for authored battlefield crop layouts.
    public static bool TryGetImageSource(Sprite sprite, out string path)
    {
        if(sprite != null) foreach(var pair in Cache)
            if(pair.Value.Sprite == sprite){path=pair.Key;return true;}
        path=null;return false;
    }

    [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.BeforeSceneLoad)]
    private static void Initialize()
    {
#if !UNITY_SERVER
        ClearCache();
        EnsureDirectory(ExternalRoot);
#endif
    }

    public static bool TryLoadFullCard(CardDefinition card, out Sprite sprite)
    {
        return TryLoadFullCard(card, 0, out sprite);
    }

    private static string DisplayKey(CardDefinition card,int faceIndex)
        => card.PrintingKey+"/"+faceIndex+"/"+GamePreferences.Language+"/"+CardArtPreferences.Get(card);
    internal static bool TryReuseFullCard(CardDefinition card,out Sprite sprite)=>TryReuseFullCard(card,0,out sprite);
    private static bool TryReuseFullCard(CardDefinition card,int faceIndex,out Sprite sprite)
    {
        sprite=null;
        if(card==null||!DisplayedFullCards.TryGetValue(DisplayKey(card,faceIndex),out var displayed)||displayed==null)return false;
        // Retain file-change checks when reusing the art from the current game.
        string path=null;
        foreach(var pair in Cache)if(pair.Value.Sprite==displayed){path=pair.Key;break;}
        if(path==null||!File.Exists(path))return false;
        sprite=LoadSprite(path);
        if(sprite!=null)DisplayedFullCards[DisplayKey(card,faceIndex)]=sprite;
        return sprite!=null;
    }
    public static bool TryLoadFullCard(CardDefinition card, int faceIndex, out Sprite sprite)
    {
        string key=card==null?null:DisplayKey(card,faceIndex);
        // A render can ask for the same printing for seven hand cards, plus its
        // previews. Resolve once per frame; later frames still discover new art.
        if(key!=null&&DisplayedFrames.TryGetValue(key,out int frame)&&frame==Time.frameCount
            &&TryReuseFullCard(card,faceIndex,out sprite))return true;
        bool loaded=TryLoadFullCardCore(card,faceIndex,out sprite);
        if(loaded&&key!=null){DisplayedFullCards[key]=sprite;DisplayedFrames[key]=Time.frameCount;}
        return loaded;
    }
    public static bool TryLoadThumbnail(CardDefinition card,out Sprite sprite)
        => TryLoadFullCardCore(card,0,out sprite,true);

    private static bool TryLoadFullCardCore(CardDefinition card,int faceIndex,out Sprite sprite,bool thumbnail=false)
    {
        sprite=null;
        if(card==null)return false;
        string key=DisplayKey(card,faceIndex)+"/"+thumbnail;
        if(IsKnownMissingImage(key))return false;
        int revision=System.Threading.Volatile.Read(ref imageRevision);
        if(TryResolveFullCard(card,faceIndex,out sprite,thumbnail)) {
            MissingImages.Remove(key);
            MissingImages.Remove(DisplayKey(card,faceIndex)+"/"+!thumbnail);
            return true;
        }
        RememberMissingImage(key,revision);
        return false;
    }

    private static bool TryResolveFullCard(CardDefinition card,int faceIndex,out Sprite sprite,bool thumbnail)
    {
        sprite = null;
        if (CardArtImportService.TryGetPath(card, faceIndex, out string customPath))
        {
            sprite = LoadSprite(customPath, thumbnail);
            if (sprite != null) return true;
        }
        // An explicit printing wins over other printings in the UI language.
        // Resolve it through the same identity index as the artwork picker.
        string preferred = CardArtPreferences.Get(card);
        IReadOnlyList<CardDefinition> versions = null;
        if (!string.IsNullOrEmpty(preferred))
        {
            versions = CardArtVersions.GetVersions(card);
            foreach (var version in versions)
                if (version.PrintingKey == preferred && TryLoadExact(version, faceIndex, out sprite, thumbnail, false))
                    return true;
        }
        // Without a usable preference, prefer local-language scans of this rules card.
        if (!card.customContent && GamePreferences.Language is "zh-CN" or "ja-JP")
        {
            if (TryLoadLocalized(card, faceIndex, out sprite, thumbnail)) return true;
            versions ??= CardArtVersions.GetVersions(card);
            foreach (var version in versions)
                if (version.PrintingKey != card.PrintingKey && TryLoadLocalized(version, faceIndex, out sprite, thumbnail))
                    return true;
        }
        if(faceIndex==1&&MeldCardArt.TryLoad(card,out sprite))return true;
        if (TryLoadExact(card,faceIndex,out sprite,thumbnail,false))return true;
        foreach (var version in versions ?? CardArtVersions.GetVersions(card))
        {
            if (version.PrintingKey!=card.PrintingKey && TryLoadExact(version,faceIndex,out sprite,thumbnail,false)) return true;
        }
        // The bundled Planechase scans are keyed by rules name, not printing.
        // Keep them out of exact-art availability and download checks.
        if (faceIndex == 0 && !card.customContent && !string.IsNullOrEmpty(card.cardName)
            && SaTableSetup.ByName.TryGetValue(card.cardName, out var entry) && entry.section == SaTableSetup.Section.Planes)
            return TryLoadReferenceArt("PlanarArt", entry.name, thumbnail, out sprite);
        return false;
    }

    private static bool TryLoadLocalized(CardDefinition card,int faceIndex,out Sprite sprite,bool thumbnail=false)
    {
        sprite=null;
        if(!PrintingKeyUtility.TryGetPrinting(card,out string setCode,out string collectorNumber))return false;
        foreach(string root in EnumerateRoots())
        {
            string languageRoot=Path.Combine(root,GamePreferences.Language);
            foreach(string folder in InstalledSetFolders(languageRoot,setCode))
            foreach(string extension in Extensions)
            {
                string path=PrintingKeyUtility.BuildImagePath(languageRoot,folder,collectorNumber,faceIndex,extension);
                if(!File.Exists(path))continue;
                sprite=LoadSprite(path,thumbnail);
                if(sprite!=null)return true;
            }
        }
        return false;
    }

    public static bool TryLoadExact(CardDefinition card, int faceIndex, out Sprite sprite)
        => TryLoadExact(card,faceIndex,out sprite,false);

    internal static bool TryLoadOfficial(CardDefinition card, int faceIndex, out Sprite sprite)
        => TryLoadExact(card,faceIndex,out sprite,false,false);

    private static bool TryLoadExact(CardDefinition card,int faceIndex,out Sprite sprite,bool thumbnail,bool includeCustom=true)
    {
        sprite = null;
        foreach (var path in ExactImagePaths(card,faceIndex,includeCustom))
        {
            sprite=LoadSprite(path,thumbnail);
            if(sprite!=null)return true;
        }
        return false;
    }

    // Token metadata has a printing key but is not part of the playable card catalog.
    // Use the same local roots and decoder, without alternate-printing or online fallback.
    public static bool TryLoadPrintingKey(string key, out Sprite sprite)
        => TryLoadPrintingKey(key,0,out sprite);

    public static bool TryLoadPrintingKey(string key, int faceIndex, out Sprite sprite)
        => TryLoadPrintingKey(key,faceIndex,null,out sprite);

    public static bool TryLoadPrintingKey(string key, int faceIndex, string language, out Sprite sprite)
    {
        sprite = null;
        var parts = (key ?? string.Empty).Split('/');
        if (faceIndex<0 || faceIndex>1 || parts.Length != 2 || !PrintingKeyUtility.IsSafePathSegment(parts[0])
            || !PrintingKeyUtility.IsSafePathSegment(parts[1])
            || !string.IsNullOrEmpty(language) && !PrintingKeyUtility.IsSafePathSegment(language)) return false;
        foreach (string root in string.IsNullOrEmpty(language) ? EnumerateLanguageRoots() : EnumerateRoots())
        {
            string artRoot=string.IsNullOrEmpty(language)?root:Path.Combine(root,language);
            foreach (string set in InstalledSetFolders(artRoot,parts[0]))
            foreach (string extension in Extensions)
            {
                string path = PrintingKeyUtility.BuildImagePath(artRoot,set,parts[1],faceIndex,extension);
                if (!File.Exists(path)) continue;
                sprite = LoadSprite(path);
                if (sprite != null) return true;
            }
        }
        return false;
    }

    public static bool TryLoadFeature(
        CardDefinition card,
        CardFeatureDefinition feature,
        out Sprite sprite)
    {
        sprite = null;
        return feature != null && TryLoadFullCard(card, feature.faceIndex, out sprite);
    }

    public static bool TryLoadBackFace(CardDefinition card, out Sprite sprite)
    {
        return TryLoadFullCard(card, 1, out sprite);
    }

    internal static void CollectPreviewFaces(CardDefinition card,List<int> faces)
    {
        faces.Clear();
        if (card == null) return;
        faces.Add(0);
        if (card.features != null)
            foreach (var feature in card.features)
                if (feature != null && feature.faceIndex > 0 && !faces.Contains(feature.faceIndex))
                    faces.Add(feature.faceIndex);
        if (!faces.Contains(1) && (card.printingSplitType is "Modal" or "Transform" or "Meld" || HasBackFace(card)))
            faces.Add(1);
        faces.Sort();
    }

    public static bool HasBackFace(CardDefinition card)
    {
        return HasCardFace(card, 1);
    }

    public static bool HasCardFace(CardDefinition card, int faceIndex)
    {
        return TryFindImagePath(card, faceIndex, out _);
    }

    public static bool TryLoadCardBack(out Sprite sprite)
    {
        if (cardBackSprite != null)
        {
            sprite = cardBackSprite;
            return true;
        }

        sprite = Resources.Load<Sprite>("UI/CardBack");
        if (sprite != null)
        {
            cardBackSprite = sprite;
            return true;
        }

        Texture2D texture = Resources.Load<Texture2D>("UI/CardBack");
        if (texture == null) return false;

        cardBackSprite = Sprite.Create(texture, new Rect(0f, 0f, texture.width, texture.height), new Vector2(0.5f, 0.5f), 100f);
        cardBackSprite.name = "CardBack";
        sprite = cardBackSprite;
        return true;
    }

    public static string GetExpectedRelativePath(CardDefinition card)
    {
        return GetExpectedRelativePath(card, 0);
    }

    public static string GetExpectedRelativePath(CardDefinition card, int faceIndex)
    {
        if (faceIndex < 0
            || !PrintingKeyUtility.TryGetPrinting(card, out string setCode, out string collectorNumber))
        {
            return string.Empty;
        }

        return PrintingKeyUtility.BuildImagePath(
            FolderName,
            setCode,
            collectorNumber,
            faceIndex,
            ".png");
    }

    public static void ClearCache()
    {
        foreach (CacheEntry entry in System.Linq.Enumerable.Concat(Cache.Values,ThumbnailCache.Values))
        {
            if (entry.Sprite == null) continue;
            Texture2D texture = entry.Sprite.texture;
            UnityEngine.Object.Destroy(entry.Sprite);
            if (texture != null) UnityEngine.Object.Destroy(texture);
        }
        Cache.Clear();ThumbnailCache.Clear();fullBytes=thumbnailBytes=0;
        ResetMissingImages();
        DisplayedFullCards.Clear();
        DisplayedFrames.Clear();
        FailedFiles.Clear();
        cardBackSprite = null;
    }

    private static Sprite LoadSprite(string path,bool thumbnail=false)
    {
        var cache=thumbnail?ThumbnailCache:Cache;
        var info = new FileInfo(path);
        string fullPath = info.FullName;
        if (cache.TryGetValue(fullPath, out CacheEntry cached)
            && cached.LastWriteTicks == info.LastWriteTimeUtc.Ticks
            && cached.Length == info.Length
            && cached.Sprite != null)
        {
            cached.LastUse=++cacheClock;
            return cached.Sprite;
        }

        try
        {
            byte[] bytes = File.ReadAllBytes(fullPath);
            var texture = new Texture2D(2, 2, TextureFormat.RGBA32, !thumbnail)
            {
                name = $"CardImage_{info.Directory?.Name}_{Path.GetFileNameWithoutExtension(info.Name)}",
                filterMode = FilterMode.Trilinear,
                // Full card scans are also mapped onto tilted world cards.
                // Anisotropic sampling keeps those prints clearer at an angle.
                anisoLevel = thumbnail ? 1 : 8,
                // Preserve fine printed strokes in flat previews as well as on the table.
                // Mipmaps and anisotropic filtering still cover oblique views.
                mipMapBias = thumbnail ? ThumbnailMipBias : -.25f,
                wrapMode = TextureWrapMode.Clamp
            };
            if (!texture.LoadImage(bytes, false))
            {
                UnityEngine.Object.Destroy(texture);
                WarnFailed(fullPath, "unsupported or invalid image data");
                return null;
            }
            texture=PrepareScan(texture,thumbnail);
            // Filter from downsampled levels when full-resolution card scans appear as small tiles.
            if(texture.isReadable)texture.Apply(updateMipmaps: true, makeNoLongerReadable: true);

            Sprite loaded = Sprite.Create(texture, new Rect(0f, 0f, texture.width, texture.height), new Vector2(0.5f, 0.5f), 100f);
            loaded.name = texture.name;

            if (cached?.Sprite != null)
            {
                if(thumbnail)thumbnailBytes-=cached.Bytes;else fullBytes-=cached.Bytes;
                Texture2D oldTexture = cached.Sprite.texture;
                UnityEngine.Object.Destroy(cached.Sprite);
                if (oldTexture != null) UnityEngine.Object.Destroy(oldTexture);
            }

            long size=UnityEngine.Profiling.Profiler.GetRuntimeMemorySizeLong(texture);
            if(thumbnail)thumbnailBytes+=size;else fullBytes+=size;
            cache[fullPath] = new CacheEntry
            {
                Sprite = loaded,
                LastWriteTicks = info.LastWriteTimeUtc.Ticks,
                Length = info.Length,Bytes=size,LastUse=++cacheClock
            };
            FailedFiles.Remove(fullPath);
            return loaded;
        }
        catch (Exception exception)
        {
            WarnFailed(fullPath, exception.Message);
            return null;
        }
    }

    // Exact printing only: download status must never mistake a fallback for an installed version.
    public static bool TryFindImagePath(CardDefinition card, int faceIndex, out string path, bool includeCustom = true)
    {
        foreach(var candidate in ExactImagePaths(card,faceIndex,includeCustom))
        {
            path=candidate;
            return true;
        }
        path = string.Empty;
        return false;
    }

    private static IEnumerable<string> ExactImagePaths(CardDefinition card,int faceIndex,bool includeCustom)
    {
        if (faceIndex < 0
            || !PrintingKeyUtility.TryGetPrinting(card, out string setCode, out string collectorNumber))
        {
            yield break;
        }

        if (includeCustom && CardArtImportService.TryGetPath(card, faceIndex, out string custom)) yield return custom;

        foreach (string root in EnumerateLanguageRoots())
        foreach (string folder in InstalledSetFolders(root,setCode))
        {
            for (int i = 0; i < Extensions.Length; i++)
            {
                string candidate = PrintingKeyUtility.BuildImagePath(
                    root,
                    folder,
                    collectorNumber,
                    faceIndex,
                    Extensions[i]);
                if (!File.Exists(candidate)) continue;
                yield return candidate;
            }
        }

    }

    // Installed localized scans share the exact printing/face key. Fall back only
    // to other local scans when no image exists in the selected language.
    private static IEnumerable<string> EnumerateLanguageRoots()
    {
        string language = GamePreferences.Language;
        if (language == "zh-CN" || language == "ja-JP")
            foreach (string root in EnumerateRoots()) yield return Path.Combine(root, language);
        foreach (string root in EnumerateRoots()) yield return root;
        if (language != "zh-CN")
            foreach (string root in EnumerateRoots()) yield return Path.Combine(root, "zh-CN");
    }

    private static IEnumerable<string> EnumerateRoots()
    {
        foreach(string root in ImageRoots())
        {
            string hd = Path.Combine(root, "HD");
            if(ImageDirectoryExists(hd))yield return hd;
            if(ImageDirectoryExists(root))yield return root;
        }
    }

    private static void EnsureDirectory(string path)
    {
        try
        {
            Directory.CreateDirectory(path);
        }
        catch (Exception exception)
        {
            Debug.LogWarning($"Could not create card image directory '{path}': {exception.Message}");
        }
    }

    private static void WarnFailed(string path, string reason)
    {
        if (!FailedFiles.Add(path)) return;
        Debug.LogWarning($"Could not load card image '{path}': {reason}");
    }
}
