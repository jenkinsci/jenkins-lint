pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        milestone '5'
        build job: 'a', quietPeriod: '5'
        junit testResults: 'a.xml', healthScaleFactor: '1'
      }
    }
  }
}
