package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocal
import androidx.compose.ui.platform.LocalContext as C
import androidx.compose.ui.platform.LocalDensity as D

open class Sup(a: Any) {
    open fun f(a: Any): Any = a

    @Composable
    @RemoteComposable
    open fun Content(a: Any) {
    }
}

operator fun Any.set(index: Any, value: Any) {
}

operator fun Any.unaryMinus(): Any = this

operator fun Any.contains(value: Any): Boolean = true

operator fun Any.rangeTo(value: Any): List<Any> = listOf()

operator fun CompositionLocal<*>.invoke(value: Any): Any = value

operator fun Any.component1(): Any = this

operator fun Any.component2(): Any = this

class Sub : Sup(1) {
    @Composable
    @RemoteComposable
    override fun Content(a: Any) {
        super.Content(D)
        super.f(C)
        this.f(D)
        Sup(C)
    }
}

@Composable
@RemoteComposable
fun MoreShapes(any: Any, map: MutableMap<Any, Any>) {
    when (val d = D) {
        in C -> 1
        !is String, D -> 2
    }
    when {
        D == any -> C
        any in D -> 1
        else -> D
    }
    val whenBlock = when (any) {
        1 -> {
            use(D)
            C
        }
        else -> return
    }
    for ((a, b) in listOf(D to C)) {
        use(a, b)
    }
    for (x in D..C) use(x)
    map[D] = C
    var list = listOf<Any>()
    list += D
    -D
    label@ D
    D.provides(C as Nothing)
    D(C)
    use(D, a = C)
    val (first, second) = D
    listOf(D).forEach { (a, b) -> use(a, b, C) }
    if (any !in C) D else if (D == any) C
    val x = if (any == 1) {
        D
    } else {
        C
    }
    val raw = """
        ${D.current}
        $C
    """
    throw IllegalArgumentException("a" + D + C)
}

fun use(b: Any, a: Any) {
}

@Composable
@RemoteComposable
fun Lambdas(any: Any) {
    val handler: (Any) -> Any = { D }
    val plain = { a: Any, b: Any -> C }
    val returned = run { D }
    any.let { it == C }
    handler(D)
    handler.invoke(C)
    val labeled = lambda@{ D }
    val composable = @Composable { C }
    Runnable { use(D) }
    val nested = { { { C } } }
    val getter = object {
        val a get() = D
        operator fun invoke() = C
    }
    fun one() = D
    fun two(): Any {
        fun three(a: Any = C) = D
        return C
    }
    return use(D, C)
}

@Composable
@RemoteComposable
fun <T : CompositionLocal<*>> Conditions(a: Any?, b: T): Any {
    a ?: return D
    a ?: throw IllegalStateException(C.toString())
    val c = a as? CompositionLocal<*> ?: D
    val d = (D ?: C) ?: C
    val e = try { D } catch (e: Exception) { C } finally { D }
    if (D is Any && C !is Any) return C
    return if (a == null) D else C
}
