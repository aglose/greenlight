package com.example.uses
import com.example.facade.*
import kotlinx.coroutines.test.*
fun c() = runTest { println(currentState == STARTED) }
fun d(i: In) = runTest { i.currentState = STARTED }
class Y { @JvmField @JvmSynthetic var currentState: Any? = null
 @JvmField @Deprecated("x", level = DeprecationLevel.HIDDEN) var STARTED: Any? = null
 @JvmField @Deprecated("x") var RESUMED: Any? = null 
 @field:JvmSynthetic private var CREATED: Any? = null
 fun a() = runTest { currentState = 1 } 
 fun b(i: In) = runTest { i.currentState = STARTED }
 fun c(i: In) = runTest { i.currentState = RESUMED }
 fun e(i: In) = runTest { i.currentState = CREATED }
}
enum class Z { @Deprecated("x", level = DeprecationLevel.HIDDEN) STARTED, @Deprecated("x") CREATED, @JvmSynthetic RESUMED }
fun a(i: In) = runTest { i.currentState = Z.STARTED }
fun b(i: In) = runTest { i.currentState = Z.CREATED }
