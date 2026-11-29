pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        timestamps(bogus: 1) { echo 'x' }
      }
    }
  }
}
