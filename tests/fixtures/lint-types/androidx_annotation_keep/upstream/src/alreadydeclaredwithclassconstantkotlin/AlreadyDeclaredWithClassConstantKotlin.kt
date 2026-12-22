package alreadydeclaredwithclassconstantkotlin

import androidx.annotation.keep.UsesReflectionToAccessMethod

class MyHiddenMethodCaller {
    @UsesReflectionToAccessMethod(
        classConstant = BaseClass::class,
        methodName = "hiddenMethod",
        parameterTypes = []
    )
    fun callHiddenMethod(base: BaseClass) {
        base.javaClass.getDeclaredMethod("hiddenMethod").invoke(base)
    }

    @UsesReflectionToAccessMethod(
        classConstant = BaseClass::class,
        methodName = "hiddenMethod",
        parameterTypes = []
    )
    fun callHiddenMethodWithFullyQualifiedClassConstant(base: BaseClass) {
        base.javaClass.getDeclaredMethod("hiddenMethod").invoke(base)
    }

    class BaseClass {
        fun hiddenMethod() {}
    }
}
