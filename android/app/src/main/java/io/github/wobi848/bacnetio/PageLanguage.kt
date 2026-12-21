package io.github.wobi848.bacnetio

import android.content.Context
import android.content.res.Configuration
import java.util.Locale

/** The language chosen in the page, kept for the app's own dialogs and its notification. */
object PageLanguage {
    private const val PREFERENCES = "page"
    private const val KEY = "language"

    fun keep(context: Context, language: String) =
        context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE).edit().putString(KEY, language).apply()

    /** For texts in that language; the system's until the page has named one. */
    fun texts(context: Context): Context {
        val language = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE).getString(KEY, null)
            ?: return context
        val configuration = Configuration(context.resources.configuration)
        configuration.setLocale(Locale.forLanguageTag(language))
        return context.createConfigurationContext(configuration)
    }
}
