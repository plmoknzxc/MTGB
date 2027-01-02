# Card artwork chooser

The deck editor groups reprints by rules identity after applying the filters.
Use **高级搜索 → 重印版本 → 显示全部版本** to browse separate printings.
The artwork chooser shows six versions per page and opens on the saved
preference. Missing previews use the normal scan and are cached separately
under `Application.persistentDataPath/CardArtPreviews`.

Choose **下载并使用** or **设为偏好** for an installed version.
PlayerPrefs stores the choice locally by rules identity. Both the thumbnail and
the full view first check for a personal import on the current printing, then the
preferred printing in the available languages, then other scans of the same card.
Planes can also use their bundled PlanarArt image for display. Exact-printing
checks exclude these fallback images. Clearing the preference restores default
selection and keeps downloaded scans and deck entries. Failed or cancelled
downloads leave the preference unchanged.

Settings select normal or large quality for future downloads. Existing images
are preserved. The fallback source is Scryfall's image CDN; an existing
`card-images.json` custom image server is still honored.

Run `python Tools/CardData/Export-ArtSources.py` after updating the printing
catalog or local Scryfall bulk cache. It writes verified matches to
`Assets/StreamingAssets/CardArtSources.jsonl`, which ships in Unity builds.
To retain the current entries and add only verified aliases, pass
`--extend-aliases-from Assets/StreamingAssets/CardArtSources.jsonl`.
Both the exporter and importer use `card_art_matching.py` to check collector
numbers, names and face order for aliases.

## Verification (2026-09-22, Unity Editor)

- Opened Lightning Bolt's chooser: 67 versions, six items/page.
- Selected 2X2/361 for 2ED/162: `TryLoadFullCard` returned the exact selected sprite.
- Preference survived a script/domain reload; clearing it restored the original
  2ED/162 sprite. Serialized deck content was identical before and after.
- Invoked the production download/write path against the real CDN in an isolated
  `.tools/art-ui-validation/downloads` directory: validated JPEG, 80,841 bytes.
- Pre-cancelled download returned cancellation without setting a preference.
- Verified layout screenshot: `Captures/Card-Art-Chooser.png`.
- A standalone Windows player build was not run for this change.
