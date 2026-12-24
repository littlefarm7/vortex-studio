#!/bin/bash
# publicar.sh <versão> <commit> <versão atual>: cria a release, se faltar, e envia o que há em pronto/.
set -euo pipefail
version=$1 commit=$2 current=$3
notes=$(mktemp)
cat "docs/releases/$version.md" > "$notes"
latest=false
[ "$version" = "$current" ] && latest=true
[ -d "docs/releases/arquivos/$version" ] && cp docs/releases/arquivos/"$version"/* pronto/

# As somas já publicadas continuam, se só um dos pacotes for refeito.
old=$(mktemp -d)
gh release download "v$version" --pattern SHA256SUMS.txt --dir "$old" 2> /dev/null || true
(cd pronto && rm -f SHA256SUMS.txt && sha256sum -- *) > "$old/novas"
{
  if [ -f "$old/SHA256SUMS.txt" ]; then grep -vFf <(cut -c67- "$old/novas") "$old/SHA256SUMS.txt" || true; fi
  cat "$old/novas"
} | sort -k2 > pronto/SHA256SUMS.txt
cat pronto/SHA256SUMS.txt

title="Vortex Studio $version"
if gh release view "v$version" > /dev/null 2>&1; then
  gh release edit "v$version" --title "$title" --notes-file "$notes" --latest="$latest"
elif ! gh release create "v$version" --target "$commit" --title "$title" --notes-file "$notes" --latest="$latest"; then
  # O GitHub pode recusar uma etiqueta em um commit antigo. A release diz de onde veio o código.
  printf '\nCódigo desta versão: %s/%s/tree/%s\n' "$GITHUB_SERVER_URL" "$GITHUB_REPOSITORY" "$commit" >> "$notes"
  gh release create "v$version" --target "$GITHUB_SHA" --title "$title" --notes-file "$notes" --latest="$latest"
fi
gh release upload "v$version" pronto/* --clobber
echo "::notice title=Publicado::v$version com $(ls pronto | tr '\n' ' ')"
