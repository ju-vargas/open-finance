#!/usr/bin/env bash
# Redesenha cada .svg do kit a partir do .mmd ao lado, com o mmdc local.
# PUPPETEER_CONFIG aponta para outro navegador local, se o caminho do Chrome mudar.
# Não use renderizadores online: os diagramas descrevem o projeto.
set -euo pipefail
cd "$(dirname "$0")/.."
find . -path ./target -prune -o -name '*.mmd' -print | sort | while read -r mmd; do
  mmdc --quiet --puppeteerConfigFile "${PUPPETEER_CONFIG:-tools/puppeteer.json}" \
    --configFile tools/mermaid.json --input "$mmd" --output "${mmd%.mmd}.svg"
  # A fonte embutida quadruplica o arquivo; sem ela, vale a fonte do sistema.
  python3 -c 'import re,sys; p=sys.argv[1]; s=open(p).read(); open(p,"w").write(re.sub(r"@font-face\s*\{[^}]*\}", "", s))' "${mmd%.mmd}.svg"
done
