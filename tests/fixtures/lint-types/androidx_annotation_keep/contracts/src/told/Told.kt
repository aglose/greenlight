package told

import common.*

// What a function's contract says of a value, the compiler knows of it from there on.
class Told {
    fun a01(o: Base) { if (o.isFoo()) o.javaClass.getMethod("a01") }
    fun a02(o: Base) { assertFoo(o); o.javaClass.getMethod("a02") }
    fun a03(o: Base?) { if (o?.isFoo() == true) o.javaClass.getMethod("a03") }
    fun a04(o: Base) { if (o isA 1) o.javaClass.getMethod("a04") }
    fun a05(o: Base) { if (!o) o.javaClass.getMethod("a05") }
    fun a06(o: Base) { if (Checks().ok(o)) o.javaClass.getMethod("a06") }
    fun a07(o: Base) { val b = o.isFoo(); if (b) o.javaClass.getMethod("a07") }
    fun a08(o: Base) { val z = o; assertFoo(z); o.javaClass.getMethod("a08") }
    fun Base.a09() { assertFoo(this); javaClass.getMethod("a09"); this.javaClass.getMethod("a09b") }
    fun a10(p: Pair<Base, Int>) { if (p.first.isFoo()) p.first.javaClass.getMethod("a10") }
    fun a11(o: Base) { log(o); o.javaClass.getMethod("a11"); val p = o to 1; o.javaClass.getMethod("a11b"); if (!p.first.isFoo()) println() }
    fun a12(o: Base) { o.javaClass.getMethod("a12"); assertFoo(o) }
}
