// The classes behind string(...), choice(...) and the other parameters.
properties([
    [$class: 'ParametersDefinitionProperty', parameterDefinitions: [
        [$class: 'StringParameterDefinition', name: 'VERSION'],
        [$class: 'TextParameterDefinition', name: 'NOTES'],
        [$class: 'PasswordParameterDefinition', name: 'PIN'],
        [$class: 'ChoiceParameterDefinition', name: 'TARGET', choices: 'dev\nprod'],
        [$class: 'BooleanParameterDefinition', name: 'DRY_RUN'],
    ]]
])

node {
    sh "deploy ${params.VERSION} ${params.NOTES} ${params.PIN}"
    sh "deploy ${params.TARGET} ${params.DRY_RUN}"
}
