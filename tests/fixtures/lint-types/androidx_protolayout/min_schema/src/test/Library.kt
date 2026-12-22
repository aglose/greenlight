package test

import androidx.wear.protolayout.ActionBuilders
import androidx.wear.protolayout.ColorBuilders.ColorProp
import androidx.wear.protolayout.DimensionBuilders
import androidx.wear.protolayout.DimensionBuilders.dp
import androidx.wear.protolayout.LayoutElementBuilders
import androidx.wear.protolayout.LayoutElementBuilders.ArcLine
import androidx.wear.protolayout.LayoutElementBuilders.Text
import androidx.wear.protolayout.ModifiersBuilders
import androidx.wear.protolayout.ModifiersBuilders.Clickable
import androidx.wear.protolayout.TypeBuilders.FloatProp
import androidx.wear.protolayout.TypeBuilders.StringLayoutConstraint
import androidx.wear.protolayout.TypeBuilders.StringProp
import androidx.wear.protolayout.expression.DynamicBuilders.DynamicBool
import androidx.wear.protolayout.expression.DynamicBuilders.DynamicFloat
import androidx.wear.protolayout.expression.DynamicBuilders.DynamicInstant
import androidx.wear.protolayout.expression.DynamicBuilders.DynamicInt32
import androidx.wear.protolayout.expression.DynamicBuilders.DynamicString
import androidx.wear.protolayout.expression.DynamicBuilders.DynamicZonedDateTime
import androidx.wear.protolayout.expression.PlatformHealthSources
import androidx.wear.protolayout.types.LayoutString
import androidx.wear.protolayout.types.asLayoutConstraint
import androidx.wear.protolayout.types.asLayoutString
import androidx.wear.protolayout.types.layoutString
import androidx.wear.protolayout.types.stringLayoutConstraint

// 1.0 API: silent.
fun old() {
    Text.Builder().setText("a").setMaxLines(2).build()
    ModifiersBuilders.Padding.Builder().setAll(dp(3f)).build()
}

fun heart(): DynamicString {
    val rate = PlatformHealthSources.heartRateBpm()
    return rate.format()
}

fun chain() {
    Text.Builder()
        .setText(
            StringProp.Builder("--")
                .setDynamicValue(PlatformHealthSources.heartRateBpm().format())
                .build(),
        )
        .setLayoutConstraintsForDynamicText(StringLayoutConstraint.Builder("000").build())
        .setMaxLines(1)
        .setMarqueeIterations(3)
        .build()
}

fun operators(a: DynamicInt32, b: DynamicInt32) {
    a + b
    a.plus(b)
    a + 3
    a - 1
    val c = a * b
    a.lt(b)
    a.eq(3)
    DynamicInt32.constant(3)
    DynamicInt32.constant(3).plus(4).times(2)
    val bool = DynamicBool.constant(true) and a.lt(3)
    -DynamicFloat.constant(3f)
    bool.negate()
}

fun properties(z: DynamicZonedDateTime, i: DynamicInstant, line: ArcLine) {
    z.year
    z.getYear()
    val m = z.month
    z.dayOfMonth.format()
    z?.hour
    with(z) {
        minute
        getMinute()
        this.second
    }
    line.arcDirection
    z.year.plus(z.month)
}

fun conditions(a: DynamicInt32) {
    DynamicInt32.onCondition(a.gt(3)).use(1).elseUse(2)
    DynamicString.onCondition(a.gt(3)).use("a").elseUse("b")
    DynamicString.constant("a").concat(DynamicString.constant("b"))
}

fun constructors() {
    LayoutElementBuilders.DashedArcLine.Builder()
    LayoutElementBuilders.FontVariationSetting.Builder("wght", 300f).build()
    LayoutElementBuilders.DashedArcLine.Builder().setThickness(3f).build()
    LayoutElementBuilders.ArcLine.Builder().setArcDirection(LayoutElementBuilders.ARC_DIRECTION_CLOCKWISE)
    val make = LayoutElementBuilders.DashedArcLine::Builder
    make()
}

fun kotlinTopLevel(s: DynamicString) {
    stringLayoutConstraint("000")
    "000".asLayoutConstraint()
    "abc".layoutString
    s.asLayoutString("abc", stringLayoutConstraint("000"))
}

fun statics() {
    DimensionBuilders.weight(3f)
    ModifiersBuilders.DefaultContentTransitions.fadeIn()
    Clickable.Builder().setMinimumClickableWidth(dp(3f)).setVisualFeedbackEnabled(false).build()
    FloatProp.Builder(1f).setDynamicValue(DynamicFloat.constant(1f)).build()
    ColorProp.Builder(1).build()
    ActionBuilders.LaunchAction.Builder().build()
}
