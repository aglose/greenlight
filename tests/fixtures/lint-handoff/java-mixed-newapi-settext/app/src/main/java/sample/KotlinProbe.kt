package sample

import android.os.Build
import android.os.VibrationEffect
import android.widget.TextView
import androidx.annotation.RequiresApi

object KotlinProbe {
    fun render(view: TextView) {
        view.setText("Kotlin sample")
        VibrationEffect.createOneShot(10L, 50)
    }

    fun renderClean(view: TextView) {
        view.setText(R.string.sample_label)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            VibrationEffect.createOneShot(10L, 50)
        }
    }

    @RequiresApi(Build.VERSION_CODES.O)
    fun renderRequiresApi() {
        VibrationEffect.createOneShot(10L, 50)
    }
}
