#if UNITY_EDITOR
using System;
using System.IO;
using System.Linq;
using System.Collections;
using System.Collections.Generic;
using System.Reflection;
using UnityEngine;
using UnityEngine.UI;
using UnityEngine.EventSystems;
public static class CardNoticeLayoutValidation1014 {
 static string Out; const BindingFlags Hidden=BindingFlags.Instance|BindingFlags.NonPublic;
 sealed class Host:MonoBehaviour{} public static bool Running;static List<string> checks=new();
 static object Get(object o,string n)=>o.GetType().GetField(n,Hidden).GetValue(o);
 static object Call(object o,string n,params object[] a)=>o.GetType().GetMethod(n,Hidden|BindingFlags.Public).Invoke(o,a);
 static ForgeSeatView Read(string n)=>JsonUtility.FromJson<ForgeSeatView>(File.ReadAllText(Out+"/ui-"+n+".json"));
 static void Check(bool ok,string n){if(!ok)throw new Exception(n);checks.Add("PASS "+n);}
 static void Capture(string n){var t=ScreenCapture.CaptureScreenshotAsTexture();File.WriteAllBytes(Out+"/"+n+".png",t.EncodeToPNG());UnityEngine.Object.Destroy(t);}
 public static void Run()=>Run(".tools/card-notice-layout-1014");
 public static void Run(string output){if(Running||!Application.isPlaying)throw new Exception("Play required and no active probe");Out=output;checks.Clear();Running=true;new GameObject("CardNoticeProbe").AddComponent<Host>().StartCoroutine(Guard(Exercise()));}
 static IEnumerator Guard(IEnumerator e){float initialScale=GamePreferences.TextScale;while(true){bool more;object next;try{more=e.MoveNext();next=more?e.Current:null;}catch(Exception ex){checks.Add("FAIL "+ex);more=false;next=null;}if(!more)break;yield return next;}GamePreferences.SetScale(initialScale);File.WriteAllLines(Out+"/ui-result.txt",checks);Running=false;}
 static IEnumerator Exercise(){
  while(!GamePreferences.Ready)yield return null;
  var ui=UnityEngine.Object.FindFirstObjectByType<ForgeBattlefieldController>()??new GameObject("CardNoticeBoard").AddComponent<ForgeBattlefieldController>();ui.enabled=false;ui.GetType().GetField("service",Hidden).SetValue(ui,null);int calls=0;
  foreach(float scale in new[]{1f,1.3f}) {
   Call(ui,"ResetNotices");GamePreferences.SetScale(scale);var forest=Read("forestcycling");
   RectTransform Window()=>(RectTransform)Get(ui,"cardNoticeWindow");
   ui.Present(forest,2,false,i=>calls++,null,"");yield return null;
   Check(Window()==null,"A card move by itself stays in history "+scale);
   Call(ui,"ResetNotices");
   // Adapt the saved movement fixtures into public reveals to exercise layout.
   var reveal=forest.notices.First(n=>n.kind=="card-move");reveal.kind="card-reveal";
   ui.Present(forest,2,false,i=>calls++,null,"");yield return new WaitForSecondsRealtime(.5f);
   var original=Window();Check(original!=null,"One reveal opens one window "+scale);
   float singleHeight=original.rect.height;
   var description=original.Find("Description").GetComponent<Text>();
   Check(description.preferredHeight<=description.rectTransform.rect.height+1,"Description fits user scale "+scale);
   var singleScroll=original.GetComponentInChildren<ScrollRect>();
   Check(singleScroll.content.rect.height<=singleScroll.viewport.rect.height+1,"Single card fits without excess scrolling "+scale);
   Vector2 old=original.anchoredPosition;var header=original.Find("Header").GetComponent<ForgeCardNoticeDrag>();
   var e=new PointerEventData(EventSystem.current){button=PointerEventData.InputButton.Left,position=RectTransformUtility.WorldToScreenPoint(null,header.transform.position)};
   header.OnPointerDown(e);e.position+=new Vector2(120,60);header.OnDrag(e);Check(original.anchoredPosition!=old,"Header drag "+scale);Vector2 moved=original.anchoredPosition;
   var mill=Read("mill");foreach(var n in mill.notices){n.id+=10000;n.kind="card-reveal";}
   ui.Present(mill,2,false,i=>calls++,null,"");yield return null;
   Check(original==Window()&&original.anchoredPosition==moved,"New reveal preserves the window and its dragged position "+scale);
   Check(original.Find("Header/Page").GetComponent<Text>().text=="1 / 2","Keep current group while the next one arrives "+scale);
   original.Find("Header/Next").GetComponent<Button>().onClick.Invoke();yield return null;
   Check(original.Find("Header/Page").GetComponent<Text>().text=="2 / 2","Navigate to the second group "+scale);
   Check(original.GetComponentsInChildren<Text>().Count(t=>t.name.StartsWith("Name_"))==5,"Five disclosed cards remain together "+scale);
   original.Find("Header/Previous").GetComponent<Button>().onClick.Invoke();yield return null;
   ui.ViewBattlefield();Check(original.GetComponent<CanvasGroup>().alpha==0,"View battlefield hides the reveal "+scale);
   ui.RestoreBattlefieldWindows();Check(original.GetComponent<CanvasGroup>().alpha==1,"Restore reveal "+scale);
   yield return new WaitForEndOfFrame();if(scale==1)Capture("movable-notices");
   var close=original.Find("Header/Close").GetComponent<Button>();
   var click=new PointerEventData(EventSystem.current){position=RectTransformUtility.WorldToScreenPoint(null,close.transform.position),button=PointerEventData.InputButton.Left};
   ExecuteEvents.Execute(close.gameObject,click,ExecuteEvents.pointerClickHandler);yield return null;
   Check(Window()==null,"Close dismisses all received groups "+scale);
   ui.Present(mill,2,false,i=>calls++,null,"");yield return null;
   Check(Window()==null,"Repeating a snapshot does not reopen the reveal "+scale);
   Check(calls==0,"Reading, moving and closing send no game action "+scale);
   var cost=JsonUtility.FromJson<ForgeSeatView>(File.ReadAllText(".tools/cost-unification-1014/exile-2.json"));cost.notices=Array.Empty<ForgeNotice>();ui.Present(cost,cost.request.seat,true,i=>calls++,null,"");yield return null;
   var hint=(RectTransform)Get(ui,"choiceHintPanel");ui.ViewBattlefield();Check(hint.GetComponent<CanvasGroup>().alpha==0,"Shared payment hint hides with View battlefield "+scale);ui.RestoreBattlefieldWindows();Check(hint.GetComponent<CanvasGroup>().alpha==1,"Payment hint restoration preserves text "+scale);
   Check(calls==0,"Hiding payment hint does not submit/cancel cost "+scale);
   Call(ui,"ResetNotices");var stress=Read("forestcycling");var large=stress.notices.First(n=>n.kind=="card-move"&&n.toZone=="Hand");large.kind="card-reveal";stress.notices=new[]{large};large.id+=20000;
   large.cards=Enumerable.Range(0,30).Select(i=>{var c=JsonUtility.FromJson<ForgeCardView>(JsonUtility.ToJson(large.cards[0]));c.id+=i*10000;return c;}).ToArray();
   ui.Present(stress,2,false,i=>calls++,null,"");yield return null;
   var many=Window();var scrolling=many.GetComponentInChildren<ScrollRect>();
   Check(many.rect.height<=640&&scrolling.content.rect.height>scrolling.viewport.rect.height,"Large group capped with scrollable content "+scale);
   scrolling.verticalNormalizedPosition=0;Canvas.ForceUpdateCanvases();yield return null;
   Check(scrolling.content.anchoredPosition.y>0,"Large group actually scrolls to final row "+scale);
   Call(ui,"ResetNotices");var longView=Read("forestcycling");var longNote=longView.notices.First(n=>n.kind=="card-move"&&n.toZone=="Hand");longNote.kind="card-reveal";longView.notices=new[]{longNote};longNote.sourceCard.name=string.Concat(Enumerable.Repeat("很长的来源牌名称",8));
   ui.Present(longView,2,false,i=>calls++,null,"");yield return null;var longWindow=Window();var longText=longWindow.Find("Description").GetComponent<Text>();
   Check(longWindow.rect.height>singleHeight&&longText.preferredHeight<=longText.rectTransform.rect.height+1,"Long cause expands window and fits text "+scale);
   Check(calls==0,"Stress layouts send no game replies "+scale);
  }
  Call(ui,"ResetNotices");Check(Get(ui,"cardNoticeWindow")==null,"Restart/match reset clears notice windows and close history");
 }
}
#endif
