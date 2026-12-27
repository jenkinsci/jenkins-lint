// Every method that passes an item to a closure.
node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        [TOKEN].each { sh "a ${it}" }
        [TOKEN].eachWithIndex { t, i -> sh "b ${t} ${i}" }
        [TOKEN].collect { sh "c ${it}" }
        [TOKEN].collectEntries { sh "d ${it}" }
        [TOKEN].find { sh "e ${it}" }
        [TOKEN].findAll { sh "f ${it}" }
        [TOKEN].any { sh "g ${it}" }
        [TOKEN].every { sh "h ${it}" }
        for (t in [TOKEN]) {
            sh "i ${t}"
        }
    }
}
