node {
    timestamps {
        def pipeline = { c -> c() }
        pipeline { echo 'variable' }
    }
    pipeline { echo 'step' }
}
