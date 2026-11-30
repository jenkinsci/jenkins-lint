pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        notARealStep 'x'
      }
    }
  }
}
