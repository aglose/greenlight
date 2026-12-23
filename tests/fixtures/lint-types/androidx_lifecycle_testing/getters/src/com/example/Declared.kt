package com.example

import kotlin.time.Duration

// The getter of a property whose declared type is a value class has a name lint does not find, so
// the property is its field; not where the type is inferred.
@JvmInline
value class Id(val i: Int) { companion object { val NONE = Id(0); val TYPED: Id = Id(0) } }
typealias Span = Duration

class Declared {
    val duration: Duration = Duration.ZERO
    val inferred = Duration.ZERO
    val aliased: Span = Duration.ZERO
    val unsigned: UInt = 1u
    val result: Result<Int>? = null
    val id: Id? = null
    val lazily: Duration by lazy { Duration.ZERO }
    val computed: Duration get() = Duration.ZERO
    val list: List<Duration> = listOf()
    val int: Int = 1
    @get:JvmName("other") val named: Int = 1
    @get:Deprecated("", level = DeprecationLevel.HIDDEN) val hidden: Int = 1
}

class Generic<T : Any>(first: T) { val value: T = first }

abstract class Base { abstract val open: Duration; open val with: Duration = Duration.ZERO }
class Derived : Base() { override val open: Duration = Duration.ZERO }

object Single { val typed: Duration = Duration.ZERO; val int: Int = 1 }
class WithCompanion { companion object { val typed: Duration = Duration.ZERO; val lazily: Duration by lazy { Duration.ZERO } } }

val topLevel: Duration = Duration.ZERO
