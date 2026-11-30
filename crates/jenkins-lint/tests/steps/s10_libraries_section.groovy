pipeline {
  agent any
  libraries {
    lib('my-lib')
  }
  stages {
    stage('A') {
      steps {
        buildPlugin()
      }
    }
  }
}
