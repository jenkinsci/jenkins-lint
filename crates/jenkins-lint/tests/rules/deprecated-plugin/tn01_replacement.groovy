node {
    sh 'make coverage'
    recordCoverage tools: [[parser: 'COBERTURA', pattern: 'coverage.xml']]
}
