pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        withDockerRegistry(url: 'b', zzz: 'c') { echo 'x' }
      }
    }
  }
}
