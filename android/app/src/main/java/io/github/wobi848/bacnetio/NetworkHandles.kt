package io.github.wobi848.bacnetio

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import java.io.File
import java.net.Inet4Address

/**
 * Keeps a file with the Android network of each own IPv4 address, a line "ADDRESS HANDLE" each:
 * bacnetio opens its sockets in the network of the chosen adapter (src/android_network.rs), as
 * Android itself sends everything over the one it prefers, such as mobile data.
 */
class NetworkHandles(context: Context) {
    val file = File(context.filesDir, "networks")
    private val connectivity = context.getSystemService(ConnectivityManager::class.java)
    private val addresses = mutableMapOf<Network, List<String>>()

    private val callback = object : ConnectivityManager.NetworkCallback() {
        override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) {
            addresses[network] = properties.linkAddresses.map { it.address }
                .filterIsInstance<Inet4Address>().mapNotNull { it.hostAddress }
            write()
        }

        override fun onLost(network: Network) {
            addresses.remove(network)
            write()
        }
    }

    /** Holds a network without watching it. */
    private val held = listOf(NetworkCapabilities.TRANSPORT_WIFI, NetworkCapabilities.TRANSPORT_ETHERNET)
        .associateWith { ConnectivityManager.NetworkCallback() }

    fun start() {
        file.delete()
        // every network, also one without internet and a VPN
        val all = NetworkRequest.Builder().removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build()
        connectivity.registerNetworkCallback(all, callback)
        // Android closes a network it does not prefer to apps, unless one of them asked for it; the
        // request names no internet, which a plant's network seldom has
        held.forEach { (transport, callback) ->
            connectivity.requestNetwork(NetworkRequest.Builder().addTransportType(transport).build(), callback)
        }
    }

    fun stop() {
        connectivity.unregisterNetworkCallback(callback)
        held.values.forEach(connectivity::unregisterNetworkCallback)
    }

    private fun write() {
        val lines = addresses.flatMap { (network, own) -> own.map { "$it ${network.networkHandle}\n" } }
        // renamed into place, so that bacnetio never reads half a list
        val fresh = File(file.path + ".new")
        fresh.writeText(lines.joinToString(""))
        fresh.renameTo(file)
    }
}
