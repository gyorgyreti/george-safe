package hu.gyorgyreti.georgesafe.bubble

import android.app.Activity
import android.app.Application
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import android.util.Log
import androidx.core.content.ContextCompat

/** Whether the floating padlock is on, and when it may be seen. */
internal object Padlock {
    private const val ON = "on"
    /** Written by versions before 0.9.7 when the padlock was turned off with a long press. */
    private const val OLD_OFF = "off_by_user"

    private fun prefs(ctx: Context) = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** What the user chose; null if they have not been asked yet. */
    fun wanted(ctx: Context): Boolean? {
        val p = prefs(ctx)
        return if (p.contains(ON)) p.getBoolean(ON, false) else if (p.getBoolean(OLD_OFF, false)) false else null
    }

    fun setWanted(ctx: Context, on: Boolean) = prefs(ctx).edit().putBoolean(ON, on).remove(OLD_OFF).apply()

    fun allowed(ctx: Context): Boolean = Settings.canDrawOverlays(ctx)

    val shown get() = BubbleService.instance?.shown == true

    fun start(ctx: Context) {
        BubbleService.instance?.comeBack() ?: ContextCompat.startForegroundService(ctx, Intent(ctx, BubbleService::class.java))
    }

    fun stop(ctx: Context) {
        BubbleService.instance?.leave() ?: ctx.stopService(Intent(ctx, BubbleService::class.java))
    }

    /** The screens of Safe that can be seen now, the panel among them: the padlock is hidden above these. */
    private val screens = HashSet<Activity>()
    val hidden get() = screens.isNotEmpty()

    private fun isMain(a: Activity) = a.javaClass.name == a.packageManager.getLaunchIntentForPackage(a.packageName)?.component?.className

    fun screenShown(a: Activity) {
        screens.add(a)
        // Thrown away it was gone only until now.
        if (!shown && isMain(a) && wanted(a) == true && allowed(a)) {
            runCatching { start(a) }.onFailure { Log.w("Padlock", "it did not start", it) }
        }
        BubbleService.instance?.update()
    }

    fun screenGone(a: Activity) {
        screens.remove(a)
        BubbleService.instance?.update()
    }

    private var following = false

    fun follow(app: Application) {
        if (following) return
        following = true
        app.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
            override fun onActivityStarted(a: Activity) = screenShown(a)
            override fun onActivityStopped(a: Activity) = screenGone(a)
            override fun onActivityDestroyed(a: Activity) = screenGone(a)
            override fun onActivityCreated(a: Activity, state: Bundle?) {
                if (isMain(a)) Back.follow(a)
            }
            override fun onActivityResumed(a: Activity) {}
            override fun onActivityPaused(a: Activity) {}
            override fun onActivitySaveInstanceState(a: Activity, out: Bundle) {}
        })
    }
}

/** After the phone has restarted or the app was updated, the padlock comes back without opening the app. */
class RestartReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED && intent.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        if (Padlock.wanted(ctx) != true || !Padlock.allowed(ctx)) return
        runCatching { Padlock.start(ctx) }.onFailure { Log.w("Padlock", "it did not start", it) }
    }
}
