node {
    def pipeline = { Map p, Closure body -> body(p) }
    pipeline([a: 1]) { p ->
        echo "inner ${p.a}"
    }
    timestamps {
        pipeline([a: 2]) { p ->
            echo "nested ${p.a}"
        }
    }
}
