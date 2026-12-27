import groovy.transform.Field
package org.example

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
