package com.example.lib
import android.app.Activity
import android.content.*
import androidx.credentials.*
open class Base { protected open val ctx: Context get() = TODO(); open fun mk(): Context = TODO(); val a: Activity get() = TODO(); lateinit var late: MutableContextWrapper }
val String.asCtx: MutableContextWrapper get() = TODO()
suspend fun CredentialManager.getCredential(context: Activity, request: GetCredentialRequest, flag: Boolean = true) = getCredential(context, request)
class Session<out C : Context>(val c: C, val r: GetCredentialRequest)
class Two<A, B>(val a: A, val b: B)
typealias MSession = Session<MutableContextWrapper>
interface Provider { val context: Context; fun wrapped(): MutableContextWrapper }
abstract class PImpl(override val context: MutableContextWrapper) : Provider
