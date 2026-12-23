package com.example

class Synthetic {
    @get:JvmSynthetic val target: Int = 1
    val accessor: Int = 1
        @JvmSynthetic get() = field
    val other: Int = 1
}
