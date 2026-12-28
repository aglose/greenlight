package test
import android.app.Activity
import android.content.Context
import androidx.compose.ui.platform.LocalContext
fun test() {
    val a = LocalContext.current as Activity
    val b = LocalContext.read() as? Activity
    val c = LocalContext.current as Context
    val d = Other.LocalContext.current as Activity
}
object Other {
    object LocalContext { val current: Context get() = TODO() }
}
