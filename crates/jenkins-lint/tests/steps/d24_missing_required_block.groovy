pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        timeout(unit: 'SECONDS') { echo 'x' }
      }
    }
  }
}
