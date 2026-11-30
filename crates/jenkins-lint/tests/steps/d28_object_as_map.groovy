pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        withDockerRegistry([credentialsId: 'a', url: 'b']) { echo 'x' }
      }
    }
  }
}
