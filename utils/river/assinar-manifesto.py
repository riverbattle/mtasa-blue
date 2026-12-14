#!/usr/bin/env python3
# Assinatura das atualizacoes do River (launcher.json e cliente.json) com Ed25519.
#
# Por que existe: o launcher baixa o jogo e a si mesmo de uma Release do GitHub. Com a assinatura, quem
# conseguir trocar o arquivo ou o manifesto no caminho nao consegue fazer o launcher instalar nada: a
# chave privada fica so no segredo RIVER_ASSINATURA do GitHub, e a publica vai compilada no launcher.
#
#   python3 assinar-manifesto.py --gerar            cria uma chave nova (cole no segredo RIVER_ASSINATURA)
#   python3 assinar-manifesto.py --publica          mostra a chave publica (usa a variavel RIVER_ASSINATURA)
#   python3 assinar-manifesto.py arquivo.json       assina o manifesto (usa a variavel RIVER_ASSINATURA)
#
# Mensagem assinada: "versao|url|sha256|tamanho" (sha256 em minusculas), igual ao launcher.
import json, os, re, sys
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives import serialization


def chave():
    s = os.environ.get("RIVER_ASSINATURA", "").strip()
    if not re.fullmatch(r"[0-9a-fA-F]{64}", s):
        sys.exit("RIVER_ASSINATURA ausente ou invalida (64 caracteres hexadecimais)")
    return Ed25519PrivateKey.from_private_bytes(bytes.fromhex(s))


def main():
    if sys.argv[1:] == ["--gerar"]:
        k = Ed25519PrivateKey.generate()
        print(k.private_bytes(serialization.Encoding.Raw, serialization.PrivateFormat.Raw, serialization.NoEncryption()).hex())
        return
    if sys.argv[1:] == ["--publica"]:
        print(chave().public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw).hex())
        return
    caminho = sys.argv[1]
    with open(caminho, encoding="utf-8-sig") as f:
        m = json.load(f)
    msg = "%s|%s|%s|%d" % (m["versao"], m["url"], str(m["sha256"]).lower(), int(m["tamanho"]))
    m["assinatura"] = chave().sign(msg.encode()).hex()
    with open(caminho, "w", encoding="utf-8") as f:
        json.dump(m, f, indent=2)
    print("assinado:", caminho)


if __name__ == "__main__":
    main()
