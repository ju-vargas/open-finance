#!/bin/sh
# Um Claude Code de mentira para os testes: o cenário vem escrito na pergunta.
init() {
  printf '{"type":"system","subtype":"init","tools":[%s],"mcp_servers":[%s],"apiKeySource":"%s","model":"x"}\n' "$1" "$2" "$3"
}
delta() {
  printf '{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"%s"}}}\n' "$1"
}
result() {
  printf '{"type":"result","subtype":"success","is_error":%s,"result":"%s"}\n' "$1" "$2"
}
new_message() { echo '{"type":"stream_event","event":{"type":"message_start","message":{}}}'; }

if [ "$1" = auth ]; then
  printf '{\n  "loggedIn": true,\n  "authMethod": "claude.ai"\n}\n'
  exit 0
fi
text=$(cat)
case "$text" in
  *cenario-ferramenta*) init '"WebSearch","Bash"' '' none; delta 'perigo'; result false 'perigo' ;;
  *cenario-mcp*) init '"WebSearch"' '{"name":"x"}' none; result false 'perigo' ;;
  *cenario-chave*) init '"WebSearch"' '' ANTHROPIC_API_KEY; result false 'perigo' ;;
  *cenario-sem-init*) delta 'perigo'; result false 'perigo' ;;
  *cenario-cota*) init '"WebSearch"' '' none; result true "You've hit your limit" ;;
  *cenario-login*) init '"WebSearch"' '' none; result true 'Not logged in' ;;
  *cenario-quebra*) init '"WebSearch"' '' none; echo 'nao e json'; exit 1 ;;
  *cenario-demora*) init '"WebSearch"' '' none; delta 'Come'; exec sleep 30 ;;
  *cenario-ambiente*)
    init '"WebSearch"' '' none
    result false "vars=$(env | cut -d= -f1 | tr '\n' ' ');pasta=$(ls -A | wc -l | tr -d ' ');args=$(printf '%s ' "$@" | tr -d '"\\\n')" ;;
  *)
    echo '{"type":"system","subtype":"ui_invalidate","event":"ui.render"}'
    init '"WebSearch"' '' none
    new_message; delta 'Vou pesquisar.'
    echo '{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{"}}}'
    echo '{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"}}'
    echo '{"type":"tipo_novo","x":1}'
    new_message; delta 'A Caixi'; delta 'nha 1 cabe.'
    result false 'A Caixinha 1 cabe.' ;;
esac
