package test.pkg.overrides

import androidx.annotation.GuardedBy
import missing.lib.Stmt

interface Raw { suspend fun <R> o1(s: String, b: suspend (Stmt) -> R): R; fun o2(s: Stmt); fun <R> o3(b: (Stmt) -> R): R; suspend fun o4(b: suspend (Stmt) -> Int); fun o5(l: List<Stmt>); fun o6(b: Int); suspend fun <R> o7(b: suspend (Int) -> R): R; fun o8(): Stmt }
class P : Raw {
    @GuardedBy("this") override suspend fun <R> o1(s: String, b: suspend (Stmt) -> R): R = TODO()
    @GuardedBy("this") override fun o2(s: Stmt) {}
    @GuardedBy("this") override fun <R> o3(b: (Stmt) -> R): R = TODO()
    @GuardedBy("this") override suspend fun o4(b: suspend (Stmt) -> Int) {}
    @GuardedBy("this") override fun o5(l: List<Stmt>) {}
    @GuardedBy("this") override fun o6(b: Int) {}
    @GuardedBy("this") override suspend fun <R> o7(b: suspend (Int) -> R): R = TODO()
    @GuardedBy("this") override fun o8(): Stmt = TODO()
    @GuardedBy("this") suspend fun <R> a(s: String, b: suspend (Stmt) -> R): R = TODO()
    @GuardedBy("this") suspend fun <R> b(b: suspend (Stmt) -> R): R = TODO()
    @GuardedBy("this") fun <R> c(b: suspend (Stmt) -> R): R = TODO()
    @GuardedBy("this") suspend fun <R> d(b: (Stmt) -> R): R = TODO()
    @GuardedBy("this") suspend fun e(b: suspend (Stmt) -> Int): Int = TODO()
    @GuardedBy("this") suspend fun <R> f(b: suspend (Stmt) -> R) {}
    @GuardedBy("this") suspend fun <R> g(b: suspend (Stmt) -> Int, r: R) {}
    @GuardedBy("this") suspend fun <R> h(b: suspend () -> R, s: Stmt) {}
    @GuardedBy("this") fun <R> i(b: suspend () -> Stmt, s: R) {}
    @GuardedBy("this") fun <R> j(s: Stmt, r: R) {}
    @GuardedBy("this") fun <R> k(s: List<Stmt>, r: List<R>) {}
    @GuardedBy("this") fun <R> l(s: Map<Stmt, R>) {}
    @GuardedBy("this") fun <R> m(s: (Stmt, R) -> Int) {}
    @GuardedBy("this") fun <R> n(s: suspend (R) -> Stmt) {}
    @GuardedBy("this") fun <R> o(s: suspend (R) -> Int): Stmt = TODO()
    @GuardedBy("this") fun <R> p(s: (R) -> Stmt) {}
    @GuardedBy("this") fun <R> q(s: suspend Stmt.() -> R) {}
    suspend fun use(s: Stmt, l: List<Stmt>) {
        o1("") { 1 }
        o2(s)
        o3 { 1 }
        o4 { 1 }
        o5(l)
        o6(1)
        o7 { 1 }
        o8()
        a("") { 1 }
        b { 1 }
        c { 1 }
        d { 1 }
        e { 1 }
        f { 1 }
        g({ 1 }, 1)
        h({ 1 }, s)
        i({ s }, 1)
        j(s, 1)
        k(l, listOf(1))
        l(mapOf(s to 1))
        m { _, _: Int -> 1 }
        n { _: Int -> s }
        o { _: Int -> 1 }
        p { _: Int -> s }
        q { 1 }
    }
}
