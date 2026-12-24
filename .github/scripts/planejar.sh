#!/bin/bash
# Escolhe as versões a gerar e escreve as listas usadas por release.yml.
# Pelo botão: todas as que ainda não têm os arquivos em Releases. Por etiqueta: só a dela.
# Em uma mudança no próprio fluxo: só a versão atual, sem publicar.
set -euo pipefail
current=$(jq -r .version apps/desktop/src-tauri/tauri.conf.json)
all=$(jq -c --arg v "$current" --arg c "$GITHUB_SHA" \
  'if any(.[]; .versao == $v) then . else . + [{versao: $v, commit: $c}] end' .github/versoes.json)
if [ "$GITHUB_EVENT_NAME" = workflow_dispatch ]; then
  chosen='[]'
  for version in $(jq -r '.[].versao' <<< "$all"); do
    files=$(gh release view "v$version" --json assets --jq '[.assets[].name] | map(select(test("\\.(exe|AppImage|dmg)$"))) | length' 2> /dev/null || echo 0)
    [ "$files" = 3 ] || chosen=$(jq -c --arg v "$version" --argjson all "$all" '. + [$all[] | select(.versao == $v)]' <<< "$chosen")
  done
else
  if [ "$GITHUB_REF_TYPE" = tag ] && [ "$GITHUB_REF_NAME" != "v$current" ]; then
    echo "::error::Etiqueta $GITHUB_REF_NAME, aplicativo $current"
    exit 1
  fi
  chosen=$(jq -nc --arg v "$current" --arg c "$GITHUB_SHA" '[{versao: $v, commit: $c}]')
fi
{
  echo "versoes=$chosen"
  echo "atual=$current"
} >> "$GITHUB_OUTPUT"
echo "::notice title=Versões::$(jq -r '[.[].versao] | join(", ")' <<< "$chosen")"
