package hu.gyorgyreti.georgesafe.bubble

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import android.webkit.WebView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import app.tauri.plugin.PluginManager

/** Controls the floating padlock from the interface. It is visible only while Perecix Safe is in the background. */
@TauriPlugin
class BubblePlugin(private val first: Activity) : Plugin(first) {
    companion object {
        var instance: BubblePlugin? = null
    }

    /** The plugin outlives the screen it was made for: the app may be swiped away and opened again. */
    private val activity: Activity get() = PluginManager.activity ?: first

    override fun load(webView: WebView) {
        instance = this
        Padlock.follow(first.application)
        if ((first as? LifecycleOwner)?.lifecycle?.currentState?.isAtLeast(Lifecycle.State.STARTED) != false) Padlock.screenShown(first)
    }

    @Command
    fun status(invoke: Invoke) {
        saveLang(activity, invoke.getArgs().optString("lang"))
        val r = JSObject()
        r.put("permission", Padlock.allowed(activity))
        r.put("running", BubbleService.instance != null)
        Padlock.wanted(activity)?.let { r.put("on", it) }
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

    /** Turns it on. It starts only once it is allowed. */
    @Command
    fun show(invoke: Invoke) {
        saveLang(activity, invoke.getArgs().optString("lang"))
        Padlock.setWanted(activity, true)
        if (!Padlock.allowed(activity)) {
            invoke.reject(tr(activity, "Nincs engedély a más alkalmazások fölötti megjelenítéshez.", "Perecix Safe is not allowed to display over other apps."))
            return
        }
        try {
            Padlock.start(activity)
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(tr(activity, "A lebegő lakat nem indítható", "Can't start the floating padlock") + ": ${e.message}")
        }
    }

    @Command
    fun hide(invoke: Invoke) {
        Padlock.setWanted(activity, false)
        Padlock.stop(activity)
        invoke.resolve()
    }

    /** The app goes to the background as it is. */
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

    fun hiddenByUser() {
        trigger("hidden", JSObject())
    }
}
