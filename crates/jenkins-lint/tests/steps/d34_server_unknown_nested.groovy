pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        withDockerServer(uri: 'b', zzz: 'd') { echo 'x' }
      }
    }
  }
}
