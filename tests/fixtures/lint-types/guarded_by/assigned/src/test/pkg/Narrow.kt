package narrow

import androidx.annotation.GuardedBy

open class Dog {
    @GuardedBy("this") open fun bark() = 1
    @GuardedBy("this") fun feed(food: Any) = 1
}

class Puppy : Dog() {
    override fun bark() = 1
    fun feed(times: Int) = 1
}

fun make(): Dog = Puppy()
fun <T> same(t: T): T = t

fun references(puppy: Puppy) {
    var dog = make()
    dog::bark
    dog = puppy
    dog::bark
}

fun notSame(dogs: List<Dog>, puppy: Puppy) {
    for (dog in dogs) {
        if (dog !== puppy) continue
        dog.bark()
        same(dog).bark()
    }
}

fun receiver(puppy: Puppy) {
    var dog = make()
    dog = puppy
    with(dog) {
        feed(1)
        this.feed(1)
        this.bark()
    }
}

fun declared(puppy: Puppy) {
    var dog = make()
    dog = puppy
    val copy: Dog = dog
    copy.bark()
    copy.feed(1)
}

fun plain(dog: Dog) {
    dog::bark
    dog.bark()
    with(dog) { this.feed(1) }
}
