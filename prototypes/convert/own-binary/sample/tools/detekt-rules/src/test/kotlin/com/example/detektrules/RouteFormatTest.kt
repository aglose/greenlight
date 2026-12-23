package com.example.detektrules

import dev.detekt.api.Config
import dev.detekt.test.lint
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class RouteFormatTest {
    @Test
    fun `reports an upper case argument`() {
        val findings = RouteFormat(Config.empty).lint("val r = \"route:home/userId\"")
        assertEquals("Route argument userId must be lower case.", findings.single().message)
    }
}
