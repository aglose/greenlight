package anim

import android.animation.ObjectAnimator
import android.animation.PropertyValuesHolder
import androidx.annotation.keep.UsesReflectionToAccessMethod
import androidx.annotation.Keep
class V {
    var alphaX: Float = 0f
    fun setFoo(f: Float) {}
    fun setBar(f: Int) {}
    @Keep fun setKept(f: Float) {}
}
class Anim {
    fun a01(v: V) { ObjectAnimator.ofFloat(v, "foo", 0f, 1f).start() }
    fun a02(v: V) { ObjectAnimator.ofInt(v, "bar", 0, 1).start() }
    fun a03(v: V) { ObjectAnimator.ofFloat(v, "alphaX", 0f, 1f).start() }
    fun a04(v: V) { ObjectAnimator.ofFloat(v, "kept", 0f, 1f).start() }
    fun a05(v: V) { ObjectAnimator.ofFloat(v, "bar", 0f, 1f).start() }
    fun a06(v: V) { ObjectAnimator.ofFloat(v, "missing", 0f, 1f).start() }
    @UsesReflectionToAccessMethod(classConstant = V::class, methodName = "setFoo") fun a07(v: V) { ObjectAnimator.ofFloat(v, "foo", 0f, 1f).start() }
    fun a08(v: V) { ObjectAnimator.ofPropertyValuesHolder(v, PropertyValuesHolder.ofFloat("foo", 0f, 1f)).start() }
    val a09 = ObjectAnimator.ofFloat(V(), "foo", 0f, 1f)
    val a10 by lazy { ObjectAnimator.ofFloat(V(), "foo", 0f, 1f) }
}
val top = ObjectAnimator.ofFloat(V(), "foo", 0f, 1f)
