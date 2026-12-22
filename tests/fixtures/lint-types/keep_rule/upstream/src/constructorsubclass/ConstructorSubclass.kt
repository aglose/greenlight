@file:Suppress("unused")

package constructorsubclass

import constructorsubclass.api.Bar

// this generates a keep for the class as well as all subclasses
// in the future, we may want to specify an arg to specify to keep subclasses only
fun tryCreateBarSubclass(name: String): Bar? {
    val klass = Class.forName(name).asSubclass(Bar::class.java)
    return try {
        klass.getDeclaredConstructor().newInstance() as Bar // ERROR 4
    } catch (_: Throwable) {
        null
    }
}

fun getBarSubclass(name: String): Class<out Bar> {
    return Class.forName(name).asSubclass(Bar::class.java) // ERROR 5
}

// this is a harder case, since the asSubclass is in a sub-method
fun tryCreateBarSubclassSplit(name: String): Bar? {
    return try {
        getBarSubclass(name).getDeclaredConstructor().newInstance() as Bar // ERROR 6
    } catch (_: Throwable) {
        null
    }
}

fun getBarSubclass2(name: String): Class<out Bar> {
    @Suppress("UNCHECKED_CAST")
    return Class.forName(name) as Class<Bar> // ERROR 7
}
