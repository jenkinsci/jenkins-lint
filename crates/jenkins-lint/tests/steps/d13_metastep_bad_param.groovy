pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        archiveArtifacts artifacts: 'a', bogus: true
      }
    }
  }
}
