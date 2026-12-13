#!/usr/bin/env bash
# River Battle: no servidor novo, troca no meta.xml os scripts cifrados pelo compilador do MTA (.luac)
# pelo arquivo original (.lua) que esta ao lado. O servidor do painel nao e tocado.
set -euo pipefail

pasta="${RIVER_PASTA:-/opt/river-battle}"
servico="river-battle"
dm="$pasta/server/mods/deathmatch"
res="$dm/resources"

dizer() { printf '\n\033[1;35m[River]\033[0m %s\n' "$*"; }
[ -d "$res" ] || { echo "nao achei $res"; exit 1; }

trocados=0
faltam=""
while IFS= read -r -d '' meta; do
    dir="$(dirname "$meta")"
    mudou=0
    while IFS= read -r src; do
        [ -n "$src" ] || continue
        arq="$dir/$src"
        [ -f "$arq" ] || continue
        b="$(head -c 1 "$arq" | od -An -tx1 | tr -d ' ')"
        [ "$b" = "1c" ] || [ "$b" = "1b" ] || continue
        fonte="${src%.luac}.lua"
        if [ "$fonte" != "$src" ] && [ -f "$dir/$fonte" ]; then
            f1="$(head -c 1 "$dir/$fonte" | od -An -tx1 | tr -d ' ')"
            if [ "$f1" != "1c" ] && [ "$f1" != "1b" ]; then
                [ "$mudou" = "1" ] || [ -f "$meta.antes" ] || cp "$meta" "$meta.antes"
                esc="$(printf '%s' "$src" | sed 's/[.[\*^$/]/\\&/g')"
                sed -i "s/\(src=[\"']\)$esc\([\"']\)/\1${fonte//\//\\/}\2/g" "$meta"
                mudou=1
                trocados=$((trocados + 1))
                continue
            fi
        fi
        faltam="$faltam\n    ${arq#$res/}"
    done < <(grep -oE "<script[^>]*src=[\"'][^\"']+[\"']" "$meta" | sed -E "s/.*src=[\"']([^\"']+)[\"']/\1/" | sort -u)
done < <(find "$res" -name meta.xml -print0)

chown -R river:river "$res" 2>/dev/null || true
echo
echo "  scripts trocados pelo original : $trocados"
if [ -n "$faltam" ]; then
    echo "  cifrados SEM original ao lado  :"
    printf "$faltam\n" | head -40
else
    echo "  cifrados sem original          : nenhum"
fi

if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then
    dizer "Reiniciando o servidor novo"
    : > "$dm/logs/server.log" 2>/dev/null || true
    systemctl restart "$servico"
    for i in $(seq 1 90); do
        grep -q "ready to accept connections" "$dm/logs/server.log" 2>/dev/null && break
        sleep 2
    done
    log="$dm/logs/server.log"
    grep -q "ready to accept connections" "$log" && dizer "PRONTO: servidor LIGADO" || dizer "ATENCAO: nao terminou de ligar"
    echo "  linhas com erro : $(grep -ciE 'ERROR|failed' "$log" || true)"
    grep -iE 'ERROR|failed' "$log" | cut -c1-170 | head -25 || true
fi
