package read

import common.*

// What is read through an `in` projection is no `Foo`, and a variable of type `Unit` is `void`.
class Read {
    fun b01(m: MutableList<in Foo>) { m[0]!!.javaClass.getMethod("b01"); m.get(0)!!.javaClass.getMethod("b01b") }
    fun b02(m: MutableList<in Foo>) { val z = m[0]!!; z.javaClass.getMethod("b02"); for (y in m) y!!.javaClass.getMethod("b02b"); m.forEach { it!!.javaClass.getMethod("b02c") } }
    fun b03(k: Class<in Foo>) { k.getMethod("b03"); k.newInstance()!!.javaClass.getMethod("b03b") }
    fun b04(k: Class<Foo>) { k.superclass!!.getConstructor().newInstance()!!.javaClass.getMethod("b04") }
    fun b05(m: Array<in Foo>, n: MutableList<Foo>) { m[0]!!.javaClass.getMethod("b05"); n[0].javaClass.getMethod("b05b") }
    fun b06(g: Gen<in Foo>, h: Gen<out Foo>) { g.v!!.javaClass.getMethod("b06"); g.k.getMethod("b06b"); h.v.javaClass.getMethod("b06c"); h.k.getMethod("b06d") }
    fun b07(u: Unit, k: Class<Unit>) { u.javaClass.getMethod("b07"); println().javaClass.getMethod("b07b"); k.getMethod("b07c") }
}
