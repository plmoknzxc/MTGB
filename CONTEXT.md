# MTGB

MTGB is a Unity 6 deck builder and digital tabletop for Magic: The Gathering. A Rust SA process resolves matches for local play, LAN hosts and dedicated servers. See the [project overview](README.md) for installation and the [2.0.6 release notes](Tools/Release/Notes/20261231.zh-CN.txt) for shipped features.

This glossary also covers design concepts such as a standalone editor and custom content packages. Their inclusion here does not imply that they ship with the client.

## Language

**Official Magic Content**:
Cards, rules, and formats reproduced from Magic: The Gathering source material for use in MTGB.
_Avoid_: Built-in cards, default card pool

**MTGB Client Distribution**:
The MTGB client release, including the card catalog and SA runtime. Players can download card image packs separately from the update screen.
_Avoid_: DIY package, data editor

**Data Editor**:
A separately distributed application for authoring and maintaining MTGB card data.
_Avoid_: Content package, in-game editor

**DIY Content Package**:
A separately downloadable package of player-authored MTGB card content, distributed externally and installed at the same version by the authoritative match server and participating players.
_Avoid_: Client distribution, data editor

**Custom Card Effect**:
Player-authored behavior attached to a card, including behavior that can alter rules or victory conditions.
_Avoid_: DIY effect, mod

**Authoritative Match Server**:
The server process that owns match state and executes the card data and effects for the selected content version. Clients submit actions and render only the server's resulting player view.
_Avoid_: Relay server, client authority

**Match Variant**:
A configurable match structure that changes the normal rules, player count, or victory conditions.
_Avoid_: Game mode, ruleset

**Verified Rules Coverage**:
The rules, mechanics and card interactions tested in a specified build and scenario. Catalog inclusion alone does not establish rules coverage.
_Avoid_: Full official support, complete rules compatibility

**Committed Online Action**:
An action that has been accepted by an online match and cannot be undone.
_Avoid_: Reversible action, takeback

**In-Match History**:
The compact player-facing projection of significant actions and outcomes in the current match, separate from the complete replay record.
_Avoid_: Full engine trace, replay

**Match Replay**:
A recording available to participants after the match or series ends. New files store initial conditions and actions for local SA playback. Sharing the file may expose hidden information. See [replay compatibility](Replays/README.md).
_Avoid_: In-match history, engine log

**Replay Video**:
A rendered video export of a match replay that preserves its visual playback at export time.
_Avoid_: Interactive replay, in-match history

**Commander Match**:
A multiplayer Match Variant based on Magic's Commander format. Regular constructed Commander supports three to five players.
_Avoid_: EDH mode, four-player mode
