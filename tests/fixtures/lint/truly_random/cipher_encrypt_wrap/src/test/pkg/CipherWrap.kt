package test.pkg

import java.security.Key
import javax.crypto.Cipher

class CipherWrap {
    fun getKey(k: Key): Key = k

    fun f(c: Cipher, k: Key) {
        c.init(Cipher.DECRYPT_MODE, k)
        c.init(Cipher.UNWRAP_MODE, k)
        c.init(Cipher.ENCRYPT_MODE, getKey(k))
        c.init(Cipher.WRAP_MODE, k)
    }
}
