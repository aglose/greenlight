package c.setters

import android.content.Context
import android.content.Intent
import android.graphics.Paint
import android.os.Bundle
import android.os.Message
import android.view.View
import android.widget.TextView
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default

fun paint(paint: Paint, message: Message, intent: Intent, text: TextView, view: View) {
    message.obj = Default.copy(fontFamily = null)
    message.what = Default.copy(fontFamily = null).hashCode()
    paint.color = Default.copy(fontFamily = null).hashCode()
    paint.apply { color = Default.copy(fontFamily = null).hashCode(); isAntiAlias = Default.copy(fontFamily = null) == null }
    intent.action = Default.copy(fontFamily = null).toString()
    text.text = Default.copy(fontFamily = null).toString()
    text.setText(Default.copy(fontFamily = null).toString())
    view.layoutParams.width = Default.copy(fontFamily = null).hashCode()
    view.layoutParams = view.layoutParams.apply { width = Default.copy(fontFamily = null).hashCode() }
    view.tag = when { Default.copy(fontFamily = null) == null -> 1; else -> Default.copy(fontFamily = null) }
    (view as TextView).text = Default.copy(fontFamily = null).toString()
    (view.tag) = Default.copy(fontFamily = null)
    if (view.tag == null) view.tag = Default.copy(fontFamily = null)
    when (view) { is TextView -> view.text = Default.copy(fontFamily = null).toString(); else -> view.tag = Default.copy(fontFamily = null) }
    @Suppress("x") view.tag = Default.copy(fontFamily = null)
    view.tag = (Default.copy(fontFamily = null))
    view.tag = @Suppress("x") Default.copy(fontFamily = null)
    listOf(view).forEach { it.tag = Default.copy(fontFamily = null) }
    listOf(view).firstOrNull()?.tag = Default.copy(fontFamily = null)
    view.parent?.let { view.tag = Default.copy(fontFamily = null) }
    with(view) { tag = Default.copy(fontFamily = null) }
    view.run { this.tag = Default.copy(fontFamily = null) }
    text.textSize += Default.copy(fontFamily = null).hashCode()
    val thread = Thread()
    thread.name = Default.copy(fontFamily = null).toString()
    thread.priority = Default.copy(fontFamily = null).hashCode()
}

class MyView(context: Context) : TextView(context) {
    var own: Any? = null
    var custom: Any?
        get() = null
        set(value) { }

    override fun setTag(tag: Any?) = super.setTag(tag)

    fun f(other: MyView) {
        tag = Default.copy(fontFamily = null)
        this.tag = Default.copy(fontFamily = null)
        super.tag = Default.copy(fontFamily = null)
        this@MyView.tag = Default.copy(fontFamily = null)
        text = Default.copy(fontFamily = null).toString()
        own = Default.copy(fontFamily = null)
        custom = Default.copy(fontFamily = null)
        other.own = Default.copy(fontFamily = null)
        other.tag = Default.copy(fontFamily = null)
        other.text = Default.copy(fontFamily = null).toString()
        other.custom = Default.copy(fontFamily = null)
    }

    init {
        tag = Default.copy(fontFamily = null)
        text = Default.copy(fontFamily = null).toString()
        own = Default.copy(fontFamily = null)
    }

    val holder = object {
        var tag: Any? = null
        fun g() { tag = Default.copy(fontFamily = null); text = Default.copy(fontFamily = null).toString() }
    }
}

open class Overridden : Thread() {
    var name2 = ""
    fun f() { name = Default.copy(fontFamily = null).toString(); name2 = Default.copy(fontFamily = null).toString() }
}

fun bundle(b: Bundle, m: MutableMap<String, Any?>, list: MutableList<Any?>, sb: StringBuilder) {
    m["a"] = Default.copy(fontFamily = null)
    list[0] = Default.copy(fontFamily = null)
    list += Default.copy(fontFamily = null)
    m += "a" to Default.copy(fontFamily = null)
    b.classLoader = Default.copy(fontFamily = null).javaClass.classLoader
    sb.setLength(Default.copy(fontFamily = null).hashCode())
    sb[0] = Default.copy(fontFamily = null).toString()[0]
    var x: Any? = null
    x = Default.copy(fontFamily = null)
    val f = { v: View -> v.tag = Default.copy(fontFamily = null) }
}
