// What says something about a value, and conversions to a number.
node {
    def t = env.CHANGE_TITLE
    sh "test ${t.size()} ${t.length()} ${t.isEmpty()} ${t.isBlank()} ${t.asBoolean()} ${t.toBoolean()}"
    sh "test ${t.isNumber()} ${t.isInteger()} ${t.isLong()} ${t.isDouble()} ${t.isFloat()} ${t.isBigInteger()} ${t.isBigDecimal()}"
    sh "test ${t.startsWith('a')} ${t.endsWith('a')} ${t.contains('a')} ${t.matches('a')} ${t.isCase('a')}"
    sh "test ${t.equals('a')} ${t.equalsIgnoreCase('a')} ${t.compareTo('a')} ${t.compareToIgnoreCase('a')} ${t.hashCode()}"
    sh "test ${t.count('a')} ${t.indexOf('a')} ${t.lastIndexOf('a')} ${t.any { it == 'a' }} ${t.every { it == 'a' }}"
    sh "test ${t.toInteger()} ${t.toLong()} ${t.toBigInteger()} ${t.toBigDecimal()} ${t.toDouble()} ${t.toFloat()}"
    sh "test ${t as int} ${t as long} ${t as double} ${t as float} ${t as boolean} ${t as BigDecimal}"
    sh "test ${t as Integer} ${t as Long} ${t as Double} ${t as Float} ${t as Boolean} ${t as BigInteger}"
    sh "test ${t.bytes.encodeBase64()} ${t.bytes.encodeBase64Url()} ${t.bytes.encodeHex()}"
}
