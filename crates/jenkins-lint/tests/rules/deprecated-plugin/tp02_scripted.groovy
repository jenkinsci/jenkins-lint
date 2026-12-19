node {
    sh 'make coverage'
    cobertura coberturaReportFile: 'coverage.xml'
}
