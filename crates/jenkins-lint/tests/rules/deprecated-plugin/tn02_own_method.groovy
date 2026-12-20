def jacoco() {
    recordCoverage tools: [[parser: 'JACOCO']]
}

node {
    jacoco()
}
