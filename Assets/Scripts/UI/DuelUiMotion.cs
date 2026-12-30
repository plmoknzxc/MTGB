using System;
using UnityEngine;

// Unscaled presentation tween. Retarget from the current pose, never from an old snapshot.
[DisallowMultipleComponent]
public sealed class DuelUiMotion : MonoBehaviour
{
    private RectTransform rect, follow;
    private Vector2 start, end, startSize, endSize;
    private float startAngle, endAngle, elapsed, duration, arc;
    private bool casting;
    private Quaternion departure;
    private Action completed;
    public bool IsMoving { get; private set; }
    internal static float CardTravel(float t)=>t*(1+t*(1-t));

    public static DuelUiMotion On(RectTransform rect)
    {
        var motion=rect.GetComponent<DuelUiMotion>();
        return motion!=null?motion:rect.gameObject.AddComponent<DuelUiMotion>();
    }

    public void MoveTo(Vector2 position, Vector2 size, float angle = 0, float seconds = .32f, float lift = 0)
    {
        rect = (RectTransform)transform;
        if (follow == null && end == position && endSize == size && Mathf.Abs(Mathf.DeltaAngle(endAngle, angle)) < .01f
            && IsMoving) return;
        Begin(position, size, angle, seconds, lift, null);
    }

    public void Follow(RectTransform destination, float seconds, Action onComplete, bool continueFlight=false, bool cast=false)
    {
        if (follow == destination && IsMoving) return;
        Pose(destination, (RectTransform)transform.parent, out var position, out var size, out var angle);
        float lift=Mathf.Min(12,Vector2.Distance(((RectTransform)transform).anchoredPosition,position)*.025f);
        if(cast)lift=Mathf.Min(74,Vector2.Distance(((RectTransform)transform).anchoredPosition,position)*.13f);
        if(continueFlight && IsMoving){
            // A pending spell can acquire a new row halfway through this same flight.
            // Preserve the clock and hand off directly for an unchanged dock.
            if((end-position).sqrMagnitude<1 && (endSize-size).sqrMagnitude<1 && Mathf.Abs(Mathf.DeltaAngle(endAngle,angle))<1){
                follow=destination;completed=onComplete;return;
            }
            seconds=Mathf.Max(.08f,duration-elapsed);
            lift*=1-Mathf.Clamp01(elapsed/duration);
        }
        Begin(position, size, angle, seconds, lift, onComplete);
        casting=cast;
        departure=rect.localRotation;
        follow = destination;
    }

    public void Cancel() { IsMoving = false; follow = null; completed = null; }

    private void Begin(Vector2 position, Vector2 size, float angle, float seconds, float lift, Action callback)
    {
        rect = (RectTransform)transform;
        start = rect.anchoredPosition; startSize = rect.sizeDelta; startAngle = rect.localEulerAngles.z;
        end = position; endSize = size; endAngle = angle;
        duration = Mathf.Max(.01f, seconds); elapsed = 0; arc = lift;
        follow = null; completed = callback; IsMoving = true; casting=false;
    }

    private void LateUpdate()
    {
        if (!IsMoving) return;
        if (follow != null) Pose(follow, (RectTransform)rect.parent, out end, out endSize, out endAngle);
        // A costly snapshot can consume the whole flight duration before its
        // first rendered frame. Keep visible intermediate poses on a slow frame.
        elapsed += follow!=null?Mathf.Min(Time.unscaledDeltaTime,.05f):Time.unscaledDeltaTime;
        float t = Mathf.Clamp01(elapsed / duration);
        // Card flights start promptly and brake into the slot. The arc settles
        // on the same clock as the translation, including a moving destination.
        float eased = follow!=null ? CardTravel(t) : 1-Mathf.Pow(1-t,3);
        float elevation = follow!=null ? 4*eased*(1-eased) : Mathf.Sin(t*Mathf.PI);
        rect.anchoredPosition = Vector2.LerpUnclamped(start, end, eased) + Vector2.up * (elevation * arc);
        rect.sizeDelta = Vector2.LerpUnclamped(startSize, endSize, eased);
        if(casting){
            // Keep the public face on the HUD until it reaches its stack slot.
            // Retargeting starts at the current tilt even during payment.
            float lift=elevation*Mathf.Min(1,arc/42);
            rect.sizeDelta*=1+.18f*lift;
            rect.localRotation=Quaternion.Slerp(departure,Quaternion.Euler(0,0,endAngle),eased)
                *Quaternion.Euler(-9*lift,16*lift,-5*lift);
        }else rect.localRotation = Quaternion.Euler(0, 0, Mathf.LerpAngle(startAngle, endAngle, eased));
        if (t < 1) return;
        IsMoving = false; follow = null;
        var callback = completed; completed = null; callback?.Invoke();
    }

    public static void Pose(RectTransform source, RectTransform space, out Vector2 position, out Vector2 size, out float angle)
    {
        position = space.InverseTransformPoint(source.TransformPoint(source.rect.center));
        var right = space.InverseTransformVector(source.TransformVector(Vector3.right * source.rect.width));
        var up = space.InverseTransformVector(source.TransformVector(Vector3.up * source.rect.height));
        size = new Vector2(right.magnitude, up.magnitude);
        angle = Mathf.Atan2(right.y, right.x) * Mathf.Rad2Deg;
    }
}
