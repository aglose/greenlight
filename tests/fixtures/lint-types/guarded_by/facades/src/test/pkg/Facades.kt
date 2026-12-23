package test.pkg

import androidx.annotation.GuardedBy

class Facades {
    @GuardedBy("Regex.class") private var a = 0
    @GuardedBy("Thing.class") private var b = 0
    @GuardedBy("String.class") private var c = 0
    @GuardedBy("Regex.topOfRegex") private var d = 0
    @GuardedBy("RegexKt.class") private var e = 0
    @GuardedBy("PrivAKt.class") private var f = 0
    @GuardedBy("FacadesKt.class") private var g = 0
    @GuardedBy("Alias.class") private var h = 0
    @GuardedBy("Inner.class") private var i = 0
    @GuardedBy("Facades.Inner.class") private var j = 0
    @GuardedBy("Multi.class") private var k = 0
    @GuardedBy("PC.class") private var l = 0
    @GuardedBy("Kind.class") private var m = 0
    @GuardedBy("Ann.class") private var n = 0
    class Inner
    fun u() { a; b; c; d; e; f; g; h; i; j; k; l; m; n; synchronized(Regex::class.java) { a }; synchronized(topOfRegex) { d }; synchronized(Inner::class.java) { i } }
}
typealias Alias = Facades
enum class Kind { A }
annotation class Ann
