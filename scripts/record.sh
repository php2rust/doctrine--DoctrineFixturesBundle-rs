#!/usr/bin/env bash
# Record test vectors from the pinned releases in the PHP oracle.
#
# The recorder loads doctrine/doctrine-fixtures-bundle and its dependencies
# from a Composer install of oracle/composer.json, made in
# upstream/oracle-vendor/ with the composer:2 image on first use.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export MSYS_NO_PATHCONV=1
mount=$root
command -v cygpath > /dev/null && mount=$(cygpath -m "$root")
vendor=upstream/oracle-vendor
if [[ ! -f $vendor/vendor/autoload.php ]]; then
    mkdir -p "$vendor"
    cp oracle/composer.json "$vendor/composer.json"
    docker run --rm -v "$mount/$vendor:/app" -w /app composer:2 \
        install --no-interaction --no-dev --ignore-platform-reqs >&2
fi
mkdir -p oracle/out tests/data
out=tests/data/doctrine_fixtures_bundle.json
tmp=$(mktemp -p oracle/out)
trap 'rm -f "$tmp"' EXIT
docker compose -f oracle/compose.yaml run --rm -T -v "$mount/$vendor:/oracle:ro" \
    php oracle/recorders/doctrine_fixtures_bundle.php > "$tmp"
python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
mv "$tmp" "$out"
