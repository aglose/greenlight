package method3.keeptest

import android.util.ArrayMap
import java.lang.reflect.Method
import kotlin.reflect.KClass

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
