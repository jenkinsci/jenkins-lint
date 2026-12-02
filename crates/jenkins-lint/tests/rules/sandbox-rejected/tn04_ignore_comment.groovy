node {
    // jenkins-lint: ignore[sandbox-rejected] approved on our controller
    def jobs = Jenkins.instance.getAllItems()
    echo "${jobs.size()} jobs"
}
