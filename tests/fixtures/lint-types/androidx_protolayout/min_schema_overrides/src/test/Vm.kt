package test

import android.content.Context
import android.os.Build
import android.util.AttributeSet
import android.view.View
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import test.data.*
import test.data.SchemaVersions.on200
import test.data.SchemaVersions.supports200

private const val MIN = 33
private val isNew = Build.VERSION.SDK_INT >= MIN
internal val Context.isNewer get() = Build.VERSION.SDK_INT >= 33

sealed interface State {
    data object Loading : State
    data class Ready(val items: List<Item>) : State { fun first() = draw(items) }
    class Failed(val e: Throwable) : State { init { draw(emptyList()) } }
}

@RequiresSchemaVersion(major = 1, minor = 200) fun draw(items: List<Item>, n: Int = items.size, onClick: (Item) -> Unit = {}) = n

@RequiresSchemaVersion(major = 1, minor = 200) operator fun State.plus(o: State) = this

class CustomView @JvmOverloads constructor(c: Context, a: AttributeSet? = null, s: Int = 0) : View(c, a, s) {
    private val n = draw(listOf())
    private var last: State = State.Loading
        set(value) { field = value; draw(listOf()); id = draw(listOf()) }
    init { draw(listOf()); if (isInEditMode) draw(listOf()) }
    override fun onDraw(canvas: android.graphics.Canvas) { super.onDraw(canvas); if (isNew) draw(listOf()); if (context.isNewer) draw(listOf()); if (supports200) draw(listOf()); on200 { draw(listOf()) } }
    override fun onMeasure(w: Int, h: Int) = setMeasuredDimension(draw(listOf()), draw(listOf()))
    companion object { private const val TAG = "x"; fun of(c: Context) = CustomView(c).apply { draw(listOf()) } }
}

class Vm(private val repo: ItemRepo, val state: State = State.Loading, private val on: Boolean = Build.VERSION.SDK_INT >= 33) {
    fun render(s: State) = when (s) {
        is State.Ready -> draw(s.items) { draw(listOf(it)) }
        is State.Failed -> { draw(listOf()); 0 }
        State.Loading -> if (isNew) draw(listOf()) else 0
    }
    fun early(s: State?) { val x = s ?: return; if (!isNew) return; draw(listOf()); x + x; x.plus(x) }
    fun early2(s: State?) { if (s == null || !isNew) return; draw(listOf()) }
    fun early3(s: State?) { if (s == null) return else if (!isNew) return; draw(listOf()) }
    fun loop() { for (i in 0..3) { if (!isNew) break; draw(listOf()) }; repeat(3) { if (!isNew) return@repeat; draw(listOf()) }; while (isNew) draw(listOf()) }
    fun taken() = draw(listOf()).takeIf { isNew }
    fun takenAfter() = isNew.takeIf { it }?.let { draw(listOf()) }
    fun useOn() { if (on) draw(listOf()) }
    fun anded(b: Boolean) = isNew && b && draw(listOf()) > 1
    fun ored(b: Boolean) = !isNew || b || draw(listOf()) > 1
    fun inv(b: Boolean) { val ok = isNew && b; if (ok) draw(listOf()); val no = !isNew || b; if (!no) draw(listOf()); if (no) return; draw(listOf()) }
    fun tryIt() = runCatching { draw(listOf()) }.onFailure { draw(listOf()) }.getOrElse { draw(listOf()) }
    fun nested() { if (isNew) { listOf(1).forEach { object : Runnable { override fun run() { draw(listOf()) } }.run(); Thread { draw(listOf()) } } } }
    fun local() { if (isNew) { fun f() = draw(listOf()); f(); val g = { draw(listOf()) }; class L { fun h() = draw(listOf()); val i = draw(listOf()) } } }
    val lazyD by lazy { if (isNew) draw(listOf()) else draw(listOf()) }
}
