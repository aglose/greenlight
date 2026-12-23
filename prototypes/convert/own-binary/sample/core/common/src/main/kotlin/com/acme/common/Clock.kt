package com.acme.common

import java.util.Date

class Clock {
    fun now(): Date = Date()

    fun waitABit() {
        Thread.sleep(10)
    }
}
