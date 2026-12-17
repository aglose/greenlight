package b
import a.*
fun L.m() {}
fun L.n(x: String) {}
val L.p: Int get() = 1
fun L.d(x: Int) {}
fun Any.o() {}
fun Open.o() {}
fun <T> G<T>.g(x: T) {}
private fun L.priv() {}
fun L?.nul() {}
fun a.Sub.o() {}
@Deprecated("x", level = DeprecationLevel.HIDDEN) fun L.n(x: String, y: Int = 0) {}
fun android.widget.TextView.setText(s: CharSequence) {}
fun android.widget.TextView.getText(): CharSequence = ""
