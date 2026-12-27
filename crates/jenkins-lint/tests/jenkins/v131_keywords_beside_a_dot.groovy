pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    echo "Building $params.package in $env.as.x"
                    def name = package.name
                    echo "$def.x $trait.y ${name}"
                }
            }
        }
    }
}
