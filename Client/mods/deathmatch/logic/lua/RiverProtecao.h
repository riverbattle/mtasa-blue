/*****************************************************************************
 *
 *  PROJECT:     River Battle (baseado no Multi Theft Auto)
 *  FILE:        mods/deathmatch/logic/lua/RiverProtecao.h
 *  PURPOSE:     Abre scripts de cliente protegidos no formato RIVP v1 (AES-256-GCM)
 *
 *  Por que existe: o formato antigo (RIVS1, AES-CTR com uma chave fixa compilada no jogo) nao
 *  autenticava o conteudo e deixava a chave dentro do executavel publico. No RIVP:
 *    - o GCM autentica o arquivo inteiro, entao um byte alterado, um arquivo cortado ou um
 *      cabecalho mexido sao recusados antes de qualquer coisa rodar;
 *    - o cabecalho leva "<resource>/<arquivo>\n<build>" como dado autenticado, entao um arquivo
 *      protegido nao pode ser trocado de resource nem de caminho;
 *    - a chave nao fica no jogo: e criada no site, entregue ao launcher so depois do login e da
 *      conferencia de banimento, e o launcher a deixa numa memoria compartilhada da sessao do
 *      Windows ("Local\RiverChaves"). Chave revogada no site some do launcher no pulso seguinte.
 *
 *  Formato: MAGIA "RIVP"(4) VERSAO 1(1) ALG 1=AES-256-GCM(1) ID_CHAVE(8) NONCE(12)
 *           TAM_AAD(2, little-endian) AAD CIFRADO TAG(16). O AAD do GCM e o cabecalho inteiro.
 *
 *  Limite honesto: a chave precisa existir na memoria do PC do jogador enquanto o script e aberto.
 *  Quem controla o proprio PC (depurador, dump de memoria) consegue extrair; a protecao impede
 *  a copia direta do cache e a adulteracao, e cada build novo troca a chave.
 *
 *  Este arquivo nao depende do resto do cliente para poder ser testado fora do Windows
 *  (utils/river/tests/teste_rivp.cpp).
 *
 *****************************************************************************/
#pragma once

#include <cryptopp/aes.h>
#include <cryptopp/gcm.h>
#include <cryptopp/filters.h>
#include <algorithm>
#include <cstdint>
#include <cstring>
#include <functional>
#include <string>
#include <vector>

#ifdef _WIN32
    #include <windows.h>
#endif

namespace River
{
    constexpr size_t RIVP_CABECALHO_FIXO = 28;
    constexpr size_t RIVP_TAG = 16;

    inline bool EhProtegido(const char* pDados, size_t uiTamanho)
    {
        return uiTamanho >= 4 && memcmp(pDados, "RIVP", 4) == 0;
    }

    // Normaliza "riv_hud\client\hud.lua" para "riv_hud/client/hud.lua" em minusculas, igual a ferramenta
    inline std::string CaminhoLogico(const std::string& strCaminho)
    {
        std::string s = strCaminho;
        std::replace(s.begin(), s.end(), '\\', '/');
        while (!s.empty() && s.front() == '/')
            s.erase(s.begin());
        std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(tolower(c)); });
        return s;
    }

    // Procura a chave pelo ID (8 bytes) e escreve 32 bytes em pChave. Devolve false se nao houver.
    using BuscarChave = std::function<bool(const unsigned char* pId, unsigned char* pChave)>;

    // Abre o arquivo protegido. Em caso de sucesso, vecSaida recebe o script aberto (o chamador zera depois).
    inline bool AbrirProtegido(const char* pDados, size_t uiTamanho, const std::string& strNomeLogico, const BuscarChave& buscar, std::vector<char>& vecSaida,
                               std::string& strErro)
    {
        const auto* p = reinterpret_cast<const unsigned char*>(pDados);
        if (uiTamanho < RIVP_CABECALHO_FIXO + RIVP_TAG || !EhProtegido(pDados, uiTamanho))
            return strErro = "arquivo protegido incompleto", false;
        if (p[4] != 1 || p[5] != 1)
            return strErro = "versao do arquivo protegido desconhecida (atualize o jogo)", false;
        const size_t uiAad = p[26] | (p[27] << 8);
        const size_t uiFimCab = RIVP_CABECALHO_FIXO + uiAad;
        if (uiFimCab + RIVP_TAG > uiTamanho)
            return strErro = "arquivo protegido truncado", false;

        // O caminho autenticado precisa ser o do arquivo que esta sendo carregado
        const std::string strAad(reinterpret_cast<const char*>(p + RIVP_CABECALHO_FIXO), uiAad);
        const std::string strCaminhoAad = strAad.substr(0, strAad.find('\n'));
        const std::string strEsperado = CaminhoLogico(strNomeLogico);
        if (strCaminhoAad.empty() || strEsperado.size() < strCaminhoAad.size() ||
            strEsperado.compare(strEsperado.size() - strCaminhoAad.size(), strCaminhoAad.size(), strCaminhoAad) != 0 ||
            (strEsperado.size() > strCaminhoAad.size() && strEsperado[strEsperado.size() - strCaminhoAad.size() - 1] != '/'))
            return strErro = "arquivo protegido fora do lugar", false;

        unsigned char chave[32];
        if (!buscar(p + 6, chave))
            return strErro = "chave do servidor indisponivel (abra o jogo pelo River Launcher)", false;

        const size_t uiCifrado = uiTamanho - uiFimCab - RIVP_TAG;
        vecSaida.assign(uiCifrado, 0);
        bool bOk = false;
        try
        {
            CryptoPP::GCM<CryptoPP::AES>::Decryption gcm;
            gcm.SetKeyWithIV(chave, sizeof(chave), p + 14, 12);
            CryptoPP::AuthenticatedDecryptionFilter filtro(
                gcm, nullptr, CryptoPP::AuthenticatedDecryptionFilter::MAC_AT_BEGIN | CryptoPP::AuthenticatedDecryptionFilter::THROW_EXCEPTION, RIVP_TAG);
            filtro.ChannelPut(CryptoPP::DEFAULT_CHANNEL, p + uiTamanho - RIVP_TAG, RIVP_TAG);
            filtro.ChannelPut(CryptoPP::AAD_CHANNEL, p, uiFimCab);
            filtro.ChannelMessageEnd(CryptoPP::AAD_CHANNEL);
            filtro.ChannelPut(CryptoPP::DEFAULT_CHANNEL, p + uiFimCab, uiCifrado);
            filtro.ChannelMessageEnd(CryptoPP::DEFAULT_CHANNEL);
            // So depois da tag conferida o conteudo sai do filtro
            if (filtro.GetLastResult() && filtro.MaxRetrievable() == uiCifrado)
            {
                filtro.Get(reinterpret_cast<CryptoPP::byte*>(vecSaida.data()), uiCifrado);
                bOk = true;
            }
        }
        catch (const CryptoPP::Exception&)
        {
        }
        std::fill(std::begin(chave), std::end(chave), 0);
        if (!bOk)
        {
            std::fill(vecSaida.begin(), vecSaida.end(), 0);
            vecSaida.clear();
            strErro = "arquivo protegido adulterado ou chave errada";
        }
        return bOk;
    }

#ifdef _WIN32
    // Chaves que o River Launcher publica para esta sessao do Windows:
    // "RIVK"(4) QUANTIDADE(4, little-endian) e, para cada chave, ID(8) + CHAVE(32).
    // A memoria e lida na hora e a copia local e zerada; o jogo nao guarda chave nenhuma.
    inline bool BuscarChaveDoLauncher(const unsigned char* pId, unsigned char* pChave)
    {
        HANDLE hMapa = OpenFileMappingW(FILE_MAP_READ, FALSE, L"Local\\RiverChaves");
        if (!hMapa)
            return false;
        bool        bAchou = false;
        const auto* pBase = static_cast<const unsigned char*>(MapViewOfFile(hMapa, FILE_MAP_READ, 0, 0, 0));
        if (pBase)
        {
            MEMORY_BASIC_INFORMATION mbi{};
            const size_t             uiMax = VirtualQuery(pBase, &mbi, sizeof(mbi)) ? mbi.RegionSize : 0;
            if (uiMax >= 8 && memcmp(pBase, "RIVK", 4) == 0)
            {
                uint32_t n;
                memcpy(&n, pBase + 4, 4);
                for (uint32_t i = 0; i < n && 8 + (i + 1) * 40 <= uiMax; i++)
                {
                    const unsigned char* e = pBase + 8 + i * 40;
                    if (memcmp(e, pId, 8) == 0)
                    {
                        memcpy(pChave, e + 8, 32);
                        bAchou = true;
                        break;
                    }
                }
            }
            UnmapViewOfFile(pBase);
        }
        CloseHandle(hMapa);
        return bAchou;
    }
#endif
}  // namespace River
