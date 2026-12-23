```console
$ git init -q -b main
$ git commit --allow-empty -q -m Initial
$ git init --bare -q .git/example-remote.git
$ git remote add origin .git/example-remote.git
```

