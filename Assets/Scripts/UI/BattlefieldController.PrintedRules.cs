using System;
using System.Linq;
using System.Text.RegularExpressions;

public sealed partial class BattlefieldController
{
    private string VisibleCardType(DuelCardView card)
    {
        if(card==null||card.faceDown)return GamePreferences.T("面朝下的牌");
        catalog.TryGetValue((card.copy||card.merged?card.currentArtPrintingKey:card.printingKey)??"",out var definition);
        var feature=definition?.features?.FirstOrDefault(f=>f.cardName==card.name);
        if(string.IsNullOrWhiteSpace(card.currentType))return feature!=null?GamePreferences.FeatureType(feature,card.originalType):definition!=null?GamePreferences.CardType(definition):CardTypeText.Line(card.originalType);
        return CopyTypeText(card.currentType,definition,feature);
    }
    private string PrintedCostText(DuelCardView source,string cost)
    {
        if(source==null||source.faceDown||string.IsNullOrWhiteSpace(cost))return GamePreferences.NativeText(cost);
        string Key(string value)=>Regex.Replace(value??"",@"\s+"," ").Trim().TrimEnd('.','。');
        foreach(string line in (source.originalRules??source.currentRules??"").Replace("\\n","\n").Split('\n')) {
            var keyword=Regex.Match(line.Trim(),@"^([A-Za-z][A-Za-z ]*)[—-](.+)$");
            if(!keyword.Success||Key(keyword.Groups[2].Value)!=Key(cost))continue;
            var entry=DeckKeywordGlossary.All.FirstOrDefault(e=>e.English==keyword.Groups[1].Value);
            if(entry==null)continue;
            string translated=PrintedRuleText(source,line);
            var body=Regex.Match(translated,"^"+Regex.Escape(entry.Name)+@"\s*[～〜—―:：-]\s*(.+)$");
            if(body.Success)return body.Groups[1].Value.TrimEnd('.','。');
        }
        return GamePreferences.NativeText(cost);
    }

    // Resolve the visible face, not just the physical printing's front face.
    // Only formatting and this source's self-name may differ from its rules.
    private readonly System.Collections.Generic.Dictionary<string,string> printedRuleCache=new();
    private int printedRuleRevision=-1;
    // Compare a native omission only against its own source paragraph. Never
    // remove arbitrary parentheses or costs from the text being displayed.
    private static string WithoutPrintedReminder(string text)
    {
        text=text.TrimEnd();
        while(text.EndsWith(")",StringComparison.Ordinal)||text.EndsWith("）",StringComparison.Ordinal)) {
            var brackets=new System.Collections.Generic.Stack<char>();int start=-1;
            for(int i=text.Length-1;i>=0;i--) {
                char c=text[i];
                if(c==')'||c=='）')brackets.Push(c);
                else if(c=='('||c=='（') {
                    if(brackets.Count==0||brackets.Pop()!=(c=='('?')':'）'))return text;
                    if(brackets.Count==0){start=i;break;}
                }
            }
            if(start<0)break;
            text=text.Substring(0,start).TrimEnd();
        }
        return text;
    }
    private static string WithoutPrintedCost(string text)=>Regex.Replace(text,@"^.*?[:：]\s*","");
    // A Universes Within variant can use its alternate self-name in native
    // rules while the public card identity still uses the original name.
    // Accept that name only when every other part of its full rules agrees.
    private string NormalizePrintedSelfNames(DuelCardView source,string text)
    {
        if(source==null||source.faceDown||string.IsNullOrEmpty(source.name)||string.IsNullOrEmpty(text)
            ||string.IsNullOrEmpty(source.originalRules)||!catalog.TryGetValue(source.printingKey??"",out var definition))return text;
        string Clean(string value)=>Regex.Replace((value??"").Replace("\\n","\n"),@"\s+"," ").Trim();
        string canonical=definition.cardName;
        if(string.IsNullOrEmpty(canonical)||source.name!=canonical)return text;
        var parts=Clean(definition.description).Split(new[]{canonical},StringSplitOptions.None);
        if(parts.Length<2)return text;
        string pattern="^"+Regex.Escape(parts[0])+@"(?<self>[^\r\n]{1,160}?)"+Regex.Escape(parts[1]);
        for(int i=2;i<parts.Length;i++)pattern+=@"\k<self>"+Regex.Escape(parts[i]);
        var match=Regex.Match(Clean(source.originalRules),pattern+"$");
        if(!match.Success)return text;
        string alias=match.Groups["self"].Value;
        if(alias==canonical||alias!=alias.Trim())return text;
        return Regex.Replace(text,@"(?<![\p{L}\p{N}])"+Regex.Escape(alias)+@"(?![\p{L}\p{N}])",_=>canonical);
    }
    private string PrintedRuleText(DuelCardView source,string paragraph)
    {
        if(source==null)return GamePreferences.RuleText(paragraph);
        if(source.faceDown||string.IsNullOrEmpty(paragraph))return paragraph;
        if(printedRuleRevision!=GamePreferences.Revision){printedRuleCache.Clear();printedRuleRevision=GamePreferences.Revision;}
        string key=source.printingKey+"/"+source.currentArtPrintingKey+"/"+source.name+"/"+source.originalName+"/"+source.originalRules+"/"+source.tokenSourcePrintingKey+"/"+source.effectSourcePrintingKey+"/"+paragraph;
        if(printedRuleCache.TryGetValue(key,out var text))return text;
        string creator=source.token||source.emblem?source.tokenSourcePrintingKey:null;
        if(string.IsNullOrEmpty(creator)&&source.effectMarker)creator=source.effectSourcePrintingKey;
        if(!string.IsNullOrEmpty(creator)&&catalog.TryGetValue(creator,out var origin))
            text=string.Join("\n",paragraph.Replace("\\n","\n").Split('\n').Select(line=>
                PublishedAbilityText.FromCreator(origin,line)??PrintedRuleTextCore(source,line)));
        else text=PrintedRuleTextCore(source,paragraph);
        // Generated tokens need not have an independent printing row. Apply
        // only complete known public templates, including keyword reminders.
        text=GamePreferences.RuleText(text??paragraph);
        if(printedRuleCache.Count>=1024)printedRuleCache.Clear();printedRuleCache[key]=text;
        return text;
    }
    private string PrintedRuleTextCore(DuelCardView source,string paragraph)
    {
        if(source==null||source.faceDown||string.IsNullOrEmpty(paragraph))return paragraph;
        catalog.TryGetValue((source.copy||source.merged?source.currentArtPrintingKey:source.printingKey)??"",out var definition);
        CardFeatureDefinition feature=definition?.features?.FirstOrDefault(f=>f!=null&&f.cardName==source.name);
        if(feature==null&&definition!=null&&source.name!=definition.cardName) {
            feature=definition.features?.FirstOrDefault(f=>f!=null&&f.cardName==source.originalName);
            if(feature==null&&source.copy&&!string.IsNullOrEmpty(source.currentArtPrintingKey))
                feature=definition.features?.FirstOrDefault(f=>f!=null&&f.role==CardFeatureRole.Primary&&f.faceIndex==(source.currentArtBackFace?1:0));
            else if(feature==null&&source.originalName!=definition.cardName)definition=null;
        }
        if(IsSpecializedFace(source)&&!string.IsNullOrEmpty(source.originalRules))
            feature=new CardFeatureDefinition{cardName=source.originalName??source.name,description=source.originalRules};
        if(feature==null&&definition==null) {
            // Public native faces can precede the client printing catalog.
            // Bind their own baseline; never translate changed text wholesale.
            if(string.IsNullOrEmpty(source.originalRules)||source.originalName!=source.name)return paragraph;
            feature=new CardFeatureDefinition{cardName=source.name,description=source.originalRules};
        }
        string canonical=feature?.cardName??definition.cardName;
        string[] Lines(string value)=>(value??"").Replace("\\n","\n").Split('\n',StringSplitOptions.RemoveEmptyEntries).Select(s=>s.Trim()).Where(s=>s.Length>0).ToArray();
        string Key(string value) {
            value=NormalizePrintedSelfNames(source,value??"").Replace("CARDNAME",canonical).Replace("\\n","\n");
            // The pinned Forge Oracle line misspells this card's own name.
            // Its live trigger and localized faces use Boggart Trawler.
            if(canonical=="Boggart Trawler")value=Regex.Replace(value,@"\bGoblin Trawler\b",canonical);
            value=Regex.Replace(value.Trim(),@"^(?:-\s+|[•●]\s*)","");
            // The printed loyalty cost is bracketed ([-1]:); a stack ability uses -1:.
            // Keep the signed cost and require the rest of the printed line to match.
            if(value.StartsWith("[",StringComparison.Ordinal))
                value=Regex.Replace(value,@"^\[([+\-−]?(?:\d+|X))\](?=\s*[:：])","$1");
            if(!string.IsNullOrEmpty(source.name)&&source.name!=canonical)
                value=Regex.Replace(value,@"(?<![\p{L}\p{N}])"+Regex.Escape(source.name)+@"(?![\p{L}\p{N}])",_=>canonical);
            // Forge's generated trigger text uses "enters" while older Oracle
            // rows use "enters the battlefield" (or "enters battlefield").
            // Normalize only this equivalent phrase; keep conditions intact.
            value=Regex.Replace(value,@"\benters (?:the )?battlefield\b","enters");
            value=Regex.Replace(value,@"(?<=[.!?])(?=\()", " ");
            // A generated keyword action may omit the period before its
            // parenthesized reminder. Keep the entire reminder in the match.
            value=Regex.Replace(value,@"\.(?=\s+\()", "");
            // Older native search prompts use "a Island" where the printed
            // paragraph uses "an Island". This is an article spelling change,
            // not a different card type or search restriction.
            value=Regex.Replace(value,@"\bfor an (?=[A-Za-z])","for a ");
            value=Regex.Replace(value,@"\bPermanent\b","permanent");
            return Regex.Replace(value,@"\s+"," ").Trim();
        }
        var native=Lines(feature?.description??definition?.description);
        string translated=feature!=null?GamePreferences.FeatureRules(feature):GamePreferences.CardRules(definition);
        if(canonical=="Boggart Trawler")translated=Regex.Replace(translated??"",@"\bGoblin Trawler\b",canonical);
        // Some translation rows contain editorial wraps inside a Japanese
        // sentence. A following grammatical particle continues that sentence;
        // it is not a new ability paragraph. Keep keyword-only lines separate.
        string aligned=GamePreferences.Language=="ja-JP"?Regex.Replace((translated??"").Replace("\\n","\n"),@"(?<=[^。！？）)\n])\n(?=[をにがはへともでやの])",""):translated;
        var localized=Lines(aligned);
        string match=Key(paragraph);
        // Forge joins a modal trigger's condition directly to the selected
        // bullet. Bind both halves to the same printed choice block.
        if(GamePreferences.Language=="zh-CN" && native.Length==localized.Length && match.StartsWith("When",StringComparison.Ordinal)) {
            for(int i=0;i<native.Length-1;i++) {
                var header=Regex.Match(native[i],@"^(When(?:ever)? .+, )choose one\s*[—-]$");
                var localHeader=Regex.Match(localized[i],@"^(.+[，,])\s*选择一项\s*[～〜—－-]$");
                if(!header.Success||!localHeader.Success)continue;
                for(int j=i+1;j<native.Length && native[j].StartsWith("•",StringComparison.Ordinal);j++) {
                    string body=StackModeBody(native[j]);
                    if(string.Equals(Key(header.Groups[1].Value+body),match,StringComparison.OrdinalIgnoreCase)
                        && localized[j].StartsWith("•",StringComparison.Ordinal))
                        return localHeader.Groups[1].Value+StackModeBody(localized[j]);
                }
            }
        }
        // Chapters can grant a quoted activation. Its live ability is the
        // quoted text, rather than the entire printed chapter sentence.
        string QuoteKey(string value)=>Key(value).Replace('"','\'').TrimEnd('.');
        for(int i=0;i<native.Length&&i<localized.Length;i++) {
            var granted=Regex.Match(native[i],@"\b(?:gains?|has|have) \""(.+)\""\.?$");
            if(!granted.Success)continue;
            string CostlessQuote(string text)=>Regex.Replace(text,@"^(?:(?:\{[^{}]+\}\s*[,，]?\s*)+|[+−-]?\d+)\s*[:：]\s*","");
            string quoted=granted.Groups[1].Value;
            bool costless=CostlessQuote(quoted)!=quoted&&QuoteKey(CostlessQuote(quoted))==QuoteKey(paragraph);
            if(QuoteKey(quoted)!=QuoteKey(paragraph)&&!costless)continue;
            var localQuote=Regex.Match(localized[i],"[“「『\"](.+)[”」』\"](?:[。.]|を(?:持つ|得る)[。.]?)?$");
            if(localQuote.Success)return costless?CostlessQuote(localQuote.Groups[1].Value):localQuote.Groups[1].Value;
        }
        var alternative=Regex.Match(paragraph.Trim(),@"^(.*?)\s+\((If .+ rather than pay this spell's mana cost\.)\)\s*$",RegexOptions.Singleline);
        if(alternative.Success){
            string body=PrintedRuleText(source,alternative.Groups[1].Value),cost=PrintedRuleText(source,alternative.Groups[2].Value);
            if(body!=alternative.Groups[1].Value&&cost!=alternative.Groups[2].Value)return body+"（"+cost+"）";
        }
        // Whole rules do not require identical editorial line breaks.
        if(native.Length>0 && string.Equals(Key(string.Join("\n",native)),match,StringComparison.OrdinalIgnoreCase))return translated;
        // Prefer a complete printed paragraph over sentence fragments. A
        // generated activation may omit both its reminder and its tap cost;
        // sentence matching below can otherwise produce several candidates
        // and leave this exact ability in English.
        if(native.Length==localized.Length){
            var exact=new System.Collections.Generic.HashSet<string>(StringComparer.Ordinal);
            for(int i=0;i<native.Length;i++){
                string original=WithoutPrintedReminder(native[i]);
                string local=WithoutPrintedReminder(localized[i]);
                if(Key(original)==match)exact.Add(local);
                if(Key(WithoutPrintedCost(original))==match)exact.Add(WithoutPrintedCost(local));
            }
            if(exact.Count==1)return exact.Single();
        }
        var variants=new System.Collections.Generic.HashSet<string>(StringComparer.Ordinal);
        void MatchVariants(string original,string local) {
            if(Key(original)==match)variants.Add(local);
            // Japanese may split one reflexive English sentence into target
            // selection and effect sentences. Pair its explicit "this way"
            // trigger boundary within this same printed paragraph.
            if(GamePreferences.Language=="ja-JP") {
                var reflexive=Regex.Match(original,@"(?<=[.!?]\s)(When you [^.!?]+ this way, .+)$");
                var localReflexive=Regex.Match(local,@"(?<=。)(これにより[^。]*とき、.+)$");
                if(reflexive.Success&&localReflexive.Success&&Key(reflexive.Groups[1].Value)==match)
                    variants.Add(localReflexive.Groups[1].Value);
            }
            // A first-draw reveal registers its later trigger from the same
            // printed paragraph. Japanese can split that trigger differently;
            // remove only the exact paired reveal instruction, not N sentences.
            const string firstDrawReveal="You may reveal the first card you draw each turn as you draw it.";
            if(original.StartsWith(firstDrawReveal,StringComparison.Ordinal)&&Key(original.Substring(firstDrawReveal.Length))==match) {
                string localReveal=TapPaymentText("你可以于你抓每回合第一张牌时展示之。",firstDrawReveal,
                    "各ターン、あなたはあなたの最初のカードを引くに際し、それを公開してもよい。");
                var revealForms=GamePreferences.Language=="ja-JP"
                    ?new[]{localReveal,"各ターンであなたの最初のカードを引くに際し、あなたはそれを公開してもよい。"}:new[]{localReveal};
                foreach(string reveal in revealForms)
                    if(local.StartsWith(reveal,StringComparison.Ordinal))variants.Add(local.Substring(reveal.Length).TrimStart());
            }
            // Spree options omit the additional-cost heading. Strip it only
            // from paired printed rows, never from a live payment description.
            const string modePrefix=@"^\+\s*(?:\{[^{}]+\}\s*)+[—～〜-]\s*";
            string mode=Regex.Replace(original,modePrefix,"");
            string localMode=Regex.Replace(local,modePrefix,"");
            if(mode!=original&&localMode!=local&&Key(mode)==match)variants.Add(localMode);
            // Pawprint callbacks omit the printed budget prefix as well.
            // Match the complete effect against its paired source row.
            const string pawPrefix=@"^(?:\{(?:P|oH+)\}\s*)+[—―～〜-]\s*";
            string paw=Regex.Replace(original,pawPrefix,"");
            string localPaw=Regex.Replace(local,pawPrefix,"");
            if(paw!=original&&localPaw!=local&&Key(paw)==match)variants.Add(localPaw);
            string noReminder=WithoutPrintedReminder(original);
            if(noReminder!=original&&Key(noReminder)==match)variants.Add(WithoutPrintedReminder(local));
            string body=WithoutPrintedCost(original);
            if(body!=original) {
                if(Key(body)==match)variants.Add(WithoutPrintedCost(local));
                if(Key(WithoutPrintedReminder(body))==match)variants.Add(WithoutPrintedReminder(WithoutPrintedCost(local)));
            }
        }
        if(native.Length==localized.Length) {
            for(int i=0;i<native.Length;i++) {
                MatchVariants(native[i],localized[i]);
                // A reflexive trigger can be a later sentence of one paragraph.
                // Keep the sentence pairing within that same translated row.
                foreach(bool omitReminder in new[]{true,false}) {
                    string original=omitReminder?WithoutPrintedReminder(native[i]):native[i];
                    string localRow=omitReminder?WithoutPrintedReminder(localized[i]):localized[i];
                    var english=Regex.Matches(original,@"[^.!?\n]+[.!?]?").Cast<Match>().Select(m=>m.Value.Trim()).Where(s=>s.Length>0).ToArray();
                    var local=Regex.Matches(localRow,@"[^。！？\n]+[。！？]?").Cast<Match>().Select(m=>m.Value.Trim()).Where(s=>s.Length>0).ToArray();
                    if(english.Length<2||english.Length!=local.Length||english.Length>128)continue;
                    for(int first=0;first<english.Length;first++)for(int count=1;count<=english.Length-first;count++)
                        MatchVariants(string.Join("\n",english.Skip(first).Take(count)),string.Join("\n",local.Skip(first).Take(count)));
                }
            }
            if(variants.Count==1)return variants.Single();
        }
        if(native.Length!=localized.Length){
            // Reminders can themselves contain sentences, and translations
            // can wrap inside an activation. Align complete rule sentences,
            // retaining paragraph boundaries for unpunctuated keyword lines.
            foreach(bool omitReminder in new[]{true,false}) {
                var english=native.Select(s=>omitReminder?WithoutPrintedReminder(s):s).SelectMany(line=>Regex.Matches(line,@"[^.!?\n]+[.!?]?").Cast<Match>().Select(m=>m.Value.Trim())).Where(s=>s.Length>0).ToArray();
                var local=localized.Select(s=>omitReminder?WithoutPrintedReminder(s):s).SelectMany(line=>Regex.Matches(line,@"[^。！？\n]+[。！？]?").Cast<Match>().Select(m=>m.Value.Trim())).Where(s=>s.Length>0).ToArray();
                if(english.Length!=local.Length||english.Length>128)continue;
                variants.Clear();
                for(int first=0;first<english.Length;first++)for(int count=1;count<=english.Length-first;count++)
                    MatchVariants(string.Join("\n",english.Skip(first).Take(count)),string.Join("\n",local.Skip(first).Take(count)));
                if(variants.Count==1)return variants.Single();
            }
            return paragraph.Contains('\n')?string.Join("\n",Lines(paragraph).Select(line=>PrintedRuleText(source,line))):GamePreferences.NativeText(paragraph);
        }
        var matches=Enumerable.Range(0,native.Length).Where(i=>Key(native[i])==match).Select(i=>localized[i]).Distinct().ToArray();
        if(matches.Length==1)return matches[0];
        // A native spell can omit its keyword paragraph or join several rules.
        var sequences=new System.Collections.Generic.HashSet<string>(StringComparer.Ordinal);
        for(int first=0;first<native.Length;first++)for(int count=2;count<=native.Length-first;count++)
            if(Key(string.Join("\n",native.Skip(first).Take(count)))==match)
                sequences.Add(string.Join("\n",localized.Skip(first).Take(count)));
        if(sequences.Count==1)return sequences.Single();
        const string clashReminder=" (Each clashing player reveals the top card of their library, then puts that card on the top or bottom. A player wins if their card had a higher mana value.)";
        int at=Array.FindIndex(native,s=>Key(s)==Key(paragraph+clashReminder));
        if(at>=0)return Regex.Replace(localized[at],@"\s+[（(][^()（）]*[)）]$","");
        at=Array.FindIndex(native,s=>s.Contains(":")&&Key(s.Substring(s.IndexOf(':')+1))==match);
        if(at>=0)return Regex.Replace(localized[at],@"^.*?[:：]\s*","");
        // Keyword-generated activations use the reminder's effect, rather than
        // the whole keyword line. Keep its costs out of the stack effect body.
        for(int i=0;i<native.Length;i++){
            var reminder=Regex.Match(native[i],@"^[^()]+\((.+)\)$");
            var localReminder=Regex.Match(localized[i],@"[（(](.+)[）)]$");
            if(!reminder.Success||!localReminder.Success)continue;
            string body=reminder.Groups[1].Value;
            // Keyword reminders can contain a real delayed/phase trigger.
            // Match that sentence against this source's own reminder rather
            // than expecting it to be a separate printed paragraph.
            string[] Sentences(string value,bool english)=>Regex.Matches(value,english?@"[^.!?]+[.!?]?":@"[^。！？]+[。！？]?")
                .Cast<Match>().Select(m=>m.Value.Trim()).Where(s=>s.Length>0).ToArray();
            var reminderNative=Sentences(body,true);
            var reminderLocal=Sentences(localReminder.Groups[1].Value,GamePreferences.Language=="en-US");
            if(reminderNative.Length==reminderLocal.Length) {
                var sentence=Enumerable.Range(0,reminderNative.Length).Where(j=>Key(reminderNative[j])==match).Select(j=>reminderLocal[j]).Distinct().ToArray();
                if(sentence.Length==1)return sentence[0];
            }
            string costless=Regex.Replace(body,@"^.*?:\s*","");
            if(Key(body)==match)return localReminder.Groups[1].Value;
            if(Key("("+body+")")==match)return "（"+localReminder.Groups[1].Value+"）";
            if(costless!=body&&Key(costless)==match)return Regex.Replace(localReminder.Groups[1].Value,@"^.*?[:：]\s*","");
        }
        var dredge=Regex.Match(paragraph,"^"+Regex.Escape(source.name??"")+@" - Dredge (\d+)$");
        if(dredge.Success) {
            at=Array.FindIndex(native,s=>s.StartsWith("Dredge "+dredge.Groups[1].Value+" (",StringComparison.Ordinal));
            if(at>=0)return localized[at];
        }
        string chapter=(source.currentType??"").Split(' ').Contains("Saga")?ChapterRuleText(paragraph,native,localized):paragraph;
        if(chapter!=paragraph)return chapter;
        return paragraph.Contains('\n')?string.Join("\n",Lines(paragraph).Select(line=>PrintedRuleText(source,line))):GamePreferences.NativeText(paragraph);
    }

    private string AbilityRecipeText(DuelCardView source,string effect,string fallback)
    {
        if(source==null||source.faceDown)return fallback;
        var recipes=AbilityRecipes(source,effect);
        if(recipes.Length!=1)return fallback;
        string recipe=recipes[0].text;var origin=recipes[0].origin;
        // Wrapped triggers can echo their target list inside rulesText.
        // AbilityEffectText already renders that list from the live effect.
        var recipeTargets=Regex.Match(recipe,@"\s+\(Targeting: [^\r\n]*\)$");
        if(recipeTargets.Success && effect.Contains(recipeTargets.Value))
            recipe=recipe.Substring(0,recipeTargets.Index);
        if(recipe=="When you do, exile that card.") {
            string translated=TapPaymentText("当你如此作时，放逐该牌。",recipe,"そうしたとき、そのカードを追放する。");
            if(effect==recipe)return translated;
            var remembered=Regex.Match(effect,"^"+Regex.Escape(recipe)+@" \(\[(.+)\]\)$");
            if(remembered.Success&&GamePreferences.IsCardIdentity(remembered.Groups[1].Value))
                return translated+"（"+GamePreferences.CardFaceName(remembered.Groups[1].Value)+"）";
        }
        string localized=PrintedRuleText(origin,recipe);
        if(localized==recipe){recipe=Regex.Replace(recipe,@"^(?:\{[^{}]+\}\s*[,，]?\s*)+[:：]\s*","");localized=PrintedRuleText(origin,recipe);}
        if(localized==recipe)return fallback;
        // Native delayed/reflexive descriptions carry remembered public cards
        // after the recipe. Keep their identity when replacing only the rule.
        string withoutTargets=Regex.Replace(effect,@"\s+\(Targeting: [^\r\n]*\)$","");
        var rememberedCards=Regex.Match(withoutTargets,"^"+Regex.Escape(recipe)+@" \(\[(.+)\]\)$");
        if(rememberedCards.Success) {
            string names=rememberedCards.Groups[1].Value;
            var cards=Regex.Matches(names,@"(.+?) \((\d+)\)(?:,\s*|$)").Cast<Match>().ToArray();
            if(cards.Length>0&&string.Concat(cards.Select(m=>m.Value))==names
                &&cards.All(m=>GamePreferences.IsCardIdentity(m.Groups[1].Value)))
                localized+="\n"+TapPaymentText("关联牌：","Referenced cards: ","関連カード：")
                    +string.Join(", ",cards.Select(m=>GamePreferences.CardFaceName(m.Groups[1].Value)+" ("+m.Groups[2].Value+")"));
            else return fallback;
        }
        return localized;
    }
    private (string text,DuelCardView origin)[] AbilityRecipes(DuelCardView source,string effect)
    {
        // JsonUtility materializes absent nested DTOs as empty objects. Legacy
        // snapshots must still bind to their real physical source, not that DTO.
        DuelCardView Origin(DuelCardView candidate)=>candidate!=null&&(candidate.faceDown||!string.IsNullOrEmpty(candidate.name)&&!string.IsNullOrEmpty(candidate.printingKey))?candidate:source;
        var recipes=(view?.stackItems??Array.Empty<DuelStackItem>()).Concat(view?.request?.orderedAbilities??Array.Empty<DuelStackItem>())
            .Concat((view?.request?.options??Array.Empty<DuelOption>()).Where(o=>o?.ability!=null).Select(o=>o.ability))
            .Where(s=>s?.source?.id==source.id&&s.description==effect).Select(s=>(text:s.rulesText,origin:Origin(s.rulesSource)))
            .Concat((view?.request?.options??Array.Empty<DuelOption>()).Where(o=>o?.card?.id==source.id&&o.label==effect).Select(o=>(text:o.rulesText,origin:Origin(o.rulesSource))))
            .Concat(view?.request?.sourceCard?.id==source.id&&view.request.abilityText==effect
                ?new[]{(text:view.request.rulesText,origin:Origin(view.request.rulesSource))}:Array.Empty<(string text,DuelCardView origin)>())
            .Where(s=>!string.IsNullOrWhiteSpace(s.text)&&s.origin!=null&&!s.origin.faceDown)
            .GroupBy(s=>(s.text,s.origin.printingKey,s.origin.name,s.origin.originalRules)).Select(g=>g.First()).ToArray();
        return recipes;
    }
}
