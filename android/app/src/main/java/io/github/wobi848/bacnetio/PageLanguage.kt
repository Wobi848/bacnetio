package io.github.wobi848.bacnetio

import android.content.Context
import android.content.res.Configuration
import java.util.Locale

/** The language chosen in the page, kept for the app's own dialogs and its notification. */
object PageLanguage {
    private const val PREFERENCES = "page"
    private const val KEY = "language"

    /** Whether that is another language than before. */
    fun keep(context: Context, language: String): Boolean {
        val kept = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
        if (kept.getString(KEY, null) == language) return false
        kept.edit().putString(KEY, language).apply()
        return true
    }

    /** For texts in that language; the system's until the page has named one. */
    fun texts(context: Context): Context {
        val language = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE).getString(KEY, null)
            ?: return context
        val configuration = Configuration(context.resources.configuration)
        configuration.setLocale(Locale.forLanguageTag(language))
        return context.createConfigurationContext(configuration)
    }
}
