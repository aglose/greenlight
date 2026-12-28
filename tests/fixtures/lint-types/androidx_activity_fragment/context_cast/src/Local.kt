package androidx.compose.ui.platform
import android.content.Context
class Holder(val current: Context, val other: Any)
@JvmField val LocalContext: Holder = TODO()
object Platform {
    val LocalContext: Holder get() = TODO()
}
