def pipeline = { c -> c() }
pipeline { echo 'inner' }
node {
    pipeline { echo 'in node' }
}
