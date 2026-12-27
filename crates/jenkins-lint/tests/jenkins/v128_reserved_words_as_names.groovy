pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    def options = [if: 1, default: 2, in: 'a']
                    echo "${options.default} $options.in ${null} \$null $this"
                    echo([catch: 1].toString())
                    while (options.if) { if (options) break else sleep 1 }
                }
            }
        }
    }
}
