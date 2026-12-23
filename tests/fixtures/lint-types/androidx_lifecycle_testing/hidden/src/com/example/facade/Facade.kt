@file:JvmMultifileClass
@file:JvmName("Multi2")
package com.example.facade
import kotlinx.coroutines.test.*
const val currentState = "a"
const val STARTED = "b"
private const val RESUMED = "b"
fun a() = runTest { println(currentState == STARTED) }
fun b() = runTest { println(currentState == RESUMED) }
class In { @JvmField var currentState: Any? = null; fun a() = runTest { currentState = STARTED } }
