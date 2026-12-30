package org.example

class Git implements Serializable {
    def steps

    Git(steps) {
        this.steps = steps
    }

    void push(String remote, String branch) {
        run("git push ${remote} ${branch}")
    }

    private void run(String command) {
        steps.sh command
    }
}
