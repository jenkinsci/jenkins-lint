pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        withDockerServer(uri: 'b', credentialsId: 'd') { echo 'x' }
      }
    }
  }
}
