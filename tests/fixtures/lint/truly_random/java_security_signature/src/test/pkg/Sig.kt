package test.pkg

import java.security.PrivateKey
import java.security.Signature

class Sig {
    fun f(s: Signature, k: PrivateKey) {
        s.initSign(k)
    }
}
