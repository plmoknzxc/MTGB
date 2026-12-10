using System;
using System.Text.RegularExpressions;

public sealed partial class ForgeBattlefieldController
{
    private static bool IsDraftEmblem(ForgeCardView card) => card != null && !card.faceDown && card.emblem && card.name == "全知全能徽记";

    private CardDefinition EmblemDefinition(ForgeCardView card)
    {
        if(card==null||!card.emblem||card.faceDown||string.IsNullOrEmpty(card.tokenSourcePrintingKey))return null;
        if(!catalog.TryGetValue(card.tokenSourcePrintingKey,out var source))return null;
        return card.name=="Emblem — "+source.cardName?source:null;
    }
    private string EmblemLocalizedName(ForgeCardView card)
    {
        if (IsDraftEmblem(card)) return TapPaymentText("全知全能徽记", "Omniscience emblem", "全知の紋章");
        var source=EmblemDefinition(card);
        if(source!=null)return TapPaymentText("徽记 — ","Emblem — ","紋章 — ")+GamePreferences.CardName(source);
        // Older recordings do not always carry the emblem's source printing.
        // The generated name still identifies the public source card.
        var match=Regex.Match(card?.name??"",@"^Emblem\s*[—-]\s*(.+)$");
        return match.Success?TapPaymentText("徽记 — ","Emblem — ","紋章 — ")+GamePreferences.CardFaceName(match.Groups[1].Value):MarkerName(card);
    }
    private string EmblemLocalizedRules(ForgeCardView card)
    {
        if (IsDraftEmblem(card)) return TapPaymentText("你可以从手上施放咒语，且不支付其法术力费用。\n加{W}{U}{B}{R}{G}。每回合只能启动一次。", "You may cast spells from your hand without paying their mana costs.\nAdd {W}{U}{B}{R}{G}. Activate only once each turn.", "手札からマナ・コストを支払わずに呪文を唱えてもよい。\n{W}{U}{B}{R}{G}を加える。毎ターン１回のみ起動できる。");
        return PrintedRuleText(card,MarkerRules(card));
    }

}
