using System;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MainMenuController
{
    void ShowLibraryDelete(DeckDefinition deck)
    {
        var panel = ExchangePanel(AiText("删除卡组", "Delete deck", "デッキを削除"), new Vector2(660, 330));
        StyleDeckDialog(panel);
        var name = AddText(panel, "DeckName", deck.name, 25, MenuVisualTheme.ArchivePaper, TextAnchor.MiddleCenter);
        FitCoverLabel(name);
        name.horizontalOverflow = HorizontalWrapMode.Wrap;
        Place(name.rectTransform, new Vector2(0, 54), new Vector2(590, 66));
        var warning = AddText(panel, "Warning", AiText("确定删除这套卡组？删除后无法恢复。",
            "Delete this deck? This cannot be undone.", "このデッキを削除しますか？元には戻せません。"),
            19, MenuVisualTheme.ArchivePaper, TextAnchor.MiddleCenter);
        FitCoverLabel(warning);
        Place(warning.rectTransform, new Vector2(0, 0), new Vector2(590, 38));
        LibraryActionButtons(panel, deck, "LibraryConfirmDelete", AiText("确认删除", "Delete", "削除"), () =>
        {
            if (!DeckRepository.DeleteByName(deck.name)) throw new InvalidOperationException(LibraryChangedMessage());
            return null;
        });
    }

    void ShowLibraryName(DeckDefinition deck, bool copy)
    {
        string title = copy ? AiText("复制卡组", "Copy deck", "デッキを複製") : AiText("重命名卡组", "Rename deck", "デッキ名を変更");
        var panel = ExchangePanel(title, new Vector2(660, 330));
        StyleDeckDialog(panel);
        var input = ExchangeInput(panel, "LibraryNameInput", new Vector2(0, 35), new Vector2(586, 60));
        MenuVisualTheme.StyleSearchInput(input);
        input.characterLimit = 100;
        input.text = copy ? deck.name + AiText(" - 副本", " - Copy", " - コピー") : deck.name;
        LibraryActionButtons(panel, deck, "LibraryConfirmName", copy ? AiText("复制", "Copy", "複製") : AiText("保存", "Save", "保存"), () =>
        {
            string name = input.text.Trim();
            if (name.Length == 0) throw new InvalidOperationException(AiText("请输入卡组名。", "Enter a deck name.", "デッキ名を入力してください。"));
            if (!copy && name == deck.name) return deck.sourcePath;
            var updated = CloneDeck(deck);
            updated.name = name;
            return copy ? DeckRepository.SaveNew(updated) : DeckRepository.SaveReplacing(deck.name, updated);
        });
        input.ActivateInputField();
    }

    static string LibraryChangedMessage() => AiText("卡组已更改，请重新选择。",
        "The deck has changed. Select it again.", "デッキが変更されました。選び直してください。");

    void LibraryActionButtons(RectTransform panel, DeckDefinition deck, string buttonName, string caption, Func<string> commit)
    {
        var error = AddText(panel, "Error", "", 17, new Color(1, .55f, .5f), TextAnchor.MiddleCenter);
        FitCoverLabel(error);
        error.horizontalOverflow = HorizontalWrapMode.Wrap;
        Place(error.rectTransform, new Vector2(0, -48), new Vector2(590, 54));
        ExchangeButton(panel, "LibraryCancel", AiText("取消", "Cancel", "キャンセル"), new Vector2(-138, -112), CloseDeckExchange);
        ExchangeButton(panel, buttonName, caption, new Vector2(138, -112), () =>
        {
            string path;
            try
            {
                if (!LibraryDeckCurrent(deck)) { error.text = LibraryChangedMessage(); return; }
                path = commit();
            }
            catch (Exception e) { error.text = e.Message; return; }
            LibraryDeckChanged(path);
        }, true);
    }
}
