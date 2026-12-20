package fixtures.mapkeyiterationlookup

fun total(stock: Map<String, Int>): Int {
    var n = 0
    for (k in stock.keys) n += stock[k] ?: 0
    return n
}

fun printAll(stock: Map<String, Int>) {
    for (key in stock.keys) {
        val count = stock.getValue(key)
        println("$key=$count")
    }
}

fun eachLambda(stock: HashMap<String, Int>) {
    stock.keys.forEach { k -> println(k + stock[k]) }
}

fun eachIt(stock: Map<String, Long>) {
    stock.keys.forEach { println(stock.get(it)) }
}
