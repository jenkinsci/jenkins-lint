node {
    def oc = load 'ci/openshift.groovy'
    oc.openshiftBuild(bldCfg: 'frontend')
}
