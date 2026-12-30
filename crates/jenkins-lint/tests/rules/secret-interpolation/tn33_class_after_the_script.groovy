// A class below the script reads its own fields, not the script's variables.
node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        auth = "--token ${TOKEN}"
        region = TOKEN
    }
    new Client(steps: this).deploy()
}

class Base {
    String region = 'eu'
}

class Client extends Base {
    def steps

    void deploy() {
        steps.sh "deploy ${auth} ${region}"
    }

    String auth = '--anonymous'
}
