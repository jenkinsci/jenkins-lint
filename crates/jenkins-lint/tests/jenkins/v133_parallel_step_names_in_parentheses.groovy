pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                parallel(('a'): { echo 'a' }, (b): { echo 'b' }, ("c"): { echo 'c' }, d: { echo 'd' }, ('failFast'): true)
            }
        }
    }
}
