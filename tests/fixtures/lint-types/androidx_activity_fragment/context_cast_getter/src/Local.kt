package androidx.compose.ui.platform
import android.content.Context
import android.app.Activity
class Holder(val current: Context)
val LocalContext: Holder = TODO()
fun cast() = LocalContext.current as Activity
object Outer {
    object LocalContext { val current: Context get() = TODO() }
}
fun nested() = Outer.LocalContext.current as Activity
