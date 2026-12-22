package test.pkg

import androidx.annotation.GuardedBy
import kotlin.time.Duration

@JvmInline value class Id(val v: String)
@JvmInline value class Num(val v: Int)
@JvmInline value class Gen<T>(val v: T)
typealias Al = Id

abstract class Shapes<T : Id>(
) {
    fun p0(x: Id) {}
    @GuardedBy("p0()") private var a0 = 0
    fun (Id).r0() {}
    @GuardedBy("r0()") private var b0 = 0
    abstract fun q0(): Id
    @GuardedBy("q0()") private var c0 = 0
    abstract val v0: Id
    @GuardedBy("getV0()") private var d0 = 0
    abstract var w0: Id
    @GuardedBy("setW0()") private var e0 = 0
    val (Id).x0 get() = 1
    @GuardedBy("getX0()") private var f0 = 0
    fun p1(x: Id?) {}
    @GuardedBy("p1()") private var a1 = 0
    fun (Id?).r1() {}
    @GuardedBy("r1()") private var b1 = 0
    abstract fun q1(): Id?
    @GuardedBy("q1()") private var c1 = 0
    abstract val v1: Id?
    @GuardedBy("getV1()") private var d1 = 0
    abstract var w1: Id?
    @GuardedBy("setW1()") private var e1 = 0
    val (Id?).x1 get() = 1
    @GuardedBy("getX1()") private var f1 = 0
    fun p2(x: Num) {}
    @GuardedBy("p2()") private var a2 = 0
    fun (Num).r2() {}
    @GuardedBy("r2()") private var b2 = 0
    abstract fun q2(): Num
    @GuardedBy("q2()") private var c2 = 0
    abstract val v2: Num
    @GuardedBy("getV2()") private var d2 = 0
    abstract var w2: Num
    @GuardedBy("setW2()") private var e2 = 0
    val (Num).x2 get() = 1
    @GuardedBy("getX2()") private var f2 = 0
    fun p3(x: Num?) {}
    @GuardedBy("p3()") private var a3 = 0
    fun (Num?).r3() {}
    @GuardedBy("r3()") private var b3 = 0
    abstract fun q3(): Num?
    @GuardedBy("q3()") private var c3 = 0
    abstract val v3: Num?
    @GuardedBy("getV3()") private var d3 = 0
    abstract var w3: Num?
    @GuardedBy("setW3()") private var e3 = 0
    val (Num?).x3 get() = 1
    @GuardedBy("getX3()") private var f3 = 0
    fun p4(x: Gen<String>) {}
    @GuardedBy("p4()") private var a4 = 0
    fun (Gen<String>).r4() {}
    @GuardedBy("r4()") private var b4 = 0
    abstract fun q4(): Gen<String>
    @GuardedBy("q4()") private var c4 = 0
    abstract val v4: Gen<String>
    @GuardedBy("getV4()") private var d4 = 0
    abstract var w4: Gen<String>
    @GuardedBy("setW4()") private var e4 = 0
    val (Gen<String>).x4 get() = 1
    @GuardedBy("getX4()") private var f4 = 0
    fun p5(x: UInt) {}
    @GuardedBy("p5()") private var a5 = 0
    fun (UInt).r5() {}
    @GuardedBy("r5()") private var b5 = 0
    abstract fun q5(): UInt
    @GuardedBy("q5()") private var c5 = 0
    abstract val v5: UInt
    @GuardedBy("getV5()") private var d5 = 0
    abstract var w5: UInt
    @GuardedBy("setW5()") private var e5 = 0
    val (UInt).x5 get() = 1
    @GuardedBy("getX5()") private var f5 = 0
    fun p6(x: UInt?) {}
    @GuardedBy("p6()") private var a6 = 0
    fun (UInt?).r6() {}
    @GuardedBy("r6()") private var b6 = 0
    abstract fun q6(): UInt?
    @GuardedBy("q6()") private var c6 = 0
    abstract val v6: UInt?
    @GuardedBy("getV6()") private var d6 = 0
    abstract var w6: UInt?
    @GuardedBy("setW6()") private var e6 = 0
    val (UInt?).x6 get() = 1
    @GuardedBy("getX6()") private var f6 = 0
    fun p7(x: Duration) {}
    @GuardedBy("p7()") private var a7 = 0
    fun (Duration).r7() {}
    @GuardedBy("r7()") private var b7 = 0
    abstract fun q7(): Duration
    @GuardedBy("q7()") private var c7 = 0
    abstract val v7: Duration
    @GuardedBy("getV7()") private var d7 = 0
    abstract var w7: Duration
    @GuardedBy("setW7()") private var e7 = 0
    val (Duration).x7 get() = 1
    @GuardedBy("getX7()") private var f7 = 0
    fun p8(x: Result<Int>) {}
    @GuardedBy("p8()") private var a8 = 0
    fun (Result<Int>).r8() {}
    @GuardedBy("r8()") private var b8 = 0
    abstract fun q8(): Result<Int>
    @GuardedBy("q8()") private var c8 = 0
    abstract val v8: Result<Int>
    @GuardedBy("getV8()") private var d8 = 0
    abstract var w8: Result<Int>
    @GuardedBy("setW8()") private var e8 = 0
    val (Result<Int>).x8 get() = 1
    @GuardedBy("getX8()") private var f8 = 0
    fun p9(x: List<Id>) {}
    @GuardedBy("p9()") private var a9 = 0
    fun (List<Id>).r9() {}
    @GuardedBy("r9()") private var b9 = 0
    abstract fun q9(): List<Id>
    @GuardedBy("q9()") private var c9 = 0
    abstract val v9: List<Id>
    @GuardedBy("getV9()") private var d9 = 0
    abstract var w9: List<Id>
    @GuardedBy("setW9()") private var e9 = 0
    val (List<Id>).x9 get() = 1
    @GuardedBy("getX9()") private var f9 = 0
    fun p10(x: Array<Id>) {}
    @GuardedBy("p10()") private var a10 = 0
    fun (Array<Id>).r10() {}
    @GuardedBy("r10()") private var b10 = 0
    abstract fun q10(): Array<Id>
    @GuardedBy("q10()") private var c10 = 0
    abstract val v10: Array<Id>
    @GuardedBy("getV10()") private var d10 = 0
    abstract var w10: Array<Id>
    @GuardedBy("setW10()") private var e10 = 0
    val (Array<Id>).x10 get() = 1
    @GuardedBy("getX10()") private var f10 = 0
    fun p11(x: (Id) -> Unit) {}
    @GuardedBy("p11()") private var a11 = 0
    fun ((Id) -> Unit).r11() {}
    @GuardedBy("r11()") private var b11 = 0
    abstract fun q11(): (Id) -> Unit
    @GuardedBy("q11()") private var c11 = 0
    abstract val v11: (Id) -> Unit
    @GuardedBy("getV11()") private var d11 = 0
    abstract var w11: (Id) -> Unit
    @GuardedBy("setW11()") private var e11 = 0
    val ((Id) -> Unit).x11 get() = 1
    @GuardedBy("getX11()") private var f11 = 0
    fun p12(x: T) {}
    @GuardedBy("p12()") private var a12 = 0
    fun (T).r12() {}
    @GuardedBy("r12()") private var b12 = 0
    abstract fun q12(): T
    @GuardedBy("q12()") private var c12 = 0
    abstract val v12: T
    @GuardedBy("getV12()") private var d12 = 0
    abstract var w12: T
    @GuardedBy("setW12()") private var e12 = 0
    val (T).x12 get() = 1
    @GuardedBy("getX12()") private var f12 = 0
    fun p13(x: Al) {}
    @GuardedBy("p13()") private var a13 = 0
    fun (Al).r13() {}
    @GuardedBy("r13()") private var b13 = 0
    abstract fun q13(): Al
    @GuardedBy("q13()") private var c13 = 0
    abstract val v13: Al
    @GuardedBy("getV13()") private var d13 = 0
    abstract var w13: Al
    @GuardedBy("setW13()") private var e13 = 0
    val (Al).x13 get() = 1
    @GuardedBy("getX13()") private var f13 = 0
    fun p14(x: UIntArray) {}
    @GuardedBy("p14()") private var a14 = 0
    fun (UIntArray).r14() {}
    @GuardedBy("r14()") private var b14 = 0
    abstract fun q14(): UIntArray
    @GuardedBy("q14()") private var c14 = 0
    abstract val v14: UIntArray
    @GuardedBy("getV14()") private var d14 = 0
    abstract var w14: UIntArray
    @GuardedBy("setW14()") private var e14 = 0
    val (UIntArray).x14 get() = 1
    @GuardedBy("getX14()") private var f14 = 0
    fun p15(x: kotlin.UShort) {}
    @GuardedBy("p15()") private var a15 = 0
    fun (kotlin.UShort).r15() {}
    @GuardedBy("r15()") private var b15 = 0
    abstract fun q15(): kotlin.UShort
    @GuardedBy("q15()") private var c15 = 0
    abstract val v15: kotlin.UShort
    @GuardedBy("getV15()") private var d15 = 0
    abstract var w15: kotlin.UShort
    @GuardedBy("setW15()") private var e15 = 0
    val (kotlin.UShort).x15 get() = 1
    @GuardedBy("getX15()") private var f15 = 0
    fun inf1() = Id("")
    fun inf2() = 1u
    fun inf3() = Duration.ZERO
    val inf4 = 1u
    val inf5 = Duration.ZERO
    val inf6 get() = 1u
    val inf7 = Id("")
    val inf8 get() = Id("")
    @JvmName("jn1") fun jn(i: Id) {}
    @get:JvmName("jn2") val jnv: Id = Id("")
    val jnw: Id @JvmName("jn3") get() = Id("")
    @JvmOverloads fun ovl(i: Int = 1, j: Id = Id("")) {}
    suspend fun susp(i: Id) {}
    fun <T : Num> bound(i: T) {}
    @GuardedBy("inf1()") private var g0 = 0
    @GuardedBy("inf2()") private var g1 = 0
    @GuardedBy("inf3()") private var g2 = 0
    @GuardedBy("getInf4()") private var g3 = 0
    @GuardedBy("getInf5()") private var g4 = 0
    @GuardedBy("getInf6()") private var g5 = 0
    @GuardedBy("getInf7()") private var g6 = 0
    @GuardedBy("getInf8()") private var g7 = 0
    @GuardedBy("jn1()") private var g8 = 0
    @GuardedBy("jn2()") private var g9 = 0
    @GuardedBy("jn3()") private var g10 = 0
    @GuardedBy("ovl()") private var g11 = 0
    @GuardedBy("susp()") private var g12 = 0
    @GuardedBy("bound()") private var g13 = 0
    fun use() {
        a0++
        b0++
        c0++
        d0++
        e0++
        f0++
        a1++
        b1++
        c1++
        d1++
        e1++
        f1++
        a2++
        b2++
        c2++
        d2++
        e2++
        f2++
        a3++
        b3++
        c3++
        d3++
        e3++
        f3++
        a4++
        b4++
        c4++
        d4++
        e4++
        f4++
        a5++
        b5++
        c5++
        d5++
        e5++
        f5++
        a6++
        b6++
        c6++
        d6++
        e6++
        f6++
        a7++
        b7++
        c7++
        d7++
        e7++
        f7++
        a8++
        b8++
        c8++
        d8++
        e8++
        f8++
        a9++
        b9++
        c9++
        d9++
        e9++
        f9++
        a10++
        b10++
        c10++
        d10++
        e10++
        f10++
        a11++
        b11++
        c11++
        d11++
        e11++
        f11++
        a12++
        b12++
        c12++
        d12++
        e12++
        f12++
        a13++
        b13++
        c13++
        d13++
        e13++
        f13++
        a14++
        b14++
        c14++
        d14++
        e14++
        f14++
        a15++
        b15++
        c15++
        d15++
        e15++
        f15++
        g0++
        g1++
        g2++
        g3++
        g4++
        g5++
        g6++
        g7++
        g8++
        g9++
        g10++
        g11++
        g12++
        g13++
    }
}
