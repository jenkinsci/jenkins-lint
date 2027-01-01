// Names that nothing is known to have, and that are not close to one that
// is: a plugin of your own may have them.
pipeline {
    agent any
    options {
        teamsNotification()
    }
    triggers {
        eventTrigger(simpleMatch('x'))
    }
    parameters {
        imageParameter(name: 'IMAGE')
    }
    tools {
        python 'py3'
        sbt 'sbt1'
        'hudson.plugins.sonar.SonarRunnerInstallation' 'sonar'
    }
    stages {
        stage('Build') {
            steps {
                echo 'x'
            }
        }
    }
}
