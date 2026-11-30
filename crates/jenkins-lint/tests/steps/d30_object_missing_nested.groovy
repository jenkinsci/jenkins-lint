pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        withDockerRegistry(credentialsId: 'a') { echo 'x' }
      }
    }
  }
}
