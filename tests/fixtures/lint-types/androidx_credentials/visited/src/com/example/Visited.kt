package com.example

import android.app.Activity
import androidx.credentials.*
import kotlinx.coroutines.runBlocking

object P { lateinit var m: CredentialManager; lateinit var r: GetCredentialRequest; lateinit var a: Activity }
fun g(m: CredentialManager, r: GetCredentialRequest, a: Activity) = runBlocking { m.getCredential(a, r) }
class A1 { @JvmSynthetic val x = runBlocking { P.m.getCredential(P.a, P.r) }
    @JvmSynthetic val y = runBlocking { P.m.getCredential(P.a, P.r) } }
class A2 { @JvmSynthetic fun x() = runBlocking { P.m.getCredential(P.a, P.r) }
    @JvmSynthetic fun y() = runBlocking { P.m.getCredential(P.a, P.r) } }
class A3 { @Deprecated("x", level = DeprecationLevel.HIDDEN) val x = runBlocking { P.m.getCredential(P.a, P.r) }
    @Deprecated("x", level = DeprecationLevel.HIDDEN) val y = runBlocking { P.m.getCredential(P.a, P.r) } }
class A4 { @Deprecated("x", level = DeprecationLevel.HIDDEN) fun x() = runBlocking { P.m.getCredential(P.a, P.r) }
    @Deprecated("x", level = DeprecationLevel.HIDDEN) fun y() = runBlocking { P.m.getCredential(P.a, P.r) } }
class A5 @JvmSynthetic constructor(val x: Any = runBlocking { P.m.getCredential(P.a, P.r) },
    val y: Any = runBlocking { P.m.getCredential(P.a, P.r) }) {
    init { runBlocking { P.m.getCredential(P.a, P.r) } }
    init { runBlocking { P.m.getCredential(P.a, P.r) } } }
class A6 { @get:JvmSynthetic val x get() = runBlocking { P.m.getCredential(P.a, P.r) }
    val y @JvmSynthetic get() = runBlocking { P.m.getCredential(P.a, P.r) }
    val z @JvmSynthetic get() = runBlocking { P.m.getCredential(P.a, P.r) } }
class A7 { @JvmSynthetic constructor() { runBlocking { P.m.getCredential(P.a, P.r) } }
    @JvmSynthetic constructor(a: Int) { runBlocking { P.m.getCredential(P.a, P.r) } } }
@JvmInline value class A8(val i: Int) {
    init { runBlocking { P.m.getCredential(P.a, P.r) } }
    constructor(s: String) : this(1) { runBlocking { P.m.getCredential(P.a, P.r) } }
    val x get() = runBlocking { P.m.getCredential(P.a, P.r) }
    fun y() = runBlocking { P.m.getCredential(P.a, P.r) }
    fun z() = runBlocking { P.m.getCredential(P.a, P.r) } }
enum class A9 { X { init { runBlocking { P.m.getCredential(P.a, P.r) } }
    val y = runBlocking { P.m.getCredential(P.a, P.r) }
    val z = runBlocking { P.m.getCredential(P.a, P.r) }
    inner class Q { fun z() = runBlocking { P.m.getCredential(P.a, P.r) } }
    fun w() = runBlocking { P.m.getCredential(P.a, P.r) } } }
annotation class An(val x: String = "") { class N { fun y() = runBlocking { P.m.getCredential(P.a, P.r) } } }
interface If { fun y() = runBlocking { P.m.getCredential(P.a, P.r) }; val x get() = runBlocking { P.m.getCredential(P.a, P.r) }; private fun z() = runBlocking { P.m.getCredential(P.a, P.r) } }
@JvmSynthetic fun top() = runBlocking { P.m.getCredential(P.a, P.r) }
@JvmSynthetic val topv = runBlocking { P.m.getCredential(P.a, P.r) }
val topd by lazy { runBlocking { P.m.getCredential(P.a, P.r) } }
@JvmName("q") fun topn() = runBlocking { P.m.getCredential(P.a, P.r) }
@JvmSynthetic internal inline fun <reified T> topi() = runBlocking { P.m.getCredential(P.a, P.r) }
inline fun <reified T> topj() = runBlocking { P.m.getCredential(P.a, P.r) }
class B0 : Runnable by Runnable({ runBlocking { P.m.getCredential(P.a, P.r) } })
open class B1(x: Any)
class B2 : B1(runBlocking { P.m.getCredential(P.a, P.r) })
class B3 : B1 { constructor() : super(runBlocking { P.m.getCredential(P.a, P.r) }) }
object B4 { init { runBlocking { P.m.getCredential(P.a, P.r) } }; val y = runBlocking { P.m.getCredential(P.a, P.r) }; const val z = 1 }
data class B5(val x: Any = runBlocking { P.m.getCredential(P.a, P.r) })
enum class B6(val a: Any) { X(runBlocking { P.m.getCredential(P.a, P.r) }), Y(runBlocking { P.m.getCredential(P.a, P.r) }) }
