package org.example

def checkout(String branch = 'main', int depth = 1) {
    sh "git fetch --depth ${depth} origin ${branch}"
}

return this
