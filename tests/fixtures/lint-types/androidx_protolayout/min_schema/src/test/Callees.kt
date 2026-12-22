package test

import androidx.wear.protolayout.expression.DynamicBuilders.DynamicInt32
import androidx.wear.protolayout.expression.RequiresSchemaVersion

const val MAJOR = 1
const val MINOR = 400
const val HUNDRED = 100

interface Feature {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun one()

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun two() {}

    fun three()
}

open class FeatureImpl : Feature {
    override fun one() {}

    @RequiresSchemaVersion(major = 1, minor = 300)
    override fun two() {}

    @RequiresSchemaVersion(major = 1, minor = 300)
    override fun three() {}
}

class FeatureChild : FeatureImpl() {
    override fun two() {}

    override fun three() {}
}

class Made @RequiresSchemaVersion(major = 1, minor = 200) constructor(val n: Int) {
    constructor() : this(3)

    @RequiresSchemaVersion(major = 1, minor = 300)
    constructor(s: String) : this(s.length)
}

class MadeChild : Feature by FeatureImpl() {
    val made = Made(3)
}

open class Opened @RequiresSchemaVersion(major = 1, minor = 200) constructor()

class OpenedChild : Opened()

class OpenedChild2 : Opened {
    constructor() : super()
}

val anonymous = object : Opened() {}

@RequiresSchemaVersion(major = 1, minor = 200)
class ClassOnly {
    fun member() {}
}

@RequiresSchemaVersion(major = 1, minor = 100)
fun hundred() {}

@RequiresSchemaVersion(major = 1, minor = 101)
fun hundredOne() {}

@RequiresSchemaVersion(major = 2, minor = 0)
fun two() {}

@RequiresSchemaVersion(major = 2, minor = 250)
fun twoTwoFifty() {}

@RequiresSchemaVersion(major = 1, minor = 700)
fun seven() {}

@RequiresSchemaVersion(major = MAJOR, minor = MINOR)
fun constants() {}

@RequiresSchemaVersion(major = MAJOR, minor = HUNDRED * 3)
fun folded() {}

@RequiresSchemaVersion(major = MAJOR, minor = HUNDRED + HUNDRED)
fun summed() {}

@androidx.wear.protolayout.expression.RequiresSchemaVersion(major = 1, minor = 0x12C)
fun qualified() {}

@RequiresSchemaVersion(major = 1, minor = 2_00)
fun underscored() {}

@RequiresSchemaVersion(minor = 200, major = 1)
fun swapped() {}

@RequiresSchemaVersion(major = 1, minor = 200)
fun String.extension() {}

@RequiresSchemaVersion(major = 1, minor = 200)
operator fun Made.invoke() {}

@RequiresSchemaVersion(major = 1, minor = 200)
operator fun Made.plus(o: Made) = o

@RequiresSchemaVersion(major = 1, minor = 200)
infix fun Made.join(o: Made) = o

@RequiresSchemaVersion(major = 1, minor = 200)
operator fun Made.get(i: Int) = i

@RequiresSchemaVersion(major = 1, minor = 200)
fun takesLambda(f: () -> Unit) = f()

@RequiresSchemaVersion(major = 1, minor = 200)
inline fun <T> generic(t: T, f: (T) -> Unit) = f(t)

@RequiresSchemaVersion(major = 1, minor = 200)
fun defaults(a: Int = 1, b: Int = 2) = a + b

@get:RequiresSchemaVersion(major = 1, minor = 200)
val getter: Int
    get() = 3

val getterAnnotated: () -> Unit
    @RequiresSchemaVersion(major = 1, minor = 200)
    get() = {}

fun calls(f: Feature, impl: FeatureImpl, child: FeatureChild, made: Made) {
    f.one()
    f.two()
    f.three()
    impl.one()
    impl.two()
    impl.three()
    child.one()
    child.two()
    child.three()
    Made(3)
    Made()
    Made("a")
    Opened()
    OpenedChild()
    ClassOnly().member()
    hundred()
    hundredOne()
    two()
    twoTwoFifty()
    seven()
    constants()
    folded()
    summed()
    qualified()
    underscored()
    swapped()
    "a".extension()
    made()
    made + made
    made join made
    made.join(made)
    made[3]
    takesLambda { hundredOne() }
    generic(3) { summed() }
    defaults()
    defaults(b = 3)
    getter
    getterAnnotated
    getterAnnotated()
    val ref = ::hundredOne
    ref()
    listOf(1).forEach { hundredOne() }
    test.hundredOne()
    "${defaults()}"
    f?.one()
    (hundredOne())
    hundredOne().toString().length
}

@RequiresSchemaVersion(major = 1, minor = 200)
fun DynamicInt32.mine(): DynamicInt32 = this

fun receiver(a: DynamicInt32) = a.mine().mine().toString()
