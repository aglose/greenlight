package test.pkg

import android.annotation.SuppressLint
import java.security.SecureRandom

@SuppressLint("TrulyRandom")
class NotSuppressed {
    @Suppress("TrulyRandom")
    fun f() {
        SecureRandom.getInstance("SHA1PRNG")
    }
}
