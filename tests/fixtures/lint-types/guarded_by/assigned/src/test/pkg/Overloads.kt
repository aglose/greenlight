package over

import androidx.annotation.GuardedBy
import kotlin.contracts.ExperimentalContracts
import kotlin.contracts.contract

open class Dog {
    @GuardedBy("this") fun feed(food: Any) = 1
    @GuardedBy("this") open fun bark() = 1
    @GuardedBy("this") fun sleep() = 1
}

class Puppy : Dog() {
    fun feed(times: Int) = 1
    override fun bark() = 1
}

@OptIn(ExperimentalContracts::class)
fun isPuppy(dog: Any?): Boolean {
    contract { returns(true) implies (dog is Puppy) }
    return dog is Puppy
}

@OptIn(ExperimentalContracts::class)
fun mustBePuppy(dog: Any?) {
    contract { returns() implies (dog is Puppy) }
}

fun overload(dog: Dog) {
    if (isPuppy(dog)) dog.feed(1) else dog.sleep()
    dog.sleep()
}

fun nullable(dog: Dog?) {
    var it: Dog? = dog
    mustBePuppy(it)
    it!!.bark()
    it::bark
    it.sleep()
}

fun plain(dog: Dog) {
    dog.feed(1)
    dog.bark()
    dog::bark
}

data class Tag(val id: Int) {
    @GuardedBy("this") fun component1(of: String) = 1
    @GuardedBy("this") fun copy(of: String) = 1
    @GuardedBy("this") fun other(of: String) = 1
}

fun generated(tag: Tag) {
    tag::component1
    tag::copy
    tag::other
    tag.component1("")
    tag.copy("")
}
