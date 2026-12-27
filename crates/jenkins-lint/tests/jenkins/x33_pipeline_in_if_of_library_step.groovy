def call(x) {
    if (x) {
        pipeline {
            stages {
                stage('A') {
                    steps {
                        echo 'a'
                    }
                }
            }
        }
    }
}
