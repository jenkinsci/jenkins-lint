def call(a, b = '') {
    echo "$a"
    sh "one $a"
    sh "two $a $b"
    bat "three $a"
}
