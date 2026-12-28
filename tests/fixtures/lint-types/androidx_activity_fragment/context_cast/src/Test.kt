package test
import android.app.Activity
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.Platform
import androidx.compose.ui.platform.LocalContext as Alias
class MyActivity: Activity()
fun test() {
    val a = LocalContext.current as Activity
    val b = LocalContext.current as? MyActivity
    val c = androidx.compose.ui.platform.LocalContext.current as Activity
    val d = Alias.current as Activity
    val e = Platform.LocalContext.current as Activity
    val f = LocalContext.other as Activity
    val g = LocalContext.current as String
    val h = (LocalContext.current) as Activity
    val LocalContext = Alias
    val i = LocalContext.current as Activity
}
