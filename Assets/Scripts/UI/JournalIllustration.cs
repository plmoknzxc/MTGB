using UnityEngine;
using UnityEngine.UI;

// A fixed illustration crop that blends into the adjacent text column.
// The alpha ramp uses the cropped texture UVs, so nothing behind the row is sampled.
public sealed class JournalIllustration : RawImage
{
    internal bool FadeLeft, Solid;
    protected override void OnPopulateMesh(VertexHelper mesh)
    {
        if(Solid){base.OnPopulateMesh(mesh);return;}
        mesh.Clear();
        Rect r=GetPixelAdjustedRect(), uv=uvRect;
        for(int column=0;column<4;column++){
            int stop=FadeLeft?3-column:column;
            float t=stop switch { 0=>0, 1=>.60f, 2=>.80f, _=>1 };
            Color tint=color;
            tint.a*=stop switch { 2=>.75f, 3=>0, _=>1f };
            float sample=FadeLeft?1-t:t;
            float x=r.xMin+r.width*sample,u=uv.xMin+uv.width*sample;
            mesh.AddVert(new Vector2(x,r.yMin),tint,new Vector2(u,uv.yMin));
            mesh.AddVert(new Vector2(x,r.yMax),tint,new Vector2(u,uv.yMax));
            if(column==0)continue;
            int i=2*column;
            mesh.AddTriangle(i-2,i-1,i+1);mesh.AddTriangle(i-2,i+1,i);
        }
    }
}
