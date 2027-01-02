using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class BattlefieldController
{
    private readonly List<DuelTargetArrow> attachmentArrows=new List<DuelTargetArrow>();
    readonly Dictionary<int,DuelCardView> tuckedAuras=new();
    readonly HashSet<int> auraHosts=new();
    bool rearrangingField;

    void PrepareAuraStacks()
    {
        tuckedAuras.Clear();
        auraHosts.Clear();
        if(worldTable==null || view?.players==null || !(IsDuelTable||IsFourPlayerScene))return;
        foreach(var p in view.players)
            foreach(var aura in p.battlefield??Array.Empty<DuelCardView>()){
                if(aura.faceDown || aura.creature || aura.land || aura.attachedToKind!="card"
                    || aura.currentType?.Split(' ').Contains("Aura")!=true)continue;
                // A player enchantment or Aura on another attachment still needs
                // its own slot. Never hide a permanent whose host is unavailable.
                var host=view.players.SelectMany(player=>player.battlefield??Array.Empty<DuelCardView>())
                    .FirstOrDefault(c=>c.id==aura.attachedToId);
                if(host==null||host.attachedToKind=="card"||host.id==aura.id)continue;
                tuckedAuras.Add(aura.id,aura);
                auraHosts.Add(host.id);
            }
    }

    void PresentAuraStacks()
    {
        foreach(var group in tuckedAuras.Values.GroupBy(c=>c.attachedToId)){
            var host=retainedCards.Select(key=>arenaCards[key]).FirstOrDefault(item=>
                item.world!=null && item.card.id==group.Key && item.card.zone=="Battlefield");
            if(IsFourPlayerScene && fourFieldLocations.TryGetValue(group.Key,out var location))
                foreach(var aura in group)fourFieldLocations[aura.id]=(location.seat,location.page,aura);
            if(host==null)continue;
            int count=group.Count(),index=0;
            foreach(var aura in group.OrderBy(c=>c.id)){
                string key="Aura:"+aura.id;
                var size=host.root.sizeDelta;
                float offset=.19f*(++index);
                DrawArenaCard(host.root,aura,1,key,key,Vector2.up*(size.y*offset),size,false,0,index);
                var item=arenaCards[key];
                item.world.AuraHost=host.world;
                item.world.AuraOffset=offset;
                item.world.SeatViewport=host.world.SeatViewport;
                item.world.SeatMotionSpace=host.world.SeatMotionSpace;
                item.world.PileFanLayer=(count-index)*2;
            }
            host.world.PileFanLayer=2*count;
        }
    }

    private DuelCardView[] PublicBattlefieldCards() => (view?.players??Array.Empty<DuelPlayerView>())
        .SelectMany(p=>p.battlefield??Array.Empty<DuelCardView>()).ToArray();

    private string AttachmentEntityName(string kind,int id)
    {
        if(kind=="player") {
            var player=view?.players?.FirstOrDefault(p=>p.targetId==id);
            return player==null?"":PlayerDisplayName(player.seat);
        }
        var card=PublicBattlefieldCards().FirstOrDefault(c=>c.id==id);
        if(card==null)return "";
        return card.faceDown?TapPaymentText("面朝下卡牌","Face-down card","裏向きのカード"):AbilitySourceName(card);
    }

    private string AttachmentDescription(DuelCardView card)
    {
        var lines=new List<string>();
        if(card.attachedToKind is "card" or "player") {
            string name=AttachmentEntityName(card.attachedToKind,card.attachedToId);
            if(name.Length>0)lines.Add(TapPaymentText("附着于：","Attached to: ","エンチャント／装備先：")+SafeDetail(name));
        }
        var names=(card.attachedByIds??Array.Empty<int>()).Select(id=>AttachmentEntityName("card",id)).Where(n=>n.Length>0);
        if(names.Any())lines.Add(TapPaymentText("附着物：","Attachments: ","ついているカード：")+string.Join(", ",names.Select(SafeDetail)));
        return string.Join("\n",lines);
    }

    // Reuse the existing animated target arrow. These links are read-only and
    // only visible while inspecting an attached object or its host.
    private void RefreshAttachmentLinks()
    {
        var links=new List<(int from,string kind,int to)>();
        if(integrated&&surface!=null&&view!=null&&inspectedCardId!=0&&Node("InspectPanel").gameObject.activeSelf) {
            var cards=PublicBattlefieldCards();var inspected=cards.FirstOrDefault(c=>c.id==inspectedCardId);
            if(inspected!=null) {
                if(inspected.attachedToKind is "card" or "player")links.Add((inspected.id,inspected.attachedToKind,inspected.attachedToId));
                foreach(int id in inspected.attachedByIds??Array.Empty<int>()) {
                    var source=cards.FirstOrDefault(c=>c.id==id);
                    if(source?.attachedToKind=="card"&&source.attachedToId==inspected.id)links.Add((id,"card",inspected.id));
                }
            }
        }
        int used=0;
        foreach(var link in links) {
            var from=AttackEntity("card",link.from);var to=AttackEntity(link.kind,link.to);
            if(from==null||to==null||!from.gameObject.activeInHierarchy||!to.gameObject.activeInHierarchy)continue;
            if(used==attachmentArrows.Count)attachmentArrows.Add(NewAttackArrow("AttachmentLink_"+used));
            var arrow=attachmentArrows[used++];arrow.SetVisible(true);
            arrow.SetEndpoints(surface.InverseTransformPoint(from.TransformPoint(from.rect.center)),surface.InverseTransformPoint(to.TransformPoint(to.rect.center)),Blue);
            // Keep links behind dialogs and the inspected card, with no raycasts.
            arrow.transform.SetSiblingIndex(Mathf.Max(0,Node("InspectPanel").GetSiblingIndex()-1));
        }
        for(int i=used;i<attachmentArrows.Count;i++)attachmentArrows[i].SetVisible(false);
    }
}
