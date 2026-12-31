using UnityEngine;

public sealed partial class BattlefieldController
{
    private void ResetRestartPresentation()
    {
        ResetCastingVisual();ResetZoneMotion();RestoreBattlefieldWindows();ResetNotices();
        expandedGroups.Clear();pages.Clear();groupRequest=0;groupExpandedFrame=-1;
        foreach(var page in fourWindowPages)page.pan=Vector2.zero;
        draggingFourSeat=-1;
        nameRequest=0;nameLanguageRevision=-1;pileRequest=0;selectedPileIndex=-1;
        CloseReviewCards();selectionPage=0;selectionKind=null;selectionLayoutKey=null;
        hoveredStack=null;detailCard=null;detailCardId=inspectedCardId=0;inspectHoverRevision++;
        if(integrated)Node("InspectPanel").gameObject.SetActive(false);
        if(cardSelectionOverlay!=null){Clear(cardSelectionOverlay);cardSelectionOverlay.gameObject.SetActive(false);}
        submitted=false;requestId=0;
        selectedBlocker=-1;ClearAttackSelection();
        automaticRequest=attemptedPaymentContext=0;
        selectedHandSource="Hand";ResetRedesignTransitions();
    }
}
