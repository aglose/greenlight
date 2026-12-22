package nullable

import common.*

// An implicit receiver that may be null is passed over for the one around it.
class Nullable : Base() {
    fun a01(b: Base?) { b.apply { javaClass.getMethod("a01") }; b?.run { javaClass.getMethod("a01b") } }
    fun a02(b: Base) { b.apply { javaClass.getMethod("a02") }; with(b) { javaClass.getMethod("a02b") } }
    fun Base?.a03() { javaClass.getMethod("a03") }
    fun a04(k: Class<Foo>?, j: Class<Bar>) { with(j) { k.apply { getMethod("a04"); declaredFields } } }
    fun a05(k: Class<Foo>?, j: Class<Bar>) { with(j) { k?.apply { getMethod("a05") } } }
    fun Class<*>.a06(k: Class<Foo>?) { k.apply { getMethod("a06"); constructors } }
    fun a07(k: Class<Foo>?) { k.apply { this?.getMethod("a07"); this!!.getMethod("a07b") } }
    fun <T : Base?> a08(t: T) { t.apply { javaClass.getMethod("a08") } }
    fun a09(k: Class<Foo>) { k.apply { getMethod("a09") }; with(k) { getMethod("a09b") } }
}
