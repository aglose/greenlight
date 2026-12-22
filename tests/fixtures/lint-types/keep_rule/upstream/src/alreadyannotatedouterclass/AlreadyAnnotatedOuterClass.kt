package alreadyannotatedouterclass

import androidx.annotation.keep.UsesReflectionToAccessMethod

@UsesReflectionToAccessMethod(
    className = "androidx.api.Printer",
    methodName = "print",
    parameterTypes = [java.lang.String::class]
)
class MyClass {
  fun alreadyAnnotated(p: Any, s: String) {
      Class.forName("androidx.api.Printer")
          .getDeclaredMethod("print", String::class.java)
          .invoke(p, s) // OK, already annotated on outer class
  }
}
