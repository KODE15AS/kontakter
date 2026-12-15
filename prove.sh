#!/usr/bin/env bash
# Prøveutgaven av Kontakter: eget Compose-prosjekt (kontakter-prove), eget
# nett og egen PostgreSQL. Leser aldri .env og når ikke den ekte tjenesten.
#
#   bash prove.sh opp [uten-nokkel]   bygger og starter på 127.0.0.1:8001
#   bash prove.sh kode                siste engangskode fra loggen
#   bash prove.sh nettleser           Playwright-scenarioene i e2e/
#   bash prove.sh ned                 fjerner alt
set -uo pipefail
cd "$(dirname "$0")"

# --env-file /dev/null: .env leses aldri, heller ikke til interpolasjon.
dc() {
  docker compose --env-file /dev/null -p kontakter-prove -f compose.prove.yaml "$@"
}

PLAYWRIGHT_IMAGE="mcr.microsoft.com/playwright:v1.55.0-noble"

bruk() {
  echo "Bruk: bash prove.sh opp [uten-nokkel] | kode | nettleser | ned"
  exit 2
}

[ $# -ge 1 ] || bruk

case "$1" in
  opp)
    if [ $# -eq 2 ] && [ "$2" = "uten-nokkel" ]; then
      export PROVE_NOKKEL_URL=
    elif [ $# -ne 1 ]; then
      bruk
    fi
    dc up -d --build --wait || { echo "Prøveutgaven startet ikke."; exit 1; }
    # Fra vertens loopback når den nås (curl). Kjører skriptet i en container,
    # for eksempel i Ravnkodr, er 127.0.0.1 ikke verten, og da spørres
    # tjenesten over prøvenettet i stedet.
    klar=0
    for _ in $(seq 1 45); do
      if curl -sf http://127.0.0.1:8001/healthz >/dev/null 2>&1 \
        || docker run --rm --network kontakter-prove-nett alpine:3 \
             wget -qO- http://kontakter-prove:8000/healthz 2>/dev/null | grep -q '"database":"ok"'; then
        klar=1; break
      fi
      sleep 2
    done
    [ "$klar" = 1 ] || { echo "healthz svarte ikke innen 90 sekunder."; exit 1; }
    cat <<'TEKST'
Prøveutgaven går på http://127.0.0.1:8001 (liksom-Nøkkel på http://127.0.0.1:8190)
Tokener for prøving:
  tjeneste: prove-tjeneste-token  (Authorization: Bearer …)
  nøkkel:   prove-nokkel-token
Lag prøve-admin (oppdiktet nummer, ingen SMS sendes):
  docker exec kontakter-prove tjeneste admin "Prøve Admin" 40000001
Be om kode, og les den:
  curl -s -X POST -H 'X-Kontakter: 1' -H 'Content-Type: application/json' \
    -d '{"mobil":"40000001"}' http://127.0.0.1:8001/api/kode
  bash prove.sh kode
TEKST
    ;;
  kode)
    [ $# -eq 1 ] || bruk
    docker logs kontakter-prove 2>&1 | grep 'Engangskode for person' | tail -n 1
    ;;
  nettleser)
    [ $# -eq 1 ] || bruk
    mkdir -p prove-bilder
    # Egen admin for nettleseren, så grensen for kode på 40000001 ikke brukes opp.
    # Kommandoen kommer i steg 2; til da feiler den uten å stoppe prøven.
    docker exec kontakter-prove tjeneste admin "Nettleser Admin" 40000002 >/dev/null 2>&1 || true
    # Og en til for det globale oppsettet (scenarioene gjenbruker sesjonen).
    docker exec kontakter-prove tjeneste admin "Nettleser Admin" 40000003 >/dev/null 2>&1 || true
    # Egne admins for passkey (e15), innlogging gjennom Kontakter (e16) og
    # utlogging overalt (e17).
    docker exec kontakter-prove tjeneste admin "Passkey Admin" 40000004 >/dev/null 2>&1 || true
    docker exec kontakter-prove tjeneste admin "Tjeneste Admin" 40000005 >/dev/null 2>&1 || true
    docker exec kontakter-prove tjeneste admin "Utlogging Admin" 40000006 >/dev/null 2>&1 || true
    echo prove-klient-hemmelighet-0123456789abcdef | docker exec -i kontakter-prove \
      tjeneste klient ny prove "Prøvetjeneste" https://tjeneste.prove/tilbake --hemmelighet-fra-stdin --av kontakter >/dev/null
    docker logs -f kontakter-prove >prove-bilder/kontakter-prove.log 2>&1 &
    FOLGER=$!
    trap 'kill $FOLGER 2>/dev/null || true' EXIT
    docker rm -f kontakter-prove-nettleser >/dev/null 2>&1 || true
    docker run --rm --name kontakter-prove-nettleser --network kontakter-prove-nett \
      --ipc=host \
      -e PROVE_URL=http://kontakter-prove:8000/ \
      -v "$PWD/e2e:/e2e" -v "$PWD/prove-bilder:/prove-bilder" \
      -w /e2e "$PLAYWRIGHT_IMAGE" \
      sh -c 'npm ci --no-audit --no-fund >/dev/null && npx playwright test'
    ut=$?
    [ $ut -eq 0 ] && echo "Bildene ligger i prove-bilder/."
    exit $ut
    ;;
  ned)
    [ $# -eq 1 ] || bruk
    docker rm -f kontakter-prove-nettleser >/dev/null 2>&1 || true
    dc down -v --remove-orphans
    docker image rm kontakter-prove:latest >/dev/null 2>&1 || true
    igjen=$( { docker ps -a --filter name=kontakter-prove --format 'container {{.Names}}'
               docker network ls --filter name=kontakter-prove --format 'nett {{.Name}}'
               docker volume ls --filter name=kontakter-prove --format 'volum {{.Name}}'
               docker image ls kontakter-prove --format 'image {{.Repository}}:{{.Tag}}'; } )
    if [ -n "$igjen" ]; then
      echo "Dette står igjen:"; echo "$igjen"; exit 1
    fi
    echo "Prøveutgaven er fjernet."
    ;;
  *)
    bruk
    ;;
esac
