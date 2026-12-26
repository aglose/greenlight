package test.pkg

import android.content.Context
import android.widget.Toast
import java.security.SecureRandom
import javax.crypto.Cipher

object Other {
    fun getInstance(s: String) = s
    fun setSeed(v: Long) {}
}
fun calls(context: Context) {
    Other.getInstance("AES")
    Cipher.getInstance("AES")
    Cipher.getInstance("AES/GCM/NoPadding")
    SecureRandom.getInstance("SHA1PRNG", "Crypto")
    SecureRandom().setSeed(47L)
    Other.setSeed(47L)
    Toast.makeText(context, "/sdcard/foo", Toast.LENGTH_SHORT)
    Toast.makeText(context, "ok", Toast.LENGTH_SHORT).show()
}
@Suppress("GetInstance")
fun suppressed() = Cipher.getInstance("AES")
