#!/usr/bin/env python3
# River Resource Protector
#
# Protege os resources do servidor do launcher (TESTE). Nunca use no servidor oficial: o MTA comum
# nao abre arquivos protegidos.
#
# O que faz:
#   - Scripts de CLIENTE (type="client"): criptografados em AES-256-GCM (formato RIVP v1). O arquivo
#     protegido carrega o nome do resource e o caminho do arquivo como dado autenticado: se alguem mexer
#     em um byte, trocar o arquivo de resource ou de caminho, o jogo recusa.
#   - A chave de cada protecao e criada e guardada no SITE (nunca no GitHub, no launcher ou no jogo).
#     O launcher so recebe as chaves ativas depois que o jogador loga e passa pelo banimento por PC.
#   - Scripts de SERVIDOR: nao mudam (nao vao para o jogador), mas entram no manifesto assinado, para
#     o comando "verificar" acusar qualquer alteracao.
#   - Scripts SHARED: rodam no servidor e no jogador, entao nao podem ser criptografados. A ferramenta
#     lista todos para a equipe separar a parte sensivel em script de servidor.
#   - Manifesto river-manifesto.json assinado com Ed25519 (chave privada so nesta VPS).
#
# Uso (dentro da VPS):
#   python3 river-protetor.py analisar  PASTA_RESOURCES
#   python3 river-protetor.py proteger  PASTA_RESOURCES --site https://jogueriver.pro --segredos /caminho/segredos.json [--aplicar] [--rotacionar]
#   python3 river-protetor.py verificar PASTA_RESOURCES [--site ... --segredos ...]
#   python3 river-protetor.py restaurar ARQUIVO_BACKUP.tar.gz PASTA_RESOURCES
#
# Sem --aplicar, "proteger" so mostra o que faria (modo de simulacao), sem mexer em nada.

import argparse
import base64
import datetime
import hashlib
import json
import os
import re
import secrets
import struct
import sys
import tarfile
import urllib.request
import xml.etree.ElementTree as ET

try:
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey
    from cryptography.hazmat.primitives import serialization
    from cryptography.exceptions import InvalidTag, InvalidSignature
except ImportError:  # pragma: no cover
    sys.exit("Falta a biblioteca de criptografia. Rode:  apt-get install -y python3-cryptography")

MAGIA = b"RIVP"
VERSAO = 1
ALG_AES256GCM = 1
TAM_TAG = 16
PASTA_CHAVES = os.path.expanduser("~/.river-protetor")
ARQ_ASSINATURA = os.path.join(PASTA_CHAVES, "assinatura-manifesto.pem")
MANIFESTO = "river-manifesto.json"


# ---------------------------------------------------------------- formato RIVP v1
# MAGIA(4) VERSAO(1) ALG(1) ID_CHAVE(8) NONCE(12) TAM_AAD(2, little-endian) AAD(TAM_AAD) CIFRADO TAG(16)
# O cabecalho inteiro (da MAGIA ate o fim do AAD) e o dado autenticado do GCM.
# AAD = "<resource>/<caminho do arquivo>\n<build>" em UTF-8, caminho com "/".

def caminho_logico(recurso, arquivo):
    return (recurso + "/" + arquivo.replace("\\", "/").lstrip("/")).lower()


def cifrar(dados, chave, id_chave, recurso, arquivo, build):
    if len(chave) != 32 or len(id_chave) != 8:
        raise ValueError("chave ou id invalidos")
    aad = (caminho_logico(recurso, arquivo) + "\n" + build).encode("utf-8")
    if len(aad) > 1024:
        raise ValueError("caminho grande demais")
    nonce = secrets.token_bytes(12)  # aleatorio por arquivo: nunca repete com a mesma chave na pratica
    cab = MAGIA + bytes([VERSAO, ALG_AES256GCM]) + id_chave + nonce + struct.pack("<H", len(aad)) + aad
    return cab + AESGCM(chave).encrypt(nonce, dados, cab)


def ler_cabecalho(blob):
    if len(blob) < 28 + TAM_TAG or blob[:4] != MAGIA:
        raise ValueError("nao e um arquivo RIVP")
    if blob[4] != VERSAO or blob[5] != ALG_AES256GCM:
        raise ValueError("versao ou algoritmo desconhecido")
    id_chave = blob[6:14]
    nonce = blob[14:26]
    (tam,) = struct.unpack("<H", blob[26:28])
    fim = 28 + tam
    if fim + TAM_TAG > len(blob):
        raise ValueError("arquivo truncado")
    aad = blob[28:fim].decode("utf-8")
    return id_chave, nonce, aad, fim


def decifrar(blob, chaves, recurso=None, arquivo=None):
    id_chave, nonce, aad, fim = ler_cabecalho(blob)
    chave = chaves.get(id_chave.hex())
    if chave is None:
        raise ValueError("chave %s nao esta ativa (revogada ou desconhecida)" % id_chave.hex())
    if recurso is not None and aad.split("\n", 1)[0] != caminho_logico(recurso, arquivo):
        raise ValueError("arquivo movido de resource ou de caminho")
    try:
        return AESGCM(chave).decrypt(nonce, blob[fim:], blob[:fim])
    except InvalidTag:
        raise ValueError("arquivo adulterado (tag de autenticacao invalida)")


# ---------------------------------------------------------------- leitura dos resources

def achar_resources(base):
    for raiz, pastas, arquivos in os.walk(base):
        pastas[:] = [p for p in pastas if not p.startswith(".")]
        if "meta.xml" in arquivos:
            nome = os.path.basename(raiz)
            if nome.startswith("[") and nome.endswith("]"):
                continue
            pastas[:] = []
            yield nome, raiz


def ler_meta(pasta):
    scripts, assets = [], []
    try:
        meta = ET.parse(os.path.join(pasta, "meta.xml")).getroot()
    except ET.ParseError as e:
        return None, str(e)
    for s in meta.iter("script"):
        src = s.get("src")
        if src:
            scripts.append((src, (s.get("type") or "server").lower(), (s.get("cache") or "true").lower()))
    for f in meta.iter("file"):
        if f.get("src"):
            assets.append(f.get("src"))
    return (scripts, assets), None


def sha256(dados):
    return hashlib.sha256(dados).hexdigest()


def analisar(base):
    rel = {"resources": 0, "client": [], "server": [], "shared": [], "assets": 0, "protegidos": 0,
           "faltando": [], "invalidos": [], "por_resource": {}}
    for nome, pasta in achar_resources(base):
        rel["resources"] += 1
        meta, erro = ler_meta(pasta)
        if meta is None:
            rel["invalidos"].append("%s/meta.xml (%s)" % (nome, erro))
            continue
        scripts, assets = meta
        rel["assets"] += len(assets)
        for src, tipo, _cache in scripts:
            caminho = os.path.join(pasta, src)
            if not os.path.isfile(caminho):
                rel["faltando"].append("%s/%s" % (nome, src))
                continue
            item = (nome, pasta, src)
            if tipo == "client":
                rel["client"].append(item)
                with open(caminho, "rb") as f:
                    if f.read(4) == MAGIA:
                        rel["protegidos"] += 1
            elif tipo == "shared":
                rel["shared"].append(item)
            else:
                rel["server"].append(item)
    return rel


def mostrar(rel, modo):
    print("River Resource Protector\n")
    print("Resources encontrados:", rel["resources"])
    print("Scripts de cliente:", len(rel["client"]), "(ja protegidos: %d)" % rel["protegidos"])
    print("Scripts de servidor:", len(rel["server"]))
    print("Scripts shared:", len(rel["shared"]))
    print("Arquivos (assets) no meta.xml:", rel["assets"])
    print("Arquivos que o meta.xml cita e nao existem:", len(rel["faltando"]))
    print("meta.xml invalidos:", len(rel["invalidos"]))
    print("\nModo:", modo)
    if rel["shared"]:
        print("\nScripts SHARED (vao abertos pro jogador, nao da pra proteger; separe a parte sensivel em script de servidor):")
        for n, _p, s in rel["shared"][:200]:
            print("  %s/%s" % (n, s))
    for titulo, lista in (("Arquivos faltando", rel["faltando"]), ("meta.xml invalidos", rel["invalidos"])):
        if lista:
            print("\n%s:" % titulo)
            for x in lista[:100]:
                print("  " + x)


# ---------------------------------------------------------------- site (chaves)

def ler_segredo_admin(arq):
    # Sem --segredos: usa o segredo guardado nesta VPS; na primeira vez pede para colar (nao aparece na tela)
    if not arq:
        arq = os.path.join(PASTA_CHAVES, "segredo-site.json")
        if not os.path.isfile(arq):
            import getpass
            s = getpass.getpass("Cole o valor de \"admin\" do segredos-river.json do site e aperte Enter: ").strip().strip('"')
            if not re.fullmatch(r"[0-9a-f]{64}", s):
                sys.exit("Esse valor nao parece o segredo admin (64 letras e numeros).")
            os.makedirs(PASTA_CHAVES, mode=0o700, exist_ok=True)
            fd = os.open(arq, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
            os.write(fd, json.dumps({"admin": s}).encode())
            os.close(fd)
    try:
        with open(arq) as f:
            s = json.load(f).get("admin", "")
    except (OSError, ValueError):
        sys.exit("Nao consegui ler o arquivo de segredos do site: %s" % arq)
    if not re.fullmatch(r"[0-9a-f]{64}", s):
        sys.exit("O arquivo de segredos nao tem o campo admin.")
    return s


def chamar_site(site, rota, segredo, corpo=None):
    req = urllib.request.Request(site.rstrip("/") + rota, method="POST" if corpo is not None else "GET",
                                 data=json.dumps(corpo).encode() if corpo is not None else None,
                                 headers={"Content-Type": "application/json", "X-River-Admin": segredo,
                                          "User-Agent": "river-protetor"})
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return json.load(r)
    except urllib.error.HTTPError as e:
        sys.exit("O site recusou (%d): %s" % (e.code, e.read()[:200].decode("utf-8", "replace")))
    except OSError as e:
        sys.exit("Nao consegui falar com o site: %s" % e)


def chaves_do_site(site, segredo):
    d = chamar_site(site, "/api/protecao/chaves", segredo)
    return {c["id"]: bytes.fromhex(c["chave"]) for c in d.get("chaves", []) if c.get("estado") == "ativa"}


# ---------------------------------------------------------------- assinatura do manifesto

def chave_assinatura():
    os.makedirs(PASTA_CHAVES, mode=0o700, exist_ok=True)
    if not os.path.isfile(ARQ_ASSINATURA):
        k = Ed25519PrivateKey.generate()
        pem = k.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption())
        fd = os.open(ARQ_ASSINATURA, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        os.write(fd, pem)
        os.close(fd)
        print("Chave de assinatura dos manifestos criada em", ARQ_ASSINATURA)
    with open(ARQ_ASSINATURA, "rb") as f:
        return serialization.load_pem_private_key(f.read(), None)


def canonico(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def gravar_manifesto(base, entradas, build, id_chave):
    k = chave_assinatura()
    pub = k.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)
    corpo = {"formato": 1, "build": build, "chave": id_chave, "gerado": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
             "arquivos": sorted(entradas, key=lambda e: e["arquivo"])}
    assinado = {"manifesto": corpo, "assinatura": base64.b64encode(k.sign(canonico(corpo))).decode(),
                "publica": pub.hex()}
    tmp = os.path.join(base, MANIFESTO + ".novo")
    with open(tmp, "w") as f:
        json.dump(assinado, f, ensure_ascii=False, indent=1)
    os.replace(tmp, os.path.join(base, MANIFESTO))


# ---------------------------------------------------------------- backup

def fazer_backup(base):
    destino = os.path.join(os.path.dirname(os.path.abspath(base)),
                           "backup-resources-%s.tar.gz" % datetime.datetime.now().strftime("%Y%m%d-%H%M%S"))
    total = 0
    with tarfile.open(destino, "w:gz") as tar:
        tar.add(base, arcname=os.path.basename(os.path.abspath(base)))
    for raiz, _p, arqs in os.walk(base):
        total += len(arqs)
    with tarfile.open(destino, "r:gz") as tar:  # confere se o backup abre e tem todos os arquivos
        n = sum(1 for m in tar.getmembers() if m.isfile())
    if n != total:
        os.remove(destino)
        sys.exit("O backup saiu incompleto (%d de %d arquivos). Nada foi alterado." % (n, total))
    print("Backup conferido (%d arquivos): %s" % (n, destino))
    return destino


def recusar_oficial(base):
    if "pterodactyl" in os.path.abspath(base).lower():
        sys.exit("Essa pasta e do servidor OFICIAL (Pterodactyl). O MTA comum nao abre arquivos protegidos. Nada foi feito.")


# ---------------------------------------------------------------- comandos

def cmd_proteger(a):
    base = a.pasta
    recusar_oficial(base)
    rel = analisar(base)
    pendentes = [c for c in rel["client"] if a.rotacionar or open(os.path.join(c[1], c[2]), "rb").read(4) != MAGIA]
    mostrar(rel, "APLICAR" if a.aplicar else "SIMULACAO (nada foi alterado; rode de novo com --aplicar)")
    print("\nScripts de cliente que serao protegidos agora:", len(pendentes))
    if not a.aplicar:
        return
    if not a.site:
        sys.exit("Para aplicar, informe --site https://jogueriver.pro")
    segredo = ler_segredo_admin(a.segredos)
    antigas = chaves_do_site(a.site, segredo) if a.rotacionar else {}
    fazer_backup(base)
    build = a.build or datetime.datetime.now().strftime("r%Y%m%d%H%M")
    nova = chamar_site(a.site, "/api/protecao/chave", segredo, {"build": build})
    chave, id_chave = bytes.fromhex(nova["chave"]), bytes.fromhex(nova["id"])
    entradas, erros = [], 0
    for nome, pasta, src in rel["client"]:
        caminho = os.path.join(pasta, src)
        with open(caminho, "rb") as f:
            dados = f.read()
        if dados[:4] == MAGIA:
            if not a.rotacionar:
                entradas.append(None)
                continue
            try:
                dados = decifrar(dados, antigas, nome, src)
            except ValueError as e:
                print("ERRO %s/%s: %s" % (nome, src, e))
                erros += 1
                continue
        blob = cifrar(dados, chave, id_chave, nome, src, build)
        assert decifrar(blob, {id_chave.hex(): chave}, nome, src) == dados
        tmp = caminho + ".rivp"
        with open(tmp, "wb") as f:
            f.write(blob)
        os.replace(tmp, caminho)
        dados = b"\0" * len(dados)
    # manifesto: todos os scripts (cliente protegido e servidor), com o hash do arquivo como esta no disco
    for tipo, lista in (("client", rel["client"]), ("server", rel["server"]), ("shared", rel["shared"])):
        for nome, pasta, src in lista:
            with open(os.path.join(pasta, src), "rb") as f:
                d = f.read()
            entradas.append({"arquivo": os.path.relpath(os.path.join(pasta, src), base).replace("\\", "/"), "resource": nome,
                             "tipo": tipo, "protegido": d[:4] == MAGIA, "sha256": sha256(d), "tamanho": len(d)})
    entradas = [e for e in entradas if e]
    gravar_manifesto(base, entradas, build, id_chave.hex())
    print("\nProtegidos com a chave %s (build %s). Erros: %d" % (id_chave.hex(), build, erros))
    print("Manifesto assinado:", os.path.join(base, MANIFESTO))


def cmd_verificar(a):
    base = a.pasta
    try:
        with open(os.path.join(base, MANIFESTO)) as f:
            m = json.load(f)
    except (OSError, ValueError):
        sys.exit("Sem manifesto em %s (rode o proteger antes)" % base)
    pub = Ed25519PublicKey.from_public_bytes(bytes.fromhex(m["publica"]))
    if os.path.isfile(ARQ_ASSINATURA):
        minha = chave_assinatura().public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw).hex()
        if minha != m["publica"]:
            print("ALERTA: o manifesto foi assinado por outra chave, nao pela desta VPS")
    try:
        pub.verify(base64.b64decode(m["assinatura"]), canonico(m["manifesto"]))
        print("Assinatura do manifesto: OK")
    except InvalidSignature:
        sys.exit("ASSINATURA INVALIDA: o manifesto foi alterado")
    chaves = chaves_do_site(a.site, ler_segredo_admin(a.segredos)) if a.site else None
    ok = alterados = faltando = falhas = 0
    for e in m["manifesto"]["arquivos"]:
        caminho = os.path.join(base, e["arquivo"])
        if not os.path.isfile(caminho):
            print("FALTANDO:", e["arquivo"])
            faltando += 1
            continue
        with open(caminho, "rb") as f:
            d = f.read()
        if sha256(d) != e["sha256"]:
            print("ALTERADO:", e["arquivo"])
            alterados += 1
            continue
        if chaves is not None and e["protegido"]:
            try:
                decifrar(d, chaves, e["resource"], e["arquivo"].split(e["resource"] + "/", 1)[-1])
            except ValueError as x:
                print("NAO ABRE:", e["arquivo"], "-", x)
                falhas += 1
                continue
        ok += 1
    print("Conferidos: %d OK, %d alterados, %d faltando, %d que nao abrem" % (ok, alterados, faltando, falhas))
    sys.exit(1 if alterados or faltando or falhas else 0)


def cmd_restaurar(a):
    recusar_oficial(a.pasta)
    destino = os.path.dirname(os.path.abspath(a.pasta))
    with tarfile.open(a.backup, "r:gz") as tar:
        raiz = os.path.basename(os.path.abspath(a.pasta))
        membros = [m for m in tar.getmembers() if m.name == raiz or m.name.startswith(raiz + "/")]
        if not membros:
            sys.exit("Esse backup nao e da pasta %s" % raiz)
        try:
            tar.extractall(destino, members=membros, filter="data")
        except TypeError:  # Python antigo, sem o filtro de seguranca do tarfile
            tar.extractall(destino, members=[m for m in membros if m.isfile() or m.isdir()])
    print("Restaurado em", a.pasta)


def main():
    p = argparse.ArgumentParser(description="River Resource Protector")
    s = p.add_subparsers(dest="cmd", required=True)
    x = s.add_parser("analisar"); x.add_argument("pasta")
    x = s.add_parser("proteger"); x.add_argument("pasta"); x.add_argument("--site"); x.add_argument("--segredos")
    x.add_argument("--build"); x.add_argument("--aplicar", action="store_true"); x.add_argument("--rotacionar", action="store_true")
    x = s.add_parser("verificar"); x.add_argument("pasta"); x.add_argument("--site"); x.add_argument("--segredos")
    x = s.add_parser("restaurar"); x.add_argument("backup"); x.add_argument("pasta")
    a = p.parse_args()
    if a.cmd == "analisar":
        mostrar(analisar(a.pasta), "SO ANALISE")
    elif a.cmd == "proteger":
        cmd_proteger(a)
    elif a.cmd == "verificar":
        cmd_verificar(a)
    else:
        cmd_restaurar(a)


if __name__ == "__main__":
    main()
