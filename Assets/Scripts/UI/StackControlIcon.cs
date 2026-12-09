using UnityEngine;
using UnityEngine.UI;

// Resolution-independent controls: magnifier, directional chevron and close.
[RequireComponent(typeof(CanvasRenderer))]
public sealed class StackControlIcon : MaskableGraphic
{
    public bool SmoothEdges;
    public enum Kind { View,Right,Left,Close,Up,Down,Cog,Ledger,Book }
    [field: SerializeField] public Kind Current {get;private set;}
    public void SetKind(Kind kind){if(Current==kind)return;Current=kind;SetVerticesDirty();}
    protected override void OnPopulateMesh(VertexHelper vh)
    {
        vh.Clear();
        // A journal rebuild can detach the old row before uGUI drains its geometry queue.
        if(canvas==null)return;
        float scale=Mathf.Min(rectTransform.rect.width,rectTransform.rect.height)/22;
        if(Current==Kind.View) {
            for(int i=0;i<32;i++){float a=i*Mathf.PI/16,b=(i+1)*Mathf.PI/16;Line(vh,new Vector2(-2,2)+new Vector2(Mathf.Cos(a),Mathf.Sin(a))*6,new Vector2(-2,2)+new Vector2(Mathf.Cos(b),Mathf.Sin(b))*6,scale);}
            Line(vh,new Vector2(2,-2),new Vector2(8,-8),scale);
        }else if(Current==Kind.Cog) {
            for(int i=0;i<8;i++){
                float a=i*Mathf.PI/4;
                var direction=new Vector2(Mathf.Cos(a),Mathf.Sin(a));
                Line(vh,direction*6,direction*9,scale);
            }
            Circle(vh,6,scale);Circle(vh,2.2f,scale);
        }else if(Current==Kind.Ledger) {
            Trace(vh,scale,new(-7,8),new(7,8),new(7,-8),new(-7,-8),new(-7,8));
            for(int y=-4;y<=4;y+=4)Line(vh,new Vector2(-3,y),new Vector2(3,y),scale);
        }else if(Current==Kind.Book) {
            Trace(vh,scale,new(0,5),new(-7,7),new(-9,7),new(-9,-5),new(-6,-5),new(0,-8),
                new(6,-5),new(9,-5),new(9,7),new(7,7),new(0,5),new(0,-8));
        }else if(Current==Kind.Close){Line(vh,new Vector2(-6,6),new Vector2(6,-6),scale);Line(vh,new Vector2(-6,-6),new Vector2(6,6),scale);}
        else if(Current is Kind.Up or Kind.Down){
            float sign=Current==Kind.Up?1:-1;
            Line(vh,new Vector2(-7,-3*sign),new Vector2(0,4*sign),scale);
            Line(vh,new Vector2(0,4*sign),new Vector2(7,-3*sign),scale);
        }else {float sign=Current==Kind.Right?1:-1;Line(vh,new Vector2(-3*sign,7),new Vector2(4*sign,0),scale);Line(vh,new Vector2(4*sign,0),new Vector2(-3*sign,-7),scale);}
    }
    private void Circle(VertexHelper vh,float radius,float scale)
    {
        for(int i=0;i<24;i++){
            float a=i*Mathf.PI/12,b=(i+1)*Mathf.PI/12;
            Line(vh,new Vector2(Mathf.Cos(a),Mathf.Sin(a))*radius,new Vector2(Mathf.Cos(b),Mathf.Sin(b))*radius,scale);
        }
    }

    private void Trace(VertexHelper vh,float scale,params Vector2[] points)
    {
        for(int i=1;i<points.Length;i++)Line(vh,points[i-1],points[i],scale);
    }

    private void Line(VertexHelper vh,Vector2 a,Vector2 b,float scale)
    {
        if (SmoothEdges) {
            BattlefieldUiStroke.Line(vh, a * scale, b * scale, 1.2f * scale, color, .65f / Mathf.Max(.1f, canvas.scaleFactor));
            return;
        }
        Vector2 n=new Vector2(-(b-a).y,(b-a).x).normalized*1.2f;int start=vh.currentVertCount;
        vh.AddVert((a+n)*scale,color,Vector2.zero);vh.AddVert((b+n)*scale,color,Vector2.zero);vh.AddVert((b-n)*scale,color,Vector2.zero);vh.AddVert((a-n)*scale,color,Vector2.zero);
        vh.AddTriangle(start,start+1,start+2);vh.AddTriangle(start,start+2,start+3);
    }
}
