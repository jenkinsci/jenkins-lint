node {
    docker.image('maven').inside {
        sh 'mvn -v'
    }
    echo env.BRANCH_NAME
}
