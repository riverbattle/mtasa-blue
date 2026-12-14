// Teste do leitor RIVP do jogo (RiverProtecao.h) contra arquivos gerados pela ferramenta Python.
// Compilar: g++ -std=c++17 -I../../../Client/mods/deathmatch/logic/lua teste_rivp.cpp -lcryptopp
#include "RiverProtecao.h"
#include <cstdio>
#include <fstream>
#include <iterator>
static std::vector<char> ler(const char* f) { std::ifstream i(f, std::ios::binary); return {std::istreambuf_iterator<char>(i), {}}; }
int main(int argc, char** argv)
{
    // argv: chave_hex id_hex arquivo esperado_original
    auto hex = [](const std::string& h) { std::vector<unsigned char> v; for (size_t i = 0; i < h.size(); i += 2) v.push_back((unsigned char)std::stoi(h.substr(i, 2), nullptr, 16)); return v; };
    auto chave = hex(argv[1]), id = hex(argv[2]);
    River::BuscarChave busca = [&](const unsigned char* p, unsigned char* k) { if (memcmp(p, id.data(), 8)) return false; memcpy(k, chave.data(), 32); return true; };
    auto blob = ler(argv[3]), orig = ler(argv[4]);
    int falhas = 0;
    auto caso = [&](const char* nome, std::vector<char> b, const char* caminho, bool deveAbrir) {
        std::vector<char> out; std::string erro;
        bool ok = River::AbrirProtegido(b.data(), b.size(), caminho, busca, out, erro);
        bool certo = ok == deveAbrir && (!ok || out == orig);
        printf("%-34s %s %s\n", nome, certo ? "OK  " : "FALHOU", ok ? "" : erro.c_str());
        falhas += !certo;
    };
    caso("abre (caminho do cache)", blob, "C:\\MTA\\mods\\deathmatch\\resource-cache\\unzipped\\riv_hud\\client\\hud.lua", true);
    caso("abre (caminho curto)", blob, "riv_hud\\client\\HUD.lua", true);
    caso("recusa outro resource", blob, "riv_outro\\client\\hud.lua", false);
    caso("recusa sufixo parecido", blob, "xriv_hud\\client\\hud.lua", false);
    { auto b = blob; b.back() ^= 1; caso("recusa tag alterada", b, "riv_hud/client/hud.lua", false); }
    { auto b = blob; b[70] ^= 1; caso("recusa conteudo alterado", b, "riv_hud/client/hud.lua", false); }
    { auto b = blob; b[30] ^= 1; caso("recusa cabecalho alterado", b, "riv_hud/client/hud.lua", false); }
    { auto b = blob; b.resize(b.size() - 3); caso("recusa truncado", b, "riv_hud/client/hud.lua", false); }
    { auto b = blob; b.resize(20); caso("recusa muito curto", b, "riv_hud/client/hud.lua", false); }
    { auto b = blob; b[26] = (char)0xff; b[27] = (char)0xff; caso("recusa tamanho de AAD falso", b, "riv_hud/client/hud.lua", false); }
    { auto b = blob; b[6] ^= 1; caso("recusa chave desconhecida", b, "riv_hud/client/hud.lua", false); }
    return falhas;
}
