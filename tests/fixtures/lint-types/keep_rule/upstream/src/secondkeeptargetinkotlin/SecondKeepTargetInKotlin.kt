package secondkeeptargetinkotlin

import androidx.annotation.keep.UsesReflectionToAccessMethod

@UsesReflectionToAccessMethod(
    className = "androidx.api.Printer",
    methodName = "print",
    parameterTypes = [String::class]
)
fun simpleCall(p: Any, s: String) {
    val cls = Class.forName("androidx.api.Printer")

    // Already annotated above
    cls.getDeclaredMethod("print", String::class.java).invoke(p, s)

    // Not annotated
    cls.getDeclaredMethod("close").invoke(p)
}
