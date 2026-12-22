/* HIDE-FROM-DOCUMENTATION */
@file:JvmName("KClasses")
package kotlin.reflect.full

import kotlin.reflect.KCallable
import kotlin.reflect.KClass
import kotlin.reflect.KFunction
import kotlin.reflect.KProperty1

val KClass<*>.declaredMembers: Collection<KCallable<*>> get() = emptyList()
val KClass<*>.functions: Collection<KFunction<*>> get() = emptyList()
val KClass<*>.declaredMemberFunctions: Collection<KFunction<*>> get() = emptyList()
val KClass<*>.declaredFunctions: Collection<KFunction<*>> get() = emptyList()
val <T : Any> KClass<T>.memberProperties: Collection<KProperty1<T, *>> get() = emptyList()
val <T : Any> KClass<T>.declaredMemberProperties: Collection<KProperty1<T, *>> get() = emptyList()
