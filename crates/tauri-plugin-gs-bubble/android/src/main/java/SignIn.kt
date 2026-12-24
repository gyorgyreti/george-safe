package hu.gyorgyreti.georgesafe.bubble

import android.app.Activity
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Bundle
import android.os.IBinder
import android.util.Log
import androidx.core.app.NotificationCompat

/**
 * Runs while the Google sign-in is open in the browser. Without it Android may freeze the app in the background or cut
 * it off from the network, and then nobody answers the browser when it comes back with the result.
 */
class SignInService : Service() {
    companion object {
        private const val TEXT = "text"
        private const val CHANNEL = "sign-in"
        private const val ID = 7301

        /** Called while the app is in front, so a plain start is allowed. */
        fun start(ctx: Context, text: String) {
            runCatching { ctx.startService(Intent(ctx, SignInService::class.java).putExtra(TEXT, text)) }
                .onFailure { Log.w("SignIn", "the service did not start", it) }
        }

        fun stop(ctx: Context) {
            ctx.stopService(Intent(ctx, SignInService::class.java))
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val text = intent?.getStringExtra(TEXT).orEmpty()
        if (Build.VERSION.SDK_INT >= 26) {
            val channel = NotificationChannel(CHANNEL, text, NotificationManager.IMPORTANCE_LOW).apply { setShowBadge(false) }
            getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        }
        val open = PendingIntent.getActivity(this, ID, packageManager.getLaunchIntentForPackage(packageName), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = NotificationCompat.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.gs_bubble_lock)
            .setContentTitle("Perecix Safe")
            .setContentText(text)
            .setContentIntent(open)
            .setOngoing(true)
            .build()
        runCatching {
            if (Build.VERSION.SDK_INT >= 34) startForeground(ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SHORT_SERVICE) else startForeground(ID, n)
        }.onFailure {
            Log.w("SignIn", "the service can't stay in front", it)
            stopSelf()
        }
        return START_NOT_STICKY
    }

    /** The system gives this kind of service about three minutes; after that the sign-in goes on without it. */
    override fun onTimeout(startId: Int) = stopSelf()
}

/** The browser opens this at the end of the sign-in: it only brings the app forward, it takes no data from the link. */
class ReturnActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        packageManager.getLaunchIntentForPackage(packageName)?.let { startActivity(it) }
        finish()
    }
}
