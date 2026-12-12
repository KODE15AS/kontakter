#!/usr/bin/env bash
# Sjekken til Prosjektet: statiske prøver, bygging (svelte-check, vitest,
# Vite og Rust) og Rust-prøvene mot en midlertidig PostgreSQL 18.
# Grønn når den avslutter med 0. Feiler den, skrives slutten av utskriften
# (60 linjer), så det går fram hvilket ledd som feilet.
#
# Alt som startes i Docker har navn med «kontakter-sjekk» og fjernes av
# `trap`, også når noe feiler. Sjekken bruker aldri .env, postgres,
# postgres-nett eller drengr-nett. SJEKK_TVING_FEIL=1 avbryter med 1 rett
# etter at databasen er startet, for å prøve ryddingen.
set -uo pipefail
cd "$(dirname "$0")"

N=$$
NETT="kontakter-sjekk-nett-$N"
VOLUM="kontakter-sjekk-data-$N"
DB="kontakter-sjekk-db-$N"
PROVE="kontakter-sjekk-prove-$N"
LOGG=$(mktemp)

rydd() {
  docker rm -fv "$PROVE" >/dev/null 2>&1 || true
  docker rm -fv "$DB" >/dev/null 2>&1 || true
  docker network rm "$NETT" >/dev/null 2>&1 || true
  docker volume rm -f "$VOLUM" >/dev/null 2>&1 || true
  # Imaget fra byggingen. Byggecachen blir stående, så neste sjekk går fort.
  docker image rm -f kontakter-sjekk:latest >/dev/null 2>&1 || true
  rm -f "$LOGG"
}
trap rydd EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

rod() {
  echo "Sjekken er rød: $1"
  exit 1
}

vis_slutten() {
  tail -n 60 "$LOGG"
}

# --- 1. Statiske prøver ---------------------------------------------------
statisk() {
  local feil=0
  # Ingen adresse fra roten i flaten.
  if grep -rnE "src=\"/|href=\"/|fetch\('/|'/api" frontend/index.html frontend/src; then
    echo "Adresse fra roten i flaten (bruk relative adresser)."; feil=1
  fi
  # var(--…) bare med --k15-.
  if grep -rhoE 'var\(--[a-z0-9-]+' frontend/src | grep -v -- '--k15-'; then
    echo "var(--…) som ikke er --k15-."; feil=1
  fi
  # compose.yaml.
  grep -q '127.0.0.1:8000:8000' compose.yaml || { echo "compose.yaml mangler porten 127.0.0.1:8000:8000."; feil=1; }
  for nett in drengr-nett postgres-nett; do
    awk -v n="$nett" '
      /^networks:/ { top=1; next }
      top && $0 ~ "^  "n":" { inn=1; next }
      top && inn && /external: true/ { ok=1 }
      top && /^  [a-z]/ && $0 !~ "^  "n":" { inn=0 }
      END { exit ok ? 0 : 1 }' compose.yaml || { echo "compose.yaml: $nett er ikke external."; feil=1; }
  done
  if grep -qE '^\s*volumes:|^volumes:' compose.yaml; then
    echo "compose.yaml har volumes."; feil=1
  fi
  grep -q 'env_file: .env' compose.yaml || { echo "compose.yaml mangler env_file: .env."; feil=1; }
  # compose.prove.yaml.
  if grep -qE 'env_file|postgres-nett|drengr-nett' compose.prove.yaml; then
    echo "compose.prove.yaml har env_file, postgres-nett eller drengr-nett."; feil=1
  fi
  if grep -o '\${[^}]*' compose.prove.yaml | grep -v '^\${PROVE_NOKKEL_URL'; then
    echo "compose.prove.yaml har interpolasjon utenom PROVE_NOKKEL_URL."; feil=1
  fi
  # .env i Git.
  if [ -n "$(git ls-files .env)" ]; then
    echo ".env er i Git."; feil=1
  fi
  # Overtakelsen: dokumentene. Filene kan byttes ut med SJEKK_README,
  # SJEKK_ENV_EKSEMPEL, SJEKK_PEKERE og SJEKK_KODE15_CSS for å prøve at
  # prøvene feiler.
  local readme="${SJEKK_README:-README.md}"
  local env_eks="${SJEKK_ENV_EKSEMPEL:-.env.example}"
  local pekere="${SJEKK_PEKERE:-handover/2026-12-09-pekere-etappe-1.md}"
  local css="${SJEKK_KODE15_CSS:-web/kode15.css}"
  # README: «## Lenker» er den første ##-overskriften.
  if [ "$(grep -m1 '^## ' "$readme" 2>/dev/null)" != "## Lenker" ]; then
    echo "README.md: «## Lenker» må være den første ##-overskriften (rett etter introen)."; feil=1
  fi
  # README: avsnitt om backup som nevner Drengen postgres.
  if ! awk '/^## /{inn = ($0 ~ /^## Backup/)} inn && /postgres/{ok=1} END{exit ok?0:1}' "$readme" 2>/dev/null; then
    echo "README.md: mangler «## Backup» som nevner Drengen postgres."; feil=1
  fi
  # .env.example: alle elleve variablene.
  local antall
  antall=$(grep -cE '^(DATABASE_URL|BASE_URL|COOKIE_SECURE|GATEWAYAPI_TOKEN|SMS_SENDER|SMS_AKTIV|TJENESTE_TOKEN|NOKKEL_URL|NOKKEL_TOKEN|REGNSKAPSSJEF_URL|REGNSKAPSSJEF_TOKEN)=' "$env_eks" 2>/dev/null)
  if [ "${antall:-0}" != "11" ]; then
    echo ".env.example: har ${antall:-0} av de 11 variablene (DATABASE_URL, BASE_URL, COOKIE_SECURE, GATEWAYAPI_TOKEN, SMS_SENDER, SMS_AKTIV, TJENESTE_TOKEN, NOKKEL_URL, NOKKEL_TOKEN, REGNSKAPSSJEF_URL, REGNSKAPSSJEF_TOKEN)."; feil=1
  fi
  # Fila med pekere.
  if [ ! -f "$pekere" ]; then
    echo "$pekere finnes ikke."; feil=1
  else
    for ord in deploi-dns web-gateway raven-platform nokkel; do
      grep -q -- "$ord" "$pekere" || { echo "$pekere nevner ikke «$ord»."; feil=1; }
    done
  fi
  # Web-profilen er uendret (sha256 av web/kode15.css slik den ble levert).
  local kode15_sha="406b83648ad4914d7dc7c1aa01a7253c6aaf517889e7b11a85675ecd3342229b"
  if [ "$(sha256sum "$css" 2>/dev/null | cut -d' ' -f1)" != "$kode15_sha" ]; then
    echo "web/kode15.css er endret (KODE15s profil endres ikke her)."; feil=1
  fi
  return $feil
}
echo "== Statiske prøver"
statisk >"$LOGG" 2>&1 || { vis_slutten; rod "de statiske prøvene feilet."; }
echo "Statiske prøver: i orden."

# --- 2. Bygget ------------------------------------------------------------
# Trinnet «flate» kjører npm run check, npm run test og npm run build, og
# trinnet «prove» kompilerer Rust-prøvene.
echo "== Bygger (svelte-check, vitest, Vite og Rust)"
if ! docker build --progress=plain --target prove -t kontakter-sjekk:latest . >"$LOGG" 2>&1; then
  vis_slutten
  rod "koden bygger ikke (npm run check, vitest, Vite eller cargo)."
fi
grep -E 'svelte-check found|Tests +[0-9]+ passed|Test Files' "$LOGG" | sed -E 's/^#[0-9]+ [0-9.]+ //' || true
echo "Bygget: npm run check, vitest og Vite er grønne, og Rust-prøvene er kompilert."

# --- 3. Midlertidig database ----------------------------------------------
echo "== Starter midlertidig PostgreSQL 18"
{
  docker network create "$NETT" &&
  docker volume create "$VOLUM" &&
  docker run -d --name "$DB" --network "$NETT" \
    -e POSTGRES_USER=kontakter -e POSTGRES_PASSWORD=sjekk -e POSTGRES_DB=postgres \
    -v "$VOLUM":/var/lib/postgresql postgres:18
} >"$LOGG" 2>&1 || { vis_slutten; rod "den midlertidige databasen startet ikke."; }

if [ "${SJEKK_TVING_FEIL:-}" = "1" ]; then
  echo "SJEKK_TVING_FEIL=1: avbryter etter at databasen er startet."
  rod "tvunget feil for å prøve ryddingen."
fi

klar=0
for _ in $(seq 1 60); do
  if docker exec "$DB" pg_isready -U kontakter -d postgres >/dev/null 2>&1; then
    klar=1; break
  fi
  sleep 1
done
[ "$klar" = 1 ] || rod "databasen ble ikke klar innen 60 sekunder."

# --- 4. Rust-prøvene ------------------------------------------------------
echo "== cargo test"
docker run --rm --name "$PROVE" --network "$NETT" \
  -e TEST_DATABASE_URL="postgres://kontakter:sjekk@$DB:5432/postgres" \
  kontakter-sjekk:latest cargo test --release --locked >"$LOGG" 2>&1 \
  || { vis_slutten; rod "en Rust-prøve feiler (cargo test)."; }
grep -E '^test result|Running' "$LOGG" || true

# --- 5. Rydding og kontroll -----------------------------------------------
rydd
igjen=$( { docker ps -a --filter name=kontakter-sjekk --format '{{.Names}}'
           docker network ls --filter name=kontakter-sjekk --format '{{.Name}}'
           docker volume ls --filter name=kontakter-sjekk --format '{{.Name}}'
           docker image ls kontakter-sjekk --format '{{.Repository}}:{{.Tag}}'; } )
if [ -n "$igjen" ]; then
  echo "$igjen" >"$LOGG"
  vis_slutten
  rod "noe med kontakter-sjekk i navnet står igjen i Docker."
fi

echo "Sjekken er grønn: koden bygger, og prøvene går."
