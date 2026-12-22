package io.github.wobi848.bacnetio

import android.content.Context
import android.net.wifi.WifiManager
import android.os.PowerManager

/** Keeps the processor and Wi-Fi going with the screen off; costs battery, so only while something runs. */
class Awake(context: Context) {
    private val wifi = context.applicationContext.getSystemService(WifiManager::class.java)
    private val processor = context.getSystemService(PowerManager::class.java)
        .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "bacnetio:run")
        .apply { setReferenceCounted(false) }

    // without it Wi-Fi drops the broadcast answers to Who-Is
    private val broadcasts = wifi.createMulticastLock("bacnetio").apply { setReferenceCounted(false) }

    // without it Wi-Fi sleeps between two readings on Android 13 and older; newer ones decide themselves
    @Suppress("DEPRECATION")
    private val radio = wifi.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "bacnetio")
        .apply { setReferenceCounted(false) }

    @Synchronized
    fun keep(awake: Boolean) {
        if (awake) {
            processor.acquire()
            broadcasts.acquire()
            radio.acquire()
        } else {
            radio.release()
            broadcasts.release()
            processor.release()
        }
    }
}
