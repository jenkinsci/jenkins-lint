package org.example

class Tools {
    static void tag(script, String name) {
        script.sh "git tag ${name}"
    }
}
