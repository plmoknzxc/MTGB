using UnityEngine;
using UnityEngine.UI;

// A typical scan has only 400 px of illustration. Always preserve proportions
// and feather the edges into the existing header instead of stretching it.
public sealed class DeckCoverBanner : RawImage
{
    internal void SetArt(Sprite sprite,Rect region)
    {
        texture=sprite!=null?sprite.texture:null;
        if(sprite==null)return;
        var r=sprite.rect;
        uvRect=new Rect((r.x+region.x*r.width)/texture.width,(r.y+region.y*r.height)/texture.height,
            region.width*r.width/texture.width,region.height*r.height/texture.height);
    }

    protected override void OnPopulateMesh(VertexHelper mesh)
    {
        mesh.Clear();
        var box=rectTransform.rect;
        if(texture==null || box.width<=0 || box.height<=0)return;
        float w=Mathf.Round(uvRect.width*texture.width),h=Mathf.Round(uvRect.height*texture.height);
        if(w<=0 || h<=0)return;
        // At most one output pixel per texel unless the scan is shorter than
        // the banner. The poster is rendered in pixel units on its own canvas.
        float pixels=canvas!=null && canvas.renderMode!=RenderMode.WorldSpace?canvas.scaleFactor:1f;
        if(pixels<=0)return;
        float scale=Mathf.Max(box.height/h,Mathf.Min(box.width/w,1f/pixels));
        float width=Mathf.Min(box.width,w*scale);
        float start=Mathf.Round((box.width-width)*.65f*pixels)/pixels;
        // Snap the crop to whole source pixels. A half-texel offset would
        // blend adjacent rows even at native resolution.
        float srcWidth=width/scale,srcHeight=box.height/scale;
        float u=Mathf.Round(uvRect.center.x*texture.width-srcWidth*.5f)/texture.width;
        float v=Mathf.Round(uvRect.y*texture.height+(h-srcHeight)*.77f)/texture.height;
        float vHeight=srcHeight/texture.height;
        int vertex=0;
        void Slice(float fraction,float alpha)
        {
            var tint=color;
            tint.a*=alpha;
            float tx=u+srcWidth*fraction/texture.width;
            float x=box.x+start+width*fraction;
            mesh.AddVert(new Vector3(x,box.yMin),tint,new Vector2(tx,v));
            mesh.AddVert(new Vector3(x,box.yMax),tint,new Vector2(tx,v+vHeight));
            if(vertex>0)
            {
                mesh.AddTriangle(vertex-2,vertex-1,vertex);
                mesh.AddTriangle(vertex,vertex-1,vertex+1);
            }
            vertex+=2;
        }
        Slice(0,0);
        Slice(.06f,.12f);
        Slice(.21f,.88f);
        Slice(.28f,1);
        Slice(.72f,1);
        Slice(.79f,.88f);
        Slice(.94f,.12f);
        Slice(1,0);
    }
}
