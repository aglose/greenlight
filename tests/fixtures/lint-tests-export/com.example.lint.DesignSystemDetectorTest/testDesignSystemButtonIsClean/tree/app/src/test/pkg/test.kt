package test.pkg

fun Button(onClick: () -> Unit, content: () -> Unit) {}

fun Screen() {
    Button(onClick = {}) {}
}