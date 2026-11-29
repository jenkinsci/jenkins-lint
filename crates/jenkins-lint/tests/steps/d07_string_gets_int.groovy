pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        echo message: 5
      }
    }
  }
}
