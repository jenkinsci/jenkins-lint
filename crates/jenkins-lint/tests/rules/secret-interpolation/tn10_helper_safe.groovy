def deploy(String pw) {
    sh 'deploy --password "$TOKEN"'
    echo "length ${pw.length()}"
}

def again(String pw) {
    again(pw)
}

node {
    withCredentials([string(credentialsId: 'deploy-token', variable: 'TOKEN')]) {
        deploy(TOKEN)
        again(TOKEN)
        publish(token: TOKEN, env: 'prod')
    }
    deploy('literal')
}

def show(String name) {
    echo name
}

def show(String name, String pw) {
    sh "show ${name}"
}

node {
    withCredentials([string(credentialsId: 'deploy-token', variable: 'TOKEN')]) {
        show(TOKEN)
        show('x', TOKEN)
    }
}

def publish(Map cfg) {
    sh "publish --env ${cfg.env} ${cfg['env']}"
    check(cfg)
}

def check(Map cfg) {
    sh "check ${cfg.get('env', 'dev')} ${cfg.region}"
}
