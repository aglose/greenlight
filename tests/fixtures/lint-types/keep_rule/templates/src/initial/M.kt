package initial

const val CS = "c.s"
val TS = "t.s"
const val CC = 'c'
const val CN = 3
val TN = 4
const val CB = false
object O { val S = "o.s"; const val N = 9 }
val a00 = "${CN}${CN}"
const val c00 = "${CN}${CN}"
val a01 = "${CC}${CC}"
const val c01 = "${CC}${CC}"
val a02 = "${CS}${CN}"
const val c02 = "${CS}${CN}"
val a03 = "${CN}${CS}"
const val c03 = "${CN}${CS}"
val a04 = "${CN}${CN}${CS}"
const val c04 = "${CN}${CN}${CS}"
val a05 = "${CC}${CC}${CS}"
const val c05 = "${CC}${CC}${CS}"
val a06 = "${CN}${CN}t"
const val c06 = "${CN}${CN}t"
val a07 = "${CC}${CC}t"
const val c07 = "${CC}${CC}t"
val a08 = "t${CN}${CN}"
const val c08 = "t${CN}${CN}"
val a09 = "${TS}${CN}"
val a10 = "${CN}${TS}"
val a11 = "t${TS}${CN}"
val a12 = "t${TN}${CN}"
val a13 = "${TS}${TN}"
val a14 = "${TN}${TN}"
val a15 = "${CC}${CN}t"
const val c15 = "${CC}${CN}t"
val a16 = "${CN}${CC}${TS}"
val a17 = "${TS}${TS}"
val a18 = "t${O.N}"
const val c18 = "t${O.N}"
val a19 = "${CS}${CB}"
const val c19 = "${CS}${CB}"
val a20 = "${CB}${CB}"
const val c20 = "${CB}${CB}"
val a21 = "t${CB}"
const val c21 = "t${CB}"
val a22 = "t${true}${7}"
const val c22 = "t${true}${7}"
val a23 = "${true}${7}t"
const val c23 = "${true}${7}t"
val a24 = "${CS}${null}"
val a25 = "$CS\n"
const val c25 = "$CS\n"
val a26 = "${CS}."+CN
const val c26 = "${CS}."+CN
val a27 = "${CN}"+"t"
const val c27 = "${CN}"+"t"
val a28 = "${CN}${CN}"+"t"
const val c28 = "${CN}${CN}"+"t"
val a29 = ("${CN}"+"t")
const val c29 = ("${CN}"+"t")
class M {
    val d00 = "${CN}${CN}"
    private val e00 = "${CN}${CN}"
    val d01 = "${CC}${CC}"
    private val e01 = "${CC}${CC}"
    val d02 = "${CS}${CN}"
    private val e02 = "${CS}${CN}"
    val d03 = "${CN}${CS}"
    private val e03 = "${CN}${CS}"
    val d04 = "${CN}${CN}${CS}"
    private val e04 = "${CN}${CN}${CS}"
    val d05 = "${CC}${CC}${CS}"
    private val e05 = "${CC}${CC}${CS}"
    val d06 = "${CN}${CN}t"
    private val e06 = "${CN}${CN}t"
    val d07 = "${CC}${CC}t"
    private val e07 = "${CC}${CC}t"
    val d08 = "t${CN}${CN}"
    private val e08 = "t${CN}${CN}"
    val d09 = "${TS}${CN}"
    private val e09 = "${TS}${CN}"
    val d10 = "${CN}${TS}"
    private val e10 = "${CN}${TS}"
    val d11 = "t${TS}${CN}"
    private val e11 = "t${TS}${CN}"
    val d12 = "t${TN}${CN}"
    private val e12 = "t${TN}${CN}"
    val d13 = "${TS}${TN}"
    private val e13 = "${TS}${TN}"
    val d14 = "${TN}${TN}"
    private val e14 = "${TN}${TN}"
    val d15 = "${CC}${CN}t"
    private val e15 = "${CC}${CN}t"
    val d16 = "${CN}${CC}${TS}"
    private val e16 = "${CN}${CC}${TS}"
    val d17 = "${TS}${TS}"
    private val e17 = "${TS}${TS}"
    val d18 = "t${O.N}"
    private val e18 = "t${O.N}"
    val d19 = "${CS}${CB}"
    private val e19 = "${CS}${CB}"
    val d20 = "${CB}${CB}"
    private val e20 = "${CB}${CB}"
    val d21 = "t${CB}"
    private val e21 = "t${CB}"
    val d22 = "t${true}${7}"
    private val e22 = "t${true}${7}"
    val d23 = "${true}${7}t"
    private val e23 = "${true}${7}t"
    val d24 = "${CS}${null}"
    private val e24 = "${CS}${null}"
    val d25 = "$CS\n"
    private val e25 = "$CS\n"
    val d26 = "${CS}."+CN
    private val e26 = "${CS}."+CN
    val d27 = "${CN}"+"t"
    private val e27 = "${CN}"+"t"
    val d28 = "${CN}${CN}"+"t"
    private val e28 = "${CN}${CN}"+"t"
    val d29 = ("${CN}"+"t")
    private val e29 = ("${CN}"+"t")
    companion object {
        val h00 = "${CN}${CN}"
        val h01 = "${CC}${CC}"
        val h02 = "${CS}${CN}"
        val h03 = "${CN}${CS}"
        val h04 = "${CN}${CN}${CS}"
        val h05 = "${CC}${CC}${CS}"
        val h06 = "${CN}${CN}t"
        val h07 = "${CC}${CC}t"
        val h08 = "t${CN}${CN}"
        val h09 = "${TS}${CN}"
        val h10 = "${CN}${TS}"
        val h11 = "t${TS}${CN}"
        val h12 = "t${TN}${CN}"
        val h13 = "${TS}${TN}"
        val h14 = "${TN}${TN}"
        val h15 = "${CC}${CN}t"
        val h16 = "${CN}${CC}${TS}"
        val h17 = "${TS}${TS}"
        val h18 = "t${O.N}"
        val h19 = "${CS}${CB}"
        val h20 = "${CB}${CB}"
        val h21 = "t${CB}"
        val h22 = "t${true}${7}"
        val h23 = "${true}${7}t"
        val h24 = "${CS}${null}"
        val h25 = "$CS\n"
        val h26 = "${CS}."+CN
        val h27 = "${CN}"+"t"
        val h28 = "${CN}${CN}"+"t"
        val h29 = ("${CN}"+"t")
    }
    fun f0001() { Class.forName("${CN}${CN}") }
    fun f0002() { Class.forName(a00) }
    fun f0003() { Class.forName(c00) }
    fun f0006() { Class.forName(this.d00) }
    fun f0007() { Class.forName(e00) }
    fun f0009() { Class.forName(M.h00) }
    fun f0013() { Class.forName("${CC}${CC}") }
    fun f0014() { Class.forName(a01) }
    fun f0015() { Class.forName(c01) }
    fun f0018() { Class.forName(this.d01) }
    fun f0019() { Class.forName(e01) }
    fun f0021() { Class.forName(M.h01) }
    fun f0025() { Class.forName("${CS}${CN}") }
    fun f0026() { Class.forName(a02) }
    fun f0027() { Class.forName(c02) }
    fun f0030() { Class.forName(this.d02) }
    fun f0031() { Class.forName(e02) }
    fun f0033() { Class.forName(M.h02) }
    fun f0037() { Class.forName("${CN}${CS}") }
    fun f0038() { Class.forName(a03) }
    fun f0039() { Class.forName(c03) }
    fun f0042() { Class.forName(this.d03) }
    fun f0043() { Class.forName(e03) }
    fun f0045() { Class.forName(M.h03) }
    fun f0049() { Class.forName("${CN}${CN}${CS}") }
    fun f0050() { Class.forName(a04) }
    fun f0051() { Class.forName(c04) }
    fun f0054() { Class.forName(this.d04) }
    fun f0055() { Class.forName(e04) }
    fun f0057() { Class.forName(M.h04) }
    fun f0061() { Class.forName("${CC}${CC}${CS}") }
    fun f0062() { Class.forName(a05) }
    fun f0063() { Class.forName(c05) }
    fun f0066() { Class.forName(this.d05) }
    fun f0067() { Class.forName(e05) }
    fun f0069() { Class.forName(M.h05) }
    fun f0073() { Class.forName("${CN}${CN}t") }
    fun f0074() { Class.forName(a06) }
    fun f0075() { Class.forName(c06) }
    fun f0078() { Class.forName(this.d06) }
    fun f0079() { Class.forName(e06) }
    fun f0081() { Class.forName(M.h06) }
    fun f0085() { Class.forName("${CC}${CC}t") }
    fun f0086() { Class.forName(a07) }
    fun f0087() { Class.forName(c07) }
    fun f0090() { Class.forName(this.d07) }
    fun f0091() { Class.forName(e07) }
    fun f0093() { Class.forName(M.h07) }
    fun f0097() { Class.forName("t${CN}${CN}") }
    fun f0098() { Class.forName(a08) }
    fun f0099() { Class.forName(c08) }
    fun f0102() { Class.forName(this.d08) }
    fun f0103() { Class.forName(e08) }
    fun f0105() { Class.forName(M.h08) }
    fun f0109() { Class.forName("${TS}${CN}") }
    fun f0110() { Class.forName(a09) }
    fun f0112() { Class.forName(this.d09) }
    fun f0113() { Class.forName(e09) }
    fun f0115() { Class.forName(M.h09) }
    fun f0119() { Class.forName("${CN}${TS}") }
    fun f0120() { Class.forName(a10) }
    fun f0122() { Class.forName(this.d10) }
    fun f0123() { Class.forName(e10) }
    fun f0125() { Class.forName(M.h10) }
    fun f0129() { Class.forName("t${TS}${CN}") }
    fun f0130() { Class.forName(a11) }
    fun f0132() { Class.forName(this.d11) }
    fun f0133() { Class.forName(e11) }
    fun f0135() { Class.forName(M.h11) }
    fun f0139() { Class.forName("t${TN}${CN}") }
    fun f0140() { Class.forName(a12) }
    fun f0142() { Class.forName(this.d12) }
    fun f0143() { Class.forName(e12) }
    fun f0145() { Class.forName(M.h12) }
    fun f0149() { Class.forName("${TS}${TN}") }
    fun f0150() { Class.forName(a13) }
    fun f0152() { Class.forName(this.d13) }
    fun f0153() { Class.forName(e13) }
    fun f0155() { Class.forName(M.h13) }
    fun f0159() { Class.forName("${TN}${TN}") }
    fun f0160() { Class.forName(a14) }
    fun f0162() { Class.forName(this.d14) }
    fun f0163() { Class.forName(e14) }
    fun f0165() { Class.forName(M.h14) }
    fun f0169() { Class.forName("${CC}${CN}t") }
    fun f0170() { Class.forName(a15) }
    fun f0171() { Class.forName(c15) }
    fun f0174() { Class.forName(this.d15) }
    fun f0175() { Class.forName(e15) }
    fun f0177() { Class.forName(M.h15) }
    fun f0181() { Class.forName("${CN}${CC}${TS}") }
    fun f0182() { Class.forName(a16) }
    fun f0184() { Class.forName(this.d16) }
    fun f0185() { Class.forName(e16) }
    fun f0187() { Class.forName(M.h16) }
    fun f0191() { Class.forName("${TS}${TS}") }
    fun f0192() { Class.forName(a17) }
    fun f0194() { Class.forName(this.d17) }
    fun f0195() { Class.forName(e17) }
    fun f0197() { Class.forName(M.h17) }
    fun f0201() { Class.forName("t${O.N}") }
    fun f0202() { Class.forName(a18) }
    fun f0203() { Class.forName(c18) }
    fun f0206() { Class.forName(this.d18) }
    fun f0207() { Class.forName(e18) }
    fun f0209() { Class.forName(M.h18) }
    fun f0213() { Class.forName("${CS}${CB}") }
    fun f0214() { Class.forName(a19) }
    fun f0215() { Class.forName(c19) }
    fun f0218() { Class.forName(this.d19) }
    fun f0219() { Class.forName(e19) }
    fun f0221() { Class.forName(M.h19) }
    fun f0225() { Class.forName("${CB}${CB}") }
    fun f0226() { Class.forName(a20) }
    fun f0227() { Class.forName(c20) }
    fun f0230() { Class.forName(this.d20) }
    fun f0231() { Class.forName(e20) }
    fun f0233() { Class.forName(M.h20) }
    fun f0237() { Class.forName("t${CB}") }
    fun f0238() { Class.forName(a21) }
    fun f0239() { Class.forName(c21) }
    fun f0242() { Class.forName(this.d21) }
    fun f0243() { Class.forName(e21) }
    fun f0245() { Class.forName(M.h21) }
    fun f0249() { Class.forName("t${true}${7}") }
    fun f0250() { Class.forName(a22) }
    fun f0251() { Class.forName(c22) }
    fun f0254() { Class.forName(this.d22) }
    fun f0255() { Class.forName(e22) }
    fun f0257() { Class.forName(M.h22) }
    fun f0261() { Class.forName("${true}${7}t") }
    fun f0262() { Class.forName(a23) }
    fun f0263() { Class.forName(c23) }
    fun f0266() { Class.forName(this.d23) }
    fun f0267() { Class.forName(e23) }
    fun f0269() { Class.forName(M.h23) }
    fun f0273() { Class.forName("${CS}${null}") }
    fun f0274() { Class.forName(a24) }
    fun f0276() { Class.forName(this.d24) }
    fun f0277() { Class.forName(e24) }
    fun f0279() { Class.forName(M.h24) }
    fun f0283() { Class.forName("$CS\n") }
    fun f0284() { Class.forName(a25) }
    fun f0285() { Class.forName(c25) }
    fun f0288() { Class.forName(this.d25) }
    fun f0289() { Class.forName(e25) }
    fun f0291() { Class.forName(M.h25) }
    fun f0295() { Class.forName("${CS}."+CN) }
    fun f0296() { Class.forName(a26) }
    fun f0297() { Class.forName(c26) }
    fun f0300() { Class.forName(this.d26) }
    fun f0301() { Class.forName(e26) }
    fun f0303() { Class.forName(M.h26) }
    fun f0307() { Class.forName("${CN}"+"t") }
    fun f0308() { Class.forName(a27) }
    fun f0309() { Class.forName(c27) }
    fun f0312() { Class.forName(this.d27) }
    fun f0313() { Class.forName(e27) }
    fun f0315() { Class.forName(M.h27) }
    fun f0319() { Class.forName("${CN}${CN}"+"t") }
    fun f0320() { Class.forName(a28) }
    fun f0321() { Class.forName(c28) }
    fun f0324() { Class.forName(this.d28) }
    fun f0325() { Class.forName(e28) }
    fun f0327() { Class.forName(M.h28) }
    fun f0331() { Class.forName(("${CN}"+"t")) }
    fun f0332() { Class.forName(a29) }
    fun f0333() { Class.forName(c29) }
    fun f0336() { Class.forName(this.d29) }
    fun f0337() { Class.forName(e29) }
    fun f0339() { Class.forName(M.h29) }
}
