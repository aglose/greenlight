package u2s

import d2.*

@Suppress("DEPRECATION")
class SuppressedClass { fun a() { OldOuter(); constMsg() } }

class PartSup {
    @Suppress("DEPRECATION") fun a() { OldOuter(); constMsg() }
    fun b() { @Suppress("DEPRECATION") OldOuter(); constMsg() }
    @SuppressWarnings("deprecation") fun c() { constMsg() }
    @Suppress("warnings") fun d() { constMsg() }
    @Suppress("UNUSED_VARIABLE", "DEPRECATION") fun e() { constMsg() }
    @Suppress("Deprecation") fun f() { constMsg() }
    @Suppress("detekt.Deprecation") fun g() { constMsg() }
    @Suppress("detekt:Deprecation") fun h() { constMsg() }
    @Suppress("WARNINGS") fun i() { constMsg() }
}

class J {
    fun j(t: Thread, d: java.util.Date, o: java.util.Observable?) {
        t.stop()
        d.toLocaleString()
        d.hours
        d.hours = 3
        Boolean::class.java
        java.lang.Boolean(true)
        val oo: java.util.Observable? = null
        java.net.URLEncoder.encode("x")
        java.net.URLDecoder.decode("x")
        java.lang.Character(1.toChar())
        System.getSecurityManager()
        val s = java.lang.String(byteArrayOf(), 0)
        "x".getBytes(0, 0, byteArrayOf(), 0)
    }
}
