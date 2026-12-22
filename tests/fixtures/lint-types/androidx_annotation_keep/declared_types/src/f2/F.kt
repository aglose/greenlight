@file:[UsesReflectionToConstruct(className = "a.b.X") JvmName("Zz")]
package f2
import androidx.annotation.keep.*
import java.lang.reflect.*
fun t() { Class.forName("a.b.X").newInstance(); Class.forName("a.b.X").getMethod("n") }
