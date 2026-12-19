def openshiftBuild(Map args) {
    sh "oc start-build ${args.bldCfg} --follow"
}

node {
    openshiftBuild bldCfg: 'frontend'
}
