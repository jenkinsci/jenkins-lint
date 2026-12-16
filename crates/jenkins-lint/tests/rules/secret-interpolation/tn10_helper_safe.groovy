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
