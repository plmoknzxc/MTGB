using System;
using System.IO;
using System.Runtime.InteropServices;
using UnityEngine;

internal static class DeckImageClipboard
{
    public static void Copy(byte[] png,Texture2D pixels)
    {
#if UNITY_EDITOR_WIN || UNITY_STANDALONE_WIN
        // PNG keeps the MTGB deck chunk. CF_DIB also lets bitmap-only apps paste the artwork.
        uint format=RegisterClipboardFormatW("PNG");
        if(format==0)throw new IOException("无法注册剪贴板图片格式。");
        var dib=BitmapData(pixels);
        IntPtr owner=CreateWindowExW(0,"STATIC",null,0,0,0,0,0,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero,IntPtr.Zero);
        IntPtr pngHandle=IntPtr.Zero,bitmapHandle=IntPtr.Zero;
        try
        {
            pngHandle=CopyToGlobal(png);
            bitmapHandle=CopyToGlobal(dib);
            if(owner==IntPtr.Zero || !OpenClipboard(owner))throw new IOException("剪贴板正忙，请再试一次。");
            try
            {
                if(!EmptyClipboard())throw new IOException("无法写入剪贴板。");
                Publish(format,ref pngHandle);
                Publish(8,ref bitmapHandle); // CF_DIB
            }
            finally {CloseClipboard();}
        }
        finally
        {
            if(pngHandle!=IntPtr.Zero)GlobalFree(pngHandle);
            if(bitmapHandle!=IntPtr.Zero)GlobalFree(bitmapHandle);
            if(owner!=IntPtr.Zero)DestroyWindow(owner);
        }
#else
        throw new PlatformNotSupportedException("此平台请使用「另存为」保存 PNG 图片。");
#endif
    }

#if UNITY_EDITOR_WIN || UNITY_STANDALONE_WIN
    static byte[] BitmapData(Texture2D pixels)
    {
        // RGB24 is bottom-up like a DIB, but Windows uses BGR with DWORD-aligned rows.
        int width=pixels.width,height=pixels.height,stride=(width*3+3)&~3;
        var result=new byte[40+height*stride];
        using var writer=new BinaryWriter(new MemoryStream(result));
        writer.Write(40);writer.Write(width);writer.Write(height);
        writer.Write((ushort)1);writer.Write((ushort)24);
        var rgb=pixels.GetRawTextureData<byte>();
        for(int y=0;y<height;y++)
        {
            int src=y*width*3,dst=40+y*stride;
            for(int x=0;x<width;x++,src+=3,dst+=3)
            {
                result[dst]=rgb[src+2];result[dst+1]=rgb[src+1];result[dst+2]=rgb[src];
            }
        }
        return result;
    }

    static IntPtr CopyToGlobal(byte[] data)
    {
        var memory=GlobalAlloc(2,(UIntPtr)(uint)data.Length); // GMEM_MOVEABLE
        if(memory==IntPtr.Zero)throw new OutOfMemoryException();
        var pointer=GlobalLock(memory);
        if(pointer==IntPtr.Zero){GlobalFree(memory);throw new IOException("无法分配剪贴板内存。");}
        try {Marshal.Copy(data,0,pointer,data.Length);}
        finally {GlobalUnlock(memory);}
        return memory;
    }

    static void Publish(uint format,ref IntPtr memory)
    {
        if(SetClipboardData(format,memory)==IntPtr.Zero)throw new IOException("无法复制卡组图片。");
        memory=IntPtr.Zero; // Windows now owns this handle.
    }

    [DllImport("user32.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern IntPtr CreateWindowExW(uint exStyle,string windowClass,string title,uint style,int x,int y,int w,int h,IntPtr parent,IntPtr menu,IntPtr instance,IntPtr parameter);
    [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr hwnd);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern uint RegisterClipboardFormatW(string name);
    [DllImport("user32.dll")] static extern bool OpenClipboard(IntPtr owner);
    [DllImport("user32.dll")] static extern bool CloseClipboard();
    [DllImport("user32.dll")] static extern bool EmptyClipboard();
    [DllImport("user32.dll")] static extern IntPtr SetClipboardData(uint format,IntPtr memory);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalAlloc(uint flags,UIntPtr size);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalLock(IntPtr memory);
    [DllImport("kernel32.dll")] static extern bool GlobalUnlock(IntPtr memory);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalFree(IntPtr memory);
#endif
}
