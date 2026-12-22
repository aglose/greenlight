package test.pkg.real

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.ConstrainScope
import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstraintLayout
import androidx.constraintlayout.compose.ConstraintLayoutScope
import androidx.constraintlayout.compose.ConstraintSet
import androidx.constraintlayout.compose.Dimension
import androidx.constraintlayout.compose.ChainStyle
import androidx.constraintlayout.compose.MotionLayout
import androidx.constraintlayout.compose.MotionScene

private object Ids {
    const val TITLE = "title"
    val BODY = "body"
    var OTHER: String = "other"
    val computed get() = "x"
    @JvmStatic fun make(n: Int) = "m$n"
}

enum class Slot(val id: String) { A("a"), B("b") }

@Composable
fun Screen(wide: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    ConstraintLayout(modifier = modifier) {
        val (title, body, button) = createRefs()
        val guide = createGuidelineFromStart(16.dp)
        createHorizontalChain(title, body, chainStyle = ChainStyle.SpreadInside)
        createVerticalChain(title, button)
        Box(Modifier.constrainAs(title) {
            start.linkTo(parent.start, 8.dp)
            end.linkTo(body.start, margin = 8.dp)
            width = Dimension.matchParent
        })
        Column(
            modifier = Modifier
                .constrainAs(body) {
                    width = Dimension.matchParent
                    start.linkTo(guide)
                    end.linkTo(parent.end)
                },
        ) {
            Box(Modifier.constrainAs(button) {
                height = Dimension.matchParent
                top.linkTo(body.bottom, margin = 8.dp)
                if (wide) width = Dimension.matchParent
                bottom.linkTo(parent.bottom)
            })
        }
        if (wide) {
            Box(Modifier.constrainAs(createRef()) {
                centerTo(parent)
                width = Dimension.matchParent
                height = if (wide) Dimension.matchParent else Dimension.wrapContent
            })
        } else {
            Box(Modifier.constrainAs(createRef()) {
                centerHorizontallyTo(title)
                centerVerticallyTo(title)
                width = Dimension.matchParent
                height = Dimension.matchParent
            })
        }
    }
}

@Composable
fun WithSet(wide: Boolean) {
    val set = remember(wide) {
        ConstraintSet {
            val (title, body, footer) = createRefsFor(Ids.TITLE, Ids.BODY)
            val (a, b) = createRefsFor(Ids.OTHER, Ids.computed, Ids.make(1))
            val (c) = createRefsFor(Slot.A.id, Slot.B.id)
            val (d, e, f) = createRefsFor(*Slot.values().map { it.id }.toTypedArray())
            val (g, h, i) = createRefsFor(Slot.A, Slot.B)
            val (j, k, l) = createRefsFor(Slot.valueOf("A").id, Slot.B.name)
            createHorizontalChain(title, body, footer)
            if (wide) {
                constrain(title) {
                    end.linkTo(body.start, 8.dp)
                    top.linkTo(parent.top)
                }
            }
            constrain(body) {
                start.linkTo(title.end, 8.dp)
                end.linkTo(footer.start, if (wide) 8.dp else 0.dp)
                top.linkTo(parent.top)
            }
            constrain(footer) {
                start.linkTo(body.end)
                end.linkTo(parent.end, 8.dp)
            }
            constrain(a) {
                width = Dimension.matchParent
                height = Dimension.matchParent
                linkTo(title.start, body.end)
                top.linkTo(title.bottom)
                start.linkTo(title.start)
            }
        }
    }
    ConstraintLayout(set, Modifier) {
    }
    ConstraintLayout(constraintSet = ConstraintSet { val (x, y) = createRefsFor("x") }) {}
    MotionLayout(
        start = ConstraintSet {
            val (x, y) = createRefsFor("x")
            constrain(x) {
                width = Dimension.matchParent
                start.linkTo(y.end)
                alpha = 0.5f
            }
        },
        end = ConstraintSet { val (x) = createRefsFor("x", "y") },
        progress = 0f,
    ) {}
    MotionLayout(
        motionScene = MotionScene {
            val (x, y) = createRefsFor("x")
            defaultTransition(
                from = constraintSet {
                    createHorizontalChain(x, y)
                    constrain(x) { start.linkTo(parent.start, 8.dp); end.linkTo(y.start) }
                    constrain(y) {
                        // comment
                        start.linkTo(x.end, 4.dp)
                        end.linkTo(parent.end)
                    }
                },
                to = constraintSet {
                    val (p, q) = this@MotionScene.createRefsFor("x")
                },
            )
        },
        progress = 0f,
    ) {}
}

fun ConstrainScope.fill(other: ConstrainedLayoutReference) {
    width = Dimension.matchParent
    apply { height = Dimension.matchParent }
    this.width = Dimension.matchParent
    centerTo(other)
}

fun ConstraintLayoutScope.refs() {
    val (a, b, c) = createRefs()
    val list = listOf(a, b, c)
    val chain = createVerticalChain(*list.toTypedArray(), chainStyle = ChainStyle.Packed(0f))
    createHorizontalChain(a, b, c)
    constrain(a) {
        start.linkTo(parent.start, 8.dp)
        end.linkTo(b.start, 8.dp)
        width = Dimension.wrapContent
    }
    constrain(b) {
        start.linkTo(a.end, 8.dp)
        end.linkTo(c.start, 8.dp)
        width = Dimension.wrapContent
    }
    list.forEachIndexed { i, r ->
        createHorizontalChain(r, a)
        constrain(r) {
            end.linkTo(a.start, 8.dp)
            top.linkTo(list[0].bottom)
        }
    }
}

object Dsl {
    val String.ref get() = this
    fun ConstrainScope.width(d: Dimension) { width = d }
    val sets = listOf("a", "b").associateWith { id ->
        ConstraintSet {
            val (r, s) = createRefsFor(id)
            val (t, u) = createRefsFor(id.ref)
            val (v, w) = createRefsFor(id.uppercase())
            val (x, y) = createRefsFor("$id-1", id + 2, id.plus(3), id.substring(1), id.repeat(2), id.toString(), "".format())
            val (z, zz) = createRefsFor(id.length.toString(), 1.toString(), 'c'.toString(), listOf("a").joinToString(), "%s".format(1))
            constrain(r) {
                width(Dimension.matchParent)
                width = Dimension.matchParent
                centerTo(s)
                Unit
            }
        }
    }
}
