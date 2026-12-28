package test.pkg

import java.security.KeyPairGenerator

class A {
    fun f() {
        KeyPairGenerator.getInstance("RSA")
    }
}
