package test.pkg

class Toolkit {
    fun Button(label: String) {}
    fun Text(text: String) {}
}

fun Screen(toolkit: Toolkit) {
    toolkit.Button("go")
    toolkit.Text("ok")
}