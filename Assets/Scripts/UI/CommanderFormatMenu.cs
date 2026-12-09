using System.Linq;

// The two N/A choices differ: a Commander deck still has a commander and 100 cards.
internal static class CommanderFormatMenu
{
    internal static readonly string[] Variants = { "duelcommander", "commander", "brawl" };
    internal static string[] BanlistOptions => new[] { DeckCompanion.Text("现行禁表", "Current list", "現行リスト"), "N/A" };
    internal static readonly string[] DeckFamilies = Families(DeckFormatLegality.Keys);
    internal static readonly string[] RoomFamilies = DeckFamilies.Append("limited").ToArray();

    internal static readonly string[] LimitedModes = {"现开","轮抓"};
    internal static string Family(string format) => DeckCommander.IsFormat(format) ? "commander" : format;
    internal static string[] Families(string[] formats) => formats.Select(Family).Distinct().ToArray();
    internal static string Format(string family, string variant) => family == "commander" ? variant : family;
    internal static string FamilyLabel(string key) => key == "commander" ? DeckCompanion.Text("指挥官", "Commander", "統率者")
        : key == "limited" ? DeckCompanion.Text("限制赛","Limited","リミテッド") : LimitedDraft.IsDraft(key) ? SealedPool.Title(key) : key == "none" ? "N/A" : GamePreferences.T(DeckFormatLegality.FormatName(key));
    internal static string SelectionLabel(string format, bool noBanlist) => DeckCommander.IsFormat(format)
        ? FamilyLabel("commander") + " · " + VariantLabel(format) + (noBanlist ? " · N/A" : "") : FamilyLabel(format);
    internal static string VariantLabel(string key) => key switch {
        "duelcommander" => DeckCompanion.Text("法禁", "Duel", "デュエル"),
        "commander" => DeckCompanion.Text("官禁", "Official", "公式"),
        "brawl" => DeckCompanion.Text("争锋", "Brawl", "ブロール"),
        _ => "N/A"
    };
}
