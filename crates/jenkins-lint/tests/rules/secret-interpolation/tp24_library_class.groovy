package org.example

class Deployer implements Serializable {
    private final def steps
    def script

    Deployer(steps) {
        super()
        this.steps = steps
    }

    void deploy(String host) {
        steps.withCredentials([steps.string(credentialsId: 'token', variable: 'TOKEN')]) {
            steps.sh "deploy ${steps.env.TOKEN}"
            this.script.sh(script: "deploy ${script.TOKEN}")
            upload(steps.env.TOKEN)
        }
    }

    private upload(String key) {
        steps.sh "upload ${key}"
    }

    abstract void check(String host);
}
