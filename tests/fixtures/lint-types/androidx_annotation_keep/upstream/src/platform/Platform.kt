package platform

@Suppress("PrivateApi", "DiscouragedPrivateApi")
fun callsPlatformReflectively(): Boolean {
    // No warning here since we don't shrink the platform
    try {
        val webViewFactoryClass = Class.forName("android.webkit.WebViewFactory") // OK
        val providerInstanceField =
            webViewFactoryClass.getDeclaredField("sProviderInstance") // OK
        providerInstanceField.isAccessible = true
        return providerInstanceField[null] != null
    } catch (e: Exception) {
        return false
    }
}
