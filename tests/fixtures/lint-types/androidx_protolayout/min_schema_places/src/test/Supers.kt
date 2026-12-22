package test

import android.os.Build.VERSION.SDK_INT
import androidx.wear.protolayout.expression.RequiresSchemaVersion

open class Base @RequiresSchemaVersion(major = 1, minor = 200) constructor(n: Int) {
    @RequiresSchemaVersion(major = 1, minor = 300)
    constructor(a: Int, b: Int) : this(a)
}

class PlainSuper : Base(1)

class TwoSuper : Base(1, 2)

class TwinOfBase(val n: Int = 1) : Base(n)

class CoveredSuper @RequiresSchemaVersion(major = 1, minor = 200) constructor() : Base(1)

class CoveredTwin @RequiresSchemaVersion(major = 1, minor = 200) constructor(val n: Int = 1) : Base(n)

class LowTwin @RequiresSchemaVersion(major = 1, minor = 101) constructor(val n: Int = 1) : Base(n)

class Secondaries : Base {
    constructor() : super(1, 2)

    constructor(n: Int) : super(n)

    @RequiresSchemaVersion(major = 1, minor = 300)
    constructor(s: String) : super(1, 2)

    constructor(l: Long) : this(1)
}

open class ThisCalls(val s: String) {
    @RequiresSchemaVersion(major = 1, minor = 200)
    constructor(n: Int, m: Int) : this("a")

    constructor(n: Int) : this(n, n)

    @RequiresSchemaVersion(major = 1, minor = 200)
    constructor(n: Int, m: Long) : this(n, 1)
}

@RequiresSchemaVersion(major = 1, minor = 300)
fun annotatedSupers() {
    val a = object : Base(1) {}
    class Local : Base(1)
    class LocalSecondary : Base {
        constructor() : super(1)
    }
}

fun plainSupers() {
    val a = object : Base(1) {}
    class Local : Base(1)
    if (SDK_INT >= 33) {
        val b = object : Base(1) {}
        class Inner : Base(1)
        class InnerSecondary : Base {
            constructor() : super(1)
        }
    }
}

@RequiresSchemaVersion(major = 1, minor = 200)
val annotatedLiteral = object : Base(1) {}

object SingleOfBase : Base(1)

class WithCompanion {
    companion object : Base(1)
}

typealias Aliased = Base

class ViaAlias : Aliased(1)

abstract class AbstractBase @RequiresSchemaVersion(major = 1, minor = 200) constructor()

class OfAbstract : AbstractBase()

enum class Mode @RequiresSchemaVersion(major = 1, minor = 200) constructor(val n: Int) {
    ONE(1),
    TWO(2) {
        override fun f() = 3
    };

    open fun f() = n
}

class GenericBase<T> : Base(1)

open class Generic<T> @RequiresSchemaVersion(major = 1, minor = 200) constructor(val t: T)

class OfGeneric : Generic<Int>(1)

private class PrivateTwin(val n: Int = 1) : Base(n)

inline fun inlined(f: () -> Int) = f()

class LambdaInSuper : Base(inlined { two() })
