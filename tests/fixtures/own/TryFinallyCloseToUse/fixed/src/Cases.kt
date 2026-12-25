package p

import java.io.Closeable

fun positive(c: Closeable) {
    c.use {
        println(c)
    }
}

fun negativeWithCatch(c: Closeable) {
    try {
        println(c)
    } catch (_: Exception) {
        println("err")
    } finally {
        c.close()
    }
}

fun negativeLoopBreak(c: Closeable, xs: List<Int>) {
    for (x in xs) {
        try {
            if (x == 0) break
        } finally {
            c.close()
        }
    }
}
