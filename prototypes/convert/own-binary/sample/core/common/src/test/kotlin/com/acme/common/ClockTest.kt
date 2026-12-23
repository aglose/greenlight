package com.acme.common

class ClockTest {
    fun slow() {
        Thread.sleep(10)
        runCatching { Clock().now() }
    }
}
