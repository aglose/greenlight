package test.pkg

import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.ConstraintSet
import androidx.constraintlayout.compose.Dimension

// The cases the detector's comments give.
val matchParent = ConstraintSet {
    val (text, button) = createRefsFor("text", "button")
    constrain(text) {
        width = Dimension.matchParent
        start.linkTo(parent.start)
        centerTo(parent)
        centerHorizontallyTo(parent)
    }
    constrain(button) {
        width = Dimension.matchParent
        start.linkTo(parent.end)
    }
    constrain(text) {
        width = Dimension.matchParent
        start.linkTo(button.start)
    }
    constrain(text) {
        width = Dimension.matchParent
        centerHorizontallyTo(button)
    }
    constrain(text) {
        width = Dimension.matchParent
        centerTo(button)
    }
}

val chain = ConstraintSet {
    val (button, text) = createRefsFor("button", "text")
    createHorizontalChain(button, text)

    constrain(button) {
        end.linkTo(text.start, 8.dp)
        end.linkTo(text.start, goneMargin = 16.dp)
    }
}

val chainAfter = ConstraintSet {
    val (button, text) = createRefsFor("button", "text")
    createHorizontalChain(button.withChainParams(endMargin = 8.dp, endGoneMargin = 16.dp), text)

    constrain(button) {
    }
}

val chainNamed = ConstraintSet {
    val button = createRefFor("button")
    val text = createRefFor("text")
    val buttonInChain = button.withChainParams(endMargin = 8.dp)
    createVerticalChain(buttonInChain, text)
    constrain(button) {
        bottom.linkTo(text.top, 8.dp)
    }
    constrain(text) {
        top.linkTo(button.bottom, 8.dp)
    }
}
