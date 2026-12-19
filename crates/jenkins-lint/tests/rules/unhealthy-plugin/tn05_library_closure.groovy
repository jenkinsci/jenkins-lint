@Library('product-pipelines-shared-library') _

pipeline {
    agent any
    stages {
        stage('Release') {
            steps {
                release(infrapool) { billOfMaterialsDirectory, assetDirectory ->
                    sh "cp dist/* ${assetDirectory}"
                }
            }
        }
    }
}
