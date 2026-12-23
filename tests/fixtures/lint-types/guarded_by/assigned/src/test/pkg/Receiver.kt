package receiver

import androidx.annotation.GuardedBy

open class Dog {
    @GuardedBy("this") open fun bark() = 1
    @GuardedBy("this") fun feed(food: Any) = 1

    fun subject() {
        when (val dog = this) {
            is Puppy -> {
                feed(1)
                dog.feed(1)
                this.takeIf { it.feed(1); true }?.feed(1)
                apply { feed(1) }.feed(1)
                let { it.feed(1) }
            }
        }
    }

    fun variable() {
        val dog = this
        if (dog is Puppy) {
            this.also { it.feed(1) }.feed(1)
            apply { bark() }.bark()
        }
    }

    fun plain() {
        this.also { it.feed(1) }.feed(1)
        apply { bark() }.bark()
    }
}

class Puppy : Dog() {
    override fun bark() = 1
    fun feed(times: Int) = 1
}

fun <T> same(t: T): T = t

fun Dog.extension() {
    when (val dog = this) {
        is Puppy -> {
            this.takeIf { it.feed(1); true }?.feed(1)
            same(this).bark()
        }
    }
}
