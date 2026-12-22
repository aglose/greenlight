package androidx.wear.compose.material3

object LocalContentColor {
    val current: Int = 1

    infix fun provides(value: Any): Any = value
}

object LocalTextStyle {
    val current: Int = 1
}
