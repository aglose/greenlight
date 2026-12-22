package test

import android.widget.ImageView

open class Logger {
    fun error(message: String) = Unit
    val sub: Logger get() = this
}
typealias Log = Logger.() -> Unit
typealias LogOf = Logger.(ImageView) -> Unit
fun interface Logs { fun Logger.go(view: ImageView) }
fun logs(l: Logs) = Unit
operator fun ImageView.minus(l: Log) = Unit
infix fun ImageView.logging(l: Log) = Unit
operator fun ImageView.get(l: Log) = 1
operator fun ImageView.set(i: Int, l: Log) = Unit
operator fun ImageView.plusAssign(l: Log) = Unit
operator fun ImageView.contains(l: Log) = true
operator fun ImageView.rangeTo(l: Log) = 1
operator fun ImageView.compareTo(l: Log) = 1
open class TakesLog(l: Log)
class Wrap<T>(val value: T)
fun <T> id(t: T): T = t
fun <T> pick(a: T, b: T): T = a
