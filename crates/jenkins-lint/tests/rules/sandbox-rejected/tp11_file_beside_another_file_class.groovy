import com.example.File

node {
    File.createTempFile('a', 'b')
    java.io.File.createTempFile('a', 'b')
    new java.io.File('a')
}
