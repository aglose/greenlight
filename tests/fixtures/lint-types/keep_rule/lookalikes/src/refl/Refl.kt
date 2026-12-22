package refl

import kotlin.reflect.*
class Foo(val members: Int) { val declaredMembers = 1; val primaryConstructor = 2; fun f() { members; declaredMembers; this.primaryConstructor; staticFunctions } ; val staticFunctions = 1 }
val KClass<*>.declaredMemberProperties get() = 1
class R {
    fun a01(k: KClass<*>) { k.members }
    fun a02(k: KClass<Foo>) { k.members.size }
    fun a03(k: KClass<Foo>?) { k?.members }
    fun a04(k: KClass<Foo>) { k.declaredMemberProperties }
    fun a05(f: Foo) { f.members; f.declaredMembers }
    fun a06(f: Foo) { f::class.members }
    fun a07(f: Any) { f::class.members.filterIsInstance<KProperty1<Any, *>>().forEach { it.get(f) } }
    fun a08() { this::class.members }
    fun a09() { R::class.members.forEach { println(it.name) } }
    fun a10() { R::class.members.first { it.name == "x" }.call(this) }
    fun a11(k: KClass<*>) { k.run { members } }
    fun a12(k: KClass<*>) { k.let { it.members } }
    fun a13() { Foo::class.run { this.members } }
    fun a14() { Foo::class::members }
    fun a15() { KClass<*>::members }
    fun a16() { val members = 1; println(members) }
    fun a17(k: KClass<*>, members: Int) { members + k.members.size }
    fun a18(k: KClass<*>) { k.`members` }
    fun a19(k: MyK<*>) { k.members }
    fun a20(k: KClassifier) { (k as KClass<*>).members; (k as? KClass<*>)?.members; if (k is KClass<*>) k.members }
    fun a21(k: List<KClass<*>>) { k.flatMap { it.members } }
    fun a22(k: KDeclarationContainer) { k.members }
    val a23 = Foo::class.members
    val a24 by lazy { Foo::class.members }
    init { Foo::class.members }
    fun a25() { Foo::class.members; Class.forName("a.b.A25"); Foo::class.java.getMethod("a25") }
    inline fun <reified T : Any> a26() { T::class.members }
    fun a27() { (Foo::class).members }
    fun a28() { Foo::class
        .members }
}
interface MyK<T : Any> : KClass<T>
