pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                for (x in ['a']) {
                    echo x
                }
                while (true) {
                    echo 'x'
                }
                try {
                    echo 'x'
                } finally {
                    echo 'y'
                }
                switch (a) {
                    case 1: echo 'x'
                }
            }
        }
    }
}
