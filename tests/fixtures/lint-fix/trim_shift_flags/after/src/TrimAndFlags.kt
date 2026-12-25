package com.example.trim

import androidx.annotation.IntDef

fun clean(s: String): List<String> = listOf(
    s.trim(),
    s.trim(),
    s.trim(),
    s.trim(),
)

const val FLAG_A = 1
const val FLAG_B = 1 shl 1
const val FLAG_C = 1 shl 2
const val FLAG_D = 1 shl 3

@IntDef(FLAG_A, FLAG_B, FLAG_C, FLAG_D, flag = true)
annotation class MyFlags
