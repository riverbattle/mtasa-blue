#!/usr/bin/env python3
# River Battle - protecao do cache dos scripts do cliente.
#
# Criptografa os scripts de cliente (type="client" no meta.xml) dos resources do servidor no formato RIVS1
# ("RIVS1" + IV de 16 bytes + conteudo em AES-256-CTR). O jogo do River abre esses arquivos so na memoria;
# no cache do jogador eles ficam ilegiveis. Scripts de servidor nao mudam.
#
# Uso (na VPS):
#   python3 river-cripto.py --gerar-chave              cria a chave (uma vez so) e mostra pra colar no GitHub
#   python3 river-cripto.py /opt/river-battle/mods/deathmatch/resources
#                                                      faz backup e criptografa os scripts de cliente
#
# A chave fica em ~/.river-chave (so o seu usuario le). A mesma chave tem que estar no segredo
# RIVER_CHAVE_SCRIPTS do GitHub, senao o jogo nao consegue abrir os scripts.
# Rodar de novo e seguro: arquivo ja protegido e pulado.

import os
import re
import subprocess
import sys
import tarfile
import time
import xml.etree.ElementTree as ET

ARQUIVO_CHAVE = os.path.expanduser("~/.river-chave")
MARCA = b"RIVS1"


def ler_chave():
    chave = os.environ.get("RIVER_CHAVE", "").strip()
    if not chave and os.path.isfile(ARQUIVO_CHAVE):
        chave = open(ARQUIVO_CHAVE).read().strip()
    if not re.fullmatch(r"[0-9a-fA-F]{64}", chave or ""):
        sys.exit("Sem chave. Rode primeiro:  python3 river-cripto.py --gerar-chave")
    if set(chave) == {"0"}:
        sys.exit("A chave nao pode ser toda zerada.")
    return chave.lower()


def gerar_chave():
    if os.path.isfile(ARQUIVO_CHAVE) and "--forcar" not in sys.argv:
        print("Ja existe uma chave em", ARQUIVO_CHAVE)
        print("Ela e esta (cole no segredo RIVER_CHAVE_SCRIPTS do GitHub, se ainda nao colou):\n")
        print(open(ARQUIVO_CHAVE).read().strip())
        print("\nPra trocar de chave (todos os scripts terao que ser criptografados de novo): --gerar-chave --forcar")
        return
    chave = os.urandom(32).hex()
    fd = os.open(ARQUIVO_CHAVE, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    os.write(fd, (chave + "\n").encode())
    os.close(fd)
    print("Chave criada e guardada em", ARQUIVO_CHAVE)
    print("Copie a linha abaixo e cole no GitHub, no segredo RIVER_CHAVE_SCRIPTS:\n")
    print(chave)
    print("\nNao mande essa chave pra ninguem nem cole em chat.")


def cifrar(caminho, chave):
    dados = open(caminho, "rb").read()
    if dados.startswith(MARCA):
        return False
    iv = os.urandom(16)
    r = subprocess.run(["openssl", "enc", "-aes-256-ctr", "-K", chave, "-iv", iv.hex(), "-nosalt"], input=dados, capture_output=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.decode(errors="replace").strip())
    temporario = caminho + ".river-tmp"
    with open(temporario, "wb") as f:
        f.write(MARCA + iv + r.stdout)
    os.replace(temporario, caminho)
    return True


def main(pasta):
    if not os.path.isdir(pasta):
        sys.exit(f"Pasta nao encontrada: {pasta}")
    chave = ler_chave()
    if subprocess.run(["openssl", "version"], capture_output=True).returncode != 0:
        sys.exit("O openssl nao esta instalado (sudo apt install openssl)")

    # Backup de tudo antes de mexer
    destino = os.path.join(os.path.dirname(os.path.abspath(pasta)), time.strftime("backup-resources-%Y%m%d-%H%M%S.tar.gz"))
    print("Fazendo backup em", destino, "...")
    with tarfile.open(destino, "w:gz") as tar:
        tar.add(pasta, arcname=os.path.basename(os.path.abspath(pasta)))

    cifrados = pulados = 0
    compartilhados = []
    for raiz, _, arquivos in os.walk(pasta):
        if "meta.xml" not in arquivos:
            continue
        try:
            meta = ET.parse(os.path.join(raiz, "meta.xml")).getroot()
        except ET.ParseError as e:
            print(f"  meta.xml com erro em {raiz}: {e}")
            continue
        for s in meta.iter("script"):
            tipo = (s.get("type") or "server").lower()
            src = s.get("src") or ""
            arquivo = os.path.normpath(os.path.join(raiz, src))
            if tipo == "shared":
                compartilhados.append(os.path.relpath(arquivo, pasta))
                continue
            if tipo != "client" or not os.path.isfile(arquivo):
                continue
            if cifrar(arquivo, chave):
                cifrados += 1
            else:
                pulados += 1

    print(f"\nPronto: {cifrados} scripts de cliente protegidos, {pulados} ja estavam protegidos.")
    if compartilhados:
        print("\nEstes scripts sao 'shared' (rodam no servidor e no cliente) e ficaram sem protecao,")
        print("porque o servidor tambem precisa ler. Pra proteger, separe a parte do cliente num arquivo type=\"client\":")
        for c in compartilhados:
            print("  -", c)
    print("\nAgora reinicie o servidor (sudo systemctl restart river-battle) pra ele mandar os arquivos novos.")
    print("Pra desfazer: pare o servidor e extraia o backup por cima da pasta de resources.")


if __name__ == "__main__":
    if "--gerar-chave" in sys.argv:
        gerar_chave()
    elif len(sys.argv) >= 2 and not sys.argv[1].startswith("-"):
        main(sys.argv[1])
    else:
        print(__doc__ if __doc__ else "")
        print("Uso: python3 river-cripto.py --gerar-chave | python3 river-cripto.py <pasta de resources>")
