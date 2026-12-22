@file:Suppress("unused", "UnusedVariable")

package kotlinreflect

import android.content.Context
import androidx.annotation.keep.UsesReflectionToAccessField
import androidx.annotation.keep.UsesReflectionToAccessMethod
import kotlin.reflect.KCallable
import kotlin.reflect.KClass
import kotlin.reflect.full.declaredFunctions
import kotlin.reflect.full.declaredMemberProperties
import kotlin.reflect.full.declaredMembers

class KotlinReflect {
    fun test() {
        val field = Context::class.members.find { it.name == "BIND_NOT_FOREGROUND" } // ERROR 1
    }

    fun test2() {
        val field =
            Context::class.declaredMembers.find { it.name == "BIND_NOT_FOREGROUND" } // ERROR 2
    }

    fun test3() {
        val method: KCallable<*>? =
            Context::class.members.find { // ERROR 3
                it.name == "getColor" &&
                        it.isFinal && it.parameters.size == 1 && it.parameters[0].type == Int
            }
        method?.call(5)
    }

    fun test4() {
        val method: KCallable<*>? =
            Context::class.declaredFunctions.find { // ERROR 4
                it.name == "getColor"
                        && it.isFinal
                        && it.parameters.size == 1
                        && it.parameters[0].type == Int
            }
        method?.call(5)
    }

    private fun test5() {
        loadConstantsFromEnclosedClasses(AbsoluteAlignment::class.java)
    }

    private fun loadConstantsFromEnclosedClasses(javaClass: Class<*>) {
        loadConstantsFromObjectInstance(javaClass.kotlin)
        javaClass.declaredClasses.forEach { loadConstantsFromEnclosedClasses(it) }
    }

    private fun loadConstantsFromObjectInstance(kClass: KClass<*>) {
        try {
            val instance = kClass.objectInstance ?: return
            kClass.declaredMemberProperties // ERROR 5
                .asSequence()
                .filter { it.isFinal && !it.isLateinit }
        } catch (_: Throwable) {
        }
    }

    @UsesReflectionToAccessField(
        className = "my.Class",
        fieldName = "*"
    )
    private fun loadConstantsFromObjectInstance2(kClass: KClass<*>) {
        try {
            val instance = kClass.objectInstance ?: return
            kClass.declaredMemberProperties // OK 1
                .asSequence()
                .filter { it.isFinal && !it.isLateinit }
        } catch (_: Throwable) {
        }
    }

    @UsesReflectionToAccessMethod(
        className = "my.Class",
        methodName = "getColor"
    )
    fun test3_alreadyAnnotated() {
        val method: KCallable<*>? =
            Context::class.members.find { // OK 2
                it.name == "getColor" &&
                        it.isFinal && it.parameters.size == 1 && it.parameters[0].type == Int
            }
        method?.call(5)
    }

    fun testUnrelatedMethods() {
        this.members.find { it == "BIND_NOT_FOREGROUND" } // OK 3
        this.declaredMembers.find { it == "BIND_NOT_FOREGROUND" } // OK 4
    }

    private val members: List<String> = emptyList()
    private val declaredMembers: List<String> = emptyList()
}

class AbsoluteAlignment
