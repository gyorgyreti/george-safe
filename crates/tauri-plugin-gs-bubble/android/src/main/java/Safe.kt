package hu.gyorgyreti.georgesafe.bubble

import android.content.Context
import org.json.JSONObject

/** The app's Rust side (app/src-tauri/src/mobile/panel.rs). It answers even when the app itself has not started yet. */
internal object Safe {
    init {
        System.loadLibrary("george_safe_lib")
    }

    @JvmStatic
    private external fun call(dir: String, lang: String, request: String): String

    /** Reads files and derives keys, so never call it on the main thread. A failed request has an "error" in the answer. */
    fun ask(ctx: Context, op: String, vararg args: Pair<String, String>): JSONObject {
        val request = JSONObject().put("op", op)
        for ((k, v) in args) request.put(k, v)
        return JSONObject(call(ctx.dataDir.absolutePath, language(ctx), request.toString()))
    }
}
