package hu.gyorgyreti.georgesafe.bubble

import android.app.Activity
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity

/**
 * Tauri passes on the phone's Back button only from the first screen of the process. The padlock keeps the app running
 * after it was swiped away, and on the screen that is opened then Back would close the app from the middle of it.
 */
internal object Back {
    fun follow(a: Activity) {
        (a as? AppCompatActivity)?.onBackPressedDispatcher?.addCallback(a, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                val page = page(a.window.decorView)
                if (page == null) {
                    a.moveTaskToBack(true)
                    return
                }
                // The interface cancels the event when it takes care of it (lib/back.ts).
                page.evaluateJavascript("window.dispatchEvent(new Event('phone-back', { cancelable: true }))") { left ->
                    if (left != "false") a.moveTaskToBack(true)
                }
            }
        })
    }

    private fun page(v: View): WebView? {
        if (v is WebView) return v
        if (v is ViewGroup) for (i in 0 until v.childCount) page(v.getChildAt(i))?.let { return it }
        return null
    }
}
