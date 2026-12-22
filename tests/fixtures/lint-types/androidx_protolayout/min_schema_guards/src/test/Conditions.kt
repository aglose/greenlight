package test

import android.os.Build
import android.os.Build.VERSION.SDK_INT
import android.os.Build.VERSION_CODES

fun levels() {
    if (Build.VERSION.SDK_INT >= 32) s200()
    if (Build.VERSION.SDK_INT >= 33) { s200(); s300() }
    if (Build.VERSION.SDK_INT > 32) { s200(); s300() }
    if (Build.VERSION.SDK_INT >= 34) { s200(); s300(); s400() }
    if (Build.VERSION.SDK_INT >= 35) { s300(); s400(); s500() }
    if (Build.VERSION.SDK_INT >= 36) { s400(); s500(); s600() }
    if (Build.VERSION.SDK_INT >= 37) { s500(); s600(); s700(); major2(); major2Minor200() }
    if (Build.VERSION.SDK_INT >= 100) { s700(); major2() }
    if (SDK_INT >= Build.VERSION_CODES.TIRAMISU) { s200(); s300() }
    if (SDK_INT >= VERSION_CODES.UPSIDE_DOWN_CAKE) { s200(); s300(); s400() }
    if (SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM) { s400(); s500() }
    if (33 <= SDK_INT) s200()
    if (SDK_INT == 33) s200()
    if (SDK_INT == 30) s200()
    if (SDK_INT in 33..35) s200()
    if (SDK_INT in 30..35) s200()
}

fun elses() {
    if (SDK_INT < 33) s200() else s200()
    if (SDK_INT >= 33) s200() else s200()
    if (SDK_INT < 33) {
        old()
    } else if (SDK_INT < 34) {
        s200()
        s300()
    } else {
        s300()
        s400()
    }
    if (!(SDK_INT >= 33)) s200() else s200()
}

fun combined(flag: Boolean) {
    if (SDK_INT >= 33 && flag) s200()
    if (flag && SDK_INT >= 33) s200()
    if (SDK_INT >= 33 || flag) s200()
    if (SDK_INT < 33 || flag) old() else s200()
    val a = SDK_INT >= 33 && s200() > 3
    val b = SDK_INT < 33 || s200() > 3
    val c = flag && s200() > 3
    val d = if (SDK_INT >= 33) s200() else 0
}

fun whens(flag: Boolean) {
    when {
        SDK_INT >= 34 -> s300()
        SDK_INT >= 33 -> { s200(); s300() }
        else -> s200()
    }
    when {
        SDK_INT < 33 -> s200()
        flag -> s200()
        else -> s200()
    }
    when (SDK_INT) {
        33 -> s200()
        in 34..36 -> { s200(); s300(); s400() }
        else -> s200()
    }
    when (flag) {
        true -> s200()
        else -> s200()
    }
}

fun exits() {
    s200()
    if (SDK_INT < 33) return
    s200()
    s300()
    if (SDK_INT < 34) {
        throw IllegalStateException()
    }
    s300()
    s400()
}

fun exitElse(): Int {
    if (SDK_INT >= 33) {
        old()
    } else {
        return 0
    }
    return s200()
}

fun exitWhen() {
    when {
        SDK_INT < 33 -> return
    }
    s200()
}

fun exitError() {
    if (SDK_INT < 33) error("too old")
    s200()
}

fun exitInLambda() {
    if (SDK_INT < 33) return
    listOf(1).forEach { s200() }
    val o = object : Runnable {
        override fun run() {
            s200()
        }
    }
}

fun exitNested(flag: Boolean) {
    if (flag) {
        if (SDK_INT < 33) return
    }
    s200()
}

fun exitNotLeaving() {
    if (SDK_INT < 33) old()
    s200()
}

fun exitInLoop() {
    for (i in 0..3) {
        if (SDK_INT < 33) continue
        s200()
    }
}

fun variables() {
    val ok = SDK_INT >= 33
    if (ok) s200()
    if (!ok) return
    s200()
}

val topLevelOk = SDK_INT >= 33

fun topLevelVariable() {
    if (topLevelOk) s200()
}

fun isAtLeast33() = SDK_INT >= 33

fun hasSchema() = SDK_INT >= 33

fun methods() {
    if (isAtLeast33()) s200()
    if (isAtLeastT()) s200()
    if (hasSchema()) s200()
}

fun isAtLeastT() = true

fun inLambda() {
    if (SDK_INT >= 33) {
        listOf(1).forEach { s200() }
        run { s200() }
        val r = Runnable { s200() }
        val o = object : Runnable {
            val field = s200()

            override fun run() {
                s200()
            }
        }
        fun local() {
            s200()
        }
        class Local {
            fun f() = s200()
        }
    }
    listOf(1).forEach { s200() }
    listOf(1).map { n -> s200() + n }.forEach { s300() }
}

fun ifSupported(f: () -> Unit) {
    if (SDK_INT >= 33) f()
}

fun always(f: () -> Unit) {
    f()
}

fun throughFunction() {
    ifSupported { s200() }
    ifSupported { s300() }
    always { s200() }
    if (SDK_INT >= 33) always { s200() }
}

fun tryCatch() {
    try {
        s200()
    } catch (e: NoSuchMethodError) {
        s200()
    }
}
