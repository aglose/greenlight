package test.pkg

import java.security.Key
import javax.crypto.Cipher

class CipherDecrypt {
    fun f(c: Cipher, k: Key) {
        c.init(Cipher.DECRYPT_MODE, k)
        c.init(Cipher.UNWRAP_MODE, k)
    }
}
