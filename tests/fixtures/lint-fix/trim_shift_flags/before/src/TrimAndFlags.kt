package com.example.trim

import androidx.annotation.IntDef

fun clean(s: String): List<String> = listOf(
    s.trim { it <= ' ' },
    s.trim({ it <= ' ' }),
    s.trim { it.isWhitespace() },
    s.trim { c -> c <= ' ' },
)

const val FLAG_A = 1
const val FLAG_B = 2
const val FLAG_C = 4
const val FLAG_D = 8

@IntDef(FLAG_A, FLAG_B, FLAG_C, FLAG_D, flag = true)
annotation class MyFlags
