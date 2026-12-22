package accessclassalreadyannotated

import androidx.annotation.keep.UsesReflectionToAccessMethod

@UsesReflectionToAccessMethod(
    className = "accessclassalreadyannotated.Something",
    methodName = "*"
)
fun accessClass(): Class<*> {
    return Class.forName("accessclassalreadyannotated.Something")
}
