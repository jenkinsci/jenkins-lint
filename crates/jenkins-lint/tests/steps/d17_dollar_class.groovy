pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        step([$class: 'ArtifactArchiver', artifacts: 'a', bogus: 1])
      }
    }
  }
}
