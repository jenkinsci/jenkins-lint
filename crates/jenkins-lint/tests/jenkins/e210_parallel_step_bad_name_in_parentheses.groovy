pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                parallel((params.NAME): { echo 'a' }, ("b${env.N}"): { echo 'b' })
            }
        }
        stage('B') {
            steps {
                parallel(('a'): 'x', ('b'): { })
            }
        }
        stage('C') {
            steps {
                parallel(('a'): { echo 'a' }, ('failFast'): 'yes')
            }
        }
        stage('D') {
            steps {
                parallel(('a'): { echo 'a' }, { echo 'b' })
            }
        }
    }
}
