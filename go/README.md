# Гостевые профили

HTTP API из [GUIDE.md](GUIDE.md) на Go и SQLite. Для сборки нужны Go 1.22 или новее и C-компилятор (Clang или GCC).

```sh
CGO_ENABLED=1 go run .
```

Сервер слушает `127.0.0.1:8080` и при старте создаёт `profiles.sqlite`. Параметры `-addr` и `-db` задают адрес и путь к базе. При запуске за HTTPS-прокси передайте `-secure-cookie`.

## Проверка API

```sh
curl -i -c cookies.txt http://127.0.0.1:8080/init
curl -i -b cookies.txt http://127.0.0.1:8080/profile
curl -i -b cookies.txt 'http://127.0.0.1:8080/profile/change-username?username=newUsername'
```

Успешные ответы содержат `id` и `username`, ошибки содержат `error`. Имя может включать буквы Unicode, цифры `0–9`, точку и подчёркивание. Регистр учитывается при проверке уникальности.

```sh
CGO_ENABLED=1 go test -race ./...
```
