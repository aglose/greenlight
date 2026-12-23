package com.other

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.MutableContextWrapper
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest

object App : ContextWrapper(null)

typealias Wrapped = MutableContextWrapper

const val NAME = "x"
val top: Context = MutableContextWrapper(App)
val topInferred = MutableContextWrapper(App)
val topRaw = Activity()
@JvmField val topField: Context = MutableContextWrapper(App)
@JvmField val topFieldRaw: Context = Activity()

fun wrap(c: Context): Context = MutableContextWrapper(c)
fun wrapInferred(c: Context) = MutableContextWrapper(c)
fun conditional(c: Context, b: Boolean) = if (b) MutableContextWrapper(c) else Activity()

class Holder(val context: Context = MutableContextWrapper(App), @JvmField val open: Context = MutableContextWrapper(App), val plain: Context) {
    val property: Context = MutableContextWrapper(App)
    val inferred = MutableContextWrapper(App)
    val raw = Activity()
    @JvmField val field: Context = MutableContextWrapper(App)
    @JvmField var fieldRaw: Context = Activity()
    var set: Context = MutableContextWrapper(App)
        private set
    lateinit var late: Context
    companion object {
        val shared: Context = MutableContextWrapper(App)
        @JvmField val exposed: Context = MutableContextWrapper(App)
        @JvmStatic val static: Context = MutableContextWrapper(App)
    }
}

interface Host { val context: Context }
abstract class Base(protected val context: Context, protected val wrapper: Wrapped) : Host by object : Host { override val context: Context = App }
abstract class Plain(protected val context: Context, protected val wrapper: Wrapped)
open class MyWrapper(c: Context) : Wrapped(c)
class MyManager(m: CredentialManager) : CredentialManager by m
abstract class Asker(protected val manager: CredentialManager, protected val r: GetCredentialRequest)
