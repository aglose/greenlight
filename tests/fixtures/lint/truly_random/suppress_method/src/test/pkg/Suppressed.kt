package test.pkg

import android.annotation.SuppressLint
import javax.crypto.KeyAgreement

class Suppressed {
    @SuppressLint("TrulyRandom")
    fun a() {
        KeyAgreement.getInstance("DH")
    }

    fun b() {
        KeyAgreement.getInstance("DH")
    }
}
