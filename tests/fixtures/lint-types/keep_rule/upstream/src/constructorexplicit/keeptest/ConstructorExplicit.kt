@file:Suppress("unused", "NewApi")

package constructorexplicit.keeptest
import constructorexplicit.api.Foo
import android.content.Context
import java.time.Clock
// Adapted from GcmWorker in Jetpack
fun tryCreateFoo(context: Context, clock: Clock): Foo? {
    val klass = Class.forName("com.example.FooImpl")
    return try {
        klass.getConstructor(Context::class.java, Clock::class.java).newInstance(context, clock)
                as Foo
    } catch (_: Throwable) {
        null
    }
}

fun tryCreateFoo(): Foo? {
    val klass = Class.forName("com.example.FooImpl")
    return try {
        klass.getDeclaredConstructor().newInstance() as Foo
    } catch (_: Throwable) {
        null
    }
}
