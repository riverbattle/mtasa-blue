#!/usr/bin/env bash
# River Battle: so le o servidor do painel e resume o que existe. Nao altera nada e nao mostra senha.
vol="${1:-$(dirname "$(dirname "$(ls -d /var/lib/pterodactyl/volumes/*/mods/deathmatch 2>/dev/null | head -1)")")}"
dm="$vol/mods/deathmatch"
res="$dm/resources"
[ -d "$res" ] || { echo "nao achei $res"; exit 1; }
conf="$dm/mtaserver.conf"
tag() { sed -n "s|.*<$1>\(.*\)</$1>.*|\1|p" "$conf" | head -1; }

echo "== CONFIG =="
for t in servername maxplayers disableac enablesd minclientversion fpslimit ase bullet_sync; do printf '%s=%s  ' "$t" "$(tag $t)"; done; echo
[ -n "$(tag password)" ] && echo "senha de entrada: SIM" || echo "senha de entrada: nao"

echo "== SCRIPTS =="
total=0; comp=0; abertos=0
while IFS= read -r -d '' f; do
    total=$((total + 1))
    b="$(head -c 1 "$f" | od -An -tx1 | tr -d ' ')"
    if [ "$b" = "1b" ] || [ "$b" = "1c" ]; then comp=$((comp + 1)); else abertos=$((abertos + 1)); fi
done < <(find "$res" -type f \( -name '*.lua' -o -name '*.luac' \) -print0)
echo "total=$total  compilados=$comp  abertos=$abertos"

echo "== BANCO =="
my="$(grep -rIlE 'dbConnect[^)]*mysql' "$res" 2>/dev/null | sed "s|$res/||" | head -8)"
sq="$(grep -rIlE 'dbConnect[^)]*sqlite' "$res" 2>/dev/null | sed "s|$res/||" | head -8)"
echo "mysql em: ${my:-nenhum arquivo aberto}"
echo "sqlite em: ${sq:-nenhum arquivo aberto}"
echo "dbConnect em arquivo aberto: $(grep -rIl 'dbConnect' "$res" 2>/dev/null | wc -l)"
ls -la "$dm" 2>/dev/null | awk '/\.db$/ {print $5, $9}'
[ -d "$dm/databases" ] && find "$dm/databases" -type f -printf '%s %P\n' | head -8
echo "mysql nesta maquina: $( (ss -ltn 2>/dev/null | grep -q ':3306' && echo SIM) || echo nao)"

echo "== LIGA PARA FORA =="
echo "discord webhook em: $(grep -rIl 'discord.com/api/webhooks\|discordapp.com/api/webhooks' "$res" 2>/dev/null | sed "s|$res/||" | cut -d/ -f1-2 | sort -u | tr '\n' ' ')"
echo "fetchRemote/callRemote em: $(grep -rIlE 'fetchRemote|callRemote' "$res" 2>/dev/null | sed "s|$res/||" | cut -d/ -f1-2 | sort -u | tr '\n' ' ')"

echo "== MODULOS =="
ls "$vol/x64/modules" "$vol/mods/deathmatch/modules" 2>/dev/null | tr '\n' ' '; echo
echo "== RESOURCES =="
find "$res" -name meta.xml | wc -l
du -sh "$res/[riverbattle]" "$res/[HexGuard]" 2>/dev/null
