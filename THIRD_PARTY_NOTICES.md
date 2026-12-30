# Licenses and third-party material

The root MIT license covers MTGB-authored Unity client/server source code and documentation. It does not relicense third-party software, Forge-derived code, card data, fonts, artwork, trademarks or Unity itself.

| Component | License / source |
|---|---|
| MTGB-authored Unity client/server source | [MIT](LICENSE) |
| Moonlit Sanctum and Tidelights menu music | [Lost Place4](https://peritune.com/blog/2017/01/11/lost_place4/) (2017) and [Oboro](https://peritune.com/blog/2019/04/08/oboro/) (2019) by PeriTune (Sei Mutsuki), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). MTGB adjusted the volume of the official loops and re-encoded them as Ogg Vorbis. |
| Crimson Crescent Court menu and battle music | [Foreboding](https://peritune.com/blog/2022/11/15/foreboding/) and [Entangle](https://peritune.com/blog/2021/07/12/entangle/) by PeriTune, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). MTGB adjusted the volume of the official loops and re-encoded them as Ogg Vorbis. |
| Moonlit Sanctum battle music | [Heartfelt Battle](https://opengameart.org/content/heartfelt-battle-loopable-fantasy-stringspianohorn) by request. The unmodified loop recording is available under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). |
| Battlefield action sounds | Kenney's [Casino Audio](https://opengameart.org/content/54-casino-sound-effects-cards-dice-chips) and [RPG Audio](https://opengameart.org/content/50-rpg-sound-effects), [CC0](https://creativecommons.org/publicdomain/zero/1.0/). MTGB cut and mixed card, cloth, metal and impact recordings for game actions. |
| Forge-derived catalog, resources and Rogue Commander adaptations | [GNU GPL v3](ThirdParty/CardData/LICENSE), also included as `Licenses/Forge/LICENSE` in the distribution. [Provenance](ThirdParty/CardData/README.md) |
| SA battle engine and card scripts for local, LAN and dedicated-server games | [SA-engine source at the pinned revision](https://github.com/smallchao/SA-engine/tree/b49fb2d64dd91bc4cef06ae0cfcad0c2cead17a4), used under the [MIT license](Assets/StreamingAssets/SaRuntime/SA-LICENSE.txt). See the [upstream notice](Assets/StreamingAssets/SaRuntime/SA-NOTICE.txt) and [Rust dependency licenses](Assets/StreamingAssets/SaRuntime/Rust-Licenses.txt). |
| Noto CJK fonts and derived SDF assets | SIL Open Font License 1.1; [bundled notice](Assets/Fonts/Noto-OFL.txt) |
| Card-template Source Han Serif/Sans, EB Garamond, renamed LXGW symbol subset | OFL 1.1; [font sources, copyright and notices](Assets/Resources/UI/CardTemplates/Fonts/README.md) |
| Renamed BabelStone Han CJK fallback subset | Original Arphic Public License; preserve [ARPHICPL.TXT](Assets/Resources/UI/CardTemplates/Fonts/ARPHICPL.TXT) |
| Unity Editor, Unity runtime and Unity packages | Their respective Unity/package licenses; not relicensed by this repository |
| Other Maven/UPM libraries | Their original licenses and copyright notices; consult the dependency POM/package metadata and distributed notices |
| FFmpeg replay video encoder (separate executable) | GPL v3; distributed client includes `VideoTools/LICENSE`, original build README and [provenance](VideoTools/PROVENANCE.md) |
| Magic card names, rules, translations, artwork and symbols | Rights remain with their respective owners, including Wizards of the Coast; software licenses do not grant ownership of these materials |

Card data originates from [Forge 583714b](https://github.com/Card-Forge/forge/tree/583714b8bfbd9cb04f8bc39ad95861190caf7691). Expedition materials and trait definitions are adapted from [Rogue Commander 154fbc3](https://github.com/Card-Forge/forge/tree/154fbc3cae08ba640b6d909ba9f4ccc023d0bc2b). Their original attributions and license continue to apply. See [historical source manifests](ThirdParty/CardData/history/).

Current builds run SA. They retain data and acknowledgements from the historical Forge integration, including the original data license in `StreamingAssets/CardData/Construction.zip`. Historical releases that bundled the Java engine have separate Forge source archives and overlays. See [source availability and distribution](Docs/OpenSourceAndDistribution.zh-CN.md).

Card-template fonts were replaced in project Assets with the reviewed open fonts on 2026-10-14. The restricted or unverified retired font files, local backup/client payloads containing them, obsolete import artifacts and unreachable Git copies have been removed. Their hashes and family names remain solely as a denylist; Unity import/build validation and repository CI reject reintroduction. Published Git history contained none of the five retired binaries. The current desktop client and open-font update use the reviewed replacements. Other asset distribution rights remain separate.

This is an independent fan/development project and is not an official Forge, Unity or Wizards of the Coast product. Card text, artwork, names and other game material have separate rights.
