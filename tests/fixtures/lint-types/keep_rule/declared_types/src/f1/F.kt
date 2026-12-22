@file:UsesReflectionToAccessMethod(className = "a.b.X", methodName = "n")
package f1
import androidx.annotation.keep.*
import java.lang.reflect.*
fun t() { Class.forName("a.b.X").getMethod("m"); Class.forName("a.b.X").getMethod("n"); Class.forName("a.b.X").getField("n") }
class Q { val z = Class.forName("a.b.X").getMethod("n"); fun t() { Class.forName("a.b.X").getMethod("n") } }
