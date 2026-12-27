node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def names = [TOKEN]
        names.with { name -> sh "echo ${name}" }
        lock(TOKEN) { name -> sh "echo ${name}" }
        ['a', 'b'].each { name -> sh "echo ${name}" }
    }
}
