package org.example

class Api implements Serializable {
    def steps

    Api(steps) {
        this.steps = steps
    }

    void publish(String token) {
        steps.sh "curl -H 'Authorization: Bearer ${token}' https://example.com/publish"
    }

    void publishAll(Map args) {
        steps.sh "curl -H 'Authorization: Bearer ${args.token}' https://example.com/publish"
    }
}
