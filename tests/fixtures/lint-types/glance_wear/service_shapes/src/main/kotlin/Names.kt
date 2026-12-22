package s.names

import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService
import s.names.fake.AssociateWithGlanceWearWidget
import s.names.fake.Multi

@AssociateWithGlanceWearWidget class A : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
@Multi(androidx.glance.wear.AssociateWithGlanceWearWidget(GlanceWearWidget::class)) class B : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
class C @androidx.glance.wear.AssociateWithGlanceWearWidget(GlanceWearWidget::class) constructor() : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
class D { @androidx.glance.wear.AssociateWithGlanceWearWidget(GlanceWearWidget::class) companion object : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
public   open
class
    E : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
@Suppress(
    "x"
)
class  F: GlanceWearWidgetService(){ override val widget: GlanceWearWidget get() = TODO() }
/* 😀é */ class Gé : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
class /* 😀 */ `H 😀` : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() }
class I { companion
  /* c */ object
  : GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
class J { /** k */ companion object: GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
class K2 { public companion /* a */ object /* b */ Named: GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
class L2 { companion object `Quoted One`: GlanceWearWidgetService() { override val widget: GlanceWearWidget get() = TODO() } }
