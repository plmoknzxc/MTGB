using System;
using UnityEngine;
#if UNITY_EDITOR
using UnityEditor;
using UnityEngine.UIElements;
using System.Reflection;
#elif UNITY_STANDALONE_WIN
using System.Collections.Concurrent;
using System.Runtime.InteropServices;
using System.Text;
#endif

// Accept files only over the import field, using the coordinates of the actual drop.
public sealed class DeckImageDropTarget : MonoBehaviour
{
    public Action<string[]> onDrop;

    bool Contains(Vector2 screenPoint)
    {
        var canvas=GetComponentInParent<Canvas>().rootCanvas;
        var camera=canvas.renderMode==RenderMode.ScreenSpaceOverlay ? null : canvas.worldCamera;
        return RectTransformUtility.RectangleContainsScreenPoint((RectTransform)transform,screenPoint,camera);
    }

#if UNITY_EDITOR
    static readonly Type GameViewType=typeof(EditorWindow).Assembly.GetType("UnityEditor.GameView");
    static readonly PropertyInfo GameRect=GameViewType?.GetProperty("targetInView",BindingFlags.NonPublic|BindingFlags.Public|BindingFlags.Instance);
    EditorWindow[] views;

    void OnEnable()
    {
        if(GameRect==null)return;
        views=Array.ConvertAll(Resources.FindObjectsOfTypeAll(GameViewType),v=>(EditorWindow)v);
        foreach(var view in views)
        {
            view.rootVisualElement.RegisterCallback<DragUpdatedEvent>(OnDragUpdate,TrickleDown.TrickleDown);
            view.rootVisualElement.RegisterCallback<DragPerformEvent>(OnDropFiles,TrickleDown.TrickleDown);
        }
    }

    void OnDisable()
    {
        if(views==null)return;
        foreach(var view in views)
        {
            if(view==null)continue;
            view.rootVisualElement.UnregisterCallback<DragUpdatedEvent>(OnDragUpdate,TrickleDown.TrickleDown);
            view.rootVisualElement.UnregisterCallback<DragPerformEvent>(OnDropFiles,TrickleDown.TrickleDown);
        }
    }

    bool OverField(object root,Vector2 position)
    {
        var view=Array.Find(views,v=>v!=null && v.rootVisualElement==root as VisualElement);
        if(view==null || DragAndDrop.paths.Length==0)return false;
        var area=(Rect)GameRect.GetValue(view);
        var mouse=view.rootVisualElement.WorldToLocal(position);
        if(!area.Contains(mouse))return false;
        var uv=Rect.PointToNormalized(area,mouse);
        return Contains(new Vector2(uv.x*Screen.width,(1-uv.y)*Screen.height));
    }

    void OnDragUpdate(DragUpdatedEvent evt)
    {
        if(!OverField(evt.currentTarget,evt.mousePosition))return;
        DragAndDrop.visualMode=DragAndDropVisualMode.Copy;
        evt.StopImmediatePropagation();
    }

    void OnDropFiles(DragPerformEvent evt)
    {
        if(!OverField(evt.currentTarget,evt.mousePosition))return;
        var files=(string[])DragAndDrop.paths.Clone();
        DragAndDrop.AcceptDrag();
        evt.StopImmediatePropagation();
        onDrop?.Invoke(files);
    }
#elif UNITY_STANDALONE_WIN
    const int GetMessageHook=3, DropFilesMessage=0x233, ExtendedStyle=-20, AcceptFilesStyle=0x10;
    const uint RemoveMessage=1;
    delegate IntPtr HookCallback(int code,IntPtr removed,IntPtr message);
    static readonly HookCallback Callback=ReadWindowMessage;
    // Unity's native window can pump messages on a separate thread.
    static readonly ConcurrentQueue<(string[] files,float x,float y)> drops=new ConcurrentQueue<(string[],float,float)>();
    static IntPtr window,hook;
    static bool previouslyAccepted;

    [StructLayout(LayoutKind.Sequential)] struct Point { public int x,y; }
    [StructLayout(LayoutKind.Sequential)] struct Bounds { public int left,top,right,bottom; }
    [StructLayout(LayoutKind.Sequential)] struct Message { public IntPtr hwnd; public uint id; public IntPtr handle; }

    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd,out uint process);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern IntPtr FindWindowExW(IntPtr parent,IntPtr after,string windowClass,string title);
    [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr hwnd,int index);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hwnd,out Bounds bounds);
    [DllImport("user32.dll")] static extern IntPtr SetWindowsHookExW(int id,HookCallback callback,IntPtr module,uint thread);
    [DllImport("user32.dll")] static extern bool UnhookWindowsHookEx(IntPtr id);
    [DllImport("user32.dll")] static extern IntPtr CallNextHookEx(IntPtr id,int code,IntPtr wParam,IntPtr lParam);
    [DllImport("shell32.dll")] static extern void DragAcceptFiles(IntPtr hwnd,bool accept);
    [DllImport("shell32.dll")] static extern bool DragQueryPoint(IntPtr drop,out Point position);
    [DllImport("shell32.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern uint DragQueryFileW(IntPtr drop,uint index,StringBuilder path,uint length);
    [DllImport("shell32.dll")] static extern void DragFinish(IntPtr drop);

    void OnEnable()
    {
        using var process=System.Diagnostics.Process.GetCurrentProcess();
        uint thread;
        var candidate=IntPtr.Zero;
        do
        {
            candidate=FindWindowExW(IntPtr.Zero,candidate,"UnityWndClass",null);
            if(candidate==IntPtr.Zero)return;
            thread=GetWindowThreadProcessId(candidate,out uint owner);
            if(owner==(uint)process.Id)break;
        } while(true);
        window=candidate;
        hook=SetWindowsHookExW(GetMessageHook,Callback,IntPtr.Zero,thread);
        if(hook==IntPtr.Zero)return;
        previouslyAccepted=(GetWindowLongW(window,ExtendedStyle)&AcceptFilesStyle)!=0;
        DragAcceptFiles(window,true);
    }

    [AOT.MonoPInvokeCallback(typeof(HookCallback))]
    static IntPtr ReadWindowMessage(int code,IntPtr removed,IntPtr address)
    {
        if(code>=0 && removed.ToInt64()==RemoveMessage && Marshal.ReadInt32(address,IntPtr.Size)==DropFilesMessage)
        {
            var msg=Marshal.PtrToStructure<Message>(address);
            if(msg.hwnd==window)
            {
                var drop=msg.handle;
                try
                {
                    if(DragQueryPoint(drop,out var point) && GetClientRect(window,out var size) && size.right>0 && size.bottom>0)
                    {
                        string[] files=Array.Empty<string>();
                        if(DragQueryFileW(drop,uint.MaxValue,null,0)==1)
                        {
                            uint length=DragQueryFileW(drop,0,null,0);
                            var file=new StringBuilder((int)length+1);
                            DragQueryFileW(drop,0,file,length+1);
                            files=new[]{file.ToString()};
                        }
                        drops.Enqueue((files,(float)point.x/size.right,1f-(float)point.y/size.bottom));
                    }
                }
                finally
                {
                    Marshal.WriteInt32(address,IntPtr.Size,0); // Consume the handle exactly once.
                    DragFinish(drop);
                }
            }
        }
        return CallNextHookEx(IntPtr.Zero,code,removed,address);
    }

    void Update()
    {
        while(drops.TryDequeue(out var drop))
            if(Contains(new Vector2(drop.x*Screen.width,drop.y*Screen.height)))onDrop?.Invoke(drop.files);
    }

    void OnDisable()
    {
        if(hook!=IntPtr.Zero)
        {
            if(!previouslyAccepted)DragAcceptFiles(window,false);
            UnhookWindowsHookEx(hook);
        }
        hook=window=IntPtr.Zero;
        while(drops.TryDequeue(out _)){}
    }
#endif
}
