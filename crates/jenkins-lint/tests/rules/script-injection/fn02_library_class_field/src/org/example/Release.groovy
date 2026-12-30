package org.example

class Release implements Serializable {
    def steps
    String tag

    Release(steps, String tag) {
        this.steps = steps
        this.tag = tag
    }

    void publish() {
        steps.sh "git push origin ${tag}"
    }
}
