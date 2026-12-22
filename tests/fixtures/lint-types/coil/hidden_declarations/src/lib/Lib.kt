package lib
import android.widget.ImageView
import coil3.request.ImageRequest
object Obj { val image: ImageView get() = TODO(); val str: String = ""; fun make(): ImageRequest.Builder = TODO(); object Deep { val image = "" } }
val image: String = ""
val pic: ImageView get() = TODO()
object both { val x = 1 }
val both: ImageView get() = TODO()
class Res(val x: String)
private fun hid(b: ImageRequest.Builder.() -> Unit) {}
fun vis(b: ImageRequest.Builder.() -> Unit) {}
open class Priv {
    private fun make(b: ImageRequest.Builder.() -> Unit) {}
    private val image: ImageView get() = TODO()
    private val lam: ImageRequest.Builder.() -> Unit = {}
    protected fun prot(b: ImageRequest.Builder.() -> Unit) {}
    private fun make2(b: () -> Unit) {}
    private val str: String = ""
    private companion object { val comp: ImageView get() = TODO(); fun cmake(b: ImageRequest.Builder.() -> Unit) {} }
    private object image2 { val y = 1 }
}
