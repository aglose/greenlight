package annotationmatching

import androidx.annotation.keep.UsesReflectionToAccessMethod

@UsesReflectionToAccessMethod(
    className = "androidx.api.Printer2",
    methodName = "print",
    parameterTypes = [String::class, Boolean::class]
)
fun wrongClassName(p: Any, s: String) {
    Class.forName("androidx.api.Printer")
        .getDeclaredMethod("print", String::class.java)
        .invoke(p, s) // ERROR 1: wrong class name
}

@UsesReflectionToAccessMethod(
    className = "androidx.api.Printer",
    methodName = "print",
    parameterTypes = [String::class, Boolean::class]
)
fun wrongParameterTypes(p: Any, s: String) {
    Class.forName("androidx.api.Printer")
        .getDeclaredMethod("print", String::class.java)
        .invoke(p, s) // ERROR 2: parameter list mismatch
}

@UsesReflectionToAccessMethod(
    className = "androidx.api.Printer",
    methodName = "print",
    parameterTypeNames = ["java.lang.String"]
)
fun matchTypeString(p: Any, s: String) {
    Class.forName("androidx.api.Printer")
        .getDeclaredMethod("print", String::class.java)
        .invoke(p, s) // OK 1
}

@UsesReflectionToAccessMethod(
    className = "androidx.api.Printer",
    methodName = "*",
)
fun wildcardMatch(p: Any, s: String) {
    Class.forName("androidx.api.Printer")
        .getDeclaredMethod("print", String::class.java)
        .invoke(p, s) // OK 2: Should be matched by *
}

@UsesReflectionToAccessMethod(
    className = "androidx.api.Printer",
    methodName = "<init>",
)
fun constructorMatch(p: Any, s: String) {
    Class.forName("androidx.api.Printer")
        .getDeclaredConstructor(String::class.java)
        .newInstance(p, s) // OK 3
}

@UsesReflectionToAccessMethod(
    className = "androidx.api.Printer",
    methodName = "print",
    parameterTypes = []
)
fun matchNoArgs(p: Any, s: String) {
    Class.forName("androidx.api.Printer")
        .getDeclaredMethod("print", String::class.java)
        .invoke(p, s) // ERROR 3: Shouldn't match empty parameter list
}
