@file:Suppress("unused")

package constructoralreadyannotated.keeptest
import constructoralreadyannotated.api.Foo
import android.annotation.SuppressLint
import android.content.Context
import androidx.annotation.keep.UsesReflectionToConstruct
import java.time.Clock

// Adapted from GcmWorker in Jetpack
@SuppressLint("NewApi")
@UsesReflectionToConstruct(
    className = "com.example.FooImpl",
    parameterTypes = [Context::class, Clock::class]
)
fun tryCreateFoo(context: Context, clock: Clock): Foo? {
    val klass = Class.forName("com.example.FooImpl")
    return try {
        klass.getConstructor(Context::class.java, Clock::class.java).newInstance(context, clock)
                as Foo
    } catch (_: Throwable) {
        null
    }
}

@UsesReflectionToConstruct(className = "com.example.FooImpl", parameterTypes = [])
fun tryCreateFoo(): Foo? {
    val klass = Class.forName("com.example.FooImpl")
    return try {
        klass.getDeclaredConstructor().newInstance() as Foo
    } catch (_: Throwable) {
        null
    }
}
