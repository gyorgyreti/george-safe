package hu.gyorgyreti.georgesafe.bubble

import android.app.Activity
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.os.PersistableBundle
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.text.InputType
import android.text.TextUtils
import android.util.Base64
import android.util.Log
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.annotation.RequiresApi
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import java.security.KeyStore
import java.util.concurrent.Executors
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import org.json.JSONObject

/**
 * The floating panel: above the app in use it shows only the entries put on the tab. A tap copies the password and
 * closes the panel. A locked vault asks for the fingerprint or the master password first.
 */
class PanelActivity : Activity() {
    companion object {
        /** The padlock is at the left edge of the screen. */
        const val LEFT = "left"
        /** The height of the padlock's middle on the screen. */
        const val MIDDLE = "middle"

        // The key and the format of tauri-plugin-biometric, which turns quick unlock on.
        private const val KEY_ALIAS = "tauri-plugin-biometric-key"
        private const val CIPHER = "AES/GCM/NoPadding"

        private val AVATARS = listOf(0x0F766E, 0x1D4ED8, 0xB45309, 0x334155, 0xB91C1C, 0x4338CA, 0x047857, 0x6D28D9, 0xBE185D, 0x0369A1)
    }

    /** The colours of app/src/lib/base.css. */
    private class Colors(dark: Boolean) {
        val surface = c(if (dark) 0x1D2024 else 0xFFFFFF)
        val field = c(if (dark) 0x17191C else 0xF7F7F6)
        val border = c(if (dark) 0x474C54 else 0xD5D5D1)
        val text = c(if (dark) 0xF2F2EF else 0x26282B)
        val muted = c(if (dark) 0xB4B6B4 else 0x5B5F64)
        val accent = c(if (dark) 0x3F5E52 else 0x4E7364)
        val onAccent = c(if (dark) 0xE8F2ED else 0xFFFFFF)
        val accentInk = c(if (dark) 0xA9CDBE else 0x3A5A4D)
        val ok = c(if (dark) 0x8FE6BE else 0x0F6B46)
        val danger = c(if (dark) 0xF87171 else 0xB91C1C)

        private fun c(rgb: Int) = rgb or (0xFF shl 24)
    }

    private val worker = Executors.newSingleThreadExecutor()
    private val handler = Handler(Looper.getMainLooper())
    private var colors = Colors(false)
    private lateinit var root: FrameLayout
    private lateinit var card: LinearLayout
    private var prompt: CancellationSignal? = null
    private var inFront = false
    private var whenInFront: (() -> Unit)? = null
    private var copied = false

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        Padlock.follow(application)
        // Not in screenshots, screen sharing and the list of recent apps.
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        root = FrameLayout(this)
        root.setOnClickListener { finish() }
        card = LinearLayout(this)
        card.orientation = LinearLayout.VERTICAL
        card.isClickable = true
        card.elevation = dp(10).toFloat()
        card.clipToOutline = true
        card.visibility = View.INVISIBLE
        root.addView(card, FrameLayout.LayoutParams(minOf(dp(340), resources.displayMetrics.widthPixels - dp(24)), WRAP_CONTENT))
        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val i = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime())
            v.setPadding(i.left + dp(12), i.top + dp(12), i.right + dp(12), i.bottom + dp(12))
            WindowInsetsCompat.CONSUMED
        }
        root.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> nextToPadlock() }
        card.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> nextToPadlock() }
        setContentView(root)
        ask("state", first = true)
    }

    override fun onResume() {
        super.onResume()
        inFront = true
        whenInFront?.invoke()
        whenInFront = null
    }

    override fun onPause() {
        inFront = false
        super.onPause()
    }

    override fun onStop() {
        super.onStop()
        finish()
    }

    override fun onDestroy() {
        prompt?.cancel()
        handler.removeCallbacksAndMessages(null)
        worker.shutdown()
        super.onDestroy()
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

    private fun tr(hu: String, en: String) = tr(this, hu, en)

    /** The card opens at the padlock's side and height, as far as it fits on the screen. */
    private fun nextToPadlock() {
        if (root.height == 0 || card.height == 0) return
        val left = intent.getBooleanExtra(LEFT, false)
        card.translationX = if (left) 0f else (root.width - root.paddingLeft - root.paddingRight - card.width).toFloat()
        val room = root.height - root.paddingTop - root.paddingBottom - card.height
        val wanted = intent.getIntExtra(MIDDLE, root.height / 2) - card.height / 2 - root.paddingTop
        card.translationY = wanted.coerceIn(0, room.coerceAtLeast(0)).toFloat()
    }

    /** Asks the Rust side, then shows its answer: the entries or the unlocking. */
    private fun ask(op: String, vararg args: Pair<String, String>, first: Boolean = false) {
        work({ Safe.ask(this, op, *args) }) { a ->
            val error = a.optString("error")
            if (error.isNotEmpty()) {
                // The state tells whether quick unlock can still be used.
                work({ Safe.ask(this, "state") }) { show(it, error, false) }
            } else show(a, "", first)
        }
    }

    private fun work(job: () -> JSONObject, then: (JSONObject) -> Unit) {
        worker.execute {
            val answer = try {
                job()
            } catch (e: Throwable) {
                Log.e("Panel", "no answer", e)
                JSONObject().put("error", tr("A széf most nem érhető el.", "The vault is not available now."))
            }
            handler.post { if (!isFinishing && !isDestroyed) then(answer) }
        }
    }

    private fun show(state: JSONObject, error: String, first: Boolean) {
        val night = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        val theme = state.optString("theme")
        colors = Colors(theme == "dark" || theme == "system" && night)
        card.background = box(colors.surface, 16, colors.border)
        card.removeAllViews()
        card.visibility = View.VISIBLE
        when {
            state.optBoolean("unlocked") -> entries(state)
            !state.optBoolean("exists") -> {
                header()
                note(error.ifEmpty { tr("Ezen a telefonon még nincs széf.", "There is no vault on this phone yet.") })
                card.addView(button(tr("A Perecix Safe megnyitása", "Open Perecix Safe")) { openSafe() }, block())
            }
            else -> locked(state.optString("quick"), error, first)
        }
    }

    // The entries

    private fun entries(state: JSONObject) {
        val items = state.getJSONArray("items")
        header(if (items.length() == 0) null else openButton(), iconButton(R.drawable.gs_lock, tr("Zárolás", "Lock"), colors.muted) {
            work({ Safe.ask(this, "lock") }) { finish() }
        })
        if (items.length() == 0) {
            note(tr("Még nincs bejegyzés a fülön. A Perecix Safe-ben jelöld be egy bejegyzésnél: „A fülön látszik”.", "No entries on the tab yet. In Perecix Safe turn on “Shown on the tab” for an entry."))
            card.addView(button(tr("A Perecix Safe megnyitása", "Open Perecix Safe")) { openSafe() }, block())
            return
        }
        val list = LinearLayout(this)
        list.orientation = LinearLayout.VERTICAL
        list.setPadding(dp(4), 0, dp(4), dp(8))
        for (i in 0 until items.length()) list.addView(row(items.getJSONObject(i)), LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        val scroll = ScrollView(this)
        scroll.addView(list)
        // The header above it stays in its place.
        card.addView(scroll, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, 1f))
    }

    private fun row(e: JSONObject): View {
        val title = e.optString("title")
        val username = e.optString("username")
        val main = when {
            e.optBoolean("has_password") -> "password"
            e.optBoolean("has_totp") -> "totp"
            else -> "username"
        }
        val row = LinearLayout(this)
        row.gravity = Gravity.CENTER_VERTICAL
        row.minimumHeight = dp(56)
        row.setPadding(dp(12), dp(4), dp(4), dp(4))
        row.background = ripple(null, 12)

        val avatar = label(title.trim().let { if (it.isEmpty()) "?" else String(Character.toChars(it.codePointAt(0))).uppercase() }, 15f, Color.WHITE, true)
        avatar.gravity = Gravity.CENTER
        avatar.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        avatar.background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(avatarColor(title, e.optString("color"))) }
        row.addView(avatar, LinearLayout.LayoutParams(dp(34), dp(34)))

        val texts = LinearLayout(this)
        texts.orientation = LinearLayout.VERTICAL
        texts.setPadding(dp(12), 0, dp(8), 0)
        texts.addView(line(label(title, 15f, colors.text, true)))
        val below = line(label(username, 13f, colors.muted, false))
        if (username.isEmpty()) below.visibility = View.GONE
        texts.addView(below)
        row.addView(texts, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))

        val id = e.optString("id")
        if (username.isNotEmpty() && main != "username") {
            row.addView(iconButton(R.drawable.gs_user, tr("Felhasználónév másolása: $title", "Copy username: $title"), colors.muted) { copy(id, "username", below) })
        }
        if (e.optBoolean("has_totp") && main != "totp") {
            val code = label("2FA", 13f, colors.muted, true)
            code.gravity = Gravity.CENTER
            code.contentDescription = tr("2FA-kód másolása: $title", "Copy 2FA code: $title")
            code.background = ripple(null, 22)
            code.setOnClickListener { copy(id, "totp", below) }
            row.addView(code, LinearLayout.LayoutParams(dp(44), dp(44)))
        }
        val icon = ImageView(this)
        icon.setImageResource(R.drawable.gs_copy)
        icon.imageTintList = ColorStateList.valueOf(colors.accentInk)
        icon.setPadding(dp(12), dp(12), dp(12), dp(12))
        row.addView(icon, LinearLayout.LayoutParams(dp(44), dp(44)))
        row.contentDescription = when (main) {
            "password" -> tr("Jelszó másolása: $title", "Copy password: $title")
            "totp" -> tr("2FA-kód másolása: $title", "Copy 2FA code: $title")
            else -> tr("Felhasználónév másolása: $title", "Copy username: $title")
        }
        row.setOnClickListener { copy(id, main, below, icon) }
        return row
    }

    private fun copy(id: String, field: String, below: TextView, icon: ImageView? = null) {
        if (copied) return
        work({ Safe.ask(this, "copy", "id" to id, "field" to field) }) { a ->
            val error = a.optString("error")
            below.visibility = View.VISIBLE
            if (error.isNotEmpty()) {
                below.setTextColor(colors.danger)
                below.text = error
                return@work
            }
            copied = true
            toClipboard(a.getString("text"), a.optBoolean("secret"))
            val seconds = a.optInt("clear_after")
            if (seconds > 0 && a.optBoolean("clears")) BubbleService.instance?.clearClipboardIn(seconds)
            val what = when (field) {
                "password" -> tr("Jelszó másolva", "Password copied")
                "totp" -> tr("2FA-kód másolva", "2FA code copied")
                else -> tr("Felhasználónév másolva", "Username copied")
            }
            below.setTextColor(colors.ok)
            below.text = if (seconds > 0) what + tr(" · $seconds mp múlva törlődik", " · clears in $seconds s") else what
            below.announceForAccessibility(what)
            icon?.setImageResource(R.drawable.gs_check)
            // Back to the app in use, once it could be read.
            handler.postDelayed({ finish() }, 700)
        }
    }

    private fun toClipboard(text: String, secret: Boolean) {
        val clip = ClipData.newPlainText("Perecix Safe", text)
        if (secret) {
            // Android 13+ does not show it in the clipboard's preview.
            val sensitive = if (Build.VERSION.SDK_INT >= 33) ClipDescription.EXTRA_IS_SENSITIVE else "android.content.extra.IS_SENSITIVE"
            clip.description.extras = PersistableBundle().apply { putBoolean(sensitive, true) }
        }
        (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(clip)
    }

    // Unlocking

    private fun locked(quick: String, error: String, first: Boolean) {
        header(openButton())
        val canUseFinger = quick.isNotEmpty() && Build.VERSION.SDK_INT >= 28
        val field = EditText(this)
        field.hint = tr("Mesterjelszó", "Master password")
        field.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        field.imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_EXTRACT_UI or (if (Build.VERSION.SDK_INT >= 26) EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING else 0)
        field.textSize = 16f
        field.setTextColor(colors.text)
        field.setHintTextColor(colors.muted)
        field.background = box(colors.field, 10, colors.border)
        field.setPadding(dp(14), 0, dp(14), 0)
        field.minimumHeight = dp(48)
        card.addView(field, block())

        val message = label(error, 13f, colors.danger, false)
        message.visibility = if (error.isEmpty()) View.GONE else View.VISIBLE
        card.addView(message, block())

        fun type() {
            field.requestFocus()
            onceInFront { field.postDelayed({ (getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager).showSoftInput(field, 0) }, 100) }
        }

        lateinit var unlock: Button
        fun send() {
            val password = field.text.toString()
            if (password.isEmpty() || !unlock.isEnabled) return
            field.isEnabled = false
            unlock.isEnabled = false
            unlock.text = tr("Feloldás…", "Unlocking…")
            ask("unlock", "password" to password)
        }
        unlock = button(tr("Feloldás", "Unlock")) { send() }
        field.setOnEditorActionListener { _, _, _ -> send(); true }
        card.addView(unlock, block())
        if (canUseFinger && Build.VERSION.SDK_INT >= 28) {
            val again = label(tr("Feloldás ujjlenyomattal", "Unlock with fingerprint"), 14f, colors.accentInk, true)
            again.gravity = Gravity.CENTER
            again.minimumHeight = dp(44)
            again.background = ripple(null, 10)
            again.setOnClickListener { askFinger(quick, message, ::type) }
            card.addView(again, block())
        }
        if (first && canUseFinger && Build.VERSION.SDK_INT >= 28) onceInFront { askFinger(quick, message, ::type) } else type()
    }

    private fun onceInFront(what: () -> Unit) {
        if (inFront) what() else whenInFront = what
    }

    /** `quick` is the vault key encrypted as "data;iv"; the phone's key opens it only after the fingerprint. */
    @RequiresApi(28)
    private fun askFinger(quick: String, message: TextView, usePassword: () -> Unit) {
        fun say(text: String) {
            message.text = text
            message.visibility = View.VISIBLE
        }
        val (data, cipher) = try {
            val (data, iv) = quick.split(";").map { Base64.decode(it, Base64.NO_WRAP) }
            val key = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.getKey(KEY_ALIAS, null) as SecretKey
            data to Cipher.getInstance(CIPHER).apply { init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, iv)) }
        } catch (e: Exception) {
            Log.w("Panel", "the fingerprint can't be used", e)
            say(
                if (e is KeyPermanentlyInvalidatedException) tr("Megváltoztak az ujjlenyomatok: kapcsold be újra a gyors feloldást.", "The fingerprints have changed. Turn quick unlock on again.")
                else tr("Az ujjlenyomat most nem használható, add meg a mesterjelszót.", "The fingerprint can't be used now. Enter the master password."),
            )
            usePassword()
            return
        }
        prompt?.cancel()
        val cancel = CancellationSignal()
        prompt = cancel
        BiometricPrompt.Builder(this)
            .setTitle("Perecix Safe")
            .setSubtitle(tr("A széf feloldása", "Unlock the vault"))
            .setNegativeButton(tr("Mesterjelszó", "Master password"), mainExecutor) { _, _ -> usePassword() }
            .build()
            .authenticate(BiometricPrompt.CryptoObject(cipher), cancel, mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    val key = runCatching { String(result.cryptoObject!!.cipher!!.doFinal(data)) }.getOrNull()
                    if (key == null) say(tr("Az ujjlenyomat most nem használható, add meg a mesterjelszót.", "The fingerprint can't be used now. Enter the master password."))
                    else ask("unlock_key", "key" to key)
                }

                override fun onAuthenticationError(code: Int, text: CharSequence) {
                    if (code != BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED && code != BiometricPrompt.BIOMETRIC_ERROR_CANCELED) say(text.toString())
                }
            })
    }

    private fun openSafe() {
        packageManager.getLaunchIntentForPackage(packageName)?.let { startActivity(it) }
        finish()
    }

    // The look

    private fun openButton() = iconButton(R.drawable.gs_open, tr("A Perecix Safe megnyitása", "Open Perecix Safe"), colors.muted) { openSafe() }

    private fun header(vararg actions: View?) {
        val h = LinearLayout(this)
        h.gravity = Gravity.CENTER_VERTICAL
        h.minimumHeight = dp(52)
        h.setPadding(dp(16), dp(4), dp(8), 0)
        h.addView(label("Perecix Safe", 16f, colors.text, true), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        actions.forEach { a -> a?.let { h.addView(it) } }
        card.addView(h, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }

    private fun note(text: String) = card.addView(label(text, 14f, colors.muted, false), block())

    private fun block() = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(dp(16), 0, dp(16), dp(12)) }

    private fun label(text: String, size: Float, color: Int, strong: Boolean) = TextView(this).apply {
        this.text = text
        textSize = size
        setTextColor(color)
        if (strong) typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    }

    private fun line(t: TextView) = t.apply {
        maxLines = 1
        ellipsize = TextUtils.TruncateAt.END
    }

    private fun button(text: String, onClick: () -> Unit) = Button(this).apply {
        this.text = text
        isAllCaps = false
        textSize = 15f
        minimumHeight = dp(48)
        setTextColor(colors.onAccent)
        stateListAnimator = null
        background = ripple(box(colors.accent, 10, null), 10)
        setOnClickListener { onClick() }
    }

    private fun iconButton(icon: Int, name: String, color: Int, onClick: () -> Unit) = ImageView(this).apply {
        setImageResource(icon)
        imageTintList = ColorStateList.valueOf(color)
        contentDescription = name
        setPadding(dp(12), dp(12), dp(12), dp(12))
        background = ripple(null, 22)
        layoutParams = LinearLayout.LayoutParams(dp(44), dp(44))
        setOnClickListener { onClick() }
    }

    private fun box(color: Int, radius: Int, border: Int?) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = dp(radius).toFloat()
        border?.let { setStroke(dp(1), it) }
    }

    private fun ripple(content: GradientDrawable?, radius: Int) =
        RippleDrawable(ColorStateList.valueOf(colors.muted and 0xFFFFFF or (0x33 shl 24)), content, box(Color.WHITE, radius, null))

    /** The same colour as in the app (colorFor in app/src/lib/api.ts). */
    private fun avatarColor(title: String, color: String): Int {
        if (Regex("#[0-9a-fA-F]{6}").matches(color)) return Color.parseColor(color)
        var h = 0
        for (c in title.codePoints().toArray()) h = h * 31 + c
        return AVATARS[Integer.remainderUnsigned(h, AVATARS.size)] or (0xFF shl 24)
    }
}
