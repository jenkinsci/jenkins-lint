import com.example.File

node {
    File.createTempFile('a', 'b')
    File.listRoots()
    new File('a')
}
