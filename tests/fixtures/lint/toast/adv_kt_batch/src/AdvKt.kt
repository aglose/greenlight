package test.pkg

import android.content.Context
import android.util.Log
import android.widget.Toast
import java.text.DateFormatSymbols
import java.text.SimpleDateFormat
import java.time.format.DateTimeFormatter
import java.util.Locale
import javax.crypto.Cipher

/* @param ctx the context */
fun advKt(ctx: Context, cond: Boolean, prefix: String) {
    // ShowToast: dropped + custom duration + unused local + properly shown
    Toast.makeText(ctx, "hi", 5000)
    val forgotten = Toast.makeText(ctx, "bye", Toast.LENGTH_SHORT)
    Toast.makeText(ctx, "ok", Toast.LENGTH_LONG).show()

    // SimpleDateFormat + WeekBasedYear
    SimpleDateFormat("YYYY-MM-dd")
    SimpleDateFormat("yyyy-MM-dd", Locale.US)
    SimpleDateFormat("YYYY-MM-dd", DateFormatSymbols())
    DateTimeFormatter.ofPattern("YYYY-ww")

    // Cipher GetInstance + DeprecatedProvider
    Cipher.getInstance("AES")
    Cipher.getInstance("AES/ECB/PKCS5Padding")
    Cipher.getInstance("RSA/ECB/PKCS1Padding")
    Cipher.getInstance("AES/GCM/NoPadding", "BC")

    // SdCardPath
    val p1 = "/sdcard/downloads"
    val p2 = "/data/data/test.pkg/files"
    val p3 = "$prefix/sdcard/nested"
    val p4 = "/sd" + "card/split"

    // LongLogTag + LogTagMismatch
    Log.d("ThisLogTagIsDefinitelyExceeding23Chars", "hello")
    if (Log.isLoggable("SHORT", Log.DEBUG)) {
        Log.v("SHORT", "wrong level")
    }

    // SuspiciousIndentation
    if (cond)
        println(p1)
        println(p2 + p3 + p4)
}
