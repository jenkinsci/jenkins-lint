node {
    withDockerContainer('maven@sha256:0123456789abcdef') { }
    withDockerContainer(image: params.IMAGE, args: '-u root') { }
    withDockerContainer(image: "node:${env.VERSION}") { }
    docker.build('org/app')
    withDockerContainer('org/app') { }
}
