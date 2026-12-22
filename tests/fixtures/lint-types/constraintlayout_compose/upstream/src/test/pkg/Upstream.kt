package test.pkg

import androidx.constraintlayout.compose.*

fun Test() {
    val scopeApplier: ConstraintSetScope.() -> Unit = {
        val (box, text) = createRefsFor("box", "text")
        val (box1, text1, image1) = createRefsFor("box", "text")
        val (box2, text2) = createRefsFor("box", "text", "image")

        val ids = arrayOf("box", "text")
        val (box3, text3, image3) = createRefsFor(*ids)
    }
}

fun Test2() {
    val scopeApplier: MotionSceneScope.() -> Unit = {
        val (box, text) = createRefsFor("box", "text")
        val (box1, text1, image1) = createRefsFor("box", "text")
        val (box2, text2) = createRefsFor("box", "text", "image")

        val ids = arrayOf("box", "text")
        val (box3, text3, image3) = createRefsFor(*ids)
    }
}
