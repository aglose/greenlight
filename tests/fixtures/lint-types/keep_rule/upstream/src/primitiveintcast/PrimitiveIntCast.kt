package primitiveintcast

import java.lang.reflect.InvocationTargetException

fun perform(classLoader: ClassLoader?): Int {
    val versionsClass =
        Class.forName("androidx.privacysandbox.sdkruntime.core.Versions", false, classLoader)
    val handShakeMethod = versionsClass.getMethod("handShake", Int::class.javaPrimitiveType)
    try {
        return handShakeMethod.invoke(null, 0) as Int
    } catch (_: InvocationTargetException) {
        return -1
    }
}
