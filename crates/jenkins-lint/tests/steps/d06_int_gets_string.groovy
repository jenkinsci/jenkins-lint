pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        sleep time: 'abc'
      }
    }
  }
}
