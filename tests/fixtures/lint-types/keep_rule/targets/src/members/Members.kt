package members

class Has {
    fun getMethod(s: String) = s
    val fields = listOf("a")
    fun newInstance() = 1
    val getField = { s: String -> s }
}

class Members {
    fun memberByName(h: Has) { Class.forName("a.b.ByName"); h.getMethod("x") }
    fun kotlinProperty(h: Has) { Class.forName("a.b.KtProp"); h.fields.size }
    fun variableInvoke(h: Has) { Class.forName("a.b.VarInvoke"); h.getField("x") }
    fun customNewInstance(h: Has) { Class.forName("a.b.CustomNew"); h.newInstance() }
    fun inLambda() { Class.forName("a.b.InLambda"); val l = { String::class.java.methods } }
    fun inLocalFun() { Class.forName("a.b.InLocalFun"); fun f() = String::class.java.getMethod("length") }
    fun inObject() { Class.forName("a.b.InObject"); object : Runnable { override fun run() { String::class.java.getMethods() } } }
    fun reference() { Class.forName("a.b.Reference"); val m = Class<*>::getMethods }
    val field = Class.forName("a.b.Field").getMethod("x")
    fun assigned() { val c = Class.forName("a.b.Assigned"); c.declaredFields.size }
    fun other() { val c = Class.forName("a.b.Other"); c.interfaces.size; c.declaredClasses }
    fun unresolvedCall() { Class.forName("a.b.Unresolved"); nope().getMethod("x") }
    fun unresolvedNew() { Class.forName("a.b.UnresolvedNew"); nope().newInstance() }
    fun constructorNew(c: java.lang.reflect.Constructor<*>) { Class.forName("a.b.ConstructorNew"); c.newInstance() }
    fun classNew(c: Class<*>) { Class.forName("a.b.ClassNew"); c.newInstance() }
}
