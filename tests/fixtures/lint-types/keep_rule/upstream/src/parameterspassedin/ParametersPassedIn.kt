package parameterspassedin

import android.content.Context
import java.lang.reflect.Constructor

class KotlinFieldType {
    private val mContext: Context? = null

    @Throws(Exception::class)
    private fun <T> newInstance(
        className: String, constructorSignature: Array<Class<*>?>,
        arguments: Array<Any?>
    ): T? {
        val clazz = Class.forName(className, false, mContext.getClassLoader())
        val constructor: Constructor<*> = clazz.getConstructor(*constructorSignature)
        constructor.setAccessible(true)
        return constructor.newInstance(*arguments) as T
    }
}
