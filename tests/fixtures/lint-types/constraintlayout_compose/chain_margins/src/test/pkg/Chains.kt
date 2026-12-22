package test.pkg

import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.ChainStyle
import androidx.constraintlayout.compose.ConstrainedLayoutReference
import androidx.constraintlayout.compose.ConstraintLayoutBaseScope
import androidx.constraintlayout.compose.ConstraintLayoutScope
import androidx.constraintlayout.compose.ConstraintSet
import androidx.constraintlayout.compose.ConstraintSetScope
import androidx.constraintlayout.compose.LayoutReference
import androidx.constraintlayout.compose.MotionScene

fun ConstraintSetScope.margins(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, c: ConstrainedLayoutReference, margin: Dp) {
    run {
        createHorizontalChain(a, b, c)
        constrain(a) {
            start.linkTo(parent.start, 8.dp)
            end.linkTo(b.start, 8.dp)
        }
        constrain(b) {
            start.linkTo(a.end, 8.dp)
            end.linkTo(c.start, 8.dp)
        }
        constrain(c) {
            start.linkTo(b.end, 8.dp)
            end.linkTo(parent.end, 8.dp)
        }
        Unit
    }
    run {
        createHorizontalChain(a, b, c)
        constrain(a) {
            start.linkTo(parent.start)
            end.linkTo(b.start)
            Unit
        }
        constrain(b) {
            start.linkTo(a.end)
            end.linkTo(c.start, margin)
            Unit
        }
        constrain(c) {
            start.linkTo(b.end, goneMargin = margin)
            end.linkTo(parent.end)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            start.linkTo(b.end, 8.dp)
            Unit
        }
        constrain(b) {
            end.linkTo(b.end, 8.dp)
            start.linkTo(b.end, 8.dp)
            start.linkTo(a.start, 8.dp)
            end.linkTo(a.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(parent.end, 8.dp)
            Unit
        }
        constrain(b) {
            start.linkTo(parent.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            absoluteRight.linkTo(b.absoluteLeft, 8.dp)
            Unit
        }
        constrain(b) {
            absoluteLeft.linkTo(a.absoluteRight, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            absoluteRight.linkTo(b.start, 8.dp)
            top.linkTo(b.bottom, 8.dp)
            bottom.linkTo(b.top, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createVerticalChain(a, b)
        constrain(a) {
            top.linkTo(parent.top, 8.dp)
            Unit
        }
        constrain(b) {
            top.linkTo(a.bottom, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createVerticalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            baseline.linkTo(b.baseline, 8.dp)
            Unit
        }
        constrain(b) {
            bottom.linkTo(parent.bottom, 8.dp, 4.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(anchor = b.start, margin = 8.dp)
            Unit
        }
        constrain(b) {
            start.linkTo(margin = 8.dp, anchor = a.end)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            this.end.linkTo(b.start, 8.dp)
            end.linkTo((b.start), 8.dp)
            end.linkTo(b .start, 8.dp)
            (end).linkTo(b.start, 8.dp)
            (end.linkTo(b.start, 8.dp))
            label@ end.linkTo(b.start, 8.dp)
            if (margin > 1.dp) end.linkTo(b.start, 8.dp)
            val linked = end.linkTo(b.start, 8.dp)
            run { end.linkTo(b.start, 8.dp) }
            Unit
        }
        constrain(b) {
            @Suppress("X") start.linkTo(a.end, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end?.linkTo(b.start, 8.dp)
            Unit
        }
        constrain(b) {
            start
                .linkTo(a.end, 8.dp)
            Unit
        }
        Unit
    }
}

fun ConstraintSetScope.elements(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, c: ConstrainedLayoutReference, refs: Array<LayoutReference>, abstract: LayoutReference, any: Any) {
    run {
        createHorizontalChain(a, b, chainStyle = ChainStyle.Packed)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(chainStyle = ChainStyle.Packed, elements = arrayOf(a, b))
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, *refs, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, (b))
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, (b))
        constrain(a) {
            end.linkTo(parent.end, 8.dp)
            Unit
        }
        constrain(b) {
            end.linkTo(parent.end, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, createRefFor("b"), c)
        constrain(a) {
            end.linkTo(c.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, abstract, c)
        constrain(a) {
            end.linkTo(c.start, 8.dp)
            Unit
        }
        constrain(c) {
            end.linkTo(parent.end, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, any as ConstrainedLayoutReference, c)
        constrain(a) {
            end.linkTo(c.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        if (any is ConstrainedLayoutReference) {
            createHorizontalChain(a, any)
            constrain(a) {
                end.linkTo(any.start, 8.dp)
                Unit
            }
            Unit
        }
    }
    run {
        val vertical = createVerticalChain(b, c)
        createHorizontalChain(a, vertical, c)
        constrain(a) {
            end.linkTo(c.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a)
        constrain(a) {
            start.linkTo(parent.start, 8.dp)
            Unit
        }
        createHorizontalChain()
        Unit
    }
    run {
        createHorizontalChain(a, b)
        createHorizontalChain(b, a)
        createVerticalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            bottom.linkTo(b.top, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b, a)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
}

fun ConstraintSetScope.params(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, c: ConstrainedLayoutReference) {
    run {
        createHorizontalChain(a.withChainParams(8.dp), b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        constrain(b) {
            start.linkTo(a.end, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a.withHorizontalChainParams(8.dp), b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        constrain(b) {
            start.linkTo(a.end, 8.dp)
            Unit
        }
        Unit
    }
    run {
        a.withChainParams(8.dp)
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        constrain(b) {
            start.linkTo(a.end, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        a.withChainParams(8.dp)
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        a.withHorizontalChainParams(8.dp)
        Unit
    }
    run {
        val other = a.withChainParams(8.dp)
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        if (a == b) {
            a.withChainParams(8.dp)
        }
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        this@params.apply { a.withChainParams(8.dp) }
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        c.apply { a.withChainParams(8.dp) }
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        apply { a.withChainParams(8.dp) }
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        a.withChainParams(8.dp).hashCode()
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        (a).withChainParams(8.dp)
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        fun later() = a.withChainParams(8.dp)
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        val text = "${a.withChainParams(8.dp)}"
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        val name = object {
            val text = a.withChainParams(8.dp)
        }
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    a.withChainParams(8.dp)
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        if (a == b) {
            val a: LayoutReference = c
            a.withChainParams(8.dp)
        }
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
}

fun ConstraintSetScope.blocks(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference, condition: Boolean, body: androidx.constraintlayout.compose.ConstrainScope.() -> Unit) {
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
    }
    run {
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        createHorizontalChain(a, b)
    }
    run {
        val chain = createHorizontalChain(a, b)
        val scope = constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        val chain = createHorizontalChain(a, b)
        constrain(chain) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        constrain(a, b) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        if (condition) {
            createHorizontalChain(a, b)
        }
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        if (condition) createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        when {
            condition -> {
                createHorizontalChain(a, b)
            }
        }
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        if (condition) {
            constrain(a) {
                end.linkTo(b.start, 8.dp)
                Unit
            }
        }
        this@blocks.constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        this@blocks.createHorizontalChain(a, b)
        constrain(a, body)
        constrain(a, constrainBlock = {
            end.linkTo(b.start, 8.dp)
            Unit
        })
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(constrainBlock = {
            end.linkTo(b.start, 8.dp)
            Unit
        }, ref = a)
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a, fun androidx.constraintlayout.compose.ConstrainScope.() {
            end.linkTo(b.start, 8.dp)
        })
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain((a)) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) label@{
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        label@ constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        @Suppress("X") constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            end.linkTo(b.start, 8.dp)
            Unit
        }.width
        Unit
    }
    run {
        createHorizontalChain(a, b)
        constrain(a) {
            return@constrain
            end.linkTo(b.start, 8.dp)
        }
        constrain(b) {
            start.linkTo(a.end, 8.dp)
        }
        Unit
    }
}

fun ConstraintSetScope.body(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    createHorizontalChain(a, b)
    constrain(a) {
        end.linkTo(b.start, 8.dp)
        width = androidx.constraintlayout.compose.Dimension.wrapContent
    }
}

fun ConstraintSetScope.expression(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) = createHorizontalChain(a, b)

val set = ConstraintSet {
    val (button, text, image) = createRefsFor("button", "text", "image")
    createVerticalChain(button, text, image, chainStyle = ChainStyle.Spread)
    constrain(button) {
        top.linkTo(parent.top, 16.dp)
        bottom.linkTo(text.top, 16.dp)
        start.linkTo(parent.start)
        end.linkTo(parent.end)
    }
    constrain(text) {
        top.linkTo(button.bottom)
        bottom.linkTo(image.top, margin = 16.dp)
        start.linkTo(parent.start)
    }
    constrain(image) {
        bottom.linkTo(parent.bottom, 16.dp)
        start.linkTo(parent.start)
    }
}

val scene = MotionScene {
    val (button, text) = createRefsFor("button", "text")
    val start = constraintSet {
        createHorizontalChain(button, text)
        constrain(button) {
            start.linkTo(parent.start, 16.dp)
            top.linkTo(parent.top)
        }
        constrain(text) {
            end.linkTo(parent.end, 16.dp)
            top.linkTo(parent.top)
        }
    }
    val end = constraintSet(extendConstraintSet = start) {
        createHorizontalChain(text, button)
        constrain(button) {
            start.linkTo(parent.start, 16.dp)
            end.linkTo(parent.end, 16.dp)
        }
        constrain(text) {
            start.linkTo(parent.start, 16.dp)
        }
    }
    defaultTransition(from = start, to = end) {}
}

fun ConstraintLayoutScope.inline(modifier: Modifier) {
    val (button, text) = createRefs()
    val single = createRef()
    createHorizontalChain(button, text, single)
    modifier.constrainAs(button) {
        end.linkTo(text.start, 8.dp)
        width = androidx.constraintlayout.compose.Dimension.wrapContent
    }
    constrain(text) {
        start.linkTo(button.end, 8.dp)
        top.linkTo(parent.top)
    }
    constrain(single) {
        start.linkTo(text.end, 8.dp)
        top.linkTo(parent.top)
    }
}

@Suppress("IncorrectChainMarginsUsage")
fun ConstraintSetScope.suppressed(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    createHorizontalChain(a, b)
    constrain(a) {
        end.linkTo(b.start, 8.dp)
        top.linkTo(parent.top)
    }
}

fun ConstraintSetScope.suppressedStatement(a: ConstrainedLayoutReference, b: ConstrainedLayoutReference) {
    @Suppress("IncorrectChainMarginsUsage")
    createHorizontalChain(a, b)
    //noinspection IncorrectChainMarginsUsage
    createHorizontalChain(a, b)
    constrain(a) {
        end.linkTo(b.start, 8.dp)
        top.linkTo(parent.top)
    }
}
