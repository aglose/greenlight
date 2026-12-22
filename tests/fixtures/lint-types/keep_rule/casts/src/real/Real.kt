package real

import android.content.Context
import android.os.Build
import android.util.Log
import java.lang.reflect.InvocationTargetException

internal object StatusBar {
    fun collapse(context: Context) {
        try {
            val service = context.getSystemService("statusbar") ?: return
            val clazz = Class.forName("android.app.StatusBarManager")
            val name = if (Build.VERSION.SDK_INT >= 17) "collapsePanels" else "collapse"
            val method = clazz.getMethod(name)
            method.isAccessible = true
            method.invoke(service)
        } catch (e: Exception) { Log.e("x", "y", e) }
    }
    @android.annotation.SuppressLint("PrivateApi", "DiscouragedPrivateApi")
    fun hidden(): Boolean {
        val forName = Class::class.java.getDeclaredMethod("forName", String::class.java)
        val getDeclaredMethod = Class::class.java.getDeclaredMethod("getDeclaredMethod", String::class.java, arrayOf<Class<*>>()::class.java)
        val vm = forName.invoke(null, "dalvik.system.VMRuntime") as Class<*>
        val getRuntime = getDeclaredMethod.invoke(vm, "getRuntime", null) as java.lang.reflect.Method
        return getRuntime.invoke(null) != null
    }
    fun app(): android.app.Application? = runCatching {
        Class.forName("android.app.ActivityThread").getMethod("currentApplication").invoke(null, *emptyArray<Any>()) as android.app.Application
    }.getOrNull()
    fun app2(): Any? {
        val at = Class.forName("android.app.ActivityThread")
        val cur = at.getDeclaredMethod("currentActivityThread").apply { isAccessible = true }.invoke(null)
        val f = at.getDeclaredField("mActivities").apply { isAccessible = true }
        val acts = f.get(cur) as Map<*, *>
        for (r in acts.values) {
            val rc = r!!.javaClass
            val p = rc.getDeclaredField("paused").also { it.isAccessible = true }
            if (!p.getBoolean(r)) return rc.getDeclaredField("activity").apply { isAccessible = true }.get(r)
        }
        return null
    }
    fun factory(ctx: Context, name: String): Any {
        val klass = ctx.classLoader.loadClass(name)
        return try { klass.getConstructor(Context::class.java).newInstance(ctx) }
        catch (e: NoSuchMethodException) { klass.newInstance() }
        catch (e: InvocationTargetException) { throw e.targetException }
    }
    fun <T : Any> create(c: Class<T>): T {
        val ctor = c.declaredConstructors.minByOrNull { it.parameterTypes.size }!!
        ctor.isAccessible = true
        @Suppress("UNCHECKED_CAST") return ctor.newInstance(*ctor.parameterTypes.map { null }.toTypedArray()) as T
    }
    fun props(o: Any) = o.javaClass.declaredFields.filter { !it.isSynthetic }.onEach { it.isAccessible = true }.joinToString { "${it.name}=${it.get(o)}" }
    fun viewBinding(o: Any, inflater: android.view.LayoutInflater): Any? {
        val type = o.javaClass.genericSuperclass as java.lang.reflect.ParameterizedType
        val clazz = type.actualTypeArguments.filterIsInstance<Class<*>>().first()
        return clazz.getDeclaredMethod("inflate", android.view.LayoutInflater::class.java).invoke(null, inflater)
    }
    fun viewBinding2(o: Any, inflater: android.view.LayoutInflater): Any? {
        val clazz = (o.javaClass.genericSuperclass as java.lang.reflect.ParameterizedType).actualTypeArguments[0] as Class<android.view.View>
        return clazz.getMethod("inflate", android.view.LayoutInflater::class.java).invoke(null, inflater)
    }
}
