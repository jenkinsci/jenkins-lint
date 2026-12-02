node {
    def jobs = Jenkins.instance.getAllItems()
    def same = jenkins.model.Jenkins.getInstance()
    def again = Jenkins.get()
    def old = Hudson.instance
    echo "${jobs.size()} jobs"
}
