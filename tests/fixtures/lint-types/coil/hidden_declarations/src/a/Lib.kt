package a
import android.widget.ImageView
import coil3.request.ImageRequest
open class Box<T>(val t: T)
interface Svc
fun Svc(a: Int): ImageView = TODO()
fun Svc(a: String): String = ""
interface Two
fun Two(a: Any): ImageView = TODO()
class Real(val x: Int)
fun Real(x: String): ImageView = TODO()
class ImgView { companion object { operator fun invoke(): String = "" } }
class MyImageView private constructor(val s: String) { companion object { operator fun invoke(): String = "" } }
class FactImageView private constructor(val s: String)
fun FactImageView(): String = ""
fun pick(a: Int): ImageView = TODO()
fun pick(a: String): String = ""
fun <T> gen(a: T): T = a
fun ImageView.make(): String = ""
private fun hiddenMake(): String = ""
