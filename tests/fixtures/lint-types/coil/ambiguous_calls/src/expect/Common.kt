package expect
import android.widget.ImageView
import coil3.load
interface Service
internal expect fun Service(a: Int): Service
internal expect fun view(): ImageView
class User(v: ImageView) {
    private val service = Service(1)
    private val picture = view()
    val a = v.load(1) { error(service) }
    fun b(v: ImageView) { v.load(1) { error(service) }; picture.load(1) { error("ambiguous") }; view().load(1) { error("ambiguous") } }
}
