package w1

enum class En { LocalContentColor, LocalTextStyle }
object LocalContentColor { val current = 1 }
class Has { val LocalContentColor = 1; val LocalTextStyle get() = 2 }
typealias LocalTextStyle = androidx.wear.compose.material3.LocalTextStyle
