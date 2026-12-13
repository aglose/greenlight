package sample

fun use(value: Any?) = value

fun broken(input: Missing, ok: String) {
    use(input)
    use(missingName)
    unresolvedCall(input)
    use(ok)
}
