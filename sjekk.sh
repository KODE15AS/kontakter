#!/usr/bin/env bash
# Sjekken til Prosjektet: bygger koden og kjører prøvene i Docker.
# Grønn når den avslutter med 0. Feiler den, skrives slutten av
# utskriften, så det går fram hvilken prøve som feilet.
set -euo pipefail
cd "$(dirname "$0")"
if ! ut=$(docker build --progress=plain --target prove . 2>&1); then
  echo "$ut" | tail -n 60
  echo "Sjekken er rød: koden bygger ikke, eller en prøve feiler."
  exit 1
fi
echo "Sjekken er grønn: koden bygger, og prøvene går."
