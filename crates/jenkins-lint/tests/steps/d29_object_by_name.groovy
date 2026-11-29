pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        withDockerRegistry(registry: [url: 'b'], toolName: 'd') { echo 'x' }
      }
    }
  }
}
