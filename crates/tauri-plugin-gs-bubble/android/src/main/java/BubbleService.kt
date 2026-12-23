package hu.gyorgyreti.georgesafe.bubble

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.Toast
import kotlin.math.abs

/**
 * Előtérszolgáltatás, amely egy húzható, a képernyő széléhez tapadó lakatot tart más alkalmazások
 * fölött. Koppintás: a Perecix Safe előjön. Hosszú nyomás: a buborék kikapcsol.
 */
class BubbleService : Service() {
    companion object {
        var instance: BubbleService? = null
        private const val CHANNEL = "gs-bubble"
        private const val PREFS = "gs-bubble"
    }

    private lateinit var wm: WindowManager
    private var view: View? = null
    private lateinit var lp: WindowManager.LayoutParams
    private val handler = Handler(Looper.getMainLooper())

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        instance = this
        startInForeground()
        wm = getSystemService(Context.WINDOW_SERVICE) as WindowManager
        addBubble()
        setShown(!BubblePlugin.foreground)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int = START_STICKY

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        view?.let { runCatching { wm.removeView(it) } }
        view = null
        instance = null
        super.onDestroy()
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

    private fun startInForeground() {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(CHANNEL, tr(this, "Lebegő buborék", "Floating bubble"), NotificationManager.IMPORTANCE_MIN)
            ch.setShowBadge(false)
            nm.createNotificationChannel(ch)
        }
        val open = packageManager.getLaunchIntentForPackage(packageName)
        val pi = PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val b = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) Notification.Builder(this, CHANNEL) else Notification.Builder(this)
        val n = b.setSmallIcon(R.drawable.gs_bubble_lock)
            .setContentTitle("Perecix Safe")
            .setContentText(tr(this, "A lebegő buborék be van kapcsolva", "The floating bubble is on"))
            .setContentIntent(pi)
            .setOngoing(true)
            .build()
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(1, n)
        }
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

        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O)
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
        else
            @Suppress("DEPRECATION") WindowManager.LayoutParams.TYPE_PHONE
        lp = WindowManager.LayoutParams(
            size, size, type,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT
        )
        lp.gravity = Gravity.TOP or Gravity.START
        val prefs = getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val sw = resources.displayMetrics.widthPixels
        val sh = resources.displayMetrics.heightPixels
        lp.x = if (prefs.getBoolean("left", false)) 0 else sw - size
        lp.y = (prefs.getFloat("ratio", 0.4f) * (sh - size)).toInt()

        val slop = ViewConfiguration.get(this).scaledTouchSlop
        var downX = 0f
        var downY = 0f
        var startX = 0
        var startY = 0
        var moved = false
        var longPressed = false
        val longPress = Runnable {
            longPressed = true
            Toast.makeText(this, tr(this, "A buborék kikapcsolva. A Perecix Safe beállításaiban kapcsolhatod vissza.", "The bubble is off. You can turn it back on in the Perecix Safe settings."), Toast.LENGTH_LONG).show()
            BubblePlugin.instance?.hiddenByUser()
            getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean("off_by_user", true).apply()
            stopSelf()
        }
        root.setOnTouchListener { _, e ->
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downX = e.rawX; downY = e.rawY; startX = lp.x; startY = lp.y
                    moved = false; longPressed = false
                    handler.postDelayed(longPress, ViewConfiguration.getLongPressTimeout().toLong() + 300)
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = e.rawX - downX
                    val dy = e.rawY - downY
                    if (!moved && (abs(dx) > slop || abs(dy) > slop)) {
                        moved = true
                        handler.removeCallbacks(longPress)
                    }
                    if (moved) {
                        lp.x = startX + dx.toInt()
                        lp.y = startY + dy.toInt()
                        runCatching { wm.updateViewLayout(root, lp) }
                    }
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    handler.removeCallbacks(longPress)
                    if (longPressed) return@setOnTouchListener true
                    if (moved) snap(root) else if (e.actionMasked == MotionEvent.ACTION_UP) tap()
                }
            }
            true
        }
        wm.addView(root, lp)
        view = root
    }

    private fun snap(v: View) {
        val sw = resources.displayMetrics.widthPixels
        val sh = resources.displayMetrics.heightPixels
        val left = lp.x + lp.width / 2 < sw / 2
        lp.x = if (left) 0 else sw - lp.width
        lp.y = lp.y.coerceIn(0, sh - lp.height)
        runCatching { wm.updateViewLayout(v, lp) }
        getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putBoolean("left", left)
            .putFloat("ratio", lp.y.toFloat() / (sh - lp.height).coerceAtLeast(1))
            .apply()
    }

    private fun tap() {
        val i = packageManager.getLaunchIntentForPackage(packageName) ?: return
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        BubblePlugin.pendingTap = true
        startActivity(i)
        BubblePlugin.instance?.tapped()
    }

    fun setShown(shown: Boolean) {
        handler.post { view?.visibility = if (shown) View.VISIBLE else View.GONE }
    }
}
