pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        echoo 'x'
      }
    }
  }
}
