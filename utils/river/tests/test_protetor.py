# Testes do formato RIVP v1 e do fluxo do River Resource Protector (sem site: chaves locais).
import importlib.util, os, struct, subprocess, sys, tempfile, unittest
AQUI = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("protetor", os.path.join(AQUI, "..", "river-protetor.py"))
P = importlib.util.module_from_spec(spec); spec.loader.exec_module(P)

K = os.urandom(32); ID = os.urandom(8); CH = {ID.hex(): K}
TXT = b"addEventHandler('onClientRender', root, function() end)\n" * 50

class Formato(unittest.TestCase):
    def blob(self):
        return P.cifrar(TXT, K, ID, "riv_hud", "client/hud.lua", "r1")
    def test_ida_e_volta(self):
        self.assertEqual(P.decifrar(self.blob(), CH, "riv_hud", "client/hud.lua"), TXT)
    def test_maiusculas_e_barras(self):
        self.assertEqual(P.decifrar(self.blob(), CH, "RIV_HUD", "client\\HUD.lua"), TXT)
    def test_nonce_unico(self):
        nonces = {self.blob()[14:26] for _ in range(500)}
        self.assertEqual(len(nonces), 500)
    def test_tag_adulterada(self):
        b = bytearray(self.blob()); b[-1] ^= 1
        with self.assertRaisesRegex(ValueError, "adulterado"): P.decifrar(bytes(b), CH)
    def test_conteudo_adulterado(self):
        b = bytearray(self.blob()); b[60] ^= 0x20
        with self.assertRaisesRegex(ValueError, "adulterado"): P.decifrar(bytes(b), CH)
    def test_metadado_adulterado(self):
        b = bytearray(self.blob()); i = bytes(b).index(b"r1"); b[i+1] = ord("2")
        with self.assertRaisesRegex(ValueError, "adulterado"): P.decifrar(bytes(b), CH)
    def test_truncado(self):
        for n in (10, 27, 40):
            with self.assertRaises(ValueError): P.decifrar(self.blob()[:n], CH)
        with self.assertRaisesRegex(ValueError, "adulterado"): P.decifrar(self.blob()[:-5], CH)
    def test_tamanho_aad_falso(self):
        b = bytearray(self.blob()); b[26:28] = struct.pack("<H", 60000)
        with self.assertRaisesRegex(ValueError, "truncado"): P.decifrar(bytes(b), CH)
    def test_movido_de_resource(self):
        with self.assertRaisesRegex(ValueError, "movido"): P.decifrar(self.blob(), CH, "riv_outro", "client/hud.lua")
    def test_chave_revogada(self):
        with self.assertRaisesRegex(ValueError, "nao esta ativa"): P.decifrar(self.blob(), {})
    def test_chave_errada_mesmo_id(self):
        with self.assertRaisesRegex(ValueError, "adulterado"): P.decifrar(self.blob(), {ID.hex(): os.urandom(32)})
    def test_versao_desconhecida(self):
        b = bytearray(self.blob()); b[4] = 9
        with self.assertRaisesRegex(ValueError, "versao"): P.decifrar(bytes(b), CH)

class Ferramenta(unittest.TestCase):
    def test_analise_e_oficial(self):
        with tempfile.TemporaryDirectory() as d:
            r = os.path.join(d, "resources", "[grupo]", "riv_x"); os.makedirs(r)
            open(os.path.join(r, "meta.xml"), "w").write('<meta><script src="c.lua" type="client"/><script src="s.lua"/><script src="sh.lua" type="shared"/><file src="a.png"/></meta>')
            for f in ("c.lua", "s.lua", "sh.lua"): open(os.path.join(r, f), "w").write("x=1")
            rel = P.analisar(os.path.join(d, "resources"))
            self.assertEqual((rel["resources"], len(rel["client"]), len(rel["server"]), len(rel["shared"]), rel["assets"]), (1, 1, 1, 1, 1))
            with self.assertRaises(SystemExit): P.recusar_oficial("/var/lib/pterodactyl/volumes/x/mods/deathmatch/resources")
    def test_manifesto_assinado(self):
        with tempfile.TemporaryDirectory() as d:
            P.ARQ_ASSINATURA = os.path.join(d, "k.pem"); P.PASTA_CHAVES = d
            base = os.path.join(d, "res"); os.makedirs(base)
            P.gravar_manifesto(base, [{"arquivo": "a/b.lua", "resource": "a", "tipo": "server", "protegido": False, "sha256": "0"*64, "tamanho": 1}], "r1", ID.hex())
            import json, base64
            m = json.load(open(os.path.join(base, P.MANIFESTO)))
            pub = P.Ed25519PublicKey.from_public_bytes(bytes.fromhex(m["publica"]))
            pub.verify(base64.b64decode(m["assinatura"]), P.canonico(m["manifesto"]))
            m["manifesto"]["arquivos"][0]["sha256"] = "1"*64
            with self.assertRaises(P.InvalidSignature): pub.verify(base64.b64decode(m["assinatura"]), P.canonico(m["manifesto"]))

if __name__ == "__main__":
    unittest.main()
