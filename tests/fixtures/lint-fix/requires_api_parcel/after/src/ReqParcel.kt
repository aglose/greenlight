package com.example.reqparcel

import android.annotation.TargetApi
import android.os.Build
import android.os.Parcel
import android.os.Parcelable

@androidx.annotation.RequiresApi(Build.VERSION_CODES.O)
fun needsOreo() {}

@androidx.annotation.RequiresApi(28)
fun needsPie() {}

class MyParcel : Parcelable {
    override fun describeContents() = 0
    override fun writeToParcel(dest: Parcel, flags: Int) {}
    companion object {
        @JvmField
        val CREATOR: Parcelable.Creator<MyParcel> = object : Parcelable.Creator<MyParcel> {
            override fun createFromParcel(source: Parcel) = MyParcel()
            override fun newArray(size: Int) = arrayOfNulls<MyParcel>(size)
        }
    }
}
