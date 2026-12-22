package test.pkg

import androidx.constraintlayout.compose.ConstraintSetScope

annotation class Marked

infix fun String.join(other: String): String = this + other

operator fun String.unaryPlus(): String = this

operator fun String.unaryMinus(): Int = 1

operator fun String.not(): String = this

operator fun String.inc(): String = this

operator fun Int.invoke(): String = ""

class Named(var name: String) {
    var custom: String
        get() = ""
        set(value) {}
    lateinit var late: String
    val inferred = "a"
    val inferredCall = "a".trim()
    val delegated by lazy { "a" }
    operator fun get(i: Int): String = ""

    fun ConstraintSetScope.members() {
        val (a, b) = createRefsFor(name)
        val (c, d) = createRefsFor(this@Named.name)
        val (e, f) = createRefsFor(custom)
        val (g, h) = createRefsFor(late)
        val (i, j) = createRefsFor(inferred)
        val (k, l) = createRefsFor(inferredCall)
        val (m, n) = createRefsFor(delegated)
        val (o, p) = createRefsFor(this@Named[0])
        val (q, r) = createRefsFor(toString())
        val (s, t) = createRefsFor(this@Named.toString())
        val (u, v) = createRefsFor(super.toString())
    }
}

// The type UAST gives an argument, by the kind of expression it is.
fun ConstraintSetScope.kinds(s: String, n: Int, f: () -> String, g: (String) -> String, e: Throwable, named: Named, nullable: Named?) {
    val (a1, b1) = createRefsFor(label@ "a")
    val (a2, b2) = createRefsFor(@Marked "a")
    val (a3, b3) = createRefsFor(@Marked s)
    val (a4, b4) = createRefsFor((s))
    val (a5, b5) = createRefsFor((label@ s))
    val (a6, b6) = createRefsFor(try { "a" } catch (e: Exception) { "b" })
    val (a7, b7) = createRefsFor(s join "a")
    val (a8, b8) = createRefsFor(+s)
    val (a9, b9) = createRefsFor(!s)
    val (a10, b10) = createRefsFor(f())
    val (a11, b11) = createRefsFor(f.invoke())
    val (a12, b12) = createRefsFor(g("a"))
    val (a13, b13) = createRefsFor(n())
    val (a14, b14) = createRefsFor(arrayOf("a")[0])
    val (a15, b15) = createRefsFor({ "a" }())
    val (a16, b16) = createRefsFor(if (n > 1) { s } else { "b" })
    val (a17, b17) = createRefsFor(if (n > 1) s else n)
    val (a18, b18) = createRefsFor(when { n > 1 -> { s } else -> "b" })
    val (a19, b19) = createRefsFor(when { n > 1 -> { s } else -> throw e })
    val (a20, b20) = createRefsFor(if (n > 1) s else return)
    val (a21, b21) = createRefsFor(s ?: return)
    val (a22, b22) = createRefsFor(e.message ?: s)
    val (a23, b23) = createRefsFor(e.message!!)
    val (a24, b24) = createRefsFor(e.message.orEmpty())
    val (a25, b25) = createRefsFor(e.message)
    val (a26, b26) = createRefsFor(nullable?.name ?: s)
    val (a27, b27) = createRefsFor(nullable?.name as String)
    val (a28, b28) = createRefsFor(s as Any)
    val (a29, b29) = createRefsFor(s as? String ?: "a")
    val (a30, b30) = createRefsFor(named.late)
    val (a31, b31) = createRefsFor(named.delegated)
    val (a32, b32) = createRefsFor(named.custom)
    val (a33, b33) = createRefsFor(named[0])
    val (a34, b34) = createRefsFor("${s}")
    val (a35, b35) = createRefsFor("")
    val (a36, b36) = createRefsFor("a" + 1 + 'c')
    val (a37, b37) = createRefsFor("a".plus("b"))
    val (a38, b38) = createRefsFor(s.lowercase())
    val (a39, b39) = createRefsFor(s.length)
    val (a40, b40) = createRefsFor(s.trim())
    val (a41, b41) = createRefsFor(s.subSequence(0, 1))
    val (a42, b42) = createRefsFor(s::class)
    val (a43, b43) = createRefsFor(s::length)
    val (a44, b44) = createRefsFor(e.javaClass.name)
    val (a45, b45) = createRefsFor(e.javaClass.simpleName)
    val (a46, b46) = createRefsFor(e.stackTrace[0].className)
    val (a47, b47) = createRefsFor(Thread.currentThread().name)
    val (a48, b48) = createRefsFor(String())
    val (a49, b49) = createRefsFor(String(charArrayOf('a')))
    val (a50, b50) = createRefsFor(StringBuilder("a"))
    val (a51, b51) = createRefsFor(StringBuilder("a").toString())
    val (a52, b52) = createRefsFor(java.lang.String("a"))
    val (a53, b53) = createRefsFor(listOf("a", "b").joinToString())
    val (a54, b54) = createRefsFor(mapOf("a" to "b").entries.first().key)
    val (a55, b55) = createRefsFor(listOf("a", "b").random(), "b", "c")
    val (a56, b56) = createRefsFor(run { "a" })
    val (a57, b57) = createRefsFor(run { s.also { } })
    val (a58, b58) = createRefsFor(object { val x = "a" }.x)
    val (a59, b59) = createRefsFor(null ?: "a")
    val (a60, b60) = createRefsFor(TODO())
    val (a61, b61) = createRefsFor(throw e)
    val (a62, b62) = createRefsFor(-s)
    val (a63, b63) = createRefsFor("a", "b", ("c" + s))
    val (a64, b64) = createRefsFor("a", "b", *arrayOf())
    val (a65, b65) = createRefsFor(*emptyArray())
    val (a66, b66) = createRefsFor(*emptyArray<Any>(), *arrayOf(s))
    val (a67, b67) = createRefsFor(id(s))
    val (a68, b68) = createRefsFor(id("a"))
    val (a69, b69) = createRefsFor(id<String>("a"))
    val (a70, b70) = createRefsFor(id<Any>("a"))
    val (a71, b71) = createRefsFor(platform())
    val (a72, b72) = createRefsFor(System.lineSeparator())
}

fun platform() = System.getProperty("a")

fun <T> id(t: T): T = t

fun String.receiver(scope: ConstraintSetScope) {
    val (a, b) = scope.createRefsFor(this)
    val (c, d) = scope.createRefsFor(this@receiver)
    val (e, f) = scope.createRefsFor(length)
    with("a") {
        val (g, h) = scope.createRefsFor(this)
    }
}

fun ConstraintSetScope.variables(any: Any, maybe: String?, map: Map<String, String>) {
    var s = "a"
    val (a, b) = createRefsFor(s++)
    val (a1, b1) = createRefsFor(++s)
    val t = if (s == "a") "a" else "b"
    val (c, d) = createRefsFor(t)
    val u = if (s == "a") "a" else 1
    val (e, f) = createRefsFor(u)
    val v: Any = "a"
    val (g, h) = createRefsFor(v)
    var w: Any = 1
    w = "a"
    val (i, j) = createRefsFor(w)
    if (maybe != null) {
        val (k, l) = createRefsFor(maybe)
    }
    val x: CharSequence = "a"
    val (m, n) = createRefsFor(x)
    if (any !is String) return
    val (o, p) = createRefsFor(any)
    val (q, r) = createRefsFor((any))
    val y = any
    val (z, aa) = createRefsFor(y)
    val bb = map["a"] ?: return
    val (cc, dd) = createRefsFor(bb)
    val ee = lazy { "a" }
    val (ff, gg) = createRefsFor(ee.value)
    val hh by lazy { "a" }
    val (ii, jj) = createRefsFor(hh)
    val kk by map
    val (ll, mm) = createRefsFor(kk)
    lateinit var nn: String
    val (oo, pp) = createRefsFor(nn)
    val qq: String
    qq = "a"
    val (rr, ss) = createRefsFor(qq)
    for ((key, value) in map) {
        val (tt, uu) = createRefsFor(key)
        val (vv, ww) = createRefsFor(value)
    }
    val (first, second) = listOf("a", "b")
    val (xx, yy) = createRefsFor(first)
    map.forEach { (k, v) ->
        val (ab, ac) = createRefsFor(k)
    }
    map.forEach { k, v ->
        val (ab, ac) = createRefsFor(k)
    }
}
