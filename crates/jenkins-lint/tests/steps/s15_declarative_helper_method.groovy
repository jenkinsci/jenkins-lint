pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        script {
          notify('ok')
        }
      }
    }
  }
}

def notify(String status) {
    slackSendd message: status
}
