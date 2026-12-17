package case03.state

import kotlin.reflect.KProperty

interface State {
    val value: Double
}

@Deprecated("Some reason")
operator fun State.getValue(thisObj: Any?, property: KProperty<*>): Double = value
