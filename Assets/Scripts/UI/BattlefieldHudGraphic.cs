using UnityEngine;
using UnityEngine.Sprites;
using UnityEngine.UI;

// ComfyUI supplies the complete frame artwork. Unity nine-slices it to fit the
// changing viewport. The small marks below identify rows and selectable targets.
public sealed class BattlefieldHudGraphic : Image
{
    internal const float EntryRadius=15;
    public enum Surface { Journal, Record, Stack, StackHeader, Entry, Phase, Seat, Portrait, Tray, Rail, JournalHeader, OpponentTray, StatusFilter, StackLink }

    MenuThemeStyle theme;
    Surface surface;
    Color trim;
    Vector2 inkUv;
    bool targetable;
    float recordOpen;
    bool UsesPlainTexture => surface is Surface.Seat or Surface.Portrait or Surface.Phase or Surface.Entry or Surface.Record or Surface.Rail
        or Surface.Journal or Surface.Stack or Surface.StatusFilter or Surface.StackLink;
    public override Texture mainTexture => UsesPlainTexture ? Texture2D.whiteTexture : base.mainTexture;

    internal void SetRecordOpen(float progress)
    {
        if(Mathf.Approximately(recordOpen,progress))return;
        recordOpen=progress;
        SetVerticesDirty();
    }

    public static void Apply(RectTransform host, MenuThemeStyle style, Surface part, Color accent, bool targetable = false)
    {
        var child = host.Find("DuelFinish") as RectTransform;
        if (child == null)
        {
            var go = new GameObject("DuelFinish", typeof(RectTransform), typeof(CanvasRenderer), typeof(BattlefieldHudGraphic));
            child = (RectTransform)go.transform;
            child.SetParent(host, false);
            child.anchorMin = Vector2.zero;
            child.anchorMax = Vector2.one;
            child.offsetMin = child.offsetMax = Vector2.zero;
            if (part == Surface.Seat)
            {
                child.offsetMin = new Vector2(-8, -3);
                child.offsetMax = new Vector2(8, 0);
            }
            go.GetComponent<BattlefieldHudGraphic>().raycastTarget = false;
        }
        // The portrait lies under its transparent metal bezel. All other
        // controls keep their native text, icons and click target above the frame.
        if (part == Surface.Portrait)
        {
            if (child.GetSiblingIndex() != host.childCount - 1) child.SetAsLastSibling();
        }
        else if (child.GetSiblingIndex() != 0) child.SetAsFirstSibling();

        var graphic = child.GetComponent<BattlefieldHudGraphic>();
        if (graphic.theme == style && graphic.surface == part && graphic.trim == accent && graphic.targetable == targetable) return;
        graphic.theme = style;
        graphic.surface = part;
        graphic.trim = accent;
        graphic.targetable = targetable;
        string name = part switch {
            Surface.Portrait => "Avatar",
            Surface.Phase => "Phase", Surface.Seat => "Seat", Surface.Tray or Surface.OpponentTray => "Hand",
            Surface.Rail => "HandRail", _ => "Ink"
        };
        bool landscape = part is Surface.JournalHeader or Surface.StackHeader;
        bool tray = part is Surface.Tray or Surface.OpponentTray;
        bool customTray = tray && style.HandFrame != null;
        graphic.sprite = customTray ? style.HandFrame : graphic.UsesPlainTexture ? null : landscape ? style.Load<Sprite>(style.HeaderArt) ?? Resources.Load<Sprite>(MenuThemeCatalog.Default.HeaderArt) : style.BattlefieldFrame(name);
        graphic.type = landscape || part == Surface.Portrait ? Type.Simple : Type.Sliced;
        graphic.pixelsPerUnitMultiplier = customTray ? 1 : 1.55f;
        if (tray) {
            bool upper = customTray && part == Surface.OpponentTray;
            child.offsetMin = customTray ? new Vector2(-9, upper ? -19 : 0) : Vector2.zero;
            child.offsetMax = customTray ? new Vector2(9, upper ? 0 : 19) : Vector2.zero;
            child.localScale = new Vector3(1, upper ? -1 : 1, 1);
        }
        var ink = style.BattlefieldFrame("Ink");
        if (ink != null)
        {
            var uv = DataUtility.GetOuterUV(ink);
            graphic.inkUv = new Vector2((uv.x+uv.z)*.5f,(uv.y+uv.w)*.5f);
        }
        if (part == Surface.Seat)
        {
            var print=child.Find("SeatPrint")?.GetComponent<SeatBackdropGraphic>();
            if (print==null) {
                var go=new GameObject("SeatPrint",typeof(RectTransform),typeof(SeatBackdropGraphic));
                print=go.GetComponent<SeatBackdropGraphic>();
                print.rectTransform.SetParent(child,false);
                print.rectTransform.anchorMin=Vector2.zero;
                print.rectTransform.anchorMax=Vector2.one;
                print.rectTransform.offsetMin=new Vector2(2,2);
                print.rectTransform.offsetMax=new Vector2(-2,-2);
                print.raycastTarget=false;
            }
            print.texture=style.Load<Texture2D>(style.DuelSeatBackdrop);
            print.enabled=print.texture!=null;
            print.color=new Color(1,1,1,.21f);
        }
        graphic.SetVerticesDirty();
    }

    protected override void OnPopulateMesh(VertexHelper mesh)
    {
        mesh.Clear();
        if (theme == null || (!UsesPlainTexture && sprite == null)) return;
        Rect r = GetPixelAdjustedRect();
        if (r.width < 2 || r.height < 2) return;

        switch (surface)
        {
            case Surface.Rail:
                DrawSourceRail(mesh,r);
                return;
            case Surface.Seat:
                DrawPlaque(mesh,r);
                return;
            case Surface.Phase:
                DrawPhasePlate(mesh,r);
                return;
            case Surface.Portrait:
                DrawPortraitRim(mesh,r);
                return;
            case Surface.Journal:
            case Surface.Stack:
                DrawSidePanel(mesh,r);
                return;
            case Surface.JournalHeader:
            case Surface.StackHeader:
                DrawHorizon(mesh, r);
                return;
            case Surface.Record:
                DrawInset(mesh,r,new Color32(32,34,41,255),
                    Color.Lerp(new Color32(63,66,77,255),trim,recordOpen*.40f));
                return;
            case Surface.StatusFilter:
                // The button supplies the hover and pressed fills behind this rim.
                DrawInset(mesh,r,Color.clear,targetable?trim:new Color32(75,78,87,255));
                return;
            case Surface.StackLink:
                DrawInset(mesh,r,new Color32(34,37,45,255),
                    Color.Lerp(new Color32(60,63,73,255),trim,.19f));
                return;
            case Surface.Entry:
                if(targetable){
                    Color highlight=Color.Lerp(new Color32(32,34,41,255),trim,.12f);
                    StackSurfaceMesh.Draw(mesh,r,Rect.zero,EntryRadius,1,highlight,highlight,trim);
                }
                return;
        }
        base.OnPopulateMesh(mesh);
        if((surface is Surface.Tray or Surface.OpponentTray) && theme.HandFrame==null)
            DrawPanelEdge(mesh,r);
    }

    // A single inset with clipped corners, kept inside its scroll mask.
    void DrawInset(VertexHelper mesh,Rect r,Color fill,Color edge)
    {
        float cut=Mathf.Min(5,Mathf.Min(r.width,r.height)*.25f);
        float line=1f/Mathf.Max(.6f,canvas==null?1:canvas.scaleFactor);
        void Point(float x,float y,float dx,float dy){
            var p=new Vector2(x,y);
            var q=p+new Vector2(dx,dy)*line;
            mesh.AddVert(p,edge,inkUv);
            mesh.AddVert(q,edge,inkUv);
            mesh.AddVert(q,fill,inkUv);
        }
        const float bevel=.4142f;
        Point(r.xMin+cut,r.yMax,bevel,-1);
        Point(r.xMax-cut,r.yMax,-bevel,-1);
        Point(r.xMax,r.yMax-cut,-1,-bevel);
        Point(r.xMax,r.yMin+cut,-1,bevel);
        Point(r.xMax-cut,r.yMin,-bevel,1);
        Point(r.xMin+cut,r.yMin,bevel,1);
        Point(r.xMin,r.yMin+cut,1,bevel);
        Point(r.xMin,r.yMax-cut,1,-bevel);
        for(int i=0;i<24;i+=3){
            int next=(i+3)%24;
            mesh.AddTriangle(i,next,next+1);
            mesh.AddTriangle(i,next+1,i+1);
            if(i>0&&next!=0&&fill.a>0)mesh.AddTriangle(2,i+2,next+2);
        }
    }

    void DrawSidePanel(VertexHelper mesh,Rect r)
    {
        // Only the header picks up the table colour. Card names behind the
        // stack must not bleed through the two columns of text.
        Color top=Color.Lerp(new Color32(35,37,45,255),theme.ArchivePanel,.14f);
        Color body=new Color32(22,24,30,255);
        Color foot=new Color32(18,20,26,255);
        top.a=.96f;
        float cut=Mathf.Min(6,Mathf.Min(r.height,r.width)*.15f);
        void Span(float y,float inset,Color tint)
        {
            int n=mesh.currentVertCount;
            mesh.AddVert(new Vector2(r.xMin+inset,y),tint,inkUv);
            mesh.AddVert(new Vector2(r.xMax-inset,y),tint,inkUv);
            if(n==0)return;
            mesh.AddTriangle(n-2,n,n+1);
            mesh.AddTriangle(n-2,n+1,n-1);
        }
        Span(r.yMax-1.5f,cut+1.5f,top);
        Span(r.yMax-cut-1.5f,1.5f,top);
        Span(r.yMax-Mathf.Min(60,r.height*.75f),1.5f,body);
        Span(r.yMin+cut+1.5f,1.5f,foot);
        Span(r.yMin+1.5f,cut+1.5f,foot);
        DrawPanelEdge(mesh,r,true);
    }

    void DrawPanelEdge(VertexHelper mesh,Rect r,bool sidePanel=false)
    {
        // One continuous edge with short accent tips. The captions sit directly
        // on the theme artwork, including when the hand is folded.
        Color rim=Color.Lerp(theme.ControlEdge,theme.ArchivePaper,.18f);
        rim.a=sidePanel?.14f:.62f;
        Color glint=Color.Lerp(trim,theme.ArchivePaper,.23f);
        glint.a=sidePanel?.42f:.9f;
        float tip=Mathf.Min(sidePanel?18:30,r.width*.2f);
        for(int side=0;side<2;side++){
            float dx=side==0?1:-1,x=side==0?r.xMin+1.5f:r.xMax-1.5f;
            Line(mesh,new Vector2(x,r.yMin+7.5f),new Vector2(x,r.yMax-7.5f),1.25f,rim);
            for(int end=0;end<2;end++){
                float dy=end==0?1:-1,y=end==0?r.yMin+1.5f:r.yMax-1.5f;
                Vector2 P(float a,float b)=>new(x+dx*a,y+dy*b);
                Line(mesh,P(0,6),P(6,0),1.8f,glint);
                Line(mesh,P(6,0),P(tip,0),1.8f,glint);
            }
        }
        Rule(mesh,r.xMin+1.5f+tip,r.xMax-1.5f-tip,r.yMax-1.5f,1.25f,rim);
        Rule(mesh,r.xMin+1.5f+tip,r.xMax-1.5f-tip,r.yMin+1.5f,1.25f,rim);
    }

    void DrawSourceRail(VertexHelper mesh,Rect r)
    {
        bool tide=theme.IsTidelights;
        Color ink=Color.Lerp(theme.SectionFill,Color.black,.20f);
        Color light=tide?Color.Lerp(theme.Recess,theme.ArchivePanel,.60f):Color.Lerp(theme.ArchivePanel,trim,.13f);
        mesh.AddVert(r.min,ink,inkUv);
        mesh.AddVert(new Vector2(r.xMin,r.yMax),light,inkUv);
        mesh.AddVert(r.max,light,inkUv);
        mesh.AddVert(new Vector2(r.xMax,r.yMin),ink,inkUv);
        mesh.AddTriangle(0,1,2);mesh.AddTriangle(0,2,3);
        Color seam=Color.Lerp(theme.ControlEdge,trim,.25f);
        if(tide){
            seam=theme.Etching;seam.a=.38f;
            Rule(mesh,r.xMin+4,r.xMax-4,r.yMin+1,1,seam);
            return;
        }
        seam.a=.63f;
        Rule(mesh,r.xMin,r.xMax,r.yMin+1,1.5f,seam);
        Rule(mesh,r.xMin,r.xMax,r.yMax-1,1.5f,seam);
        Color engraving=seam;engraving.a=.23f;
        float y=r.center.y;
        // The Sanctum rail echoes the facets in its stonework.
        for(float x=r.xMin+7;x+40<r.xMax;x+=40){
            Line(mesh,new Vector2(x,y),new Vector2(x+15,y),1,engraving);
            Line(mesh,new Vector2(x+15,y),new Vector2(x+20,y+4),1,engraving);
            Line(mesh,new Vector2(x+20,y+4),new Vector2(x+25,y),1,engraving);
            Line(mesh,new Vector2(x+25,y),new Vector2(x+20,y-4),1,engraving);
            Line(mesh,new Vector2(x+20,y-4),new Vector2(x+15,y),1,engraving);
            Line(mesh,new Vector2(x+25,y),new Vector2(x+40,y),1,engraving);
        }
    }

    // One ink wash beneath the text, with a folded corner and a narrow metallic edge.
    void DrawPlaque(VertexHelper mesh, Rect r)
    {
        float left=r.xMin, right=r.xMax, top=r.yMax, bottom=r.yMin;
        const float cut=SeatBackdropGraphic.Corner;
        Color light=Color.Lerp(theme.ArchivePanel,trim,.08f), dark=Color.Lerp(theme.SectionFill,Color.black,.28f);
        light.a=.98f;dark.a=.97f;
        mesh.AddVert(new Vector2(left,top),light,inkUv);
        mesh.AddVert(new Vector2(right-cut,top),dark,inkUv);
        mesh.AddVert(new Vector2(right,top-cut),dark,inkUv);
        mesh.AddVert(new Vector2(right,bottom),dark,inkUv);
        mesh.AddVert(new Vector2(left,bottom),Color.Lerp(light,dark,.65f),inkUv);
        mesh.AddTriangle(0,1,2);mesh.AddTriangle(0,2,3);mesh.AddTriangle(0,3,4);
        Color edge=theme.ControlEdge;edge.a=.46f;
        Rule(mesh,left+1,right-cut,top-1,1,edge);
        Line(mesh,new Vector2(right-cut,top-1),new Vector2(right-1,top-cut),1,edge);
        Line(mesh,new Vector2(right-1,top-cut),new Vector2(right-1,bottom+1),1,edge);
        edge.a=.23f;Rule(mesh,left+1,right-1,bottom+1,1,edge);
        Line(mesh,new Vector2(left+1,bottom+1),new Vector2(left+1,top-1),1,edge);
        Color inlay=trim;inlay.a=.92f;
        Rule(mesh,left+1,left+49,top-1,2,inlay);
    }

    // One continuous ground for the readout and its optional action row.
    void DrawPhasePlate(VertexHelper mesh, Rect r)
    {
        Color light=Color.Lerp(theme.ArchivePanel,trim,.065f);
        Color dark=Color.Lerp(theme.SectionFill,Color.black,.24f);
        light.a=dark.a=.98f;
        StackSurfaceMesh.Draw(mesh,r,Rect.zero,8,1,light,dark,Color.clear);
        DrawPanelEdge(mesh,r);
    }

    void DrawPortraitRim(VertexHelper mesh, Rect r)
    {
        var contour=BattlefieldPortraitShape.Contour;
        float radius=BattlefieldPortraitShape.Radius(r);
        float bevel=Mathf.Clamp(radius*.052f,1f,2.2f)+(targetable?1.15f:0f);
        Color shadow=Color.Lerp(theme.SectionFill,Color.black,.54f);
        Color darkMetal=Color.Lerp(shadow,trim,targetable?.8f:.36f);
        Color lightMetal=Color.Lerp(trim,theme.ArchivePaper,targetable?.88f:.56f);
        for(int i=0;i<contour.Length;i++){
            Vector2 point=contour[i];
            float light=Mathf.Clamp01(.54f+.36f*point.y-.31f*point.x);
            Color metal=Color.Lerp(darkMetal,lightMetal,light);
            mesh.AddVert(r.center+point*(radius-.6f),shadow,inkUv);
            mesh.AddVert(r.center+point*(radius+.35f),metal,inkUv);
            mesh.AddVert(r.center+point*(radius+bevel),metal,inkUv);
            metal.a=0;
            mesh.AddVert(r.center+point*(radius+bevel+.85f),metal,inkUv);
        }
        for(int i=0;i<contour.Length;i++){
            int a=4*i,b=4*((i+1)%contour.Length);
            for(int band=0;band<3;band++){
                mesh.AddTriangle(a+band,b+band,a+band+1);
                mesh.AddTriangle(a+band+1,b+band,b+band+1);
            }
        }
    }

    // Crop at the source aspect ratio. The two docks show different sections of the
    // same landscape, fading behind the title and into the panel below.
    void DrawHorizon(VertexHelper mesh, Rect r)
    {
        Vector4 uv = DataUtility.GetOuterUV(sprite);
        float fraction = Mathf.Min(1, r.width * sprite.rect.height / (r.height * sprite.rect.width));
        float start = (1 - fraction) * (surface == Surface.JournalHeader ? .30f : .84f);
        for (int y = 0; y < 3; y++)
        {
            float v = y == 1 ? .32f : y / 2f;
            for (int x = 0; x < 4; x++)
            {
                float u = x / 3f;
                float alpha = x switch { 0 => .08f, 1 => .14f, 2 => .39f, _ => .26f };
                alpha *= y == 0 ? 0 : y == 1 ? .72f : 1f;
                mesh.AddVert(new Vector2(r.xMin + u*r.width, r.yMin + v*r.height), new Color(1,1,1,alpha),
                    new Vector2(Mathf.Lerp(uv.x,uv.z,start + u*fraction),Mathf.Lerp(uv.y,uv.w,v)));
                if (y == 0 || x == 0) continue;
                int i = y*4+x;
                mesh.AddTriangle(i-5,i-1,i);
                mesh.AddTriangle(i-5,i,i-4);
            }
        }
    }

    void Rule(VertexHelper mesh,float x1,float x2,float y,float width,Color tint) =>
        Line(mesh,new Vector2(x1,y),new Vector2(x2,y),width,tint);

    void Line(VertexHelper mesh,Vector2 a,Vector2 b,float width,Color tint)
    {
        Vector2 normal = Vector2.Perpendicular((b-a).normalized)*(.5f*width);
        int i = mesh.currentVertCount;
        mesh.AddVert(a-normal,tint,inkUv); mesh.AddVert(b-normal,tint,inkUv);
        mesh.AddVert(b+normal,tint,inkUv); mesh.AddVert(a+normal,tint,inkUv);
        mesh.AddTriangle(i,i+1,i+2); mesh.AddTriangle(i,i+2,i+3);
    }
}

// Sample the entire theme print inside the same clipped corner as its metal rim.
internal sealed class SeatBackdropGraphic : RawImage
{
    internal const float Corner=12;
    protected override void OnPopulateMesh(VertexHelper mesh)
    {
        mesh.Clear();
        Rect r=GetPixelAdjustedRect();
        if(r.width<=0 || r.height<=0)return;
        float cut=Mathf.Min(Corner-1,Mathf.Min(r.width,r.height));
        void Point(float x,float y)=>mesh.AddVert(new Vector2(x,y),color,
            new Vector2((x-r.xMin)/r.width,(y-r.yMin)/r.height));
        Point(r.xMin,r.yMax);Point(r.xMax-cut,r.yMax);Point(r.xMax,r.yMax-cut);
        Point(r.xMax,r.yMin);Point(r.xMin,r.yMin);
        mesh.AddTriangle(0,1,2);mesh.AddTriangle(0,2,3);mesh.AddTriangle(0,3,4);
    }
}
