using System.IO;
using UnityEngine;
using UnityEngine.UI;

// Display the exact pixels used for both clipboard and file export.
public sealed class DeckPosterPreview : RawImage
{
    string deckText;
    byte[] png;

    public void Display(Texture2D pixels,string serializedDeck)
    {
        texture=pixels;
        deckText=serializedDeck;
        enabled=true;
    }

    public byte[] Encode()
    {
        if(png!=null)return png;
        using var output=new MemoryStream();
        DeckPosterPng.Write(output,((Texture2D)texture).EncodeToPNG(),deckText);
        png=output.ToArray();
        return png;
    }

    protected override void OnDestroy()
    {
        if(texture!=null)Destroy(texture);
        base.OnDestroy();
    }
}
