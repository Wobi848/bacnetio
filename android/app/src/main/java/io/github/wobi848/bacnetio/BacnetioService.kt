package io.github.wobi848.bacnetio

import android.app.ActivityManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import android.util.Log
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.ServerSocket
import java.net.URL
import kotlin.concurrent.thread

/**
 * Keeps bacnetio running, also with the screen off (recordings): a foreground service with a
 * notification that starts the program (libbacnetio.so) and starts it again after it ended.
 */
class BacnetioService : Service() {
    private lateinit var awake: Awake
    private lateinit var networks: NetworkHandles
    /** Guards [process] and [stopping] together: a bacnetio started while the service stops would stay. */
    private val turn = Any()
    private var process: Process? = null
    @Volatile private var stopping = false

    override fun onCreate() {
        super.onCreate()
        startForeground(NOTIFICATION, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
        awake = Awake(this).apply { keep(true) }
        networks = NetworkHandles(this).apply { start() }
        thread(name = "bacnetio") {
            val port = choosePort()
            synchronized(turn) { if (!stopping) webPort = port }
            supervise(port)
        }
        thread(name = "awake") { stayAwakeWhileNeeded() }
    }

    /** Awake while the app is in front or something runs, such as a recording; the battery's otherwise. */
    private fun stayAwakeWhileNeeded() {
        while (!stopping) {
            Thread.sleep(AWAKE_CHECK_MS)
            // no answer says nothing: stays as it is. In front is asked last: it may change meanwhile
            val busy = busy() ?: continue
            if (!stopping) awake.keep(busy || inFront)
        }
    }

    /** Whether something runs that sleep would interrupt; null without an answer. */
    private fun busy(): Boolean? {
        // another program may have taken the port
        val runs = runCatching { JSONObject(ask("/api/busy").orEmpty()) }.getOrNull() ?: return null
        return listOf("search", "reading", "object_lists", "recording", "capture").any { runs.optBoolean(it) }
    }

    /**
     * The port kept from last time, at first [PREFERRED_PORT]; another free one only when another
     * app holds it. The page keeps its settings per port, so the port changes as seldom as possible.
     */
    private fun choosePort(): Int {
        val port = keptPort()
        // a bacnetio that was just stopped may still hold it for a moment
        repeat(PORT_TRIES) {
            if (isFree(port)) return port
            Thread.sleep(250)
        }
        val other = ServerSocket(0, 1, InetAddress.getLoopbackAddress()).use { it.localPort }
        Log.i(TAG, "port $port is taken, using $other")
        preferences().edit().putInt(PORT_KEY, other).apply()
        return other
    }

    private fun preferences() = getSharedPreferences(PREFERENCES, MODE_PRIVATE)

    private fun keptPort() = preferences().getInt(PORT_KEY, PREFERRED_PORT)

    private fun isFree(port: Int): Boolean = try {
        ServerSocket(port, 1, InetAddress.getLoopbackAddress()).close()
        true
    } catch (e: IOException) {
        false
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopSelf()
            // without bacnetio the page is dead: it closes too, as with Stop in the app
            getSystemService(ActivityManager::class.java).appTasks.forEach { it.finishAndRemoveTask() }
        } else {
            awake.keep(true)
            // shown anew: the page's language may have changed
            getSystemService(NotificationManager::class.java).notify(NOTIFICATION, notification())
        }
        return START_STICKY
    }

    override fun onDestroy() {
        synchronized(turn) {
            stopping = true
            webPort = NO_PORT
            process?.destroy()
        }
        networks.stop()
        awake.keep(false)
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun supervise(port: Int) {
        while (true) {
            val started = System.currentTimeMillis()
            val running = synchronized(turn) {
                if (stopping) return
                start(port).also { process = it }
            }
            val code = running.waitFor()
            Log.i(TAG, "bacnetio ended with $code")
            // crashed right away again: do not spin
            if (System.currentTimeMillis() - started < 5000) Thread.sleep(5000)
        }
    }

    private fun start(port: Int): Process {
        val log = logFile(this)
        if (log.length() > LOG_MAX) log.renameTo(File(filesDir, "bacnetio.log.1"))
        return ProcessBuilder(
            File(applicationInfo.nativeLibraryDir, "libbacnetio.so").path,
            "--no-browser",
            "--web-port", port.toString(),
            "--data-dir", File(filesDir, "data").path,
        ).apply {
            // an app may not write to Android's /data/local/tmp
            environment()["TMPDIR"] = cacheDir.path
            environment()["BACNETIO_NETWORKS"] = networks.file.path
            redirectErrorStream(true)
            redirectOutput(ProcessBuilder.Redirect.appendTo(log))
        }.start()
    }

    private fun notification(): Notification {
        val manager = getSystemService(NotificationManager::class.java)
        val texts = PageLanguage.texts(this)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, texts.getString(R.string.channel), NotificationManager.IMPORTANCE_LOW)
        )
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE
        )
        val stop = PendingIntent.getService(
            this, 1, Intent(this, BacnetioService::class.java).setAction(ACTION_STOP), PendingIntent.FLAG_IMMUTABLE
        )
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(texts.getString(R.string.running))
            .setContentText(texts.getString(R.string.running_text))
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(null, texts.getString(R.string.stop), stop).build())
            .setOngoing(true)
            .build()
    }

    companion object {
        private const val PREFERRED_PORT = 8081
        private const val PREFERENCES = "bacnetio"
        private const val PORT_KEY = "webPort"
        private const val PORT_TRIES = 12
        const val ACTION_STOP = "io.github.wobi848.bacnetio.STOP"
        private const val NOTIFICATION = 1
        private const val CHANNEL = "run"
        private const val TAG = "bacnetio"
        private const val AWAKE_CHECK_MS = 30_000L
        private const val LOG_MAX = 1024 * 1024L

        private const val NO_PORT = 0

        /** Where the page is served; chosen when the service starts, [NO_PORT] until then. */
        @Volatile var webPort = NO_PORT
            private set

        fun logFile(context: Context) = File(context.filesDir, "bacnetio.log")

        /** Is the app on the screen? */
        @Volatile var inFront = false

        /** Does bacnetio answer yet, and not some other program on the port? */
        fun reachable(): Boolean = ask("/api/info")?.contains("\"version\"") == true

        private fun ask(path: String): String? = if (webPort == NO_PORT) null else try {
            val connection = URL("http://127.0.0.1:$webPort$path").openConnection() as HttpURLConnection
            connection.connectTimeout = 500
            connection.readTimeout = 1000
            if (connection.responseCode == 200) connection.inputStream.use { it.reader().readText() } else null
        } catch (e: IOException) {
            null
        }
    }
}
