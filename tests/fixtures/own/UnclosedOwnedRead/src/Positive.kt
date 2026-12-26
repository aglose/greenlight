package reads

import android.content.res.AssetManager
import android.content.res.Resources
import java.io.File

fun bytes(file: File) = file.inputStream().readBytes()
fun text(file: File) = file.reader().readText()
fun buffered(file: File) = file.bufferedReader().readText()
fun decoded(file: File) = file.inputStream().reader().readText()
fun raw(resources: Resources, id: Int) = resources.openRawResource(id).readBytes()
fun resourceText(resources: Resources, id: Int) = resources.openRawResource(id).reader().readText()
fun asset(assets: AssetManager) = assets.open("icon").readBytes()
fun assetText(assets: AssetManager) = assets.open("index").bufferedReader().readText()
