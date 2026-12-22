package fieldalreadyannotated

import androidx.annotation.keep.UsesReflectionToAccessField
import java.lang.reflect.Field

annotation class ErrorCode {
    companion object {
        const val PROVIDER_NOT_INSTALLED = 1
        const val PROVIDER_NOT_ENABLED = 2
        const val INTERNAL_ERROR = 3
    }
}

@UsesReflectionToAccessField(
    classConstant = ErrorCode::class,
    fieldName = "*"
)
@ErrorCode
fun multiMethod(errorCode: Int): Int {
    return ErrorCode::class
        .java
        .declaredFields
        .filter { it.type.isAssignableFrom(Int::class.java) }
        .map { field: Field ->
            try {
                return@map field[null] as Int
            } catch (e: IllegalAccessException) {
                return@map ErrorCode.INTERNAL_ERROR
            }
        }
        .firstOrNull { value: Int -> value == errorCode } ?: ErrorCode.INTERNAL_ERROR
}

fun getFields() {}
