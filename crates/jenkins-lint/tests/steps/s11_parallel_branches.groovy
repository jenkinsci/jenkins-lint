parallel linux: {
    node('linux') { shh 'make' }
}, windows: {
    node('windows') { bat 'make' }
}, failFast: true
