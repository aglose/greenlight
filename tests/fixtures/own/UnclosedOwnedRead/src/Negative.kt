package reads

import android.content.ContentResolver
import android.content.res.AssetManager
import android.content.res.Resources
import android.net.Uri
import java.io.File
import java.io.FileDescriptor
import java.io.FileInputStream
import java.io.InputStream
import java.io.Reader

fun bytesDirect(file: File) = file.readBytes()
fun textDirect(file: File) = file.readText()
fun existing(stream: InputStream) = stream.readBytes()
fun reader(input: Reader) = input.readText()
fun wrapped(stream: InputStream) = stream.bufferedReader().readText()
fun memory(text: String) = text.byteInputStream().readBytes()
fun descriptor(fd: FileDescriptor) = FileInputStream(fd).readBytes()
fun constructor(file: File) = FileInputStream(file).readBytes()
fun resolver(r: ContentResolver, uri: Uri) = r.openInputStream(uri)?.readBytes()
fun safely(file: File) = file.inputStream().use { it.readBytes() }
fun closed(file: File) = file.bufferedReader().use { it.readText() }
fun protectedRaw(r: Resources) = r.openRawResource(1).use { it.readBytes() }
fun protectedAsset(a: AssetManager) = a.open("asset").use { it.reader().readText() }
fun escaping(file: File, save: (InputStream) -> Unit) = file.inputStream().also(save).readBytes()
fun explicit(file: File) = file.reader(Charsets.UTF_16).readText()
fun assigned(file: File): String {
    val reader = file.bufferedReader()
    return try { reader.readText() } finally { reader.close() }
}

class Custom {
    fun open(name: String) = name.byteInputStream()
    fun openRawResource(id: Int) = id.toString().byteInputStream()
}
fun unknown(c: Custom) = c.open("asset").readBytes()
fun another(c: Custom) = c.openRawResource(1).reader().readText()
