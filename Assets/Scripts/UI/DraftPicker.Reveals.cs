using System;
using System.Collections.Generic;
using System.Text.RegularExpressions;
using UnityEngine;
using UnityEngine.UI;

internal sealed partial class DraftPicker
{
    private Func<int,string> seatName;
    private readonly Queue<(int seat,string key,string reason)> revealQueue = new();
    private string revealDraft;
    private int revealViewer, noticesRead;
    private const int RevealSeconds=3;
    private float revealRemaining;
    private Text revealCountdown;
    private Image revealRing;
    private CanvasGroup revealContent;
    private int displayedSeconds;
    private RectTransform revealPanel;
    private enum RevealLayout { Side, Corner, Single, Footer }
    private RevealLayout revealLayout;

    private static string DraftPlayerName(OnlineMatchService service,int seat)
    {
        var lobby=service.LobbyState;
        if (lobby==null) return null;
        // Pair rooms put their guest opposite the host (LimitedDraft.GuestSeat).
        if (lobby.pod==null && seat!=1) {
            if (seat!=service.LocalDraftHand?.draftSeats/2+1) return "AI";
            seat=2;
        }
        var player=lobby.players?.Find(p=>p.seat==seat);
        return player?.isAi==true ? "AI" : player?.displayName;
    }

    // Existing hosts send these particular reveals as names without a printing key.
    private static readonly Dictionary<string,string> NamedReveals = new()
    {
        ["齿轮追猎犬"]="CNS/60", ["乙太探寻客"]="CNS/53", ["上城帕兰诺"]="CNS/65",
        ["弑君"]="CN2/45", ["高塔幻象"]="CN2/37", ["齿轮探子"]="CNS/59", ["觅识械"]="CNS/62"
    };

    private static string WithRevealKey(string notice)
    {
        var match = Regex.Match(notice, @"^\d+ 号位　(?:展示([^「，。]+)[，。]|(齿轮追猎犬)记下)");
        if (!match.Success) return notice;
        var name = match.Groups[1].Success ? match.Groups[1] : match.Groups[2];
        return NamedReveals.TryGetValue(name.Value, out var key)
            ? notice.Remove(name.Index,name.Length).Insert(name.Index,"「"+key+"」") : notice;
    }

    private void ReadReveals()
    {
        var notices=shown.notices;
        int count=notices?.Length ?? 0;
        if (revealDraft!=shown.id || revealViewer!=shown.viewerSeat || noticesRead>count) {
            revealDraft=shown.id;
            revealViewer=shown.viewerSeat;
            // A newly opened picker can be a reconnect with several packs of history.
            noticesRead=shown.round>1 || shown.step>1 ? count : 0;
            revealQueue.Clear();
            revealRemaining=0;
            ClearReveal();
        }
        // The exchange has a persistent public board in place of transient popups.
        if (shown.tradeStage!=TradeStage.None) {
            noticesRead=count;
            revealQueue.Clear();
            revealRemaining=0;
            ClearReveal();
            return;
        }
        for (;noticesRead<count;noticesRead++) {
            // Only consume explicit public announcements from this viewer's log.
            // Never infer cards from private reports, choices or the contents of the pack.
            var line=Regex.Match(WithRevealKey(notices[noticesRead]),@"^(\d+) 号位　(.+)$");
            if (!line.Success || !int.TryParse(line.Groups[1].Value,out int seat)) continue;
            if (seat<1 || seat>shown.draftSeats) continue;
            string message=line.Groups[2].Value;
            var card=Regex.Match(message,@"^(展示|正面朝上抓取|乙太探寻客记下|以掠食原心移出|交易掮客展示|"+
                @"为(?:帕兰诺城先锋|贵族掌旗|走私船长)展示|高塔幻象猜测「[^」]+」，(\d+) 号位展示)「([^「」]+/[^「」]+)」(.*)$");
            if (!card.Success) {
                if (message.StartsWith("「CNS/60」记下")) revealQueue.Enqueue((seat,"CNS/60","记录传牌者"));
                continue;
            }
            string cause=card.Groups[1].Value;
            string suffix=card.Groups[4].Value.Trim('，','。');
            if (card.Groups[2].Success) {
                if (!int.TryParse(card.Groups[2].Value,out seat)) continue;
                cause="高塔幻象 · "+suffix;
            } else if (cause=="展示") {
                cause=card.Groups[3].Value switch {
                    "CNS/65" or "CN2/45" => "展示并选择颜色",
                    "CN2/37" => suffix.Length>0 ? "本包已空，无需猜牌" : "猜这包下一张牌",
                    "CNS/59" => "可查看下一手抓牌",
                    "CNS/62" => "可追加补充包",
                    _ => suffix.Length>0 ? suffix : "抓取时展示"
                };
            } else if (cause.StartsWith("为")) cause=cause.Substring(1,cause.Length-3)+" · 展示";
            else if (cause=="乙太探寻客记下") cause="乙太探寻客 · 记录牌名";
            else if (cause=="以掠食原心移出") cause="掠食原心 · 移出轮抓";
            else if (cause=="交易掮客展示") cause="交易掮客 · 提议交换";
            if (seat>=1 && seat<=shown.draftSeats) revealQueue.Enqueue((seat,card.Groups[3].Value,cause));
        }
    }

    private static Vector2 DraftPointerPosition()
    {
#if ENABLE_INPUT_SYSTEM
        return UnityEngine.InputSystem.Pointer.current?.position.ReadValue() ?? Vector2.negativeInfinity;
#else
        return Input.mousePosition;
#endif
    }

    private void ClearReveal()
    {
        if (revealPanel==null) return;
        if (revealLayout==RevealLayout.Footer) detailHint.enabled=true;
        revealPanel.gameObject.SetActive(false);
        Destroy(revealPanel.gameObject);
        revealPanel=null;
        revealCountdown=null;
        revealRing=null;
        revealContent=null;
    }

    private void ShowQueuedReveal(RevealLayout layout)
    {
        revealLayout=layout;
        if (revealRemaining<=0) revealRemaining=RevealSeconds;
        var item=revealQueue.Peek();
        DrawReveal(item.seat,item.key,item.reason);
        if (layout==RevealLayout.Footer) detailHint.enabled=false;
        displayedSeconds=0;
    }

    private void DrawRevealCountdown(float x,float y,int diameter)
    {
        var track=ReplayWidgets.Panel(revealPanel,"Timer",x,y,diameter,diameter,
            new Color(1f,1f,1f,.18f)).GetComponent<Image>();
        track.sprite=IntegratedUiUtility.RoundedRectOutline(64,64,32,4);
        track.raycastTarget=false;
        revealRing=ReplayWidgets.Panel(track.transform,"Remaining",0,0,diameter,diameter,
            MenuVisualTheme.MainAccent).GetComponent<Image>();
        revealRing.sprite=track.sprite;
        revealRing.type=Image.Type.Filled;
        revealRing.fillMethod=Image.FillMethod.Radial360;
        revealRing.fillOrigin=(int)Image.Origin360.Top;
        revealRing.fillClockwise=false;
        revealRing.raycastTarget=false;
        int size=diameter/2;
        revealCountdown=ReplayWidgets.Label(track.transform,"",0,0,diameter,diameter,size,TextAnchor.MiddleCenter);
        revealCountdown.resizeTextForBestFit=true;
        revealCountdown.resizeTextMinSize=14;
        revealCountdown.resizeTextMaxSize=size;
    }

    private void UpdateRevealCountdown()
    {
        revealRing.fillAmount=revealRemaining/RevealSeconds;
        int seconds=Mathf.CeilToInt(revealRemaining);
        if (seconds==displayedSeconds) return;
        displayedSeconds=seconds;
        revealCountdown.text=seconds.ToString();
    }

    private void AnimateReveal(bool hovered)
    {
        // Only the contents move. Keep the frame and the hover target stationary.
        float enter=Mathf.SmoothStep(0,1,(RevealSeconds-revealRemaining)/.20f);
        float exit=Mathf.SmoothStep(0,1,revealRemaining/.16f);
        float alpha=hovered ? 1 : Mathf.Min(enter,exit);
        if (revealContent.alpha==alpha && alpha==1) return;
        revealContent.alpha=alpha;
        ((RectTransform)revealContent.transform).anchoredPosition=Vector2.up*(hovered ? 0 : (enter-exit)*6);
    }

    private void UpdateReveals(float delta, Vector2 pointer)
    {
        UpdateLogPreview(pointer,delta);
        if (revealQueue.Count==0) return;
        if (showPool || motion!=PackMotion.Still || inspected!=null || logCard!=null) {
            if (revealPanel!=null) revealPanel.gameObject.SetActive(false);
            if (revealLayout==RevealLayout.Footer) detailHint.enabled=true;
            return;
        }
        // Use only empty slots. A full pack leaves room in the footer beside Confirm.
        var layout=actionLayer!=null || !tiles.gameObject.activeSelf
            ? RevealLayout.Side : cardButtons.Count<=PageSize-2 ? RevealLayout.Corner
            : cardButtons.Count<PageSize ? RevealLayout.Single : RevealLayout.Footer;
        if (revealPanel==null || layout!=revealLayout) {
            ClearReveal();
            ShowQueuedReveal(layout);
        }
        if (!revealPanel.gameObject.activeSelf) revealPanel.gameObject.SetActive(true);
        if (layout==RevealLayout.Footer) detailHint.enabled=false;
        if (revealPanel.GetSiblingIndex()!=panel.childCount-1) revealPanel.SetAsLastSibling();
        bool hovered=RectTransformUtility.RectangleContainsScreenPoint(revealPanel,pointer);
        if (!hovered) revealRemaining-=delta;
        if (revealRemaining<=0) {
            revealQueue.Dequeue();
            ClearReveal();
            if (revealQueue.Count==0) return;
            ShowQueuedReveal(layout);
        }
        UpdateRevealCountdown();
        AnimateReveal(hovered);
    }

    private string DraftPlayerLabel(int seat)
    {
        string name=seatName?.Invoke(seat);
        return !string.IsNullOrWhiteSpace(name) ? name : seat==shown.viewerSeat ? "你" : seatName==null ? "AI" : "玩家";
    }

    private void DrawReveal(int seat,string key,string reason)
    {
        string player=$"{seat} 号位 · {DraftPlayerLabel(seat)}";
        var card=DeckRepository.ResolveCard(SealedPool.Entry(key),CardDatabaseRepository.LoadAll());
        string title=card==null ? key : GamePreferences.CardName(card);
        bool side=revealLayout==RevealLayout.Side;
        bool footer=revealLayout==RevealLayout.Footer;
        float width=side ? 316 : footer ? 428 : revealLayout==RevealLayout.Single ? 216 : 348;
        float height=side ? 556 : footer ? 76 : 356;
        float x=footer ? (shown.canRemoveFaceUp || shown.canRemoveFaceDown ? -202 : 374) : 926-width/2;
        float y=footer ? -437 : side ? 0 : -190;
        revealPanel=ReplayWidgets.Panel(panel,"PublicReveal",x,y,width,height,MenuVisualTheme.Recess);
        revealPanel.gameObject.AddComponent<CanvasGroup>().blocksRaycasts=false;
        var content=ReplayWidgets.Rect(revealPanel,"RevealContent",0,0,width,height);
        revealContent=content.gameObject.AddComponent<CanvasGroup>();
        Text Caption(string value,float cy,int size,float w,float cx=0) {
            var t=ReplayWidgets.Label(content,value,cx,cy,w,size+10,size,TextAnchor.MiddleCenter);
            t.resizeTextForBestFit=true; t.resizeTextMinSize=13; t.resizeTextMaxSize=size;
            return t;
        }
        float header=side ? 58 : 44;
        if (footer) {
            DrawRevealCountdown(-184,0,38);
            PreviewCard(content,key,-134,0,48);
            Caption(player+" · "+reason,16,19,300,50).color=MenuVisualTheme.MainAccent;
            Caption(title,-14,22,300,50);
            return;
        }
        var heading=Caption(player,0,side ? 25 : 21,width-32);
        MenuVisualTheme.StyleDeckDialogSurface(revealPanel,heading,header);
        heading.rectTransform.offsetMin=new Vector2(16,-header);
        heading.rectTransform.offsetMax=new Vector2(-16,0);
        heading.alignment=TextAnchor.MiddleCenter;
        // Leave a gutter for the timer even when only one card slot is free.
        bool single=revealLayout==RevealLayout.Single;
        float artWidth=side ? 250 : single ? 154 : 158;
        float artX=side ? 15 : single ? 12 : 0;
        float artY=side ? 15 : 14;
        int diameter=side ? 34 : single ? 30 : 48;
        float gutter=width/2+artX-artWidth/2;
        DrawRevealCountdown((gutter-width)/2+3,artY+artWidth*.7f-diameter/2,diameter);
        PreviewCard(content,key,artX,artY,artWidth);
        Caption(title,side ? -202 : -122,side ? 26 : 22,width-28);
        Caption(reason,side ? -244 : -153,side ? 21 : 18,width-26).color=MenuVisualTheme.MainAccent;
    }

    private readonly List<(RectTransform rect,CardDefinition card)> logNames=new();
    private RectTransform logPanel;
    private LimitedCardPreview logPreview;
    private ScrollRect logScroll;
    private CardDefinition logCard;
    private float leaveLogAfter;

    private static Text LogText(RectTransform row,string value,float left,float y,float width,int size,Color color)
    {
        var label=ReplayWidgets.Label(row,value,left+width/2,y,width,size+10,size);
        label.color=color;
        label.resizeTextForBestFit=true;
        label.resizeTextMinSize=15;
        label.resizeTextMaxSize=size;
        return label;
    }

    private static CardDefinition RecordCard(string key) =>
        DeckRepository.ResolveCard(SealedPool.Entry(key),CardDatabaseRepository.LoadAll());

    private void LogFace(RectTransform row,string key,float left,string caption=null)
    {
        var card=RecordCard(key);
        if (card==null) {
            LogText(row,key,left,0,318,22,MenuVisualTheme.Paper);
            return;
        }
        var art=ReplayWidgets.Rect(row,"Illustration",left+50,0,100,70);
        if (CardImageLibrary.TryLoadThumbnail(card,out var sprite)) {
            var image=art.gameObject.AddComponent<RawImage>();
            image.raycastTarget=false;
            CardArtCrop.Illustration(image,sprite);
        } else {
            var image=art.gameObject.AddComponent<Image>();
            image.preserveAspect=true;
            image.raycastTarget=false;
            MainMenuController.BindTileArt(image,card);
        }
        var name=LogText(row,GamePreferences.CardName(card),left+114,caption==null ? 0 : 15,202,23,MenuVisualTheme.Paper);
        if (caption==null) name.rectTransform.sizeDelta=new Vector2(202,66);
        else LogText(row,caption,left+114,-16,202,19,MenuVisualTheme.Silver);
        logNames.Add((ReplayWidgets.Rect(row,"Inspect",left+158,0,316,74),card));
    }

    // Only interpret the viewer's own announcements. In particular, never
    // reconstruct a face-down card from the pool or another seat's notices.
    private void DrawNotice(RectTransform strip,string notice)
    {
        var line=Regex.Match(WithRevealKey(notice),@"^(\d+) 号位　(.+)$");
        string message=(line.Success ? line.Groups[2].Value : notice).TrimEnd('。');
        bool shared=int.TryParse(line.Groups[1].Value,out int actor);
        string player=!shared || actor==shown.viewerSeat ? "你" : DraftPlayerLabel(actor);
        LogText(strip,player,-476,15,126,23,actor==shown.viewerSeat || !shared ? MenuVisualTheme.MainAccent : MenuVisualTheme.Paper);
        LogText(strip,shared ? $"{actor} 号位" : "仅你可见",-476,-16,126,19,MenuVisualTheme.Silver);

        void Entry(string key,string verb,string result=null,string target=null,string caption=null) {
            LogFace(strip,key,-334,caption);
            if (result==null && target==null) {
                LogText(strip,verb,12,0,458,22,MenuVisualTheme.ArchivePaper);
                return;
            }
            LogText(strip,verb,0,0,128,21,MenuVisualTheme.MainAccent).alignment=TextAnchor.MiddleCenter;
            if (target!=null) LogFace(strip,target,154,result);
            else LogText(strip,result,154,0,318,22,MenuVisualTheme.Paper);
        }

        var keys=Regex.Matches(message,@"「([^「」]+/[^「」]+)」");
        string Key(int i)=>keys[i].Groups[1].Value;
        if (keys.Count==2) {
            var guess=Regex.Match(message,@"，(\d+) 号位展示「.+?」，(未?猜中)$");
            var trade=Regex.Match(message,@"与 (\d+) 号位的「");
            if (guess.Success) {
                Entry(Key(0),guess.Groups[2].Value,$"{guess.Groups[1]} 号位抓取",Key(1),"高塔幻象猜牌");
                return;
            }
            if (trade.Success) {
                Entry(Key(0),"换得",$"{trade.Groups[1]} 号位提供",Key(1),"换出");
                return;
            }
        }
        if (keys.Count==1) {
            string key=Key(0);
            var peek=Regex.Match(message,@"^(齿轮探子|虚幻信使) · (\d+) 号位");
            if (peek.Success) {
                Entry(peek.Groups[1].Value=="齿轮探子" ? "CNS/59" : "CN2/32","查看",$"{peek.Groups[2]} 号位抓取",key);
                return;
            }
            var reveal=Regex.Match(message,@"^为(走私船长|贵族掌旗|帕兰诺城先锋)展示");
            if (reveal.Success) {
                string source=reveal.Groups[1].Value switch {
                    "走私船长"=>"CN2/47", "贵族掌旗"=>"CN2/17", _=>"CN2/20"
                };
                Entry(source,"展示",source=="CN2/20" ? "记下生物类别" : "记下牌名",key);
                return;
            }
            string action=message.Remove(keys[0].Index,keys[0].Length).Trim('，');
            if (action=="乙太探寻客记下") Entry("CNS/53","记下",target:key);
            else if (action=="以掠食原心移出") Entry("CN2/60","公开移出",target:key);
            else if (action=="交易掮客展示") Entry("CNS/61","提出交换",target:key);
            else if (action=="交易掮客 · 报价") Entry("CNS/61","报价",target:key);
            else if (action=="展示" && key is "CNS/65" or "CN2/45") Entry(key,"展示，开始选色");
            else if (action=="展示" && key=="CN2/37") Entry(key,"猜这包的下一张牌");
            else Entry(key,action.Replace("正面朝上抓取","公开抓取").Replace("展示，记下本包第","本轮第"));
            return;
        }
        var color=Regex.Match(message,@"^为(上城帕兰诺|弑君)选择(.)色$");
        if (color.Success) {
            string name=color.Groups[2].Value;
            LogFace(strip,NamedReveals[color.Groups[1].Value],-334);
            LogText(strip,"选色",0,0,128,21,MenuVisualTheme.MainAccent).alignment=TextAnchor.MiddleCenter;
            LogText(strip,name+"色",200,0,254,22,MenuVisualTheme.Paper);
            int index="白蓝黑红绿".IndexOf(name,StringComparison.Ordinal);
            if (index<0) return;
            var mana=CardSymbolText.Create(strip,"Color",30,Color.white);
            mana.alignment=TMPro.TextAlignmentOptions.Center;
            mana.rectTransform.sizeDelta=new Vector2(44,44);
            mana.rectTransform.anchoredPosition=new Vector2(171,0);
            mana.text=CardSymbolText.Format("{"+"WUBRG"[index]+"}");
            return;
        }
        if (message.StartsWith("将齿轮图书管理员")) Entry("CNS/58","放回包中","多抓 1 张");
        else if (message.StartsWith("将征收密探")) Entry("CNS/54","拿走余牌","本轮不再抓牌");
        else if (message.StartsWith("将列沃德的特务")) Entry("CN2/66","多抓 1 张","跳过下一包");
        else if (message.StartsWith("将嗫语窥械")) Entry("CNS/64","私下查看了一包牌");
        else if (message.StartsWith("以齿轮碾磨兽")) Entry("CNS/57","移出 1 张","牌面朝下");
        else if (message.StartsWith("随机抓满三张")) Entry("CN2/39","已随机抓满 3 张");
        else if (message.StartsWith("以觅识械加入一包")) Entry("CNS/62","加入新包",message.Substring("以觅识械加入一包".Length).Trim());
        else if (message.Contains("虚幻信使")) Entry("CN2/32","查看",Regex.Match(message,@"\d+ 号位").Value+"的下一抓");
        else if (message.StartsWith("将末张牌传给")) Entry("CNS/55",message);
        else LogText(strip,LocalizeDraft(message),-334,0,808,22,MenuVisualTheme.Paper);
    }

    private void UpdateLogPreview(Vector2 pointer,float delta)
    {
        foreach (var link in logNames) {
            if (!RectTransformUtility.RectangleContainsScreenPoint(link.rect,pointer)) continue;
            leaveLogAfter=.45f;
            if (logCard==link.card) return;
            if (logPanel==null) {
                logPanel=ReplayWidgets.Panel(actionLayer,"RecordPreview",728,0,380,730,MenuVisualTheme.Recess);
                var heading=ReplayWidgets.Label(logPanel,"卡牌详情",0,0,200,56,25);
                MenuVisualTheme.StyleDeckDialogSurface(logPanel,heading,56);
                var image=ReplayWidgets.Panel(logPanel,"Card",0,86,288,404,MenuVisualTheme.Ink).GetComponent<Image>();
                image.preserveAspect=true;
                logScroll=ReplayWidgets.VerticalScroll(logPanel,"Rules",0,-238,338,210,out var content);
                // The mana symbol atlas needs stencil clipping as well as RectMask2D.
                logScroll.viewport.GetComponent<Image>().color=Color.white;
                logScroll.viewport.gameObject.AddComponent<Mask>().showMaskGraphic=false;
                content.sizeDelta=Vector2.zero;
                var rules=new DeckCardDetailsView(ReplayWidgets.Label(content,"",0,0,0,0));
                logPreview=new LimitedCardPreview(image,rules,logPanel,94,337);
            }
            logPanel.gameObject.SetActive(true);
            logCard=link.card;
            logPreview.Show(logCard);
            logScroll.StopMovement();
            logScroll.verticalNormalizedPosition=1;
            return;
        }
        if (logCard==null) return;
        if (RectTransformUtility.RectangleContainsScreenPoint(logPanel,pointer)) leaveLogAfter=.45f;
        else if ((leaveLogAfter-=delta)<=0) {
            logCard=null;
            logPanel.gameObject.SetActive(false);
        }
    }
}
