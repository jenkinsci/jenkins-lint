pipeline {
    agent any
    stages {
        stage('Cause') {
            steps {
                script {
                    def cause = currentBuild.rawBuild.getCause(hudson.model.Cause$UserIdCause)
                    def log = currentBuild.getRawBuild().getLog(100)
                    echo "${cause} ${log}"
                }
            }
        }
    }
}
