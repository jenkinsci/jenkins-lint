pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        echo 'ok'
      }
    }
  }
  post { always { sh script: 'x', bogus: 1 } }
}
