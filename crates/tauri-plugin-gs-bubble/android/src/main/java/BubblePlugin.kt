package hu.gyorgyreti.georgesafe.bubble

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.webkit.WebView
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/**
 * Controls the floating bubble from the interface. The bubble is visible only while Perecix Safe
 * is in the background; a tap brings the app forward, and the interface gets a "tap" event.
 */
@TauriPlugin
class BubblePlugin(private val activity: Activity) : Plugin(activity) {
    companion object {
        var instance: BubblePlugin? = null
        @Volatile var foreground = true
        /** The bubble was tapped, but the interface has not asked for it yet (e.g. the app is just starting). */
        @Volatile var pendingTap = false
    }

    override fun load(webView: WebView) {
        instance = this
    }

    private fun canDraw(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.M || Settings.canDrawOverlays(activity)

    @Command
    fun status(invoke: Invoke) {
        saveLang(activity, invoke.getArgs().optString("lang"))
        val r = JSObject()
        r.put("permission", canDraw())
        r.put("running", BubbleService.instance != null)
        r.put("tapped", pendingTap)
        pendingTap = false
        invoke.resolve(r)
    }

    /** Opens the "Display over other apps" setting. */
    @Command
    fun permit(invoke: Invoke) {
        try {
            val i = Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:" + activity.packageName))
            activity.startActivity(i)
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(tr(activity, "A beállítás nem nyitható meg", "Can't open the setting") + ": ${e.message}")
        }
    }

    @Command
    fun show(invoke: Invoke) {
        saveLang(activity, invoke.getArgs().optString("lang"))
        if (!canDraw()) {
            invoke.reject(tr(activity, "Nincs engedély a más alkalmazások fölötti megjelenítéshez.", "Perecix Safe is not allowed to display over other apps."))
            return
        }
        try {
            ContextCompat.startForegroundService(activity, Intent(activity, BubbleService::class.java))
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(tr(activity, "A buborék nem indítható", "Can't start the bubble") + ": ${e.message}")
        }
    }

    @Command
    fun hide(invoke: Invoke) {
        activity.stopService(Intent(activity, BubbleService::class.java))
        invoke.resolve()
    }

    /** Back to the previous app (after copying). */
    @Command
    fun back(invoke: Invoke) {
        activity.moveTaskToBack(true)
        invoke.resolve()
    }

    /** Between `on` and off the app stays awake in the background too, so that the browser's answer gets here. */
    @Command
    fun signingIn(invoke: Invoke) {
        val a = invoke.getArgs()
        if (a.optBoolean("on")) SignInService.start(activity, a.optString("text")) else SignInService.stop(activity)
        invoke.resolve()
    }

    override fun onResume() {
        foreground = true
        BubbleService.instance?.setShown(false)
    }

    override fun onPause() {
        foreground = false
        BubbleService.instance?.setShown(true)
    }

    fun tapped() {
        pendingTap = true
        trigger("tap", JSObject())
    }

    fun hiddenByUser() {
        trigger("hidden", JSObject())
    }
}
