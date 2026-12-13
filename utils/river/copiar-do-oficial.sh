#!/usr/bin/env bash
# River Battle: copia resources, configuracao, permissoes e contas do servidor do painel para o servidor novo.
# O servidor do painel so e lido. Rodar de novo refaz a copia por cima.
set -euo pipefail

pasta="${RIVER_PASTA:-/opt/river-battle}"
servico="river-battle"
usuario="river"
dm="$pasta/server/mods/deathmatch"

dizer() { printf '\n\033[1;35m[River]\033[0m %s\n' "$*"; }
parar() { printf '\n\033[1;31m[River] ERRO:\033[0m %s\n' "$*" >&2; exit 1; }

[ "$(id -u)" = "0" ] || parar "rode como root"
[ -f "$dm/mtaserver.conf" ] || parar "o servidor novo ainda nao foi instalado nesta maquina"

origem="${1:-}"
if [ -z "$origem" ]; then
    achados="$(ls -d /var/lib/pterodactyl/volumes/*/mods/deathmatch 2>/dev/null || true)"
    [ -n "$achados" ] || parar "nao achei o servidor do painel"
    [ "$(printf '%s\n' "$achados" | wc -l)" = "1" ] || parar "ha mais de um servidor de MTA no painel, diga qual"
    origem="$achados"
fi
[ -d "$origem/resources" ] || parar "nao achei os resources em $origem"

tem_systemd=0
if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then tem_systemd=1; fi

ler() { sed -n "s|.*<$1>\([0-9]*\)</$1>.*|\1|p" "$dm/mtaserver.conf" | head -1; }
porta="$(ler serverport)"; porta="${porta:-22010}"
http="$(ler httpport)"; http="${http:-$((porta + 2))}"

if [ "$tem_systemd" = "1" ]; then
    dizer "Desligando o servidor novo para copiar"
    systemctl stop "$servico" || true
fi

quando="$(date +%Y%m%d-%H%M%S)"
mkdir -p "$pasta/antes"
tar -czf "$pasta/antes/config-$quando.tar.gz" -C "$dm" --exclude=resources --exclude=resource-cache --exclude=logs --exclude=dumps . 2>/dev/null || true

dizer "Copiando os resources (348 MB, leva um pouco)"
rm -rf "$dm/resources" "$dm/resource-cache"
cp -a "$origem/resources" "$dm/resources"

dizer "Copiando configuracao, permissoes e contas"
for arq in mtaserver.conf acl.xml settings.xml banlist.xml vehiclecolors.conf internal.db registry.db; do
    [ -f "$origem/$arq" ] && cp -f "$origem/$arq" "$dm/$arq"
done
rm -f "$dm"/internal.db-* "$dm"/registry.db-*
for arq in internal.db-wal internal.db-shm registry.db-wal registry.db-shm; do
    [ -f "$origem/$arq" ] && cp -f "$origem/$arq" "$dm/$arq"
done
if [ -d "$origem/databases" ]; then rm -rf "$dm/databases"; cp -a "$origem/databases" "$dm/databases"; fi

c="$dm/mtaserver.conf"
por() { if grep -q "<$1>" "$c"; then sed -i "s|<$1>.*</$1>|<$1>$2</$1>|" "$c"; else sed -i "s|</config>|    <$1>$2</$1>\n</config>|" "$c"; fi; }
por serverport "$porta"
por httpport "$http"
por ase 0
por donotbroadcastlan 0
por disableac "5,6,21"
por password ""

chown -R "$usuario:$usuario" "$pasta"

echo
echo "  resources copiados : $(find "$dm/resources" -name meta.xml | wc -l)"
echo "  ligam sozinhos     : $(grep -c '<resource .*startup="1"' "$c")"
echo "  porta              : $porta   (lista publica desligada)"

if [ "$tem_systemd" = "1" ]; then
    dizer "Ligando o servidor novo com tudo"
    : > "$dm/logs/server.log" 2>/dev/null || true
    systemctl start "$servico"
    for i in $(seq 1 90); do
        grep -q "ready to accept connections" "$dm/logs/server.log" 2>/dev/null && break
        systemctl is-active --quiet "$servico" || break
        sleep 2
    done
    log="$dm/logs/server.log"
    if grep -q "ready to accept connections" "$log" 2>/dev/null; then
        dizer "PRONTO: servidor LIGADO com os resources do River"
    else
        dizer "ATENCAO: o servidor nao terminou de ligar, veja as linhas abaixo"
    fi
    echo "  linhas com erro   : $(grep -ciE 'ERROR|failed' "$log" || true)"
    echo "  linhas com aviso  : $(grep -ci 'WARNING' "$log" || true)"
    echo "  -- primeiros erros --"
    grep -iE 'ERROR|failed' "$log" | cut -c1-170 | head -25 || true
    echo "  -- fim do registro --"
    tail -n 5 "$log" | cut -c1-170
fi
