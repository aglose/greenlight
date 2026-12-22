package decl

import java.lang.reflect.Method
fun getMethod(s: String) = s
@JvmName("getMethod") fun renamed(s: String, i: Int = 0) = s
class Has {
    @JvmName("getMethods") fun other() = 1
    val jn: Int @JvmName("getFields") get() = 1
    val fields: Int @JvmName("zzz") get() = 1
}
@JvmName("getDeclaredMethods") fun Has.ext() = 1
