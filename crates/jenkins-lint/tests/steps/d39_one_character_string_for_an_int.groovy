pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        sleep '5'
        retry('3') { echo 'x' }
        timeout(time: '5') { echo 'x' }
      }
    }
  }
}
