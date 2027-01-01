pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        sleep '10'
      }
    }
  }
}
