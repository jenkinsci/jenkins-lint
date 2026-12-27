node {
    sh 'docker rm -f ${env.NAME} || true'
    sh script: '''
        if [ "${params.ENV}" = prod ]; then exit 1; fi
    ''', label: 'check'
    echo 'Built ${env.BUILD_URL}'
    bat 'build.cmd ${params.TARGET}'
}
