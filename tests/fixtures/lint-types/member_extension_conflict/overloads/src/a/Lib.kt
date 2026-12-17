package a
open class P { open fun m(x: Any) {} }
class Q : P() {
  fun m(x: CharSequence) {}
  fun lit(x: Int) {}
  fun lit(x: Long) {}
  fun nn(s: String) {}
  fun ch(x: Int) {}
  fun fl(x: Float) {}
  fun lst(x: List<String>) {}
  fun lst2(x: List<String>) {}
  fun k(a: String = "") {}
  fun k() {}
  suspend fun sus() {}
  @Deprecated("x", level = DeprecationLevel.ERROR) fun dep() {}
  @Deprecated("x", level = DeprecationLevel.HIDDEN) fun hid() {}
  fun nul(x: String?) {}
  fun dbl(x: Double) {}
  fun cb(f: () -> Unit) {}
  fun ref(f: (String) -> Int) {}
  fun pair(p: Pair<String, Int>) {}
  fun arr(a: Array<String>) {}
  fun opt(a: Int, b: String = "x") {}
  protected fun prot() {}
  internal fun intl() {}
  fun <T> gen(t: T) {}
  fun sam(r: Runnable) {}
  fun bx(x: Int?) {}
}
