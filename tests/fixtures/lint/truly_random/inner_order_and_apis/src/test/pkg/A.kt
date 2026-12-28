package test.pkg

import java.nio.ByteBuffer
import javax.crypto.KeyGenerator
import javax.net.ssl.SSLEngine

class A {
    fun outer() {
        KeyGenerator.getInstance("AES")
    }

    class Inner {
        fun inner(e: SSLEngine, b: ByteBuffer) {
            e.wrap(b, b)
        }
    }
}
