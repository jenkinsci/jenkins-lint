pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        script { sh script: 'x', bogus: 1 }
      }
    }
  }
}
