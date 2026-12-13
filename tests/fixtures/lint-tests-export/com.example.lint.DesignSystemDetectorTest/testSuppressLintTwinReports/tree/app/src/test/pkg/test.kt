package test.pkg

import android.annotation.SuppressLint
import androidx.compose.material3.Button
import androidx.compose.material3.Text

@SuppressLint("DesignSystemDialog")
fun Screen() {
    Button(onClick = {}) { Text("ok") }
}