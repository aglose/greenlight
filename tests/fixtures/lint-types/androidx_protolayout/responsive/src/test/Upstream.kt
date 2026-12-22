package test

import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.material.layouts.EdgeContentLayout
import androidx.wear.protolayout.material.layouts.PrimaryLayout

val params = DeviceParameters.Builder().build()

// The cases of the detector's own tests.
val layout = PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true).build()
val layoutWithFalse = PrimaryLayout.Builder(params)
    .setResponsiveContentInsetEnabled(false)
    .build()

class Good {
    val layout = PrimaryLayout.Builder(params)
        .setResponsiveContentInsetEnabled(true)
        .build()
    val edge = EdgeContentLayout.Builder(params)
        .setResponsiveContentInsetEnabled(true)
        .build()

    fun build(): PrimaryLayout {
        val l = PrimaryLayout.Builder(params)
            .setResponsiveContentInsetEnabled(true)
        return l.build()
    }

    fun update(): PrimaryLayout.Builder {
        return PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true)
    }

    fun build2() {
        update().build()
        update().setResponsiveContentInsetEnabled(false).build()
    }
}

class Bad {
    val layout = PrimaryLayout.Builder(params)
        .build()
    val layoutFalse = PrimaryLayout.Builder(params)
        .setResponsiveContentInsetEnabled(false)
        .build()
    val edge = EdgeContentLayout.Builder(params).build()
    val edgeFalse = EdgeContentLayout.Builder(params).setResponsiveContentInsetEnabled(false).build()

    fun buildFalse(): PrimaryLayout {
        val l = PrimaryLayout.Builder(params)
            .setResponsiveContentInsetEnabled(false)
        return l.build()
    }

    fun update() {
        val enabled = false
        PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(enabled)
    }

    fun build2(): PrimaryLayout {
        return PrimaryLayout.Builder(params).build()
    }

    fun doubleFalse() {
        PrimaryLayout.Builder(params)
            .setResponsiveContentInsetEnabled(true)
            .setResponsiveContentInsetEnabled(false)
    }

    fun create(): PrimaryLayout.Builder {
        return PrimaryLayout.Builder(params)
    }

    fun build() {
        create().setResponsiveContentInsetEnabled(true).build()
    }
}
