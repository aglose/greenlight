package nothing

import androidx.annotation.GuardedBy

class Dog {
    @GuardedBy("this") fun bark() = 1
}

fun <T> same(t: T): T = t

fun returned(dog: Dog) {
    if (dog != null) return
    dog.apply { bark() }.bark()
}

fun branch(dog: Dog) {
    if (dog === null) with(dog) { bark() }
    when (dog) {
        null -> dog.also { it.bark() }.bark()
    }
}

fun checked(dog: Dog) {
    check(dog == null)
    same(dog).bark()
}

fun nullable(dog: Dog?) {
    if (dog == null) return
    dog.apply { bark() }.bark()
}

fun nullableBranch(dog: Dog?) {
    if (dog == null) dog?.apply { bark() }?.bark()
}

fun assigned(dog: Dog?) {
    var d = dog
    same(d)?.bark()
    d?.apply { bark() }?.bark()
    d = null
    d?.bark()
    d?.apply { bark() }?.bark()
    d.let { it?.bark() }
}
