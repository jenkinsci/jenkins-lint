// The shell's own variables, and Maven's.
node {
    sh 'make $TARGET ${TARGET}'
    sh 'mvn -Dv=${project.version} ${parsedVersion.majorVersion}'
}
