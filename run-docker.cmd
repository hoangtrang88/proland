REM docker run --rm --name proland-local -p 8080:10000 -e PORT=10000 proland
docker run --rm --name proland-local -p 8080:10000 --env-file .env -e PORT=10000 proland