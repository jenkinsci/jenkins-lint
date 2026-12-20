node {
    sh 'mvn gatling:test'
    step([$class: 'GatlingPublisher', enabled: true])
}
