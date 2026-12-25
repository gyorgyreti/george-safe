package hu.gyorgyreti.georgesafe.bubble

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowInsets
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.Toast
import kotlin.math.abs

/**
 * A foreground service that keeps a draggable padlock, snapped to the screen edge, above other
 * apps. Tap: the panel with the entries on the tab opens (PanelActivity). Dropped on the cross at the bottom: it is gone
 * until Safe is opened again. Long press: the padlock turns off.
 */
class BubbleService : Service() {
    companion object {
        var instance: BubbleService? = null
        private const val CHANNEL = "gs-bubble"
        /** The size of the cross and of its circle, the latter also when the padlock is over it. */
        private const val TARGET = 76
        private const val CIRCLE = 56
    }

    private lateinit var wm: WindowManager
    private var view: View? = null
    private lateinit var lp: WindowManager.LayoutParams
    private var target: View? = null
    private lateinit var targetLp: WindowManager.LayoutParams
    /** A copied secret still has to be cleared from the clipboard. */
    private var clearing = false
    private val handler = Handler(Looper.getMainLooper())

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        wm = getSystemService(Context.WINDOW_SERVICE) as WindowManager
        try {
            startInForeground()
            addTarget()
            addBubble()
            instance = this
            update()
        } catch (e: Exception) {
            // The permission was taken away meanwhile, or the system does not let it start now.
            Log.w("Padlock", "it can't be shown", e)
            stopSelf()
        }
    }

    /** The screen was turned: the padlock stays at the same edge and height. */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        view?.let {
            place()
            runCatching { wm.updateViewLayout(it, lp) }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int = START_STICKY

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        removeViews()
        if (instance === this) instance = null
        super.onDestroy()
    }

    private fun removeViews() {
        listOfNotNull(view, target).forEach { runCatching { wm.removeView(it) } }
        view = null
        target = null
    }

    val shown get() = view != null

    /** Takes the padlock away. The service stays until the clipboard is cleared, if that is still to be done. */
    fun leave() {
        removeViews()
        if (clearing) return
        instance = null
        stopSelf()
    }

    /** The padlock comes back while the service is still there. */
    fun comeBack() {
        if (shown) return
        try {
            addTarget()
            addBubble()
            update()
        } catch (e: Exception) {
            Log.w("Padlock", "it can't be shown", e)
            leave()
        }
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

    private fun startInForeground() {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(CHANNEL, tr(this, "Lebegő lakat", "Floating padlock"), NotificationManager.IMPORTANCE_MIN)
            ch.setShowBadge(false)
            nm.createNotificationChannel(ch)
        }
        val open = packageManager.getLaunchIntentForPackage(packageName)
        val pi = PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val b = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) Notification.Builder(this, CHANNEL) else Notification.Builder(this)
        val n = b.setSmallIcon(R.drawable.gs_bubble_lock)
            .setContentTitle("Perecix Safe")
            .setContentText(tr(this, "A lebegő lakat be van kapcsolva", "The floating padlock is on"))
            .setContentIntent(pi)
            .setOngoing(true)
            .build()
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(1, n)
        }
    }

    private fun overlay(size: Int): WindowManager.LayoutParams {
        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O)
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
        else
            @Suppress("DEPRECATION") WindowManager.LayoutParams.TYPE_PHONE
        return WindowManager.LayoutParams(
            size, size, type,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            // Its place is counted from the corner of the screen, as in area(), not from below the status bar.
            if (Build.VERSION.SDK_INT >= 30) {
                fitInsetsTypes = 0
                layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            }
        }
    }

    /** The cross at the bottom, shown only while the padlock is dragged. It is added first, so that the padlock is above it. */
    private fun addTarget() {
        val root = FrameLayout(this)
        val circle = ImageView(this)
        circle.setImageResource(R.drawable.gs_close)
        val pad = dp(16)
        circle.setPadding(pad, pad, pad, pad)
        circle.background = GradientDrawable().apply {
            shape = GradientDrawable.OVAL
            setColor(0xE6141414.toInt())
            setStroke(dp(2), 0x99FFFFFF.toInt())
        }
        root.addView(circle, FrameLayout.LayoutParams(dp(CIRCLE), dp(CIRCLE), Gravity.CENTER))
        root.visibility = View.GONE
        targetLp = overlay(dp(TARGET))
        targetLp.flags = targetLp.flags or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
        targetLp.title = "Padlock target"
        wm.addView(root, targetLp)
        target = root
    }

    private fun showTarget() {
        val a = area()
        targetLp.x = a.centerX() - targetLp.width / 2
        targetLp.y = a.bottom - dp(24) - targetLp.height
        target?.let {
            grow(false)
            it.visibility = View.VISIBLE
            runCatching { wm.updateViewLayout(it, targetLp) }
        }
    }

    private fun hideTarget() {
        target?.visibility = View.GONE
    }

    private fun grow(big: Boolean) {
        val scale = if (big) TARGET.toFloat() / CIRCLE else 1f
        (target as? FrameLayout)?.getChildAt(0)?.animate()?.scaleX(scale)?.scaleY(scale)?.setDuration(120)?.start()
    }

    /** Whether a padlock at this place would be thrown away: near the cross, or below it. */
    private fun overTarget(x: Int, y: Int): Boolean {
        val near = dp(72)
        return abs(x + lp.width / 2 - targetLp.x - targetLp.width / 2) < near && y + lp.height / 2 > targetLp.y + targetLp.height / 2 - near
    }

    /** Thrown away it is not turned off: it comes back when Safe is opened (Padlock.screenShown). */
    private fun throwAway() {
        Toast.makeText(this, tr(this, "A lebegő lakat eltűnt. A Perecix Safe következő megnyitása után újra itt lesz.", "The floating padlock is gone. It will be back after you next open Perecix Safe."), Toast.LENGTH_LONG).show()
        leave()
    }

    private fun addBubble() {
        val size = dp(52)
        val root = FrameLayout(this)
        val bg = GradientDrawable()
        bg.shape = GradientDrawable.OVAL
        bg.setColor(0xF0141414.toInt())
        bg.setStroke(dp(2), 0x66FFFFFF)
        root.background = bg
        root.elevation = dp(6).toFloat()
        val icon = ImageView(this)
        icon.setImageResource(R.drawable.gs_bubble_lock)
        val pad = dp(13)
        icon.setPadding(pad, pad, pad, pad)
        root.addView(icon, FrameLayout.LayoutParams(size, size))

        lp = overlay(size)
        place()

        val slop = ViewConfiguration.get(this).scaledTouchSlop
        var downX = 0f
        var downY = 0f
        var startX = 0
        var startY = 0
        var moved = false
        var longPressed = false
        var over = false
        val longPress = Runnable {
            longPressed = true
            Toast.makeText(this, tr(this, "A lebegő lakat kikapcsolva. A Perecix Safe beállításaiban kapcsolhatod vissza.", "The floating padlock is off. You can turn it back on in the Perecix Safe settings."), Toast.LENGTH_LONG).show()
            Padlock.setWanted(this, false)
            leave()
        }
        root.setOnTouchListener { _, e ->
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downX = e.rawX; downY = e.rawY; startX = lp.x; startY = lp.y
                    moved = false; longPressed = false; over = false
                    handler.postDelayed(longPress, ViewConfiguration.getLongPressTimeout().toLong() + 300)
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = e.rawX - downX
                    val dy = e.rawY - downY
                    if (!moved && (abs(dx) > slop || abs(dy) > slop)) {
                        moved = true
                        handler.removeCallbacks(longPress)
                        showTarget()
                    }
                    if (moved) {
                        lp.x = startX + dx.toInt()
                        lp.y = startY + dy.toInt()
                        val now = overTarget(lp.x, lp.y)
                        if (now != over) {
                            over = now
                            grow(over)
                            if (over) root.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
                        }
                        if (over) {
                            // The cross pulls it in.
                            lp.x = targetLp.x + (targetLp.width - lp.width) / 2
                            lp.y = targetLp.y + (targetLp.height - lp.height) / 2
                        }
                        runCatching { wm.updateViewLayout(root, lp) }
                    }
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    handler.removeCallbacks(longPress)
                    if (longPressed) return@setOnTouchListener true
                    hideTarget()
                    val lifted = e.actionMasked == MotionEvent.ACTION_UP
                    if (moved && over && lifted) throwAway() else if (moved) snap(root) else if (lifted) tap()
                }
            }
            true
        }
        // A drag from the edge moves the padlock, it is not the phone's Back.
        if (Build.VERSION.SDK_INT >= 29) root.addOnLayoutChangeListener { v, _, _, _, _, _, _, _, _ ->
            v.systemGestureExclusionRects = listOf(Rect(0, 0, v.width, v.height))
        }
        wm.addView(root, lp)
        view = root
    }

    /** The part of the screen without the status bar and the navigation bar. */
    private fun area(): Rect {
        if (Build.VERSION.SDK_INT >= 30) {
            val m = wm.maximumWindowMetrics
            val i = m.windowInsets.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            return Rect(i.left, i.top, m.bounds.width() - i.right, m.bounds.height() - i.bottom)
        }
        return resources.displayMetrics.let { Rect(0, 0, it.widthPixels, it.heightPixels) }
    }

    /** Puts it to its saved place. */
    private fun place() {
        val prefs = getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val a = area()
        lp.x = if (prefs.getBoolean("left", false)) a.left else a.right - lp.width
        lp.y = a.top + (prefs.getFloat("ratio", 0.4f) * (a.height() - lp.height)).toInt()
    }

    private fun snap(v: View) {
        val a = area()
        val ratio = (lp.y - a.top).toFloat() / (a.height() - lp.height).coerceAtLeast(1)
        getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putBoolean("left", lp.x + lp.width / 2 < a.centerX())
            .putFloat("ratio", ratio.coerceIn(0f, 1f))
            .apply()
        place()
        runCatching { wm.updateViewLayout(v, lp) }
    }

    private fun tap() {
        val i = Intent(this, PanelActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .putExtra(PanelActivity.LEFT, lp.x + lp.width / 2 < area().centerX())
            .putExtra(PanelActivity.MIDDLE, lp.y + lp.height / 2)
        startActivity(i)
    }

    /** For a secret copied while the app itself does not run. In the background the clipboard can't be read, only cleared. */
    fun clearClipboardIn(seconds: Int) {
        clearing = true
        handler.removeCallbacks(clearClipboard)
        handler.postDelayed(clearClipboard, seconds * 1000L)
    }

    private val clearClipboard = Runnable {
        val c = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        runCatching { if (Build.VERSION.SDK_INT >= 28) c.clearPrimaryClip() else c.setPrimaryClip(ClipData.newPlainText("", "")) }
        clearing = false
        if (!shown) leave()
    }

    /** Above Safe itself and its panel the padlock is hidden. */
    fun update() {
        handler.post { view?.visibility = if (Padlock.hidden) View.GONE else View.VISIBLE }
    }
}
