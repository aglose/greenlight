@file:JvmMultifileClass
@file:JvmName("Mm")
package com.example
import kotlinx.coroutines.runBlocking
val mx = runBlocking { P.m.getCredential(P.a, P.r) }
val my by lazy { runBlocking { P.m.getCredential(P.a, P.r) } }
val mz get() = runBlocking { P.m.getCredential(P.a, P.r) }
fun mw() = runBlocking { P.m.getCredential(P.a, P.r) }
class Mq { val x = runBlocking { P.m.getCredential(P.a, P.r) } }
