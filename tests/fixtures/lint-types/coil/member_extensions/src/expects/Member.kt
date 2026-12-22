package e1
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
class M { fun mo(x: ImageRequest.Builder.() -> Unit)
 suspend fun u() { mo { error("member") } } }
object O { fun oo(x: ImageRequest.Builder.() -> Unit)
 suspend fun u() { oo { error("object") } } }
interface I { fun io(x: ImageRequest.Builder.() -> Unit)
 suspend fun u() { io { error("interface") } } }
class C { companion object { fun co(x: ImageRequest.Builder.() -> Unit) }
 suspend fun u() { co { error("companion") } } }
