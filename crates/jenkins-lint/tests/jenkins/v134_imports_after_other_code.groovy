def a = 1
@Deprecated
import groovy.json.JsonOutput

pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                echo JsonOutput.toJson([a: a])
            }
        }
    }
}

import java.util.regex.Pattern
