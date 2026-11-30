pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        sleep time: 1, unit: 'YEARS'
      }
    }
  }
}
