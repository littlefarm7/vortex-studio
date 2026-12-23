#!/bin/bash
# Executa o comando e, se ele falhar, resume os erros em uma anotação.
set -o pipefail
log=$(mktemp)
"$@" 2>&1 | tee "$log"
code=$?
if [ $code -ne 0 ]; then
  summary=$(grep -aE -A4 'panicked at|^error|FAILED|FAIL |Error|não ' "$log" | head -c 3500)
  [ -n "$summary" ] || summary=$(tail -n 25 "$log")
  # Formato das anotações do GitHub: quebras de linha codificadas.
  summary=${summary//'%'/'%25'}
  summary=${summary//$'\r'/}
  summary=${summary//$'\n'/'%0A'}
  echo "::error title=Falha em $1::$summary"
else
  echo "::notice title=$1::$(grep -aE '^ok: |test result|Tests |Voice \{|Finished' "$log" | tail -n 25 | tr -d '\r' | sed 's/%/%25/g' | paste -sd'|' | sed 's/|/%0A/g')"
fi
exit $code
