using System;
using System.Buffers.Binary;
using System.IO;
using System.Text;

// Private ancillary PNG chunk. A normal image viewer skips it.
public static class DeckPosterPng
{
    static readonly byte[] Signature={137,80,78,71,13,10,26,10};
    static readonly byte[] ChunkType=Encoding.ASCII.GetBytes("mtGb");
    static readonly UTF8Encoding Utf8=new UTF8Encoding(false,true);
    const byte Version=1;
    const int MaxPayload=800001; // 200,000 deck-text characters, plus the version.

    public static void Write(Stream output,byte[] png,string deckText)
    {
        int length=1+Utf8.GetByteCount(deckText);
        if(length>MaxPayload || deckText.Length>200000)throw new InvalidDataException("牌表过长，无法写入图片。");
        // EncodeToPNG always ends in a twelve-byte IEND chunk.
        int end=png.Length-12;
        if(end<8 || BinaryPrimitives.ReadUInt32BigEndian(png.AsSpan(end,4))!=0 ||
           Encoding.ASCII.GetString(png,end+4,4)!="IEND")throw new InvalidDataException("PNG 编码失败。");
        var payload=new byte[length];payload[0]=Version;
        Utf8.GetBytes(deckText,0,deckText.Length,payload,1);
        output.Write(png,0,end);
        WriteNumber(output,(uint)length);
        output.Write(ChunkType,0,4);output.Write(payload,0,length);
        WriteNumber(output,Checksum(payload));
        output.Write(png,end,12);
    }

    public static string Read(string path)
    {
        using var file=File.OpenRead(path);
        using var reader=new BinaryReader(file);
        if(!reader.ReadBytes(Signature.Length).AsSpan().SequenceEqual(Signature))
            throw new InvalidDataException("请选择 PNG 格式的卡组展示图。");
        string text=null;
        bool header=false,pixels=false;
        var buffer=new byte[8];
        while(file.Length-file.Position>=12)
        {
            if(file.Read(buffer,0,8)!=8)break;
            uint length=BinaryPrimitives.ReadUInt32BigEndian(buffer);
            if(length>file.Length-file.Position-4)break;
            string type=Encoding.ASCII.GetString(buffer,4,4);
            if(!header && (type!="IHDR" || length!=13))break;
            header=true;
            if(type=="mtGb"){
                if(text!=null || length<2 || length>MaxPayload)break;
                var payload=reader.ReadBytes((int)length);
                if(payload.Length!=length || file.Read(buffer,0,4)!=4 || Checksum(payload)!=BinaryPrimitives.ReadUInt32BigEndian(buffer))break;
                if(payload[0]!=Version)throw new InvalidDataException("此卡组图片使用了较新的格式，请更新 MTGB。");
                text=Utf8.GetString(payload,1,payload.Length-1);
            }
            else{
                if(type=="IDAT")pixels=true;
                file.Seek(length+4L,SeekOrigin.Current);
                if(type=="IEND"){
                    if(length!=0 || !pixels)break;
                    return text??throw new InvalidDataException("图片里没有 MTGB 牌表数据，请选择新版导出的 PNG 原图。");
                }
            }
        }
        throw new InvalidDataException("PNG 或其中的牌表数据不完整，请重新获取原图。");
    }

    static void WriteNumber(Stream stream,uint value)
    {
        var bytes=new byte[4];
        BinaryPrimitives.WriteUInt32BigEndian(bytes,value);
        stream.Write(bytes,0,bytes.Length);
    }

    static uint Checksum(byte[] payload)
    {
        uint crc=uint.MaxValue;
        void Update(byte b){
            crc^=b;
            for(int i=0;i<8;i++)crc=(crc&1)==0?crc>>1:(crc>>1)^0xEDB88320u;
        }
        foreach(byte b in ChunkType)Update(b);
        foreach(byte b in payload)Update(b);
        return ~crc;
    }
}
