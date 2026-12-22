package test

import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder

//noinspection ProtoLayoutMinSchema
fun a() = need()

/** @noinspection ProtoLayoutMinSchema */
fun b() = need()

/*
 * noinspection ProtoLayoutMinSchema
 */
fun c() {
    need()
}

fun d() {
    //noinspection ProtoLayoutMinSchema
    need()
    need() //noinspection ProtoLayoutMinSchema
    need()

    need() + /* noinspection ProtoLayoutMinSchema */ need()
    listOf(1)
        //noinspection ProtoLayoutMinSchema
        .map { need() }
        .map { need() }
    if (need() > 1) //noinspection AndroidLintProtoLayoutMinSchema
        need()
    // noinspection ProtoLayoutMinSchema
    val x = listOf(
        need(),
        //noinspection ProtoLayoutMinSchema, NewApi
        need(),
        need(),
    )
    //noinspection all
    need()
    "noinspection ProtoLayoutMinSchema"
    need()
}

class E {
    /** Docs
     *  @noinspection ProtoLayoutMinSchema
     */
    @Deprecated("x")
    val a = need()

    //noinspection ProtoLayoutMinSchema

    val b = need()
    //noinspection ProtoLayoutMinSchema
    companion object { val c = need() }

    val d //noinspection ProtoLayoutMinSchema
        get() = need()
}

//noinspection ProtoLayoutMinSchema
class F(val a: Int = need()) { init { need() } }

class G(
    //noinspection ProtoLayoutMinSchema
    val a: Int = need(),
    val b: Int = need(),
) {
    //noinspection ProtoLayoutMinSchema
    init { need() }
    init { need() }
}

//noinspection ProtoLayoutPrimaryLayoutResponsive
fun h(d: DeviceParameters) = Builder(d)

fun i(d: DeviceParameters) {
    //noinspection ProtoLayoutPrimaryLayoutResponsive
    Builder(d)
    Builder(d)
}
