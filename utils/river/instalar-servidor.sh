#!/usr/bin/env bash
# River Battle: instala ou atualiza o servidor no Ubuntu.
# Uso (como root):  curl -fsSL https://raw.githubusercontent.com/riverbattle/mtasa-blue/river/utils/river/instalar-servidor.sh | bash
# Rodar de novo so troca os programas do servidor: configuracao, contas e resources ficam como estao.
set -euo pipefail

repo="riverbattle/mtasa-blue"
pasta="${RIVER_PASTA:-/opt/river-battle}"
usuario="river"
servico="river-battle"
espelho="https://mirror-cdn.multitheftauto.com/bdata"
bruto="https://raw.githubusercontent.com/$repo/river/Server/mods/deathmatch"
jogo="$pasta/server"
dm="$jogo/mods/deathmatch"

dizer() { printf '\n\033[1;35m[River]\033[0m %s\n' "$*"; }
parar() { printf '\n\033[1;31m[River] ERRO:\033[0m %s\n' "$*" >&2; exit 1; }

[ "$(id -u)" = "0" ] || parar "rode como root"
tem_systemd=0
if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then tem_systemd=1; fi

dizer "Instalando o que o servidor precisa"
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq curl tar ca-certificates libncursesw6 libmysqlclient21 >/dev/null || apt-get install -y -qq curl tar ca-certificates libncursesw6 >/dev/null

id "$usuario" >/dev/null 2>&1 || useradd --system --home-dir "$pasta" --shell /usr/sbin/nologin "$usuario"
mkdir -p "$pasta"

novo=1
[ -f "$dm/mtaserver.conf" ] && novo=0

ocupada() { ss -lun 2>/dev/null | grep -qE ":$1\b" || ss -ltn 2>/dev/null | grep -qE ":$1\b"; }
porta="${RIVER_PORTA:-}"
if [ "$novo" = "1" ]; then
    if [ -z "$porta" ]; then
        for p in 22003 22010 22020 22030 22040; do
            if ! ocupada "$p" && ! ocupada "$((p + 2))" && ! ocupada "$((p + 123))"; then porta="$p"; break; fi
        done
    fi
    [ -n "$porta" ] || parar "nao achei porta livre, rode de novo com RIVER_PORTA=numero"
    if ocupada "$porta" || ocupada "$((porta + 2))"; then parar "a porta $porta ja esta em uso nesta maquina"; fi
    [ "$porta" = "22003" ] || dizer "A porta 22003 ja tem dono nesta maquina, este servidor vai usar a $porta"
else
    porta="$(sed -n 's|.*<serverport>\([0-9]*\)</serverport>.*|\1|p' "$dm/mtaserver.conf" | head -1)"
    porta="${porta:-22003}"
fi
http="$((porta + 2))"
lista="$((porta + 123))"

dizer "Baixando o servidor do River Battle"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fL --retry 3 -o "$tmp/servidor.tar.gz" "https://github.com/$repo/releases/latest/download/servidor-linux-x64.tar.gz"
tar -xzf "$tmp/servidor.tar.gz" -C "$tmp"
[ -f "$tmp/server/mta-server64" ] || parar "o pacote baixado veio sem o servidor"

if [ "$tem_systemd" = "1" ] && systemctl is-active --quiet "$servico"; then
    dizer "Parando o servidor para atualizar"
    systemctl stop "$servico"
fi

mkdir -p "$jogo/x64" "$dm/resources"
cp -f "$tmp/server/mta-server64" "$jogo/mta-server64"
cp -f "$tmp/server/x64/"*.so "$jogo/x64/"
if [ ! -f "$tmp/server/x64/net.so" ]; then
    curl -fL --retry 3 -o "$jogo/x64/net.so" "$espelho/net_64.so"
fi
chmod +x "$jogo/mta-server64"

if [ "$novo" = "1" ]; then
    dizer "Criando a configuracao inicial"
    for arq in mtaserver.conf acl.xml vehiclecolors.conf; do
        if [ -f "$tmp/server/mods/deathmatch/$arq" ]; then
            cp "$tmp/server/mods/deathmatch/$arq" "$dm/$arq"
        else
            curl -fL --retry 3 -o "$dm/$arq" "$bruto/$arq"
        fi
    done
    c="$dm/mtaserver.conf"
    sed -i 's|<servername>.*</servername>|<servername>River Battle</servername>|' "$c"
    sed -i 's|<disableac>.*</disableac>|<disableac>5,6,21</disableac>|' "$c"
    sed -i 's|<ase>.*</ase>|<ase>0</ase>|' "$c"
    sed -i 's|<donotbroadcastlan>.*</donotbroadcastlan>|<donotbroadcastlan>1</donotbroadcastlan>|' "$c"
    sed -i 's|<maxplayers>.*</maxplayers>|<maxplayers>100</maxplayers>|' "$c"
    sed -i "s|<serverport>.*</serverport>|<serverport>$porta</serverport>|" "$c"
    sed -i "s|<httpport>.*</httpport>|<httpport>$http</httpport>|" "$c"
    sed -i '/<resource src="[^"]*" startup="1"/d' "$c"
fi

chown -R "$usuario:$usuario" "$pasta"

if command -v ufw >/dev/null 2>&1 && ufw status 2>/dev/null | grep -q "Status: active"; then
    dizer "Liberando as portas no firewall"
    ufw allow "$porta/udp" >/dev/null
    ufw allow "$lista/udp" >/dev/null
    ufw allow "$http/tcp" >/dev/null
fi

if [ "$tem_systemd" = "1" ]; then
    cat > "/etc/systemd/system/$servico.service" <<UNIT
[Unit]
Description=River Battle (servidor)
After=network-online.target
Wants=network-online.target

[Service]
User=$usuario
Group=$usuario
WorkingDirectory=$jogo
ExecStart=$jogo/mta-server64 -n -t -u
Restart=always
RestartSec=5
LimitNOFILE=65535

[Install]
WantedBy=multi-user.target
UNIT
    systemctl daemon-reload
    systemctl enable --quiet "$servico"
    systemctl restart "$servico"
    sleep 6
    if systemctl is-active --quiet "$servico"; then
        dizer "PRONTO: o servidor esta LIGADO e vai ligar sozinho quando a maquina reiniciar"
    else
        journalctl -u "$servico" -n 30 --no-pager || true
        parar "o servidor nao ficou ligado, as linhas acima mostram o motivo"
    fi
    tail -n 6 "$dm/logs/server.log" 2>/dev/null || true
fi

ip="$(curl -fsS -4 --max-time 8 https://api.ipify.org 2>/dev/null || hostname -I | awk '{print $1}')"
cat <<FIM

  Endereco do servidor : $ip:$porta
  Pasta                : $jogo
  Resources            : $dm/resources
  Configuracao         : $dm/mtaserver.conf

  Ver se esta ligado   : systemctl status $servico
  Reiniciar            : systemctl restart $servico
  Desligar             : systemctl stop $servico
  Ver o que acontece   : tail -f $dm/logs/server.log

FIM
