using System;
using System.Threading;
using System.Threading.Tasks;
using UnityEngine;
using UnityEngine.UI;

// This button is enabled whenever the title menu becomes visible.
public sealed class ClientUpdateNotice : MonoBehaviour
{
    readonly CancellationTokenSource lifetime = new CancellationTokenSource();
    Task<ClientReleaseUpdate> pending;
    GameObject badge;

    internal bool HasNotice => badge != null && badge.activeSelf;

    void Awake()
    {
        var dot = ReplayWidgets.Panel(transform, "NewVersionBadge", 0, 0, 13, 13, new Color(1f,.79f,.21f));
        dot.anchorMin = dot.anchorMax = Vector2.one;
        dot.anchoredPosition = new Vector2(-9, -9);
        var image = dot.GetComponent<Image>();
        image.sprite = IntegratedUiUtility.Circle(32);
        image.raycastTarget = false;
        badge = dot.gameObject;
        badge.SetActive(false);
    }

    async void OnEnable()
    {
        await Task.Yield();
        if (!this || !isActiveAndEnabled) return;
        try { await Check(true); }
        catch (Exception) { /* Background checks are silent. Manual checks display errors and a retry. */ }
    }

    internal Task<ClientReleaseUpdate> Check(bool refresh)
    {
        if (pending == null || pending.IsCanceled || pending.IsFaulted || (refresh && pending.IsCompleted))
            pending = Query(Version.Parse(Application.version));
        return pending;
    }

    async Task<ClientReleaseUpdate> Query(Version installed)
    {
        var release = await ClientReleaseUpdate.CheckAsync(installed, lifetime.Token);
        if (this) badge.SetActive(release != null && release.HasPackage);
        return release;
    }

    void OnDestroy() => lifetime.Cancel();
}
