package com.example.detektrules

import dev.detekt.api.Config
import dev.detekt.test.lint
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class NoBlockingSleepTest {
    @Test
    fun `reports Thread sleep`() {
        val findings = NoBlockingSleep(Config.empty).lint("fun f() { Thread.sleep(10) }")
        assertEquals(1, findings.size)
    }

    @Test
    fun `leaves TimeUnit sleep alone`() {
        val findings = NoBlockingSleep(Config.empty).lint("fun f() { TimeUnit.SECONDS.sleep(1) }")
        assertEquals(0, findings.size)
    }
}
