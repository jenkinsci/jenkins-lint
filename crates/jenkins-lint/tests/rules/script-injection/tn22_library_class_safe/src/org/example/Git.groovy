package org.example

class Git implements Serializable {
    def steps

    Git(steps) {
        this.steps = steps
    }

    void checkout(String branch) {
        steps.withEnv(["BRANCH=${branch}"]) {
            steps.sh 'git checkout "$BRANCH"'
        }
    }

    void describe(String branch) {
        steps.echo "Branch ${branch}"
    }
}
