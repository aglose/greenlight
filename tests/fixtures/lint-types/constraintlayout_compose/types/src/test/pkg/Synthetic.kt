package test.pkg.synthetic

import android.app.Activity
import android.content.Context
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*

// Kotlin's synthetic property of a Java getter comes before a property of a receiver further out.
abstract class Titled(c: Context) : TextView(c) {
    override fun getText(): CharSequence = "a"
    fun getHint2(): String = "a"
}
interface Named { fun getWidth(): Dimension }
class KotlinGetter { fun getWidth(): Dimension = TODO() }
val width: Dimension = Dimension.wrapContent
val String.width: Dimension get() = Dimension.wrapContent

fun ConstrainScope.receivers(view: View, text: TextView, titled: Titled, params: ViewGroup.LayoutParams, own: KotlinGetter, named: Named, r: ConstrainedLayoutReference, thread: Thread) {
    with(view) { width == Dimension.matchParent; centerTo(r); Unit }
    view.run { height == Dimension.matchParent; centerTo(r); Unit }
    text.apply { width = Dimension.matchParent; centerTo(r); Unit }
    titled.apply { height = Dimension.matchParent; centerTo(r); Unit }
    params.apply { width == Dimension.matchParent; centerTo(r); Unit }
    own.apply { width == Dimension.matchParent; centerTo(r); Unit }
    named.apply { width == Dimension.matchParent; centerTo(r); Unit }
    thread.apply { width == Dimension.matchParent; centerTo(r); Unit }
    "a".apply { width == Dimension.matchParent; centerTo(r); Unit }
    view.let { width == Dimension.matchParent; centerTo(r); Unit }
    view.apply { this@receivers.apply { width = Dimension.matchParent; centerTo(r); Unit } }
    view.apply { run { width == Dimension.matchParent; centerTo(r); Unit } }
    val o = object : View(view.context) {
        fun f() { width == Dimension.matchParent; centerTo(r) }
        val g = run { height == Dimension.matchParent; centerTo(r); 1 }
        override fun onAttachedToWindow() { height == Dimension.matchParent; centerTo(r) }
    }
    val p = object : Named { override fun getWidth(): Dimension = TODO()
        fun f() { width == Dimension.matchParent; centerTo(r) } }
    class Local(c: Context) : TextView(c) { init { width == Dimension.matchParent; centerTo(r) } }
    class Local2(c: Context) : Titled(c) { fun f() { width == Dimension.matchParent; centerTo(r) } }
}

class Screen(c: Context, val scope: ConstraintSetScope) {
    val name = "a"; val id = "b"; val text = "c"; val tag = "d"; val title = "e"; val priority = "f"; val a: ConstrainedLayoutReference = TODO(); val action: ConstrainedLayoutReference = TODO(); val data: ConstrainedLayoutReference = TODO()
    fun refs(view: View, t: TextView, thread: Thread, activity: Activity, titled: Titled) {
        with(view) { val (x, y) = scope.createRefsFor(id) }
        with(view) { val (x, y) = scope.createRefsFor(tag) }
        with(view) { val (x, y) = scope.createRefsFor(name) }
        with(view) { val (x, y) = scope.createRefsFor(this@Screen.id) }
        t.run { val (x, y) = scope.createRefsFor(text) }
        titled.run { val (x, y) = scope.createRefsFor(text) }
        thread.run { val (x, y) = scope.createRefsFor(name) }
        thread.run { val (x, y) = scope.createRefsFor(priority) }
        activity.run { val (x, y) = scope.createRefsFor(title) }
        activity.apply { val (x, y) = scope.createRefsFor("$title", title.toString()) ; val (z) = scope.createRefsFor("$title", title.toString()) }
        java.io.File("a").run { val (x, y) = scope.createRefsFor(name) }
        Exception().run { val (x, y) = scope.createRefsFor(message!!) }
        with(scope) { val (x, y) = createRefsFor(id) }
        with(scope) { with(view) { val (x, y) = createRefsFor(id) } }
        with(scope) { with(view) { val (x, y) = createRefsFor(name) } }
    }
    fun chains(i: android.content.Intent) {
        with(scope) {
            i.run { createHorizontalChain(action, a); constrain(action) { end.linkTo(a.start, 8.dp); Unit }; constrain(a) { start.linkTo(action.end, 8.dp); Unit }; Unit }
            createHorizontalChain(action, a); constrain(action) { end.linkTo(a.start, 8.dp); Unit }; constrain(a) { start.linkTo(action.end, 8.dp); Unit }
            i.run { createHorizontalChain(data, a); constrain(a) { start.linkTo(data.end, 8.dp); Unit }; Unit }
            i.run { createHorizontalChain(a, a); constrain(a) { start.linkTo(parent.start, 8.dp); Unit }; Unit }
        }
    }
}
