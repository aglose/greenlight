package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion

@JvmInline
value class Id(val n: Int)

typealias AliasId = Id

open class Sup(n: Int)

interface HasF {
    fun f(): Int
}

class S1 {
    companion object : HasF {
        @JvmStatic override fun f() = need()
        @JvmStatic private fun p() = need()
        @JvmStatic internal fun i() = need()
        @JvmStatic suspend fun s() = need()
        @JvmStatic fun Int.e() = need()
        @JvmStatic fun id(id: Id) = need()
        @JvmStatic inline fun <reified T> r(t: T) = need()
        @JvmStatic protected fun q() = need()
        @JvmStatic fun nested() { listOf(1).forEach { need() }; val o = object : Runnable { val z = need(); override fun run() { need() } }; fun l() = need() }
        @get:JvmStatic val a: Int get() = need()
        val b: Int @JvmStatic get() = need()
        @JvmStatic private val c: Int get() = need()
        @JvmStatic var d = need()
            private set(value) { field = need() }
        @set:JvmStatic var e = need()
            get() = need()
            set(value) { field = need() }
        @JvmStatic val l by lazy { need() }
        @JvmStatic @RequiresSchemaVersion(major = 1, minor = 200) fun covered() = need()
        @JvmStatic @RequiresSchemaVersion(major = 1, minor = 200) fun own() = 1
        class In { fun f() = need() }
    }

    fun use() { own(); Companion.own(); S1.own() }
}

enum class S2 { A; companion object Named { @JvmStatic fun f() = need() } }

object S3 { @JvmStatic fun f() = need(); object In { @JvmStatic fun f() = need() } }

interface S4 { companion object { @JvmStatic fun f() = need() } }

class T1(val id: Id = Id(1)) : Sup(need()) { init { need() } }

class T2(val id: AliasId? = null) : Sup(need()) { init { need() } }

class T3(val id: List<Id> = listOf()) : Sup(need()) { init { need() } }

class T4(val id: UInt = 1u, val n: Int = need()) : Sup(need()) { init { need() } }

class T5(val id: kotlin.time.Duration = kotlin.time.Duration.ZERO) : Sup(need()) { init { need() } }

class T6<T : Id>(val id: T? = null) : Sup(need()) { init { need() } }

class T7(val f: (Id) -> Unit = {}) : Sup(need()) { init { need() } }

class T8 internal constructor(val f: Int = 1) : Sup(need()) { init { need() } }

class T9 protected constructor(val f: Int = 1) : Sup(need()) { init { need() } }

class T10(vararg val f: Int) : Sup(need()) { init { need() } }

class T11(val f: Int = 1) : Sup(need()) { constructor() : this(need()); init { need() } }

class T12 @JvmOverloads constructor(val f: Int = 1) : Sup(need()) { init { need() } }

data class T13(val f: Int = 1) : Sup(need()) { init { need() } }

class T14 { inner class T(val f: Int = 1) : Sup(need()) { init { need() } } }
