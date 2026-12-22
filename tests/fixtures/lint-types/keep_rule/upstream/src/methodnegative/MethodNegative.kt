package methodnegative

import methodnegative.api.Bar
import methodnegative.api.Foo
import android.util.ArrayMap
import java.lang.reflect.Method
import kotlin.reflect.KClass
import androidx.annotation.keep.UsesReflectionToAccessMethod

@UsesReflectionToAccessMethod(
    className = "com.example.SomeClass",
    methodName = "getFoo",
    returnType = Foo::class
)
fun callStatic(): Foo? {
    val foo = runCatching {
        val classLoader =
            Foo::class.java.classLoader!! // this is an arbitrary way to get a classloader
        val className = "com.example.SomeClass"
        val methodName = "getFoo"

        val methodRef = classLoader.loadClass(className).getMethod(methodName)
        methodRef.invoke(null) as? Foo
    }
    return foo.getOrNull()
}

@UsesReflectionToAccessMethod(
    className = "com.example.SomeClass",
    methodName = "getFoo",
    returnType = Foo::class
)
@UsesReflectionToAccessMethod(
    className = "com.example.SomeClass",
    methodName = "getBar",
    returnType = Bar::class
)
fun callStaticMulti(): Foo? {
    val foo = runCatching {
        val classLoader =
            Foo::class.java.classLoader!! // this is an arbitrary way to get a classloader
        val className = "com.example.SomeClass"
        val methodName = "getFoo"
        val clazz = classLoader.loadClass(className)
        if (clazz.getMethod("getBar").invoke(null) as? Bar == null) {
            return null
        }

        clazz.getMethod(methodName).invoke(null) as? Foo
    }
    return foo.getOrNull()
}

// Copied from navigation-common, several complexities:
// - extracted method signature
// - method return type defined in object type's superclass
// - method map used to define type

open class NavArgs

class SavedState

internal val methodSignature = arrayOf(SavedState::class.java)
internal val methodMap = ArrayMap<KClass<out NavArgs>, Method>()

class NavArgsLazy<Args : NavArgs>(
    private val navArgsClass: KClass<Args>,
    private val argumentProducer: () -> SavedState
) : Lazy<Args> {
    private var cached: Args? = null

    override val value: Args
        @UsesReflectionToAccessMethod(
            classConstant = NavArgs::class,
            methodName = "fromBundle",
            parameterTypes = [SavedState::class]
        )
        get() {
            var args = cached
            if (args == null) {
                val arguments = argumentProducer()
                val method: Method =
                    methodMap[navArgsClass]
                        ?: navArgsClass.java.getMethod("fromBundle", *methodSignature).also { method
                            ->
                            // Save a reference to the method
                            methodMap[navArgsClass] = method
                        }

                @Suppress("UNCHECKED_CAST")
                args = method.invoke(null, arguments) as Args
                cached = args
            }
            return args
        }

    override fun isInitialized(): Boolean = cached != null
}
