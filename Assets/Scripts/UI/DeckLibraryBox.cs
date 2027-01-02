using UnityEngine;
using UnityEngine.UI;

// The hinged lid and lining sit behind the preview cards, the print and binding in front.
[RequireComponent(typeof(CanvasRenderer))]
public sealed class DeckLibraryBox : RawImage
{
    const float Width=260, Height=182, Depth=112;
    const float Left=-Width/2, Right=Width/2, Bottom=-Height/2, Top=Height/2;
    const float Lid=62;
    const float FaceLeft=Left+4, FaceRight=Right-4, FaceBottom=Bottom+7, FaceTop=Lid+1;
    bool cover,hinged;
    float opening,lift;
    Color edge,leather;
    static Texture2D grain;
    DeckLibraryBox shell,cap;

    internal static DeckLibraryBox Create(RectTransform host)
    {
        DeckLibraryBox Layer(string id,float w,float h)
        {
            var layer=ReplayWidgets.Rect(host,id,0,0,w,h).gameObject.AddComponent<DeckLibraryBox>();
            layer.raycastTarget=false;
            return layer;
        }

        var lid=Layer("Lid",Width+Depth,Height+Depth);
        lid.hinged=true;
        var print=Layer("Cover",FaceRight-FaceLeft,FaceTop-FaceBottom);
        print.cover=true;
        print.cap=lid;
        print.shell=Layer("Case",Width+Depth,Height+Depth);
        print.shell.texture=lid.texture=LeatherGrain();
        return print;
    }

    // One small, tileable texture for every case. Never read the card image
    // back from the GPU or consume game random numbers to shade the leather.
    static Texture2D LeatherGrain()
    {
        if(grain!=null)return grain;
        const int size=128;
        var rng=new System.Random(673);
        var pixels=new Color32[size*size];
        for(int i=0;i<pixels.Length;i++)
        {
            var value=(byte)rng.Next(219,252);
            pixels[i]=new Color32(value,value,value,255);
        }
        grain=new Texture2D(size,size,TextureFormat.RGBA32,true)
        {
            name="Deck case grain",hideFlags=HideFlags.HideAndDontSave,wrapMode=TextureWrapMode.Repeat
        };
        grain.SetPixels32(pixels);
        grain.Apply(true,true);
        return grain;
    }

    internal void SetBinding(ManaColorFlags colors)
    {
        int count=0;
        Color blend=Color.clear;
        void Mix(ManaColorFlags flag,Color32 tone)
        {
            if((colors&flag)==0)return;
            blend+=tone;
            count++;
        }
        Mix(ManaColorFlags.White,new Color32(119,96,70,255));
        Mix(ManaColorFlags.Blue,new Color32(37,78,126,255));
        Mix(ManaColorFlags.Black,new Color32(71,50,87,255));
        Mix(ManaColorFlags.Red,new Color32(138,52,40,255));
        Mix(ManaColorFlags.Green,new Color32(32,101,75,255));
        shell.leather=cap.leather=count>0?blend/count:new Color32(65,75,95,255);
        shell.SetVerticesDirty();
        cap.SetVerticesDirty();
    }

    internal void SetPose(float open,float emphasis)
    {
        Color accent=MenuVisualTheme.MainAccent;
        if(Mathf.Approximately(open,opening) && Mathf.Approximately(emphasis,lift) && shell.edge==accent)return;
        opening=shell.opening=cap.opening=open;
        lift=shell.lift=cap.lift=emphasis;
        shell.edge=cap.edge=accent;
        cap.SetVerticesDirty();
        SetVerticesDirty();
        shell.SetVerticesDirty();
    }

    protected override void OnPopulateMesh(VertexHelper mesh)
    {
        mesh.Clear();
        float yaw=(19f-16f*opening)*Mathf.Deg2Rad, pitch=11f*Mathf.Deg2Rad;
        var across=new Vector2(Mathf.Cos(yaw),-Mathf.Sin(yaw)*Mathf.Sin(pitch));
        var back=new Vector2(Mathf.Sin(yaw),Mathf.Cos(yaw)*Mathf.Sin(pitch));
        // The front slides down as the lid rotates around the rear edge.
        float drop=50f*Mathf.SmoothStep(0,1,opening*1.7f);
        float angle=opening*126f*Mathf.Deg2Rad;
        float sin=Mathf.Sin(angle),cos=Mathf.Cos(angle);
        Vector2 Project(float x,float y,float z)=>across*x+Vector2.up*(Mathf.Cos(pitch)*y)+back*(z-Depth*.5f);
        Vector2 Point(float x,float y,float z=0)
        {
            if(!hinged)return Project(x,y-drop*Mathf.InverseLerp(Bottom,Lid,y),z);
            float along=y-Lid,fromHinge=Depth-z;
            return Project(x,Lid-drop+along*cos+fromHinge*sin,Depth+along*sin-fromHinge*cos);
        }
        var uv=uvRect;
        if(cover)uv.yMin+=uv.height*drop/(Lid-Bottom);

        void Quad(Vector2 a,Vector2 b,Vector2 c,Vector2 d,Color ca,Color cb,Color cc,Color cd)
        {
            int start=mesh.currentVertCount;
            mesh.AddVert(a,ca,cover?new Vector2(uv.xMin,uv.yMin):a/128f);
            mesh.AddVert(b,cb,cover?new Vector2(uv.xMin,uv.yMax):b/128f);
            mesh.AddVert(c,cc,cover?new Vector2(uv.xMax,uv.yMax):c/128f);
            mesh.AddVert(d,cd,cover?new Vector2(uv.xMax,uv.yMin):d/128f);
            mesh.AddTriangle(start,start+1,start+2);
            mesh.AddTriangle(start,start+2,start+3);
        }

        void Front(float x0,float x1,float y0,float y1,Color low,Color high)
        {
            Quad(Point(x0,y0),Point(x0,y1),Point(x1,y1),Point(x1,y0),low,high,high,low);
        }
        if(cover)
        {
            Front(FaceLeft,FaceRight,FaceBottom,FaceTop,color,color);
            return;
        }

        void Side(float z0,float z1,float y0,float y1,Color near,Color far)
        {
            Quad(Point(Right,y0,z0),Point(Right,y1,z0),Point(Right,y1,z1),Point(Right,y0,z1),near,near,far,far);
        }
        void Cap(float z0,float z1,Color near,Color far)
        {
            Quad(Point(Left,Top,z0),Point(Left,Top,z1),Point(Right,Top,z1),Point(Right,Top,z0),near,far,far,near);
        }
        void Line(Vector2 a,Vector2 b,float width,Color tint)
        {
            Vector2 delta=b-a;
            Vector2 normal=new Vector2(-delta.y,delta.x).normalized;
            Vector2 inset=normal*(width*.5f);
            Vector2 feather=inset+normal*.8f;
            var clear=new Color(tint.r,tint.g,tint.b,0);
            Quad(a-inset,a+inset,b+inset,b-inset,tint,tint,tint,tint);
            Quad(a+inset,a+feather,b+feather,b+inset,tint,clear,clear,tint);
            Quad(a-feather,a-inset,b-inset,b-feather,clear,tint,tint,clear);
        }

        Color ink=new Color32(11,12,19,255);
        Color dark=Color.Lerp(leather,ink,.63f);
        Color bevel=Color.Lerp(leather,Color.white,.26f);
        Color trim=Color.Lerp(new Color32(227,192,135,255),edge,lift);
        Color rim=Color.Lerp(bevel,edge,lift*.68f);
        var shade=new Color(0,0,0,.65f);

        if(hinged)
        {
            var rimY=Lid-drop;
            var nearL=Project(Left,rimY,0);
            var nearR=Project(Right,rimY,0);
            var farL=Project(Left,rimY,Depth);
            var farR=Project(Right,rimY,Depth);
            // The visible mouth of the case, then the inside of its lid.
            Quad(nearL,farL,farR,nearR,ink,dark,dark,ink);
            Line(nearL,farL,2,leather);
            Line(nearR,farR,2,leather);
            if(angle>pitch)
            {
                Quad(farL,Point(Left,Lid),Point(Right,Lid),farR,ink,dark,dark,ink);
                Line(farL,Point(Left,Lid),3,leather);
                Line(farR,Point(Right,Lid),3,leather);
            }
            Side(0,Depth,Lid,Top,Color.Lerp(leather,dark,.5f),ink);
            if(angle<=pitch)
            {
                Cap(0,Depth,bevel,dark);
                Cap(5,Depth-7,Color.Lerp(leather,bevel,.4f),Color.Lerp(leather,dark,.25f));
                Cap(0,4,bevel,leather);
                Line(Point(Left+6,Top,12),Point(Right-6,Top,12),.65f,dark);
                Line(Point(Right-6,Top,12),Point(Right-6,Top,Depth-10),.65f,dark);
                Line(Point(Left,Top),Point(Left,Top,Depth),.6f,bevel);
                Line(Point(Left,Top,Depth),Point(Right,Top,Depth),.6f,leather);
            }
            Front(Left,Right,Lid,Top,dark,leather);
            Front(Left,Right,Top-6,Top,Color.clear,new Color(1,1,1,.12f));
            Side(0,Depth,Lid+1,Lid+3,trim,Color.Lerp(trim,ink,.8f));
            Line(Point(Left,Lid+2),Point(Right,Lid+2),1.2f,trim);
            Line(Point(Left,Top),Point(Right,Top),1,rim);
            Line(Point(Left,Lid),Point(Left,Top),.75f,bevel);
            Line(Point(Right,Lid),Point(Right,Top),.75f,leather);
            // The clasp stays entirely on the flap, clear of faces near the top of the art.
            Front(-16,16,Lid+5,Lid+18,ink,dark);
            Front(-16,16,Lid+7,Lid+18,Color.Lerp(trim,dark,.42f),trim);
            Front(-12,12,Lid+10,Lid+15,dark,ink);
            Line(Point(-16,Lid+18),Point(16,Lid+18),1,Color.Lerp(trim,Color.white,.7f));
            return;
        }

        // Recessed spine. The lid sits proud of the binding and shades it.
        Side(0,Depth,Bottom,Lid,dark,ink);
        Side(0,6,Bottom,Lid,leather,dark);
        Side(10,Depth-12,Bottom+10,Lid-12,ink,dark);
        Side(14,Depth-16,Bottom+13,Lid-15,Color.Lerp(leather,dark,.34f),ink);
        Side(0,Depth,Lid-9,Lid,shade,shade);
        // Fold the binding around the illustration with a narrow turned edge.
        Front(Left,FaceLeft+.2f,Bottom,Lid,ink,dark);
        Front(FaceRight-.2f,Right,Bottom,Lid,ink,dark);
        Front(Left,Right,Bottom,FaceBottom+.2f,ink,dark);
        Front(FaceLeft,FaceRight,FaceBottom,FaceBottom+14,shade,Color.clear);
        Front(FaceLeft,FaceRight,Lid-8,Lid,Color.clear,shade);
        Line(Point(Left,Bottom),Point(Left,Lid),.75f,bevel);
        Line(Point(Right,Bottom),Point(Right,Lid),.75f,leather);
        Line(Point(Left,Bottom),Point(Right,Bottom),.75f,dark);
        Line(Point(Left,Lid),Point(Right,Lid),1.5f,trim);
        Line(Point(Right,Lid),Point(Right,Lid,Depth),1,leather);
        Line(Point(Right,Lid,Depth),Point(Right,Bottom,Depth),.65f,dark);
        Line(Point(Right,Bottom),Point(Right,Bottom,Depth),.65f,dark);

        // Light catches the lower lip and fades up the corners as the case lifts.
        if(lift>0)
        {
            Color light=edge;
            light.a*=lift*lift;
            Color fade=light;
            fade.a=0;
            Line(Point(Left,Bottom+1),Point(Right,Bottom+1),2,light);
            Front(Left,Left+2,Bottom,Bottom+45,light,fade);
            Front(Right-2,Right,Bottom,Bottom+45,light,fade);
            Side(0,Depth,Bottom,Bottom+2,light,fade);
        }
    }
}
