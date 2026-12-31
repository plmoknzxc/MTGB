using System;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;

public sealed partial class BattlefieldController
{
    private int selectedBlocker=-1;
    private long blockRequest;
    private DuelTargetArrow blockArrow;
    private readonly List<CombatLink> blockLines=new();
    private bool IsBlockingChoice=>integrated&&!IsFourPlayerScene&&canAct&&!submitted&&view?.awaitingInput==true&&view.request.kind=="InputBlock" && view.request.seat==seat && !GameSettingsPanel.IsOpen && !viewingBattlefield;
    private bool CanSelectBlocker(int id)
    {
        if(!IsBlockingChoice)return false;
        string remove="block-remove:"+id;
        return view.request.options.Any(o=>!o.disabled && (o.defenderId==id && o.id.StartsWith("block:") || o.id==remove));
    }
    private bool BlockCandidate(int id)=>CanSelectBlocker(id) || IsBlockingChoice && selectedBlocker>=0 &&
        view.request.options.Any(o=>!o.disabled && o.defenderId==selectedBlocker && o.attackerId==id && o.id.StartsWith("block:"));
    private bool BeginBlock(int id,long expected)
    {
        if(expected!=requestId || !CanSelectBlocker(id))return false;
        Node("InspectPanel").gameObject.SetActive(false);
        selectedBlocker=id;blockRequest=requestId;PresentIntegrated(connectionText.text);return true;
    }
    private bool CancelBlockSelection()
    {
        if(!IsBlockingChoice || selectedBlocker<0 || blockRequest!=requestId)return false;
        selectedBlocker=-1;
        PresentIntegrated(connectionText.text);
        return true;
    }
    private void ClickBlockCard(int id,long expected)
    {
        if(!IsBlockingChoice || expected!=requestId)return;
        if(id==selectedBlocker){CancelBlockSelection();return;}
        if(selectedBlocker>=0)
        {
            int pair=OptionIndex("block:"+selectedBlocker+":"+id);
            if(pair>=0){Choose(pair,expected);return;}
        }
        // A click undoes this blocker's last assignment. Dragging still starts
        // in BeginBlock so it can change targets or toggle an individual pair.
        int remove=OptionIndex("block-remove:"+id);
        if(remove>=0 && !view.request.options[remove].disabled){Choose(remove,expected);return;}
        BeginBlock(id,expected);
    }
    private bool DropBlock(Vector2 position,long expected)
    {
        if(!IsBlockingChoice||expected!=requestId)return false;
        int option=BlockOptionAt(position);
        if(option>=0)return TrySubmitPresentedOption(option,expected);
        CancelBlockSelection();return false;
    }
    private int BlockOptionAt(Vector2 position)
    {
        var button=ChoiceButtonAt(position);
        if(button==null || !button.name.StartsWith("Card_"))return -1;
        int option=OptionIndex("block:"+selectedBlocker+":"+button.name.Substring(5));
        return option>=0 && !view.request.options[option].disabled?option:-1;
    }
    private void UpdateBlockArrow(Vector2 position)
    {
        if(blockArrow==null)return;
        if(!IsBlockingChoice || selectedBlocker<0 || blockRequest!=requestId || !canvas.pixelRect.Contains(position)){blockArrow.SetVisible(false);return;}
        var source=AttackEntity("card",selectedBlocker);
        if(source==null){blockArrow.SetVisible(false);return;}
        int option=BlockOptionAt(position);
        // An assigned pair already has a live link. Don't draw a second one over it
        // or trail an arrow across the HUD while the player moves to Undo.
        if(option>=0 ? view.request.options[option].selected : !BattlefieldCardDragCapture.Active ||
            RectTransformUtility.RectangleContainsScreenPoint(source,position,canvas.worldCamera))
        {blockArrow.SetVisible(false);return;}
        var target=option>=0?AttackEntity("card",view.request.options[option].attackerId):null;
        RectTransformUtility.ScreenPointToLocalPointInRectangle(surface,position,canvas.worldCamera,out var end);
        if(target!=null)end=PlayerArrowEdge(target,surface.InverseTransformPoint(source.position));
        blockArrow.SetVisible(true);
        blockArrow.SetEndpoints(PlayerArrowEdge(source,end),end,target!=null?BlockInk:new Color(.28f,.56f,.76f),target!=null,true,target);
    }
    private void PresentBlocking()
    {
        bool selecting=IsBlockingChoice&&selectedBlocker>=0&&blockRequest==requestId;
        if(selecting)
        {
            phaseText.text=TapPaymentText("选择阻挡目标","Choose attacker","ブロック先を選択");
            if(blockArrow==null)blockArrow=NewAttackArrow("BlockDraftArrow");
            UpdateBlockArrow(Input.mousePosition);
        }
        else if(blockArrow!=null)blockArrow.SetVisible(false);
        foreach(var blocker in (view?.players??Array.Empty<DuelPlayerView>()).SelectMany(p=>p.battlefield??Array.Empty<DuelCardView>()))
            foreach(int attacker in blocker.blockedAttackerIds??Array.Empty<int>())
                ShowCombatLink(blockLines,"BlockAssignment_",blocker.id,"card",attacker,BlockInk);
        FinishCombatLinks(blockLines);
    }
}
