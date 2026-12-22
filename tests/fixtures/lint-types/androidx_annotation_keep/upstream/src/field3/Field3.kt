package field3
fun accessField(o: Any) {
    Class.forName("androidx.api.Printer")
        .getDeclaredField("SPOOL_SIZE")
        .get(o)
}
