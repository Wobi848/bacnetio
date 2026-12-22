package io.github.wobi848.bacnetio

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.ContentValues
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.print.PrintAttributes
import android.print.PrintManager
import android.provider.MediaStore
import android.provider.Settings
import android.text.Html
import android.util.Base64
import android.view.WindowInsets
import android.window.OnBackInvokedDispatcher
import android.view.WindowInsetsController
import android.webkit.JavascriptInterface
import android.webkit.MimeTypeMap
import android.webkit.RenderProcessGoneDetail
import android.webkit.URLUtil
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.Toast
import org.json.JSONObject
import org.json.JSONTokener
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

/** The bacnetio web UI in the whole window; bacnetio itself runs in BacnetioService. */
class MainActivity : Activity() {
    private lateinit var web: WebView
    private lateinit var frame: FrameLayout
    /** The page's file field that waits for a choice; the WebView opens no other until it is answered. */
    private var fileField: ValueCallback<Array<Uri>>? = null
    @Volatile private var pageShown = false
    private var pageTurn = 0
    /** For the app's own texts, in the page's language. */
    private val texts get() = PageLanguage.texts(this)
    private val home get() = "http://127.0.0.1:${BacnetioService.webPort}/"

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 0)
        web = WebView(this)
        web.settings.javaScriptEnabled = true
        web.settings.domStorageEnabled = true
        web.addJavascriptInterface(PageBridge(), "bacnetioAndroid")
        web.webViewClient = object : WebViewClient() {
            // other links in the browser, bacnetio itself here
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                if (request.url.toString().startsWith(home)) return false
                startActivity(Intent(Intent.ACTION_VIEW, request.url))
                return true
            }

            // bacnetio went away while the page loaded: load it again when the app comes to the front
            override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
                if (request.isForMainFrame) pageShown = false
            }

            // Android ends the page's process when memory is short; unhandled, that ends the app and
            // with it a running recording
            override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                frame.removeView(view)
                view.destroy()
                recreate()
                return true
            }
        }
        web.webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(view: WebView, field: ValueCallback<Array<Uri>>, params: FileChooserParams): Boolean {
                chooseFile(field)
                return true
            }
        }
        web.setDownloadListener { url, _, disposition, mime, _ ->
            if (url.startsWith("blob:")) savePageFile(url)
            else save(URLUtil.guessFileName(url, disposition, mime), mime) { open(url) }
        }
        setContentView(clearOfSystemBars(web))
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT) { back() }
        }
    }

    /** Coming to the front: bacnetio may have been stopped meanwhile, so it is started here again. */
    override fun onStart() {
        super.onStart()
        BacnetioService.inFront = true
        startForegroundService(Intent(this, BacnetioService::class.java))
        showPage()
    }

    override fun onStop() {
        BacnetioService.inFront = false
        super.onStop()
    }

    /**
     * Since Android 15 the app draws under the status bar, the camera cutout and the navigation
     * bar: the page keeps clear of them, and of the keyboard, so nothing hides behind them. The
     * strips take the colour of the system's theme until the page names its own (SystemBars).
     */
    private fun clearOfSystemBars(content: WebView): FrameLayout {
        val night = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK ==
            Configuration.UI_MODE_NIGHT_YES
        frame = FrameLayout(this)
        frame.addView(content)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            frame.setOnApplyWindowInsetsListener { view, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
                val keyboard = insets.getInsets(WindowInsets.Type.ime())
                view.setPadding(bars.left, bars.top, bars.right, maxOf(bars.bottom, keyboard.bottom))
                WindowInsets.CONSUMED
            }
        }
        // the three-button navigation otherwise lays a grey veil of its own over the strip
        window.isNavigationBarContrastEnforced = false
        window.isStatusBarContrastEnforced = false
        // web/css/tokens.css, --surface of the light and the dark theme
        paintSystemBars(Color.parseColor(if (night) "#141c2b" else "#ffffff"), night)
        return frame
    }

    /** The strips behind the system bars in `color`, with light symbols on a dark page. */
    @Suppress("DEPRECATION")
    private fun paintSystemBars(color: Int, dark: Boolean) {
        frame.setBackgroundColor(color)
        // before Android 15 the bars are not drawn by the app but coloured
        window.statusBarColor = color
        window.navigationBarColor = color
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            frame.post { window.insetsController?.setSystemBarsAppearance(if (dark) 0 else light, light) }
        }
    }

    /** What the page may call, as `bacnetioAndroid`. */
    private inner class PageBridge {
        /** The page's theme or background changed (web/theme.js). */
        @JavascriptInterface
        fun systemBars(surface: String, dark: Boolean) {
            // any page in the WebView may call this, so take nothing but a plain colour
            if (!Regex("#[0-9a-fA-F]{6}").matches(surface)) return
            runOnUiThread { paintSystemBars(Color.parseColor(surface), dark) }
        }

        /** The page's language, at the start and when another is chosen (web/i18n.js). */
        @JavascriptInterface
        fun language(code: String) {
            if (!Regex("[a-z]{2}").matches(code) || !PageLanguage.keep(this@MainActivity, code)) return
            // the notification follows; in front only, as Android allows no other start
            if (BacnetioService.inFront) startForegroundService(Intent(this@MainActivity, BacnetioService::class.java))
        }

        /** A recording was started (web/recording-actions.js). */
        @JavascriptInterface
        fun recordingStarts() = runOnUiThread { askToRunWithScreenOff() }

        /**
         * Prints the page (web/print.js): a WebView has no window.print(). Only the print view, so that
         * a plugin's frame, which can call this too, does not open the dialog at will.
         */
        @JavascriptInterface
        fun print() = runOnUiThread {
            web.evaluateJavascript("Boolean(document.querySelector('.print-page'))") { shown ->
                if (shown == "true") printPage()
            }
        }
    }

    /**
     * Android stops an app's network a while after the screen went off, also of one that shows a
     * notification, unless the user allows it: asked once, when a recording needs it.
     */
    private fun askToRunWithScreenOff() {
        val power = getSystemService(PowerManager::class.java)
        val asked = getPreferences(MODE_PRIVATE)
        if (power.isIgnoringBatteryOptimizations(packageName) || asked.getBoolean(BATTERY_ASKED, false)) return
        asked.edit().putBoolean(BATTERY_ASKED, true).apply()
        AlertDialog.Builder(this)
            .setTitle(texts.getString(R.string.battery_title))
            .setMessage(texts.getString(R.string.battery_text))
            .setPositiveButton(texts.getString(R.string.battery_allow)) { _, _ ->
                @SuppressLint("BatteryLife") // a recording is what the exemption is for
                val allow = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName"))
                runCatching { startActivity(allow) }.onFailure { tell(it.message.orEmpty()) }
            }
            .setNegativeButton(texts.getString(R.string.battery_not_now), null)
            .show()
    }

    private fun printPage() {
        val name = web.title ?: "BACnetIO"
        getSystemService(PrintManager::class.java)
            .print(name, web.createPrintDocumentAdapter(name), PrintAttributes.Builder().build())
    }

    /**
     * Any file, not only what the page's field accepts: Android knows no type for .bacnetio-plugin or
     * a certificate and would show them greyed out. The page checks what it gets.
     */
    private fun chooseFile(field: ValueCallback<Array<Uri>>) {
        fileField?.onReceiveValue(null)
        fileField = field
        val choose = Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        try {
            @Suppress("DEPRECATION") // Activity without AndroidX
            startActivityForResult(choose, CHOOSE_FILE)
        } catch (e: ActivityNotFoundException) {
            answerFileField(null)
            tell(texts.getString(R.string.no_file_app))
        }
    }

    @Deprecated("Activity without AndroidX")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == CHOOSE_FILE) answerFileField(data?.data.takeIf { resultCode == RESULT_OK })
    }

    /** Also without a choice: a field that gets no answer never opens again. */
    private fun answerFileField(chosen: Uri?) {
        fileField?.onReceiveValue(chosen?.let { arrayOf(it) })
        fileField = null
    }

    /**
     * Loads the page once bacnetio answers. A page that is shown stays while its bacnetio answers, also
     * after a moment without an answer: the service starts a crashed one again within seconds.
     */
    private fun showPage() {
        val turn = ++pageTurn
        thread {
            if (pageShown && answersWithin(RESTART_TRIES)) return@thread
            onPage(turn) {
                pageShown = false
                say(texts.getString(R.string.starting))
            }
            val answers = answersWithin(START_TRIES)
            onPage(turn) {
                pageShown = answers
                if (answers) web.loadUrl(home)
                else say(texts.getString(R.string.failed), logEnd())
            }
        }
    }

    /** The app's own page while bacnetio's is not there: a sentence, and small below it `details`. */
    private fun say(sentence: String, details: String = "") {
        val night = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        // web/css/tokens.css, --surface and --text of the light and the dark theme
        val colours = if (night) "background:#141c2b;color:#e8edf5" else "background:#ffffff;color:#0f1728"
        val page = """<meta name="viewport" content="width=device-width"><body style="$colours;font:18px sans-serif;
            margin:0;min-height:100vh;display:grid;place-content:center;padding:24px;box-sizing:border-box">
            <p style="text-align:center">${Html.escapeHtml(sentence)}</p>
            <pre style="font-size:12px;white-space:pre-wrap;overflow-wrap:anywhere">${Html.escapeHtml(details)}</pre>"""
        web.loadData(Uri.encode(page), "text/html; charset=utf-8", null)
    }

    /** The last lines of bacnetio's log, which no one can open on a phone. */
    private fun logEnd() = runCatching { BacnetioService.logFile(this).readLines().takeLast(LOG_LINES).joinToString("\n") }
        .getOrDefault("")

    private fun answersWithin(tries: Int): Boolean {
        repeat(tries) {
            if (BacnetioService.reachable()) return true
            Thread.sleep(500)
        }
        return false
    }

    /** Changes the page, unless the app came to the front anew meanwhile and a later turn does it. */
    private fun onPage(turn: Int, change: () -> Unit) = runOnUiThread {
        if (turn == pageTurn && !isDestroyed) change()
    }

    /** A file of bacnetio; its own words when it refuses one, such as an export without a search. */
    private fun open(url: String): InputStream {
        val connection = URL(url).openConnection() as HttpURLConnection
        if (connection.responseCode < 400) return connection.inputStream
        val answer = connection.errorStream?.use { it.reader().readText() }.orEmpty()
        val reason = runCatching { JSONObject(answer).getString("error") }.getOrNull()
        throw IOException(reason ?: "${connection.responseCode} ${connection.responseMessage}")
    }

    /** A file made in the page, such as the messages: its blob: address leads nowhere outside it (web/download.js). */
    private fun savePageFile(url: String) = web.evaluateJavascript("window.bacnetioTakeFile?.(${JSONObject.quote(url)})") { result ->
        val file = runCatching { JSONObject(result) }.getOrNull() ?: return@evaluateJavascript
        val name = file.getString("name")
        // by its ending: Downloads adds the ending of the type where the two differ (report.csv.txt)
        save(name, MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())) {
            Base64.decode(file.getString("data"), Base64.DEFAULT).inputStream()
        }
    }

    /** Exports and other files go to Downloads. */
    private fun save(name: String, mime: String?, content: () -> InputStream) = thread {
        try {
            // opened first: an export that fails leaves no empty file behind
            content().use { write(name, mime, it) }
            runOnUiThread { tell(texts.getString(R.string.saved, name)) }
        } catch (e: IOException) {
            runOnUiThread { tellNotSaved(e) }
        } catch (e: IllegalStateException) {
            // Downloads holds too many files of this name
            runOnUiThread { tellNotSaved(e) }
        }
    }

    private fun write(name: String, mime: String?, content: InputStream) {
        val values = ContentValues().apply {
            put(MediaStore.Downloads.DISPLAY_NAME, name)
            put(MediaStore.Downloads.MIME_TYPE, mime ?: "application/octet-stream")
        }
        val target = contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
            ?: throw IOException(name)
        try {
            contentResolver.openOutputStream(target)!!.use { content.copyTo(it) }
        } catch (e: IOException) {
            contentResolver.delete(target, null, null)
            throw e
        }
    }

    /** The page knows the server's words in the user's language (web/keys.js). */
    private fun tellNotSaved(error: Exception) {
        val reason = error.message.orEmpty()
        web.evaluateJavascript("window.bacnetioErrorText?.(${JSONObject.quote(reason)})") { result ->
            val words = runCatching { JSONTokener(result).nextValue() as? String }.getOrNull()
            tell(texts.getString(R.string.save_failed, words ?: reason))
        }
    }

    private fun tell(message: String) = Toast.makeText(this, message, Toast.LENGTH_LONG).show()

    @Deprecated("Activity without AndroidX")
    override fun onBackPressed() = back()

    /** The back key steps back in the page (web/app.js, bacnetioBack); with no step left it asks. */
    private fun back() {
        web.evaluateJavascript("window.bacnetioBack ? window.bacnetioBack() : null") { result ->
            val answer = runCatching { JSONObject(JSONTokener(result).nextValue() as String) }.getOrNull()
            if (answer?.getBoolean("stepped") != true) askToLeave(answer?.getInt("held") ?: 0)
        }
    }

    private fun askToLeave(held: Int) {
        val text = texts.getString(R.string.leave_text) +
            if (held > 0) "\n\n" + texts.resources.getQuantityString(R.plurals.leave_held, held, held) else ""
        AlertDialog.Builder(this)
            .setTitle(texts.getString(R.string.leave_title))
            .setMessage(text)
            .setPositiveButton(texts.getString(R.string.leave)) { _, _ -> moveTaskToBack(true) }
            .setNeutralButton(texts.getString(R.string.stop)) { _, _ ->
                startService(Intent(this, BacnetioService::class.java).setAction(BacnetioService.ACTION_STOP))
                finishAndRemoveTask()
            }
            .setNegativeButton(texts.getString(R.string.stay), null)
            .show()
    }

    companion object {
        private const val CHOOSE_FILE = 1
        private const val LOG_LINES = 20
        private const val BATTERY_ASKED = "batteryAsked"

        /** Half seconds to wait for bacnetio: at the start, and for one that was already running. */
        private const val START_TRIES = 60
        private const val RESTART_TRIES = 14
    }
}
