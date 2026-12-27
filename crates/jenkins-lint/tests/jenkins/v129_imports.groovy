package org.example

import static java.util.Collections.*
import groovy.json.JsonSlurper as Json; import java.util.regex.Pattern

pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    echo 'a'
                }
            }
        }
    }
}
