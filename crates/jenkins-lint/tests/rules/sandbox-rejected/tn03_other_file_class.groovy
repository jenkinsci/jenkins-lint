import com.example.ci.File

node {
    def f = new File('VERSION')
    echo f.name
}
