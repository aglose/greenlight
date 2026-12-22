package test.pkg

import android.content.Context
import android.content.Intent

class Holder(ctx: Context) {
    @JvmField
    val fieldIntent = Intent(ctx, JavaLaunching::class.java)
    val intent = Intent(ctx, JavaLaunching::class.java)
}
