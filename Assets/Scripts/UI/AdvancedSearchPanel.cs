using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed class AdvancedSearchPanel : MonoBehaviour
{
    AdvancedCardSearch draft;
    Dropdown template;
    RectTransform content;
    Text message;
    Button apply;
    GameObject setPicker;
    Action<AdvancedCardSearch> submit;
    bool commanderAvailable,companionAvailable;
    readonly List<Action> read = new List<Action>();
    readonly List<Action> colorLabels = new List<Action>();
    void OnEnable() { GamePreferences.Changed += RefreshColorLabels; }
    void OnDisable() { GamePreferences.Changed -= RefreshColorLabels; }
    void RefreshColorLabels() { foreach (var refresh in colorLabels) refresh(); }
    public static void Show(Canvas canvas, Dropdown dropdownTemplate, AdvancedCardSearch state, Action<AdvancedCardSearch> submit, bool commanderAvailable = false, bool companionAvailable = false)
    {
        if (!Application.isPlaying) return;
        var overlay = ReplayWidgets.Panel(canvas.transform, "AdvancedSearch", 0, 0, 0, 0, MenuVisualTheme.DialogShade);
        overlay.gameObject.hideFlags = HideFlags.DontSaveInEditor;
        overlay.anchorMin = Vector2.zero; overlay.anchorMax = Vector2.one; overlay.offsetMin = overlay.offsetMax = Vector2.zero;
        var view = overlay.gameObject.AddComponent<AdvancedSearchPanel>();
        view.template = dropdownTemplate; view.submit = submit;
        view.commanderAvailable=commanderAvailable;view.companionAvailable=companionAvailable;
        view.Build(state.Copy());
    }
    void Build(AdvancedCardSearch state)
    {
        colorLabels.Clear();
        draft = state;
        var panel = ReplayWidgets.Panel(transform, "SearchPanel", 0, 0, 1120, 940, Color.white);
        var heading = ReplayWidgets.Label(panel, "高级搜索", 0, 424, 1032, 48, 31);
        MenuVisualTheme.StyleDeckDialogSurface(panel, heading);
        ReplayWidgets.Label(panel, "条件同时生效；留空表示不限", 0, 378, 1032, 38, 17);
        var viewport = ReplayWidgets.Panel(panel, "Viewport", 0, 0, 1040, 700, MenuVisualTheme.ArchivePanel);
        viewport.gameObject.AddComponent<RectMask2D>();
        var scroll = viewport.gameObject.AddComponent<ScrollRect>();
        content = ReplayWidgets.Rect(viewport, "Fields", 0, 0, 1020, 1472);
        content.anchorMin = content.anchorMax = new Vector2(.5f, 1); content.pivot = new Vector2(.5f, 1);
        scroll.viewport = viewport; scroll.content = content; scroll.horizontal = false;
        scroll.movementType = ScrollRect.MovementType.Clamped; scroll.scrollSensitivity = 45;
        var track = ReplayWidgets.Panel(panel, "ScrollTrack", 534, 0, 20, 700, MenuVisualTheme.Recess);
        var bar = track.gameObject.AddComponent<Scrollbar>();
        var handle = ReplayWidgets.Panel(track, "Handle", 0, 0, 0, 0, MenuVisualTheme.Stone);
        handle.anchorMin = Vector2.zero; handle.anchorMax = Vector2.one; handle.offsetMin = handle.offsetMax = Vector2.zero;
        bar.handleRect = handle; bar.targetGraphic = handle.GetComponent<Image>(); bar.direction = Scrollbar.Direction.BottomToTop;
        scroll.verticalScrollbar = bar;
        MenuVisualTheme.StyleDeckScrollThumb(bar);
        Field(0, 0, "卡名", draft.Name, v => draft.Name = v);
        Field(1, 0, "效果文本", draft.Rules, v => draft.Rules = v);
        Heading(1, 1, DeckCompanion.Text("牌组适配（可关闭）","Deck fit (optional)","デッキ適合（任意）"));
        ConstructionToggle("CommanderFit",DeckCompanion.Text("主将适配","Commander fit","統率者適合"),130,draft.CommanderFit,commanderAvailable,v=>draft.CommanderFit=v);
        ConstructionToggle("CompanionFit",DeckCompanion.Text("行侣适配","Companion fit","相棒適合"),390,draft.CompanionFit,companionAvailable,v=>draft.CompanionFit=v);
        TypeField();
        ColorRow(0, 2, "颜色", draft.Colors, v => draft.Colors = v);
        ColorRow(1, 2, "颜色标识", draft.Identity, v => draft.Identity = v);
        string[] modes = { "包含任意所选颜色", "包含全部所选颜色", "恰好这些颜色", "仅使用所选颜色（含无色）" };
        Choice(0, 3, "颜色匹配", modes, draft.ColorMode, v => draft.ColorMode = v);
        Choice(1, 3, "颜色标识匹配", modes, draft.IdentityMode, v => draft.IdentityMode = v);
        NumberField(0, 4, "法术力值（例如 <=3）", draft.Value, v => draft.Value = v);
        Field(1, 4, "费用符号（例如 {U}{U}）", draft.Mana, v => draft.Mana = v, true);
        NumberField(0, 5, "力量（例如 >=2）", draft.Power, v => draft.Power = v);
        NumberField(1, 5, "防御力（例如 >=2）", draft.Toughness, v => draft.Toughness = v);
        NumberField(0, 6, "忠诚度", draft.Loyalty, v => draft.Loyalty = v);
        Choice(1, 6, "稀有度", new[] { "不限", "普通", "非普通", "稀有", "秘稀", "特殊", "奖励" }, draft.Rarity, v => draft.Rarity = v);
        var sets = Field(0, 7, "系列（可多选）", draft.Sets, v => draft.Sets = v);
        var setsRect=(RectTransform)sets.transform;setsRect.sizeDelta=new Vector2(328,52);setsRect.anchoredPosition+=new Vector2(-82,0);
        sets.textComponent.rectTransform.sizeDelta=new Vector2(304,46);
        var browse=ReplayWidgets.Button(content,"系列一览",X(0)+170,-7*112-70,152,()=>OpenSets(sets));
        MenuVisualTheme.StyleDeckTool(browse);
        ((RectTransform)browse.transform).anchorMin=((RectTransform)browse.transform).anchorMax=new Vector2(.5f,1);
        Field(1, 7, "画师", draft.Artist, v => draft.Artist = v);
        Field(0, 8, "发行起日（YYYY-MM-DD）", draft.From, v => draft.From = v);
        Field(1, 8, "发行止日（YYYY-MM-DD）", draft.To, v => draft.To = v);
        FormatChoice();
        Choice(1, 9, "合法性", new[] { "合法", "限一", "禁止" }, draft.Status, v => draft.Status = v);
        Choice(0, 10, "卡牌版式", new[] { "不限", "普通版式", "转化双面", "模式双面", "历险", "连体", "倒转", "融合", "传纪", "职业" }, draft.Layout, v => draft.Layout = v);
        Choice(1, 10, "卡牌来源", new[] { "全部内容", "官方卡牌", "DIY 卡牌" }, draft.Source, v => draft.Source = v);
        Choice(0, 11, "排序", new[] {
            DeckCompanion.Text("默认（颜色、类别、法术力值）", "Default (color, type, mana value)", "既定（色、タイプ、マナ総量）"),
            "卡名", "法术力值升序", "发行日期降序" }, draft.Sort, v => draft.Sort = v);
        Choice(1, 11, "重印版本", new[] { "显示全部版本", "每张卡只显示一个版本" }, draft.Unique ? 1 : 0, v => draft.Unique = v == 1);
        PlatformRow(12);
        message = ReplayWidgets.Label(panel, "正在读取筛选资料…", 0, -378, 1032, 42, 16);
        MenuVisualTheme.StyleDeckTool(ReplayWidgets.Button(panel, "重置", -358, -432, 240, () =>
        { Destroy(panel.gameObject); read.Clear(); Build(new AdvancedCardSearch()); }));
        apply = ReplayWidgets.Button(panel, "查看结果", 0, -432, 240, Apply, true);
        MenuVisualTheme.StyleDeckTool(apply,true);
        MenuVisualTheme.StyleDeckTool(ReplayWidgets.Button(panel, "取消", 358, -432, 240, () => Destroy(gameObject)));
        apply.interactable = false;
        GamePreferences.BindScene();
        Load();
    }
    async void Load()
    {
        var button = apply; var label = message;
        try
        {
            await CardSearchMetadata.LoadAsync();
            if (button == null) return;
            button.interactable = true;
            label.text = "未收录平台或合法性资料的版本不参与搜索";
        }
        catch (Exception ex)
        {
            Debug.LogException(ex);
            if (label != null) label.text = "筛选资料读取失败，请关闭后重试";
        }
    }
    void Apply()
    {
        foreach (var get in read) get();
        try { submit(draft.Copy()); Destroy(gameObject); }
        catch (FormatException ex) { message.text = GamePreferences.T(ex.Message); }
    }
    void Update() { if (Input.GetKeyDown(KeyCode.Escape)) { if(setPicker!=null){Destroy(setPicker);return;} if(!GetComponentsInChildren<SearchInsertionMenu>().Any(m => m.IsOpen)) Destroy(gameObject); } }
    static float X(int col) => col == 0 ? -260 : 260;
    const float TypeAddWidth = 48, TypeControlHeight = 44;
    void TypeField()
    {
        const float modeWidth = 92, gap = 8;
        const float width = 492 - modeWidth - TypeAddWidth - 2 * gap;
        var tags = new List<(string name, RectTransform rect)>();
        var input = Field(0, 1, "类别与副类别", "", null, false);
        // Pasting a list must not silently truncate the last term.
        input.characterLimit = 0;
        var box = (RectTransform)input.transform;
        box.pivot = new Vector2(0, 1);
        box.anchoredPosition = new Vector2(-506, -156);
        var mode = Choice(0, 1, "类别匹配", new[] {
            DeckCompanion.Text("全部", "All", "全て"), DeckCompanion.Text("任一", "Any", "任意")
        }, draft.AnyType ? 1 : 0, v => draft.AnyType = v == 1, false);
        var modeRect = (RectTransform)mode.transform;
        modeRect.anchoredPosition = new Vector2(box.anchoredPosition.x + width + gap + modeWidth / 2, -182 + TypeControlHeight / 2);
        modeRect.sizeDelta = new Vector2(modeWidth, TypeControlHeight);
        mode.GetComponentInChildren<DropdownChevron>().SetCompactCaption(mode);
        mode.captionText.GetComponent<PreferenceText>().SetBaseSize(16);
        mode.itemText.GetComponent<PreferenceText>().SetBaseSize(16);

        // Keep the rest of the form together when the selected tags wrap.
        var fields = content;
        var below = ReplayWidgets.Rect(fields, "BelowTypes", 0, 0, fields.sizeDelta.x, fields.sizeDelta.y);
        below.anchorMin = below.anchorMax = below.pivot = new Vector2(.5f, 1);
        content = below;
        var menu = input.GetComponent<SearchInsertionMenu>();
        menu.HasType = name => tags.Any(t => string.Equals(t.name, name, StringComparison.OrdinalIgnoreCase));
        menu.AddType = name => { Add(name); Layout(); RevealLastRow(); };
        input.onValueChanged.AddListener(_ => { Layout(); RevealLastRow(); });
        input.onEndEdit.AddListener(text =>
        {
            if (string.IsNullOrWhiteSpace(text) || !input.isActiveAndEnabled) return;
            Commit(text);
            RevealLastRow();
        });
        read.Add(() =>
        {
            Commit(input.text);
            draft.Type = string.Join(" ", tags.Select(t => t.name));
        });
        Commit(draft.Type);
        Layout();

        void Commit(string text)
        {
            if (string.IsNullOrEmpty(text) || !input.isActiveAndEnabled) return;
            input.SetTextWithoutNotify("");
            foreach (var term in AdvancedCardSearch.TypeTerms(text)) Add(term);
            Layout();
        }
        void Add(string name)
        {
            if (menu.HasType(name)) return;
            var tag = ReplayWidgets.Panel(box, "TypeTag_" + name, 0, 0, 0, 38, MenuVisualTheme.Raised);
            tag.anchorMin = tag.anchorMax = tag.pivot = new Vector2(0, 1);
            ObsidianArenaTheme.EnsureOutline(tag.GetComponent<Image>(), MenuVisualTheme.MistBlue, Vector2.one);
            var label = ReplayWidgets.Label(tag, name, -14, 0, 0, 36, 18, TextAnchor.MiddleCenter);
            label.GetComponent<PreferenceText>().Literal = true;
            float w = Mathf.Min(width - 12, Mathf.Ceil(label.preferredWidth) + 46);
            label.rectTransform.sizeDelta = new Vector2(w - 38, 36);
            label.horizontalOverflow = HorizontalWrapMode.Wrap;
            float h = Mathf.Max(38, Mathf.Ceil(label.preferredHeight) + 4);
            label.rectTransform.sizeDelta = new Vector2(w - 38, h);
            tag.sizeDelta = new Vector2(w, h);
            var remove = ReplayWidgets.Button(tag, "×", w / 2 - 17, 0, 34, () =>
            {
                tags.RemoveAll(t => t.rect == tag);
                tag.gameObject.SetActive(false);
                Destroy(tag.gameObject);
                Layout();
            });
            remove.name = "RemoveType_" + name;
            remove.image.color = Color.clear;
            ((RectTransform)remove.transform).sizeDelta = new Vector2(34, 38);
            remove.GetComponentInChildren<Text>().rectTransform.sizeDelta = new Vector2(32, 36);
            tags.Add((name, tag));
        }
        void Layout()
        {
            float x = 6, y = 0, rowHeight = 38;
            foreach (var tag in tags)
            {
                if (x + tag.rect.sizeDelta.x > width - 6) { x = 6; y += rowHeight + 6; rowHeight = 38; }
                tag.rect.anchoredPosition = new Vector2(x, -7 - y);
                rowHeight = Mathf.Max(rowHeight, tag.rect.sizeDelta.y);
                x += tag.rect.sizeDelta.x + 6;
            }
            // Don't reserve a blank row after the last tag. Expand while typing.
            if (input.text.Length > 0 && width - x < 104) { x = 6; y += rowHeight + 6; rowHeight = 38; }
            x = Mathf.Min(x, width - 14);
            float extraHeight = y + rowHeight - 38;
            box.sizeDelta = new Vector2(width, 52 + extraHeight);
            var text = input.textComponent.rectTransform;
            text.anchorMin = text.anchorMax = text.pivot = new Vector2(0, 1);
            text.anchoredPosition = new Vector2(x + 4, -3 - y);
            text.sizeDelta = new Vector2(width - x - 10, 46);
            below.anchoredPosition = new Vector2(0, -extraHeight);
            fields.sizeDelta = below.sizeDelta + new Vector2(0, extraHeight);
        }
        void RevealLastRow()
        {
            var scroll = fields.GetComponentInParent<ScrollRect>();
            float bottom = box.rect.height - box.anchoredPosition.y;
            float delta = bottom + 8 - scroll.viewport.rect.height - fields.anchoredPosition.y;
            if (delta <= 0) return;
            scroll.StopMovement();
            fields.anchoredPosition += Vector2.up * delta;
        }
    }
    void ConstructionToggle(string name,string label,float x,bool selected,bool available,Action<bool> assign)
    {
        var toggle = FilterToggle(name, label, x, -182, 236, selected && available, available, literalLabel: true);
        read.Add(()=>assign(toggle.isOn&&available));
    }
    Toggle FilterToggle(string name, string label, float x, float y, float width, bool selected, bool available, bool literalLabel = false)
    {
        var rect = ReplayWidgets.Panel(content, name, x, y, width, 46, MenuVisualTheme.Panel);
        rect.anchorMin = rect.anchorMax = new Vector2(.5f, 1);
        var toggle = rect.gameObject.AddComponent<Toggle>();
        toggle.interactable = available;
        MenuVisualTheme.StyleArchiveControl(toggle);
        var box = ReplayWidgets.Panel(rect, "Box", 24 - width / 2, 0, 22, 22, MenuVisualTheme.Recess);
        box.GetComponent<Image>().raycastTarget = false;
        ObsidianArenaTheme.EnsureOutline(box.GetComponent<Image>(), MenuVisualTheme.MistBlue, Vector2.one);
        var check = ReplayWidgets.Label(box, "✓", 0, 0, 28, 32, 21, TextAnchor.MiddleCenter);
        MenuTypography.Use(check, MenuTypography.Face.Control);
        check.color = MenuVisualTheme.Silver;
        toggle.graphic = check;
        var text = ReplayWidgets.Label(rect, label, 20, 0, width - 58, 44, 17);
        MenuTypography.Use(text, MenuTypography.Face.Control);
        text.GetComponent<PreferenceText>().Literal = literalLabel;
        text.color=available?MenuVisualTheme.ArchivePaper:MenuVisualTheme.Stone;
        toggle.SetIsOnWithoutNotify(selected);
        return toggle;
    }
    void PlatformRow(int row)
    {
        Heading(0,row,"平台");
        int mask=draft.Games;
        string[] names={"纸质","MTGA","MO"};
        for(int i=0;i<3;i++)
        {
            int bit=1<<i;
            var toggle = FilterToggle("Platform_" + names[i], names[i],
                -330 + i * 330, -row * 112 - 70, 300, (mask & bit) != 0, true);
            toggle.onValueChanged.AddListener(on=>mask=on?mask|bit:mask&~bit);
        }
        read.Add(()=>draft.Games=mask);
    }
    void Heading(int col, int row, string title)
    {
        var label = ReplayWidgets.Label(content, title, X(col), -row * 112 - 24, 492, 34, 17);
        MenuTypography.Use(label, MenuTypography.Face.Control);
        label.color = MenuVisualTheme.MistBlue;
        label.rectTransform.anchorMin = label.rectTransform.anchorMax = new Vector2(.5f, 1);
        label.horizontalOverflow = HorizontalWrapMode.Overflow;
    }
    static readonly string[] Comparisons = { ">", ">=", "<", "<=", "=", "!=", "&", "|" };
    static bool Connector(char c) => c is '&' or '|' or '＆' or '｜';
    static int ClauseStart(string text, int caret)
    {
        while (caret > 0 && !Connector(text[caret - 1])) caret--;
        return caret;
    }
    static int NumberStart(string text, int start)
    {
        while (start < text.Length && (char.IsWhiteSpace(text[start]) || "><=!".IndexOf(text[start]) >= 0)) start++;
        return start;
    }
    public static string InsertComparison(string text, int caret, string token, out int next)
    {
        caret = Mathf.Clamp(caret, 0, text.Length);
        if (token is "&" or "|")
        {
            // A second click switches the connector instead of adding an empty condition.
            if (caret > 0 && Connector(text[caret - 1])) caret--;
            int end = caret < text.Length && Connector(text[caret]) ? caret + 1 : caret;
            next = caret + 1;
            return text.Substring(0, caret) + token + text.Substring(end);
        }
        int start = ClauseStart(text, caret);
        int number = NumberStart(text, start);
        next = start + token.Length + Math.Max(0, caret - number);
        return text.Substring(0, start) + token + text.Substring(number);
    }

    void NumberField(int col, int row, string title, string value, Action<string> assign)
    {
        var input = Field(col, row, title, value, assign);
        var box = (RectTransform)input.transform;
        box.sizeDelta = new Vector2(328, 52);
        box.anchoredPosition += new Vector2(-82, 0);
        input.textComponent.rectTransform.sizeDelta = new Vector2(304, 46);

        var labels = new[] {
            DeckCompanion.Text("大于", "Greater", "より大きい"), DeckCompanion.Text("大于等于", "At least", "以上"),
            DeckCompanion.Text("小于", "Less", "より小さい"), DeckCompanion.Text("小于等于", "At most", "以下"),
            DeckCompanion.Text("等于", "Equal", "等しい"), DeckCompanion.Text("不等于", "Not equal", "等しくない"),
            DeckCompanion.Text("且", "AND", "かつ"), DeckCompanion.Text("或", "OR", "または")
        };
        for (int i = 0; i < labels.Length; i++) labels[i] = Comparisons[i] + "  " + labels[i];
        var menu = Choice(col, row, "Compare_" + title, labels, 0, null, false);
        var rect = (RectTransform)menu.transform;
        rect.anchoredPosition += new Vector2(170, 0);
        rect.sizeDelta = new Vector2(152, 52);
        // Keep the caption separate from Dropdown.RefreshShownValue on re-enable and rebind.
        menu.captionText.gameObject.SetActive(false);
        var caption = ReplayWidgets.Label(menu.transform, "插入", -6, 0, 112, 46, 18, TextAnchor.MiddleCenter);
        MenuTypography.Use(caption, MenuTypography.Face.Control);
        caption.color = MenuVisualTheme.ArchivePaper;
        float rowHeight = menu.itemText.GetComponentInParent<Toggle>(true).GetComponent<RectTransform>().rect.height;
        menu.template.SetSizeWithCurrentAnchors(RectTransform.Axis.Vertical, rowHeight * labels.Length + 12);
        menu.itemText.GetComponent<PreferenceText>().SetBaseSize(16);
        menu.itemText.supportRichText = false;
        int caret = input.text.Length;
        input.onEndEdit.AddListener(text => caret = Mathf.Clamp(input.selectionFocusPosition, 0, text.Length));
        input.onValueChanged.AddListener(text => caret = text.Length);
        var placeholder = new Dropdown.OptionData();
        ResetSelection();
        menu.onValueChanged.AddListener(index =>
        {
            string changed = InsertComparison(input.text, caret, Comparisons[index], out int next);
            input.SetTextWithoutNotify(changed);
            caret = Math.Min(next, input.text.Length);
            ResetSelection();
            StartCoroutine(FocusNumber(input, caret));
        });

        void ResetSelection()
        {
            // uGUI clamps negative indices to zero and ignores repeat selections.
            // Park the selection outside the visible commands, including when reusing the same operator.
            menu.options.Add(placeholder);
            menu.SetValueWithoutNotify(labels.Length);
            menu.options.RemoveAt(labels.Length);
        }
    }

    static System.Collections.IEnumerator FocusNumber(InputField input, int caret)
    {
        // Dropdown.Hide restores its own focus. Wait for InputField's select-all before moving the caret.
        yield return null;
        if (!input || !input.isActiveAndEnabled) yield break;
        input.Select();
        input.ActivateInputField();
        yield return null;
        if (input && input.isFocused)
        {
            input.selectionAnchorPosition = input.selectionFocusPosition = caret;
            input.ForceLabelUpdate();
        }
    }

    InputField Field(int col, int row, string title, string value, Action<string> assign, bool? manaInsertion = null)
    {
        Heading(col, row, title);
        var input = ReplayWidgets.Input(content, value, X(col), -row * 112 - 70, 492);
        MenuVisualTheme.StyleSearchInput(input);
        input.gameObject.name = "Search_" + title;
        var rect = (RectTransform)input.transform; rect.anchorMin = rect.anchorMax = new Vector2(.5f, 1);
        if (manaInsertion.HasValue)
        {
            rect.sizeDelta = new Vector2(328, 52); rect.anchoredPosition += new Vector2(-82, 0);
            input.textComponent.rectTransform.sizeDelta = new Vector2(304, 46);
            float buttonWidth = manaInsertion.Value ? 152 : TypeAddWidth;
            var insert = ReplayWidgets.Button(content, manaInsertion.Value ? "插入" : "＋", X(col) + 246 - buttonWidth / 2, -row * 112 - 70, buttonWidth, null);
            MenuVisualTheme.StyleDeckTool(insert);
            var insertRect = (RectTransform)insert.transform;
            insertRect.anchorMin = insertRect.anchorMax = new Vector2(.5f, 1);
            if (manaInsertion.Value)
            {
                var chevron = ReplayWidgets.Rect(insertRect, "Chevron", buttonWidth / 2 - 16, 0, 14, 14);
                chevron.gameObject.AddComponent<CanvasRenderer>();
                chevron.gameObject.AddComponent<DropdownChevron>().color = MenuVisualTheme.ArchivePaper;
            }
            else
            {
                insert.name = "AddType";
                insertRect.sizeDelta = new Vector2(buttonWidth, TypeControlHeight);
                insert.GetComponentInChildren<Text>().rectTransform.sizeDelta = insertRect.sizeDelta;
            }
            var menu = input.gameObject.AddComponent<SearchInsertionMenu>();
            menu.Initialize(input, insert, transform, manaInsertion.Value);
        }
        if (assign != null) read.Add(() => assign(input.text.Trim()));
        return input;
    }
    void OpenSets(InputField target)
    {
        if (setPicker == null) setPicker = SetBrowserPanel.Show(transform, target);
    }
    void FormatChoice()
    {
        string selected=draft.Format>0 ? DeckFormatLegality.Keys[draft.Format-1] : null;
        var keys=CommanderFormatMenu.DeckFamilies;
        int initial=Array.IndexOf(keys,CommanderFormatMenu.Family(selected))+1;
        var family=Choice(0,9,"赛制",new[]{"不限"}.Concat(keys.Select(CommanderFormatMenu.FamilyLabel)).ToArray(),initial,null);
        var variant=Instantiate(family,content,false);
        variant.name="Search_CommanderVariant";
        variant.onValueChanged=new Dropdown.DropdownEvent();
        variant.ClearOptions();
        variant.AddOptions(CommanderFormatMenu.Variants.Select(CommanderFormatMenu.VariantLabel).ToList());
        string rule=DeckCommander.IsFormat(selected) ? selected : "commander";
        variant.SetValueWithoutNotify(Array.IndexOf(CommanderFormatMenu.Variants,rule));
        var a=(RectTransform)family.transform;
        var b=(RectTransform)variant.transform;
        var banlist=Instantiate(variant,content,false);
        banlist.name="Search_CommanderBanlist";
        banlist.ClearOptions();
        var lists=CommanderFormatMenu.BanlistOptions.ToList();
        bool historical=DeckCommander.IsFormat(selected)&&draft.Banlist!=DeckFormatLegality.Current
            && draft.Banlist!=DeckFormatLegality.Latest(selected);
        if(historical)lists.Add(draft.Banlist);
        banlist.AddOptions(lists);
        banlist.SetValueWithoutNotify(draft.CommanderNoBanlist ? 1 : historical ? 2 : 0);
        if(historical)variant.onValueChanged.AddListener(_=>{
            banlist.SetValueWithoutNotify(0);
            if(banlist.options.Count>2)banlist.options.RemoveAt(2);
            banlist.RefreshShownValue();
        });
        var c=(RectTransform)banlist.transform;
        b.anchoredPosition=new Vector2(X(0)+4,a.anchoredPosition.y);
        b.sizeDelta=new Vector2(132,b.sizeDelta.y);
        c.anchoredPosition=new Vector2(X(0)+163,a.anchoredPosition.y);
        c.sizeDelta=new Vector2(166,c.sizeDelta.y);
        void Arrange(int value) {
            bool show=value>0 && keys[value-1]=="commander";
            variant.gameObject.SetActive(show);
            banlist.gameObject.SetActive(show);
            a.anchoredPosition=new Vector2(X(0)-(show?159:0),a.anchoredPosition.y);
            a.sizeDelta=new Vector2(show?174:492,a.sizeDelta.y);
        }
        family.onValueChanged.AddListener(Arrange);
        Arrange(initial);
        read.Add(()=>{
            string familyKey=family.value==0 ? null : keys[family.value-1];
            string variantKey=CommanderFormatMenu.Variants[variant.value];
            draft.Format=Array.IndexOf(DeckFormatLegality.Keys,CommanderFormatMenu.Format(familyKey,variantKey))+1;
            draft.CommanderNoBanlist=familyKey=="commander" && banlist.value==1;
            if(familyKey!="commander" || banlist.value!=2)draft.Banlist=DeckFormatLegality.Current;
        });
    }

    Dropdown Choice(int col, int row, string title, string[] options, int selected, Action<int> assign, bool showHeading = true)
    {
        if (showHeading) Heading(col, row, title);
        var dropdown = Instantiate(template, content, false);
        dropdown.gameObject.name = "Search_" + title; dropdown.gameObject.SetActive(true);
        dropdown.onValueChanged = new Dropdown.DropdownEvent();
        var rect = (RectTransform)dropdown.transform;
        rect.anchorMin = rect.anchorMax = rect.pivot = new Vector2(.5f, 1);
        rect.anchoredPosition = new Vector2(X(col), -row * 112 - 44); rect.sizeDelta = new Vector2(492, 52);
        dropdown.ClearOptions(); dropdown.AddOptions(options.Select(GamePreferences.T).ToList());
        dropdown.SetValueWithoutNotify(selected); dropdown.RefreshShownValue();
        MenuVisualTheme.StyleArchiveDropdown(dropdown);
        dropdown.captionText.resizeTextForBestFit = false;
        dropdown.captionText.GetComponent<PreferenceText>()?.SetBaseSize(18);
        dropdown.itemText.GetComponent<PreferenceText>()?.SetBaseSize(18);
        dropdown.captionText.horizontalOverflow = HorizontalWrapMode.Overflow;
        DropdownChevron.Apply(dropdown);
        if(assign!=null)read.Add(() => assign(dropdown.value));
        return dropdown;
    }
    void ColorRow(int col, int row, string title, int selected, Action<int> assign)
    {
        Heading(col, row, title);
        int mask = selected;
        string[] names = { "W", "U", "B", "R", "G", "C" };
        var buttons = new Button[6];
        for (int i = 0; i < 6; i++)
        {
            int bit = 1 << i;
            var button = ReplayWidgets.Button(content, names[i], X(col) - 205 + i * 82, -row * 112 - 70, 74, () =>
            {
                mask = (mask & bit) != 0 ? mask & ~bit : bit == 32 ? 32 : (mask & 31) | bit;
                Refresh();
            });
            ((RectTransform)button.transform).anchorMin = ((RectTransform)button.transform).anchorMax = new Vector2(.5f, 1);
            var label=button.GetComponentInChildren<Text>();
            label.resizeTextForBestFit=false;
            label.GetComponent<PreferenceText>().Literal=true;
            PreferenceText.SetSize(label,20);
            buttons[i] = button;
        }
        void RefreshLabels() {
            string[] captions=GamePreferences.Language=="ja-JP"?new[]{"白","青","黒","赤","緑","無色"}
                :GamePreferences.Language=="en-US"?names:new[]{"白","蓝","黑","红","绿","无色"};
            for(int i=0;i<6;i++)buttons[i].GetComponentInChildren<Text>().text=captions[i];
        }
        colorLabels.Add(RefreshLabels);RefreshLabels();
        void Refresh() { for (int i = 0; i < 6; i++) MenuVisualTheme.StyleDeckTool(buttons[i],(mask & (1 << i)) != 0); }
        Refresh(); read.Add(() => assign(mask));
    }
}
