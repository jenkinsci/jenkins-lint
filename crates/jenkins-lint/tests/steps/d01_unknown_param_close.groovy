pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        junit testResultz: 'a.xml'
      }
    }
  }
}
