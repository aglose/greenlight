package test.pkg

import androidx.compose.material3.Button

fun broken(x: UnresolvedType = ) {}

fun Screen() {
    Button(onClick = {}) {}
}