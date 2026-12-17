package vc.use

import vc.ui.MyColor
import vc.ui.colorWhite
import vc.ui.setBackgroundColor
import vc.view.MyView

fun test(v: MyView, c: MyColor) {
  v.setBackgroundColor(42) // Member
  v.setBackgroundColor(c) // Extension
  v.setBackgroundColor(colorWhite()) // Extension
}
