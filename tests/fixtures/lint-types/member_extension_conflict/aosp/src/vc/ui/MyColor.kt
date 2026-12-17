package vc.ui

import vc.view.MyView

@JvmInline
value class MyColor(val rgb: Int) {
  companion object {
    val White = MyColor(0xffffffff.toInt())
  }
}

fun MyView.setBackgroundColor(c: MyColor) = TODO()

fun colorWhite() = MyColor.White
