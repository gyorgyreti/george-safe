package hu.gyorgyreti.georgesafe.bubble

import android.content.Context
import java.util.Locale

private const val PREFS = "gs-bubble"
private const val KEY = "lang"

/** The app's language ("hu" or "en") as the interface sent it; the service can start without it too. */
internal fun saveLang(ctx: Context, lang: String?) {
    if (lang == "hu" || lang == "en") {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(KEY, lang).apply()
    }
}

internal fun tr(ctx: Context, hu: String, en: String): String {
    val lang = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, null) ?: Locale.getDefault().language
    return if (lang == "hu") hu else en
}
