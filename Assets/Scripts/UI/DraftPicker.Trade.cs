using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;

internal sealed partial class DraftPicker
{
    private string TradeHint()
    {
        if (submitted) return "正在确认…";
        if (!shown.waiting && shown.pickSeconds>0 && shown.tradeStage!=TradeStage.Result)
            return shown.tradeStage switch {
                TradeStage.Reveal => "超时自动展示选中的牌，未选则放弃交换。",
                TradeStage.Offer => "超时自动提交选中的牌，未选则不报价。",
                _ => "超时自动接受选中的报价，未选则全部拒绝。"
            };
        return shown.tradeStage switch {
            TradeStage.Reveal => shown.waiting ? $"等待 {shown.tradeOwner} 号位选牌…" : "展示一张牌，或放弃这次交换。",
            TradeStage.Offer => shown.waiting ? "等待其他玩家提交报价…" : "每人可出一张牌，所有人答复后一起公开。",
            TradeStage.Select => shown.waiting ? $"等待 {shown.tradeOwner} 号位决定是否交换…" : "只能接受一份报价，也可以全部拒绝。",
            _ => shown.waiting ? "等待其他玩家查看结果…" : "悬停查看卡牌详情"
        };
    }

    private static Text TradeText(RectTransform parent,string value,float x,float y,float width,int size,Color color,
        TextAnchor align=TextAnchor.MiddleCenter)
    {
        var label=ReplayWidgets.Label(parent,value,x,y,width,42,size,align);
        label.resizeTextForBestFit=true;
        label.resizeTextMinSize=15;
        label.resizeTextMaxSize=size;
        label.color=color;
        return label;
    }

    private void DrawTrade()
    {
        var phase=shown.tradeStage;
        bool reveal=phase==TradeStage.Reveal;
        bool bid=phase==TradeStage.Offer;
        bool result=phase==TradeStage.Result;
        bool pool=reveal || bid;
        bool choosing=!shown.waiting && !result;
        bool traded=shown.tradePartner>0;
        int count=pool ? (shown.optionKeys?.Length ?? 1)-1 : shown.tradeOffers?.Length ?? 0;
        string owner=shown.tradeOwner+" 号位";
        string heading=phase switch {
            TradeStage.Reveal => "选择要展示的牌",
            TradeStage.Offer => "提出报价",
            TradeStage.Select => "查看报价",
            _ => traded ? "交换成功" : count==0 ? "无人报价" : "未接受报价"
        };
        if ((pool && shown.waiting) || (result && count==0)) {
            string message=result ? "没有人提出报价，牌池保持不变" :
                reveal ? $"等待 {owner} 选择要展示的牌" : $"{owner} 展示的牌";
            var wait=ActionPanel("交易掮客 · "+(result ? heading : "等待"+(bid ? "报价" : "选牌")),726,698);
            TradeText(wait,message,0,231,642,25,MenuVisualTheme.MainAccent);
            PreviewCard(wait,reveal ? "CNS/61" : shown.tradeKey,0,-3,296);
            TradeText(wait,reveal ? "交易掮客" : LocalizeDraft($"「{shown.tradeKey}」"),0,-241,640,23,MenuVisualTheme.Paper);
            if (result && !shown.waiting) ActionButton(wait,"知道了",0,-300,196,()=>SubmitDecision(0),true);
            else if (bid) TradeText(wait,shown.viewerSeat==shown.tradeOwner ? "所有人答复后，报价将一起公开" : "已答复，等待其他玩家",0,-300,640,21,MenuVisualTheme.Silver);
            return;
        }

        var body=ActionPanel("交易掮客 · "+heading,1520,750);
        Rule(body,-285);
        var scroll=ReplayWidgets.VerticalScroll(body,"TradePool",-282,-21,892,506,out var content);
        scroll.viewport.GetComponent<Image>().color=Color.clear;
        scroll.scrollSensitivity=76;
        var compare=ReplayWidgets.Panel(body,"Comparison",449,-21,550,506,MenuVisualTheme.Recess);
        MenuVisualTheme.DialogRim(compare,"Border",0,1.5f,MenuVisualTheme.Etching);
        var confirmTrade=choosing ? ActionButton(body,reveal ? "公开展示" : bid ? "提交报价" : "确认交换",
            618,-328,210,()=>SubmitDecision(pendingOption),true) : null;
        if (choosing) {
            ActionButton(body,reveal ? "放弃交换" : bid ? "不报价" : "全部拒绝",395,-328,190,()=>SubmitDecision(0));
        } else if (result && !shown.waiting) ActionButton(body,"知道了",618,-328,210,()=>SubmitDecision(0),true);
        string Key(int i)=>pool ? shown.optionKeys[i] : shown.tradeOffers[i-1].key;
        var db=CardDatabaseRepository.LoadAll();
        var entries=new List<(int index,CardDefinition card,DraftCardButton button)>();
        var info=TradeText(body,"",-369,-328,710,23,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
        RectTransform previewArea=null;
        void Compare(int index)
        {
            if (previewArea!=null) { previewArea.gameObject.SetActive(false); Destroy(previewArea.gameObject); }
            previewArea=ReplayWidgets.Rect(compare,"Cards",0,0,550,506);
            void Face(string caption,string key,int x,int width)
            {
                TradeText(previewArea,caption,x,214,width+10,22,MenuVisualTheme.MainAccent);
                PreviewCard(previewArea,key,x,0,width);
                TradeText(previewArea,LocalizeDraft($"「{key}」"),x,-212,width+16,21,MenuVisualTheme.Paper);
            }
            if (reveal) {
                Face(index>0 ? "将向全桌展示" : "卡牌预览",Key(Math.Max(index,1)),0,264);
            } else {
                Face(owner+" 展示",shown.tradeKey,-142,236);
                if (!result || traded) TradeText(previewArea,"⇄",0,0,46,32,MenuVisualTheme.MainAccent);
                if (index>0) {
                    string who=bid ? "你的报价" : shown.tradeOffers[index-1].seat+" 号位报价";
                    Face(who,Key(index),142,236);
                } else TradeText(previewArea,result ? "未成交" : bid ? "选择一张牌报价" : "选择一份报价",142,0,232,21,MenuVisualTheme.Silver);
            }
            foreach (var entry in entries) entry.button.SetChosen(entry.index==index && (!result || traded));
            if (confirmTrade!=null) confirmTrade.interactable=index>0;
            info.text=result ? traded ? $"{owner} 与 {shown.tradePartner} 号位已交换，双方牌池已更新" : "本次未交换，牌池保持不变" :
                index>0 ? (reveal ? "已选  " : "报价  ")+LocalizeDraft($"「{Key(index)}」") : "尚未选择";
        }
        // With up to four offers, use a single row of larger faces. Keep seat
        // labels above the artwork so they never cover a card's title or cost.
        bool singleRow=!pool && count<=4;
        int pitch=singleRow ? Math.Min(324,864/count) : 216;
        int artWidth=pool ? 142 : singleRow ? Math.Min(256,pitch-30) : 120;
        int artHeight=(int)(artWidth*1.4f);
        int height=pool ? 242 : singleRow ? artHeight+96 : 242;
        int focus=result ? -1 : 1;
        for (int i=1;i<=count;i++) {
            int index=i;
            var card=DeckRepository.ResolveCard(SealedPool.Entry(Key(i)),db);
            var tile=ReplayWidgets.Panel(content,"TradeCard"+i,0,0,pitch-12,height,MenuVisualTheme.Recess);
            var edge=ReplayWidgets.Panel(tile,"Edge",0,pool ? 16 : 0,artWidth+6,artHeight+6,Color.clear).GetComponent<Image>();
            var face=ReplayWidgets.Panel(edge.rectTransform,"Art",0,0,artWidth,artHeight,MenuVisualTheme.Ink).GetComponent<Image>();
            face.preserveAspect=true;
            if (singleRow ? CardImageLibrary.TryLoadFullCard(card,out var sprite) : CardImageLibrary.TryLoadThumbnail(card,out sprite)) {face.sprite=sprite;face.color=Color.white;}
            else MainMenuController.BindTileArt(face,card);
            var name=TradeText(tile,"",0,-height/2f+(singleRow ? 23 : 17),pitch-22,singleRow ? 22 : 19,MenuVisualTheme.Paper);
            var rim=MenuVisualTheme.DialogRim(tile,"Selection",0,3,MenuVisualTheme.MainAccent);
            var button=tile.gameObject.AddComponent<DraftCardButton>();
            button.transition=Selectable.Transition.None;
            button.Bind(edge,rim.gameObject,name,card,SetHover);
            entries.Add((index,card,button));
            if (!pool) {
                int seat=shown.tradeOffers[i-1].seat;
                bool winner=seat==shown.tradePartner;
                if (winner) focus=i;
                TradeText(tile,seat+" 号位"+(winner ? " · 已成交" : ""),0,height/2f-(singleRow ? 23 : 17),
                    pitch-22,singleRow ? 22 : 19,winner ? MenuVisualTheme.MainAccent : MenuVisualTheme.ArchivePaper);
            }
            button.onClick.AddListener(()=>{
                if (submitted || result || !body.gameObject.activeInHierarchy) return;
                if (choosing) {
                    pendingOption=pendingOption==index ? -1 : index;
                    PreviewSelection();
                }
                HideDetail();
                hovered=null;
                Compare(choosing ? pendingOption : index);
            });
        }
        if (choosing) focus=pendingOption;
        Compare(focus);
        var total=TradeText(body,"",-283,267,868,24,MenuVisualTheme.MainAccent,TextAnchor.MiddleLeft);
        var empty=TradeText(scroll.viewport,"没有符合条件的牌",0,0,520,23,MenuVisualTheme.Silver);
        void Filter(string term)
        {
            term=term.Trim();
            int n=0;
            foreach (var entry in entries) {
                bool visible=term.Length==0 || GamePreferences.CardName(entry.card).IndexOf(term,StringComparison.OrdinalIgnoreCase)>=0 ||
                    entry.card.cardName.IndexOf(term,StringComparison.OrdinalIgnoreCase)>=0;
                entry.button.gameObject.SetActive(visible);
                if (!visible) continue;
                var rt=(RectTransform)entry.button.transform;
                rt.anchorMin=rt.anchorMax=new Vector2(.5f,1);
                rt.anchoredPosition=singleRow ? new Vector2((n-(count-1)*.5f)*pitch,-253)
                    : new Vector2((n%4-1.5f)*216,-125-(n/4)*252);
                n++;
            }
            empty.gameObject.SetActive(n==0);
            total.text=pool ? $"我的牌池  ·  {n} 张" : $"全桌报价  ·  {n} 份";
            content.sizeDelta=new Vector2(0,Math.Max(506,(n+3)/4*252));
            scroll.StopMovement();
            content.anchoredPosition=Vector2.zero;
        }
        if (pool) {
            var search=ReplayWidgets.Input(body,"",-35,267,360);
            search.placeholder=ReplayWidgets.Label(search.transform,"搜索中英文卡名",0,0,336,46,21);
            search.placeholder.color=MenuVisualTheme.Silver;
            search.onValueChanged.AddListener(Filter);
        }
        Filter("");
        if (pool && focus>0) content.anchoredPosition=new Vector2(0,Math.Min((focus-1)/4*252,content.sizeDelta.y-506));
        TradeText(body,reveal ? "展示预览" : result && traded ? "成交牌张" : "交换对比",449,267,550,24,MenuVisualTheme.MainAccent);
    }
}
