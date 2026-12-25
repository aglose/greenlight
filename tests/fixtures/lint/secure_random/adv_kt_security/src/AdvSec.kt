package test.pkg

import android.content.Context
import android.net.SSLCertificateSocketFactory
import android.os.Build
import android.provider.Settings
import android.telephony.TelephonyManager
import android.webkit.WebSettings
import android.webkit.WebView
import java.net.InetAddress
import java.security.SecureRandom
import java.security.cert.X509Certificate
import javax.net.ssl.HostnameVerifier
import javax.net.ssl.SSLSession
import javax.net.ssl.X509TrustManager

class BadVerifier : HostnameVerifier {
    override fun verify(hostname: String, session: SSLSession): Boolean = true
}

class GoodVerifier : HostnameVerifier {
    override fun verify(hostname: String, session: SSLSession): Boolean {
        return hostname == "example.com"
    }
}

class BadTrustManager : X509TrustManager {
    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) {}
    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {}
    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

fun advSecurity(
    ctx: Context,
    tm: TelephonyManager,
    ws: WebSettings,
    wv: WebView,
    factory: SSLCertificateSocketFactory,
    addr: InetAddress,
) {
    // SecureRandom
    val sr = SecureRandom()
    sr.setSeed(12345L)
    sr.setSeed(System.currentTimeMillis())

    // SetJavaScriptEnabled (method + property form + false ignored)
    ws.setJavaScriptEnabled(true)
    ws.javaScriptEnabled = true
    wv.settings.javaScriptEnabled = false

    // HardwareIds
    val serial = Build.SERIAL
    val aid = Settings.Secure.getString(ctx.contentResolver, Settings.Secure.ANDROID_ID)
    val did = tm.deviceId
    println(serial + aid + did)

    // SSLCertificateSocketFactory
    SSLCertificateSocketFactory.getInsecure(1000, null)
    factory.createSocket(addr, 443)

    // WorldReadable / WorldWriteable
    ctx.openFileOutput("a", Context.MODE_WORLD_READABLE)
    ctx.openFileOutput("b", Context.MODE_WORLD_WRITEABLE)
}
