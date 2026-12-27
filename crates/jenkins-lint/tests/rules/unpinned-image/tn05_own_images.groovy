node {
    docker.image('org/app').push('latest')
    docker.image('org/app:1').tag('2')
    docker.build('org/web')
    docker.image('org/web').inside { sh 'make' }
    docker.build("org/api:${env.BUILD_ID}")
    docker.image('org/api:ci').inside { sh 'make' }
    sh 'docker build --pull -t localhost:5000/tests:latest .'
    docker.image('localhost:5000/tests').inside { sh 'make' }
}
