package test.pkg.overloads

import androidx.annotation.GuardedBy

interface PA<R, S : Any> {
    fun build(a: Boolean, d: Map<*, Any?>): S?
    fun build(a: Boolean, d: Map<*, Any?>, e: Map<CameraId, Map<*, Any?>>): S? = build(a = a, d = d)
}
class A1 : PA<Int, String> {
    override fun build(a: Boolean, d: Map<*, Any?>): String? = build(a = a, d = d, e = emptyMap())
    @GuardedBy("A1.class") override fun build(a: Boolean, d: Map<*, Any?>, e: Map<CameraId, Map<*, Any?>>): String? { return null }
}
class A2 : PA<Int, String> {
    override fun build(a: Boolean, d: Map<*, Any?>): String? =
        build(
            a = a, d = d, e = emptyMap())
    @GuardedBy("A2.class") override fun build(a: Boolean, d: Map<*, Any?>, e: Map<CameraId, Map<*, Any?>>): String? { return null }
    fun other() = build(true, mapOf<String, Int>(), e = emptyMap())
    fun other2() { val x = build(true, mapOf<String, Int>(), e = emptyMap()) }
    fun other3(m: Map<CameraId, Map<*, Any?>>) { val x = build(true, mapOf<String, Int>(), e = m) }
}
class A3 {
    @GuardedBy("A3.class") fun one(e: Map<CameraId, Map<*, Any?>>) {}
    @GuardedBy("A3.class") fun two(e: Map<CameraId, Map<Any, Any?>>) {}
    @GuardedBy("A3.class") fun three(e: Map<*, Any?>) {}
    @GuardedBy("A3.class") fun four(e: Map<String, Map<*, Any?>>) {}
    @GuardedBy("A3.class") fun five(e: Map<String, Map<Any, Any?>>) {}
    @GuardedBy("A3.class") fun six(e: List<CameraId>) {}
    @GuardedBy("A3.class") fun seven(e: CameraId) {}
    fun two(x: Int) {}
    fun six(x: Int) {}
    fun five(x: Int) {}
    fun use() {
        one(e = emptyMap())
        two(e = emptyMap())
        three(e = emptyMap())
        four(e = emptyMap())
        five(e = emptyMap())
        six(e = emptyList())
        seven(e = TODO())
        one(emptyMap())
        two(emptyMap())
        two(e = mapOf())
        six(e = listOf())
    }
}
