pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        withDockerRegistry(url: 'b', toolName: 'd') { echo 'x' }
      }
    }
  }
}
