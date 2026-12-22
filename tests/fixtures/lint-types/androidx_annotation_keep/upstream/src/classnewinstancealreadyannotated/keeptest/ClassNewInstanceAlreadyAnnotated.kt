@file:Suppress("unused", "NewApi")

package classnewinstancealreadyannotated.keeptest
import classnewinstancealreadyannotated.api.Foo
import classnewinstancealreadyannotated.api.Bar
import androidx.annotation.keep.UsesReflectionToConstruct

@UsesReflectionToConstruct(
    className = "com.example.FooImpl",
    parameterTypes = []
)
fun tryCreateFoo(): Foo? {
    val klass = Class.forName("com.example.FooImpl")
    return try {
        klass.newInstance() as Foo
    } catch (_: Throwable) {
        null
    }
}

@UsesReflectionToConstruct(className = "com.example.FooImpl")
fun tryCreateFooChained(): Foo? {
    return try {
        Class.forName("com.example.FooImpl").newInstance() as Foo
    } catch (_: Throwable) {
        null
    }
}

@UsesReflectionToConstruct(
    classConstant = Foo::class,
    parameterTypes = []
)
fun tryCreateFooLiteral(): Foo? {
    return try {
        Foo::class.java.newInstance()
    } catch (_: Throwable) {
        null
    }
}

@UsesReflectionToConstruct(
    classConstant = Bar::class,
    parameterTypes = []
)
fun tryCreateBarSubclass(name: String): Bar? {
    val klass = Class.forName(name).asSubclass(Bar::class.java)
    return try {
        klass.newInstance() as Bar
    } catch (_: Throwable) {
        null
    }
}
