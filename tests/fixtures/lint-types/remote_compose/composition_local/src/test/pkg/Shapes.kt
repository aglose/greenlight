package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalDensity as D

open class Base(a: Any)

interface Shape

annotation class Marker(val name: String)

fun use(vararg any: Any?) {
}

operator fun Any.get(index: Any): Any = index

@Composable
@RemoteComposable
fun Shapes(flag: Boolean, any: Any?) {
    with(LocalDensity.current) { 1.toDp() }
    println("a ${LocalDensity.current} and $D")
    (LocalDensity).current
    LocalDensity!!.current
    LocalDensity?.current
    val (first, second) = LocalDensity.current to LocalContext.current
    val lazily by lazy { LocalDensity }
    val state by remember(LocalDensity.current) { mutableStateOf(LocalContext) }
    val reference = LocalDensity::current
    val property = ::LocalDensity
    val type = LocalDensity::class
    val named = object : Base(LocalDensity) {}
    val chosen = if (flag) LocalDensity else LocalContext
    val matched = when (LocalDensity) {
        LocalContext -> LocalDensity
        is Any -> LocalContext
        else -> null
    }
    val cast = LocalDensity as Any
    val elvis = any ?: LocalDensity
    use(any = arrayOf(LocalDensity))
    use(*arrayOf(LocalDensity))
    val indexed = any!![LocalDensity]
    val receiver = LocalDensity[1]
    var assigned: Any? = null
    assigned = LocalDensity
    for (x in listOf(LocalDensity)) {
        use(x)
    }
    while (LocalDensity == any) {
        use(LocalContext)
    }
    do {
        use(LocalDensity)
    } while (LocalDensity != any)
    try {
        use(LocalDensity)
    } catch (e: IllegalStateException) {
        use(LocalContext)
    } finally {
        use(LocalDensity)
    }
    val function = fun(a: Any): Any = LocalDensity
    val function2 = fun(a: Any): Any {
        return LocalContext
    }
    label@ use(LocalDensity)
    run label@{ return@label use(LocalContext) }
    if (flag) return use(LocalDensity)
    if (LocalDensity in listOf(any)) throw IllegalStateException("$LocalContext")
    LocalDensity
    val typed: Any = LocalDensity
    @Suppress("UNUSED_EXPRESSION")
    LocalDensity
    val comparing = LocalDensity === LocalContext && LocalDensity !== any
    object : Shape {
        val inside = LocalDensity
    }
    listOf(1).forEach { (LocalDensity) }
    LocalDensity.apply { use(this) }.also { it.current }
}

@Composable
@RemoteComposable
@Marker("$LocalDensityName")
fun Annotated(@Marker(LocalDensityName) a: Any) {
}

const val LocalDensityName = "LocalDensity"

@Composable
@RemoteComposable
fun Lazily() {
    val local by lazy {
        val inner = LocalDensity
        inner
    }
    val delegated: Any by object {
        operator fun getValue(a: Any?, b: Any?): Any = LocalContext
    }
}
