package p

import androidx.annotation.GuardedBy

val size = 1
val weight = 2

// A private member is not inherited: in the class itself too, an instance of a subclass has none.
open class Shape {
    @GuardedBy("this") private var size = 0
    @GuardedBy("this") private var weight = 0

    fun own(other: Shape) {
        size
        other.size
        with(other) { weight }
    }

    // The subclass's `size` is protected there, and its `weight` is none: the ones of this class.
    fun outer(round: Round) {
        with(round) { size }
        round.apply { weight }
    }

    // There is no instance of this class around: the ones of the file.
    companion object {
        fun of(round: Round) {
            with(round) { size }
            round.apply { weight }
        }

        fun of(shape: Shape) {
            with(shape) { size }
            shape.apply { weight }
        }
    }

    class Nested {
        fun of(round: Round) = with(round) { size + weight }
        fun of(shape: Shape) = with(shape) { size + weight }
    }

    inner class Inner {
        fun of(round: Round) = with(round) { size + weight }
    }
}

open class Round : Shape() {
    protected val size = 3
}
