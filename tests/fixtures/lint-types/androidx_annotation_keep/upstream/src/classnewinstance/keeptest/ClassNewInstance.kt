@file:Suppress("unused", "NewApi")

package classnewinstance.keeptest
import classnewinstance.api.Foo
import classnewinstance.api.Bar

fun tryCreateFoo(): Foo? {
    val klass = Class.forName("com.example.FooImpl")
    return try {
        klass.newInstance() as Foo
    } catch (_: Throwable) {
        null
    }
}

fun tryCreateFooChained(): Foo? {
    return try {
        Class.forName("com.example.FooImpl").newInstance() as Foo
    } catch (_: Throwable) {
        null
    }
}

fun tryCreateFooLiteral(): Foo? {
    return try {
        Foo::class.java.newInstance()
    } catch (_: Throwable) {
        null
    }
}

fun tryCreateBarSubclass(name: String): Bar? {
    val klass = Class.forName(name).asSubclass(Bar::class.java)
    return try {
        klass.newInstance() as Bar
    } catch (_: Throwable) {
        null
    }
}
