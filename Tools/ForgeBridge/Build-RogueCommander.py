"""Build the isolated Rogue Commander overlay for MTGB's pinned Forge engine."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[2]
VENDOR = ROOT / "ThirdParty/Forge/RogueCommander"
BASE = ROOT / ".tools/forge-proof/upstream"
RUNTIME = ROOT / "ForgeRuntime"


def replace(path, before, after):
    source = path.read_text(encoding="utf-8")
    if before not in source:
        raise ValueError(f"Missing compatibility anchor in {path.name}: {before}")
    path.write_text(source.replace(before, after), encoding="utf-8")


def build(folder):
    with zipfile.ZipFile(VENDOR / "upstream.zip") as archive:
        archive.extractall(folder)
    src = folder / "src/main/java/forge"
    game_type = src / "game/GameType.java"
    game_type.parent.mkdir(parents=True)
    shutil.copyfile(BASE / "forge-game/src/main/java/forge/game/GameType.java", game_type)
    replace(game_type, "    Quest ", '    RogueCommander (DeckFormat.RogueCommander, true, false, false, "lblRogueCommander", "lblRogueCommanderDesc"),\n    Quest ')
    fmt = src / "deck/DeckFormat.java"
    fmt.parent.mkdir()
    shutil.copyfile(ROOT / "ThirdParty/Forge/native-patches/forge/deck/DeckFormat.java", fmt)
    replace(fmt, "    CommanderDraft ", """    RogueCommander(Range.of(40,45), Range.of(0,10), 1, null,
            card -> StaticData.instance().getCommanderPredicate().test(card)) {
        @Override public boolean hasCommander() { return true; }
    },
    CommanderDraft """)
    # Achievement bookkeeping belongs to the campaign process, outside FModel's older registry.
    achievements = src / "localinstance/achievements/RogueCommanderAchievements.java"
    replace(achievements, "ForgeConstants.ROGUE_COMMANDER_ACHIEVEMENT_LIST_FILE", 'ForgeConstants.LISTS_DIR + "rogue-commander-achievements.txt"')
    replace(achievements, "    public static RogueCommanderAchievements getInstance()", "    private static class Holder { static final RogueCommanderAchievements INSTANCE = new RogueCommanderAchievements(); }\n    public static RogueCommanderAchievements getInstance()")
    replace(achievements, "(RogueCommanderAchievements) FModel.getAchievements(GameType.RogueCommander)", "Holder.INSTANCE")
    replace(achievements, 'ForgeConstants.ACHIEVEMENTS_DIR + "rogue-commander.xml"', 'forge.gamemodes.rogue.RogueIO.ROGUE_SAVE_DIR + "achievements.xml"')
    ach = src / "localinstance/achievements/Achievement.java"
    shutil.copyfile(BASE / "forge-gui/src/main/java/forge/localinstance/achievements/Achievement.java", ach)
    replace(ach, "    private ISkinImage image;", "    private boolean hidden;\n    public boolean isHidden() { return hidden; }\n    public void setHidden(boolean value) { hidden = value; }\n    private ISkinImage image;")
    # The pinned catalog has no user-hidden printings. Rogue's explicit exclusion and legality filters still apply.
    replace(src / "gamemodes/rogue/RogueDeck.java", "allCards.removeIf(StaticData.instance()::isHidden);", "")
    replace(src / "gamemodes/rogue/RogueWinLoseController.java", "GamePlayerUtil.getGuiPlayer()", "lastGame.getGame().getRegisteredPlayers().get(0).getLobbyPlayer()")
    replace(src / "gamemodes/rogue/RogueIO.java", 'ForgeConstants.USER_DIR + "rogue-commander" + ForgeConstants.PATH_SEPARATOR', 'System.getProperty("mtgb.rogue.save") + java.io.File.separator')
    hosted = src / "gamemodes/match/HostedMatch.java"
    hosted.parent.mkdir(exist_ok=True)
    shutil.copyfile(BASE / "forge-gui/src/main/java/forge/gamemodes/match/HostedMatch.java", hosted)
    replace(hosted, "private static GameRules getDefaultRules", "public static GameRules getDefaultRules")
    mulligan = Path("forge-game/src/main/java/forge/game/mulligan/MulliganService.java")
    shutil.copyfile(BASE / mulligan, folder / mulligan)
    replace(folder / mulligan, "game.getRules().hasAppliedVariant(GameType.Brawl);", "game.getRules().hasAppliedVariant(GameType.Brawl) || game.getRules().getGameType() == GameType.RogueCommander;")
    classes = folder / "classes"
    classes.mkdir()
    sources = [*src.rglob("*.java"), *(folder / "forge-game").rglob("*.java"), *(VENDOR / "bridge").glob("*.java")]
    args = folder / "sources"
    args.write_text("\n".join('"' + p.as_posix() + '"' for p in sources), encoding="utf-8")
    cp = os.pathsep.join(str(RUNTIME / p) for p in ("classes", "lib/*"))
    subprocess.run(["javac", "-encoding", "UTF-8", "-cp", cp, "-d", str(classes), "@"+str(args)], check=True)
    # Keep the jar out of lib/* so ordinary matches never load campaign-only enum or rules overrides.
    dest = RUNTIME / "assets/res/rogue"
    dest.mkdir(exist_ok=True)
    files = [(p, p.relative_to(classes).as_posix()) for p in sorted(classes.rglob("*.class"))]
    files.append((folder / "en.properties", "rogue-en.properties"))
    translations = ROOT / "Assets/StreamingAssets/CardTranslations"
    files.append((translations / "zh-CN.supplement.txt", "supplement-cards-zh.txt"))
    files.append((translations / "zh-CN.rogue.txt", "rogue-cards-zh.txt"))
    files.extend((p, p.name) for p in sorted((VENDOR / "i18n").glob("*")))
    temp_jar = dest / "campaign.jar.tmp"
    try:
        with zipfile.ZipFile(temp_jar, "w") as jar:
            for path, name in files:
                info = zipfile.ZipInfo(name)
                info.external_attr = 0o644 << 16
                jar.writestr(info, path.read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
        temp_jar.replace(dest / "campaign.jar")
    finally:
        temp_jar.unlink(missing_ok=True)
    shutil.copytree(folder / "res/rogue", dest, dirs_exist_ok=True)
    shutil.copy2(folder / "forge-gui/res/lists/rogue-commander-achievements.txt", RUNTIME / "assets/res/lists")
    lang = RUNTIME / "assets/res/languages/en-US.properties"
    existing = lang.read_text(encoding="utf-8").splitlines()
    keys = {line.partition("=")[0] for line in existing}
    addition = [line for line in (folder / "en.properties").read_text(encoding="utf-8").splitlines() if line.partition("=")[0] not in keys]
    if addition:
        with lang.open("a", encoding="utf-8") as stream:
            stream.write("\n" + "\n".join(addition) + "\n")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="mtgb-rogue-") as tmp:
        build(Path(tmp))
