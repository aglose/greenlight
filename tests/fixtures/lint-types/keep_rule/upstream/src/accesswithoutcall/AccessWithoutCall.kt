package accesswithoutcall

@Suppress("PrivateApi", "DiscouragedPrivateApi")
fun callReflectively(): Boolean {
    try {
        val webViewFactoryClass = Class.forName("androidx.webkit.WebViewFactory")
        val providerInstanceField =
            webViewFactoryClass.getDeclaredField("sProviderInstance")
        providerInstanceField.isAccessible = true
        return providerInstanceField[null] != null
    } catch (e: Exception) {
        return false
    }
}
