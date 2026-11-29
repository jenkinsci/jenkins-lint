pipeline {
  agent any
  options { timeout(time: 1, bogus: 2) }
  stages {
    stage('A') {
      steps {
        echo 'x'
      }
    }
  }
}
