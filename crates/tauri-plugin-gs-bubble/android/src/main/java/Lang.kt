package hu.gyorgyreti.georgesafe.bubble

import android.content.Context
import java.util.Locale

internal const val PREFS = "gs-bubble"
private const val KEY = "lang"

/** The app's language ("hu" or "en") as the interface sent it; the service can start without it too. */
internal fun saveLang(ctx: Context, lang: String?) {
    if (lang == "hu" || lang == "en") {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(KEY, lang).apply()
    }
}

internal fun language(ctx: Context): String =
    ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, null) ?: if (Locale.getDefault().language == "hu") "hu" else "en"

internal fun tr(ctx: Context, hu: String, en: String): String = if (language(ctx) == "hu") hu else en
