using System.Collections;
using System.Collections.Generic;
using System;
using System.IO;
using UnityEngine;
using UnityEngine.UI;

public sealed partial class MainMenuController
{
    private CardDefinition previewFaceCard;
    private readonly List<int> previewFaceIndexes = new List<int>();
    private int previewFacePosition;
    private int CurrentPreviewFace => previewFaceIndexes.Count == 0 ? 0 : previewFaceIndexes[previewFacePosition];
    private RectTransform previewPanelRect, previewDetailsRect;
    private RectTransform previewMat, previewGallery;
    internal const float InspectorToolSize=36, InspectorToolGap=6, InspectorToolInset=10;
    private Button previewFlipButton;
    private Image previewFlipIcon;
    private Text previewMissingLabel, previewHeading;
    private Coroutine previewFlipAnimation;
    private Vector2 previewLayoutSize;
    private bool previewHadSwitch, previewWasGallery;
    private int previewRevision = -1;

    private string localArtworkDirectory;

    private void OpenLocalArtwork(CardDefinition card)
    {
        var root=(RectTransform)deckBuilderGroup.transform;
        var shade=PuzzleModal(root,"LocalArtwork");
        var panel=MenuVisualTheme.ArchiveSection(shade,"Gallery","本地异画",0,0,790,730,MenuVisualTheme.SideAccent);
        var faces=previewFaceIndexes.FindAll(index=>{
            try { CardArtImportService.GetPath(card,index); return true; }
            catch (ArgumentException) { return false; }
        });
        int facePosition=Mathf.Max(0,faces.IndexOf(CurrentPreviewFace));
        int face=faces[facePosition];
        var heading=ReplayWidgets.Label(panel,"",0,262,710,54,24,TextAnchor.MiddleCenter);
        var art=ReplayWidgets.Rect(panel,"CardImage",0,26,276,376).gameObject.AddComponent<Image>();
        art.preserveAspect=true;
        var caption=ReplayWidgets.Label(panel,"",0,-189,690,44,20,TextAnchor.MiddleCenter);
        string[] paths=Array.Empty<string>();
        int index=0;
        Button prev=null,next=null,apply=null,reset=null;
        prev=PuzzleButton(panel,"上一张",-230,26,130,()=>{index--;Draw();});
        next=PuzzleButton(panel,"下一张",230,26,130,()=>{index++;Draw();});
        apply=PuzzleButton(panel,"使用此图",0,-254,194,()=>{CardArtImportService.Select(card,face,paths[index]);Refresh();},true);
        reset=PuzzleButton(panel,"恢复此面",218,-254,194,()=>{CardArtImportService.Select(card,face,null);Refresh();});
        PuzzleButton(panel,"导入图片",-218,-254,194,()=>{
            string directory=Directory.Exists(localArtworkDirectory)?localArtworkDirectory:Environment.GetFolderPath(Environment.SpecialFolder.MyPictures);
            OpenTransferFile(shade,"LocalArtworkFile","导入卡面图片",".png",Directory.Exists(directory)?directory:null,null,(path,_)=>{
                CardArtImportService.Import(card,path,face);
                localArtworkDirectory=Path.GetDirectoryName(path);
                Refresh();
            },".jpg",".jpeg");
        });
        if(faces.Count>1)
            PuzzleButton(panel,"切换牌面",-110,-319,192,()=>{
                facePosition=(facePosition+1)%faces.Count;
                face=faces[facePosition];
                Reload();
            });
        PuzzleButton(panel,"关闭",faces.Count>1?110:0,-319,192,()=>ClosePuzzleModal(root,shade));

        void Reload()
        {
            paths=CardArtImportService.List(card,face);
            CardArtImportService.TryGetPath(card,face,out string active);
            index=Mathf.Max(0,Array.IndexOf(paths,active));
            Draw();
        }
        void Refresh()
        {
            RefreshArtwork();
            cardArtPanel.RefreshLocalSelection();
            Reload();
        }
        void Draw()
        {
            heading.text=GamePreferences.CardName(card)+"  ·  "+card.PrintingKey+
                (faces.Count>1?(face==0?"  ·  正面":face==1?"  ·  背面":"  ·  第 "+(face+1)+" 面"):"");
            bool hasArt=paths.Length>0;
            bool active=CardArtImportService.TryGetPath(card,face,out string current);
            bool inUse=hasArt && active && paths[index]==current;
            if(hasArt) art.sprite=CardImageLibrary.LoadLocalArtworkPreview(paths[index]);
            else {CardImageLibrary.TryLoadFullCard(card,face,out var original);art.sprite=original;}
            art.enabled=art.sprite!=null;
            caption.text=hasArt?$"{index+1} / {paths.Length}"+(inUse?"  ·  使用中":""):"选择 PNG 或 JPEG 卡面图片";
            prev.gameObject.SetActive(paths.Length>1);next.gameObject.SetActive(paths.Length>1);
            prev.interactable=index>0;next.interactable=index+1<paths.Length;
            apply.interactable=hasArt && !inUse && art.enabled;
            reset.interactable=active;
        }
        Reload();
    }

    private void CreateCardPreviewChrome()
    {
        if (cardPreviewImage == null || cardPreviewGroup == null) return;
        previewPanelRect = (RectTransform)cardPreviewGroup.transform;
        previewDetailsRect = previewPanelRect.Find("CardInfoScroll") as RectTransform;
        previewHeading=AddText(previewPanelRect,"CardDetailsHeading","卡牌详情",21,MenuVisualTheme.ArchivePaper,TextAnchor.MiddleLeft);
        MenuTypography.Use(previewHeading,MenuTypography.Face.Heading);
        previewMat=MenuVisualTheme.Detail(previewPanelRect,"PortraitMat",MenuVisualTheme.Recess).rectTransform;
        previewMat.SetAsFirstSibling();
        previewMat.gameObject.AddComponent<RectMask2D>();
        MenuVisualTheme.Background(previewMat,MenuThemeArtwork.Role.Hall,.11f);
        previewGallery=(RectTransform)new GameObject("DeckEditorArtContent",typeof(RectTransform)).transform;
        previewGallery.SetParent(previewPanelRect,false);
        previewGallery.anchorMin=Vector2.zero;previewGallery.anchorMax=Vector2.one;
        previewGallery.gameObject.SetActive(false);
        cardPreviewImage.preserveAspect = true;
        cardPreviewImage.raycastTarget = false;

        previewMissingLabel = AddText(previewPanelRect,"MissingFaceImage","",17,MenuVisualTheme.Muted,TextAnchor.MiddleCenter);
        previewMissingLabel.gameObject.SetActive(false);
        var flip = ReplayWidgets.Panel(previewPanelRect, "FlipPreviewFace", 0, 0, 46, 40, MenuVisualTheme.Slate);
        previewFlipButton = flip.gameObject.AddComponent<Button>();
        MenuVisualTheme.StyleArchiveControl(previewFlipButton);
        previewFlipButton.onClick.AddListener(CyclePreviewFace);
        previewFlipIcon = MenuVisualTheme.Detail(flip, "FlipIcon", MenuVisualTheme.Silver);
        previewFlipIcon.sprite = Resources.Load<Sprite>("Menu/FlipCard");
        previewFlipIcon.preserveAspect = true;
        previewFlipIcon.rectTransform.sizeDelta = new Vector2(34, 34);
        previewFlipButton.gameObject.SetActive(false);
        RefreshPreviewLayout();
    }

    private void RefreshAvailablePreviewFaces(CardDefinition card)
    {
        int previous = CurrentPreviewFace;
        previewFaceIndexes.Clear();
        previewFacePosition = 0;
        if (card == null) return;
        previewFaceIndexes.Add(0);
        if (card.features != null)
            foreach (var feature in card.features)
                if (feature != null && feature.faceIndex > 0 && !previewFaceIndexes.Contains(feature.faceIndex))
                    previewFaceIndexes.Add(feature.faceIndex);
        if (!previewFaceIndexes.Contains(1) && (CardImageLibrary.HasBackFace(card) || card.forgeSplitType is "Modal" or "Transform"))
            previewFaceIndexes.Add(1);
        previewFaceIndexes.Sort();
        previewFacePosition = Mathf.Max(0,previewFaceIndexes.IndexOf(previous));
    }

    private void CyclePreviewFace()
    {
        if (previewFaceCard == null || previewFaceIndexes.Count < 2 || previewFlipAnimation != null) return;
        previewFlipAnimation = StartCoroutine(FlipPreview());
    }

    private IEnumerator FlipPreview()
    {
        yield return TurnPreview(0, 88);
        if (previewFaceIndexes.Count > 1)
        {
            previewFacePosition = (previewFacePosition + 1) % previewFaceIndexes.Count;
            RenderCardDetail(previewFaceCard);
        }
        yield return TurnPreview(-88, 0);
        previewFlipAnimation = null;
    }

    private IEnumerator TurnPreview(float start, float end)
    {
        const float halfDuration = .12f;
        float began = Time.unscaledTime;
        for (float t = 0; t < 1; t = (Time.unscaledTime - began) / halfDuration)
        {
            float angle = Mathf.Lerp(start, end, Mathf.SmoothStep(0, 1, t));
            SetPreviewRotation(angle);
            yield return null;
        }
        SetPreviewRotation(end);
    }

    private void SetPreviewRotation(float angle)
    {
        var rotation = Quaternion.Euler(0, angle, 0);
        cardPreviewImage.rectTransform.localRotation = rotation;
        previewMissingLabel.rectTransform.localRotation = rotation;
    }

    private void CancelPreviewFlip()
    {
        if (previewFlipAnimation == null) return;
        StopCoroutine(previewFlipAnimation);
        previewFlipAnimation = null;
        SetPreviewRotation(0);
    }

    private void OnDisable() => CancelPreviewFlip();

    private void RefreshPreviewImages(CardDefinition card)
    {
        if (cardPreviewImage == null || previewFlipButton == null) return;
        int index = CurrentPreviewFace;
        Sprite art = null;
        if (card != null)
        {
            if (index == 0) art = LoadCardSprite(card);
            else CardImageLibrary.TryLoadFullCard(card,index,out art);
        }
        cardPreviewImage.sprite = art;
        cardPreviewImage.enabled = art != null;
        cardPreviewImage.color = Color.white;
        bool missing = card != null && art == null;
        previewMissingLabel.gameObject.SetActive(missing && !previewGallery.gameObject.activeSelf);
        if (missing) previewMissingLabel.text = DeckCompanion.Text("此面暂无卡图","No artwork for this face","この面の画像は未取得");
        previewFlipIcon.rectTransform.localScale = index == 0 ? Vector3.one : new Vector3(-1, 1, 1);
        RefreshPreviewLayout();
    }

    private void LateUpdate()
    {
        if (previewFlipAnimation != null && !IsDeckBuilderVisible()) CancelPreviewFlip();
        UpdateDeckCollapseLayout();
        RefreshPreviewLayout();
    }

    private void RefreshPreviewLayout()
    {
        if (previewPanelRect == null || previewFlipButton == null) return;
        Vector2 panel = previewPanelRect.rect.size;
        bool gallery=previewGallery.gameObject.activeSelf;
        bool canFlip=previewFaceIndexes.Count>1;
        if (panel == previewLayoutSize && canFlip == previewHadSwitch && gallery==previewWasGallery && previewRevision==GamePreferences.Revision) return;
        previewLayoutSize = panel;
        previewHadSwitch = canFlip;
        previewWasGallery=gallery;
        previewMat.gameObject.SetActive(!gallery);
        cardPreviewImage.gameObject.SetActive(!gallery);
        previewFlipButton.gameObject.SetActive(!gallery && canFlip);
        previewMissingLabel.gameObject.SetActive(!gallery && previewFaceCard!=null && cardPreviewImage.sprite==null);
        previewDetailsRect.gameObject.SetActive(!gallery);
        previewRevision=GamePreferences.Revision;
        previewHeading.text = DeckCompanion.Text("卡牌详情","Card details","カード詳細");
        float width = Mathf.Max(1,Mathf.Min(242,panel.x-32,panel.y*.355f/1.4f));
        float height = width*1.4f;
        void AtTop(RectTransform rect,float y,float w,float h)
        {
            rect.anchorMin=rect.anchorMax=new Vector2(.5f,1);
            rect.pivot=new Vector2(.5f,1);
            rect.anchoredPosition=new Vector2(0,-y);
            rect.sizeDelta=new Vector2(w,h);
        }
        float headerHeight=2*InspectorToolInset+InspectorToolSize;
        float collapseSlot=InspectorToolSize+InspectorToolGap;
        AtTop(previewHeading.rectTransform,InspectorToolInset,panel.x-2*InspectorToolInset-collapseSlot,InspectorToolSize);
        previewHeading.rectTransform.anchoredPosition+=Vector2.left*(collapseSlot*.5f);
        previewGallery.offsetMin=new Vector2(3,4);
        previewGallery.offsetMax=new Vector2(-3,-headerHeight);
        float artTop=headerHeight+12;
        AtTop(cardPreviewImage.rectTransform,artTop,width,height);
        AtTop(previewMissingLabel.rectTransform,artTop,width,height);
        float bottom = artTop+height;
        AtTop(previewMat,headerHeight,panel.x-2,height+24);
        if (canFlip)
        {
            var flip = (RectTransform)previewFlipButton.transform;
            AtTop(flip, bottom + 15, flip.sizeDelta.x, flip.sizeDelta.y);
            bottom += 15 + flip.sizeDelta.y;
        }
        previewDetailsRect.offsetMin = new Vector2(7,8);
        previewDetailsRect.offsetMax = new Vector2(-5,-bottom-18);
    }
}
