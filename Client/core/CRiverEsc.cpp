/*****************************************************************************
 *
 *  PROJECT:     River Battle (baseado no Multi Theft Auto)
 *  LICENSE:     See LICENSE in the top level directory
 *  FILE:        core/CRiverEsc.cpp
 *  PURPOSE:     Telas do River Battle desenhadas pelo navegador embutido:
 *               abertura, menu, carregamento e pausa (ESC)
 *
 *  A pagina fica em MTA/river/esc (esc.html). Ela fala com o jogo por
 *  mta.triggerEvent("river", acao, ...) e recebe os dados por riverModo,
 *  riverEstado, riverConfig e riverTeclas.
 *  Se a pagina nao existir ou o navegador falhar, as telas antigas continuam valendo.
 *
 *****************************************************************************/

#include "StdInc.h"
#include "CRiverEsc.h"
#include "CGUI.h"
#include "CCommands.h"
#include "CSettings.h"
#include "CModManager.h"
#include <game/CGame.h>
#include <game/CSettings.h>
#include <game/CControllerConfigManager.h>
#include <core/CWebCoreInterface.h>
#include <core/CWebViewInterface.h>
#include <core/CRenderItemManagerInterface.h>
#include <river.h>

namespace
{
    const char* const RIVER_ESC_PASTA = "MTA/river/esc";
    const char* const RIVER_ESC_URL = "http://mta/local/esc.html";
    const char* const RIVER_ESC_PACOTE = "MTA/river/telas.riv";
    const char* const RIVER_ESC_PREFIXO = "river-tela/";

    const unsigned char RIVER_ESC_CHAVE[] = {0x52, 0xc1, 0x9b, 0x07, 0xe4, 0x5a, 0x3d, 0xf8, 0xa6, 0x10, 0x5e, 0x9c,
                                             0x2b, 0x77, 0xd3, 0x40, 0x6f, 0x8e, 0x1a, 0x95, 0xc4, 0x02, 0x3b, 0xd7};

    const char* const RIVER_CONTROLES[] = {"fire",        "aim_weapon",    "next_weapon",  "previous_weapon",   "forwards",           "backwards",
                                           "left",        "right",         "jump",         "sprint",            "crouch",             "walk",
                                           "enter_exit",  "action",        "look_behind",  "change_camera",     "zoom_in",            "zoom_out",
                                           "accelerate",  "brake_reverse", "vehicle_left", "vehicle_right",     "handbrake",          "horn",
                                           "vehicle_fire", "vehicle_secondary_fire", "vehicle_look_left", "vehicle_look_right", "vehicle_look_behind"};

    SString RiverTextoJS(const std::string& strTexto)
    {
        SString strSaida;
        for (const char c : strTexto)
        {
            if (c == '\\' || c == '"' || c == '\'')
            {
                strSaida += '\\';
                strSaida += c;
            }
            else if (c == '\n')
                strSaida += "\\n";
            else if (c == '<' || c == '>' || static_cast<unsigned char>(c) < 0x20)
                strSaida += ' ';
            else
                strSaida += c;
        }
        return strSaida;
    }

    bool RiverComandoPadrao(const std::string& strComando, const std::string& strArgumentos)
    {
        if (strComando == "chatbox")
            return strArgumentos == "chatboxsay" || strArgumentos.compare(0, 7, "teamsay") == 0;
        if (strComando == "voiceptt")
            return strArgumentos == "1";
        return strComando == "screenshot" || strComando == "enter_passenger";
    }

    std::string RiverIdComando(const CCommandBind* pBind)
    {
        return "cmd:" + pBind->command + "|" + pBind->arguments + "|" + pBind->resource;
    }

    bool RiverComandoListado(const CCommandBind* pBind)
    {
        if (!pBind || pBind->isBeingDeleted || !pBind->isActive || !pBind->triggerState || !pBind->boundKey)
            return false;
        return !pBind->resource.empty() || RiverComandoPadrao(pBind->command, pBind->arguments);
    }

    int RiverPorcento(float fValor)
    {
        return static_cast<int>(std::max(0.0f, std::min(1.0f, fValor)) * 100.0f + 0.5f);
    }
}

CRiverEsc& CRiverEsc::Instancia()
{
    static CRiverEsc instancia;
    return instancia;
}

void CRiverEsc::Preparar()
{
    if (m_bTentou)
        return;
    m_bTentou = true;

    // Com os arquivos soltos na pasta (modo de desenvolvimento) eles valem; sem eles, vale o pacote cifrado
    m_bSoltas = FileExists(CalcMTASAPath(PathJoin(RIVER_ESC_PASTA, "esc.html")));
    if (!m_bSoltas && !CarregarPacote())
        return;

    CGUI*              pGUI = g_pCore->GetGUI();
    CWebCoreInterface* pWebCore = g_pCore->GetWebCore();
    if (!pGUI || !pWebCore)
        return;

    const CVector2D vecTela = pGUI->GetResolution();
    if (vecTela.fX < 320.0f || vecTela.fY < 240.0f)
        return;

    m_pItem = g_pCore->GetGraphics()->GetRenderItemManager()->CreateWebBrowser(static_cast<uint>(vecTela.fX), static_cast<uint>(vecTela.fY));
    if (!m_pItem)
        return;

    m_pView = pWebCore->CreateWebView(static_cast<unsigned int>(vecTela.fX), static_cast<unsigned int>(vecTela.fY), true, m_pItem, true);
    if (!m_pView)
    {
        m_pItem->Release();
        m_pItem = nullptr;
        return;
    }

    m_ulPreparou = GetTickCount32();
    m_pView->SetWebBrowserEvents(this);
    m_pView->Initialise();
    m_pView->LoadURL(RIVER_ESC_URL, false);

    m_pGUI = pGUI->CreateWebBrowser(static_cast<CGUIElement*>(nullptr));
    if (m_pGUI)
    {
        m_pGUI->SetPosition(CVector2D(0.0f, 0.0f), false);
        m_pGUI->SetSize(vecTela, false);
        m_pGUI->LoadFromWebView(m_pView);
        m_pGUI->SetFrameEnabled(false);
        m_pGUI->SetVisible(false);

        // Fica acima das janelas dos scripts e abaixo do console e dos avisos do jogo
        m_pGUI->SetAlwaysOnTop(true);
        m_pGUI->MoveToBack();
        m_pGUI->SetZOrderingEnabled(false);
    }
}

bool CRiverEsc::CarregarPacote()
{
    if (!m_pacote.empty())
        return true;

    std::vector<char> dados;
    if (!FileLoad(CalcMTASAPath(RIVER_ESC_PACOTE), dados) || dados.size() < 9 || memcmp(dados.data(), "RIVT1", 5) != 0)
        return false;

    // Decifra o corpo (mesma conta do empacotador)
    const size_t  uiTamanho = dados.size() - 5;
    auto*         pCorpo = reinterpret_cast<unsigned char*>(dados.data()) + 5;
    std::uint32_t uiEstado = 0x9E3779B9u ^ static_cast<std::uint32_t>(uiTamanho);
    for (size_t i = 0; i < uiTamanho; i++)
    {
        uiEstado ^= uiEstado << 13;
        uiEstado ^= uiEstado >> 17;
        uiEstado ^= uiEstado << 5;
        pCorpo[i] ^= static_cast<unsigned char>(uiEstado & 0xFF) ^ RIVER_ESC_CHAVE[i % sizeof(RIVER_ESC_CHAVE)];
    }

    auto ler = [&](size_t uiPosicao, size_t uiBytes) -> std::uint32_t
    {
        std::uint32_t uiValor = 0;
        for (size_t i = 0; i < uiBytes; i++)
            uiValor |= static_cast<std::uint32_t>(pCorpo[uiPosicao + i]) << (8 * i);
        return uiValor;
    };

    size_t              uiPosicao = 4;
    const std::uint32_t uiArquivos = ler(0, 4);
    if (uiArquivos == 0 || uiArquivos > 512)
        return false;

    for (std::uint32_t i = 0; i < uiArquivos; i++)
    {
        if (uiPosicao + 2 > uiTamanho)
            return false;
        const size_t uiNome = ler(uiPosicao, 2);
        uiPosicao += 2;
        if (uiPosicao + uiNome + 4 > uiTamanho)
            return false;
        const std::string strNome(reinterpret_cast<const char*>(pCorpo) + uiPosicao, uiNome);
        uiPosicao += uiNome;
        const size_t uiDados = ler(uiPosicao, 4);
        uiPosicao += 4;
        if (uiDados > uiTamanho || uiPosicao + uiDados > uiTamanho)
            return false;
        m_pacote[strNome] = std::string(reinterpret_cast<const char*>(pCorpo) + uiPosicao, uiDados);
        uiPosicao += uiDados;
    }

    if (m_pacote.find("esc.html") == m_pacote.end())
    {
        m_pacote.clear();
        return false;
    }
    return true;
}

void CRiverEsc::Destruir()
{
    m_strModo.clear();
    m_bPronto = false;
    m_bFalhou = false;
    m_bTentou = false;
    m_bCapturando = false;
    m_fila.clear();
    m_bVisivel = false;
    m_bFoco = false;
    m_bConsole = false;
    m_uiConsolePendentes = m_console.size();
    m_pAvisoDono = nullptr;
    m_avisoClique = nullptr;

    if (m_pView)
        m_pView->ClearWebBrowserEvents(this);

    if (m_pGUI)
    {
        m_pGUI->LoadFromWebView(nullptr);
        delete m_pGUI;
        m_pGUI = nullptr;
    }

    if (m_pView)
    {
        if (CWebCoreInterface* pWebCore = g_pCore->GetWebCoreUnchecked())
            pWebCore->DestroyWebView(m_pView);
        m_pView = nullptr;
    }

    if (m_pItem)
    {
        m_pItem->Release();
        m_pItem = nullptr;
    }
}

void CRiverEsc::Atualizar()
{
    if (!m_pView || !m_pGUI)
        return;

    const bool bFechando = m_ulSaiuDaPausa != 0 && GetTickCount32() - m_ulSaiuDaPausa < 190;
    const bool bVisivel = Disponivel() && (!m_strModo.empty() || m_bConsole || m_pAvisoDono != nullptr || bFechando);
    if (bVisivel != m_bVisivel)
    {
        m_bVisivel = bVisivel;
        m_pGUI->SetVisible(bVisivel);
        m_pView->SetRenderingPaused(!bVisivel);
    }

    const bool bFoco = bVisivel && RecebeTeclado();
    if (bFoco != m_bFoco)
    {
        m_bFoco = bFoco;
        if (bFoco)
            m_pGUI->Activate();
        m_pView->Focus(bFoco);
    }
}

bool CRiverEsc::Definir(const char* szModo)
{
    std::string strModo = szModo ? szModo : "";
    if (!Disponivel())
        strModo.clear();

    if (strModo != m_strModo)
    {
        m_ulSaiuDaPausa = (m_strModo == "pausa" && strModo.empty()) ? GetTickCount32() : 0;
        m_strModo = strModo;
        m_bCapturando = false;

        if (m_pView)
        {
            m_pView->ExecuteJavascript(SString("if (window.riverModo) riverModo(\"%s\");", strModo.c_str()));
            if (!strModo.empty())
            {
                m_iQuadros = 0;
                m_ulUltimoEnvio = GetTickCount32();
                EnviarEstado();
                if (strModo == "pausa" || strModo == "menu")
                {
                    EnviarConfig();
                    EnviarTeclas();
                }
            }
        }
    }

    Atualizar();
    return !m_strModo.empty();
}

void CRiverEsc::Console(bool bAberto)
{
    if (!Disponivel())
        bAberto = false;
    if (bAberto == m_bConsole)
        return;

    m_bConsole = bAberto;
    if (m_pView)
        m_pView->ExecuteJavascript(bAberto ? "if (window.riverConsoleAberto) riverConsoleAberto(true);" : "if (window.riverConsoleAberto) riverConsoleAberto(false);");
    Atualizar();
}

void CRiverEsc::ConsoleLinha(const char* szTexto)
{
    if (!szTexto)
        return;

    std::vector<SString> partes;
    const SString        strTexto(std::string{szTexto});
    strTexto.Split("\n", partes);
    for (const SString& strParte : partes)
    {
        if (strParte.empty() && partes.size() > 1)
            continue;

        m_console.push_back(strParte.length() > 600 ? strParte.Left(600) : strParte);
        m_uiConsolePendentes++;
        if (m_console.size() > 400)
            m_console.pop_front();
    }
    m_uiConsolePendentes = std::min(m_uiConsolePendentes, m_console.size());
}

void CRiverEsc::ConsoleLimpar()
{
    m_console.clear();
    m_uiConsolePendentes = 0;
    if (m_pView && Disponivel())
        m_pView->ExecuteJavascript("if (window.riverConsoleLimpar) riverConsoleLimpar();");
}

bool CRiverEsc::Aviso(const void* pDono, const std::string& strTitulo, const std::string& strTexto, const std::vector<std::string>& botoes,
                      std::function<void(unsigned int)> aoClicar, const char* szCampo)
{
    if (!Disponivel() || !pDono)
        return false;

    SString strBotoes;
    for (const std::string& strBotao : botoes)
    {
        if (!strBotoes.empty())
            strBotoes += ", ";
        strBotoes += SString("\"%s\"", *RiverTextoJS(strBotao));
    }

    m_pAvisoDono = pDono;
    m_avisoClique = std::move(aoClicar);
    m_bAvisoCampo = szCampo != nullptr;
    m_strAvisoCampo.clear();
    // Com campo (ex.: senha do servidor) a pagina mostra uma caixa de texto e recebe o teclado
    const SString strCampo = szCampo ? SString(", campo: \"%s\"", *RiverTextoJS(szCampo)) : SString();
    m_pView->ExecuteJavascript(SString("if (window.riverAviso) riverAviso({ titulo: \"%s\", texto: \"%s\", botoes: [%s]%s });", *RiverTextoJS(strTitulo),
                                       *RiverTextoJS(strTexto), strBotoes.c_str(), strCampo.c_str()));
    Atualizar();
    return true;
}

void CRiverEsc::AvisoFechar(const void* pDono)
{
    if (!pDono || m_pAvisoDono != pDono)
        return;

    m_pAvisoDono = nullptr;
    m_avisoClique = nullptr;
    m_bAvisoCampo = false;
    if (m_pView)
        m_pView->ExecuteJavascript("if (window.riverAviso) riverAviso(null);");
    Atualizar();
}

bool CRiverEsc::Carregando(bool bAtivo, float fProgresso, const char* szTexto)
{
    m_bCarregando = bAtivo;
    m_fProgresso = std::max(0.0f, std::min(1.0f, fProgresso));
    m_strCarregando = szTexto ? szTexto : "";
    return Disponivel();
}

void CRiverEsc::EnviarEstado()
{
    if (!m_pView)
        return;

    std::string strApelido;
    CVARS_GET("nick", strApelido);

    int iPing = 0;
    if (g_pCore->IsConnected() && g_pCore->GetNetwork())
        iPing = g_pCore->GetNetwork()->GetPing();

    m_pView->ExecuteJavascript(SString("if (window.riverEstado) riverEstado({ apelido: \"%s\", ping: %d, fps: %d, jogadores: %d, baixando: %s, progresso: %d, "
                                       "carga: \"%s\" });",
                                       *RiverTextoJS(strApelido), iPing, m_iFPS, m_iJogadores, m_bCarregando ? "true" : "false",
                                       static_cast<int>(m_fProgresso * 1000.0f), *RiverTextoJS(m_strCarregando)));
}

void CRiverEsc::EnviarConfig()
{
    if (!m_pView || !g_pCore->GetGame())
        return;

    CGameSettings* pJogo = g_pCore->GetGame()->GetSettings();
    if (!pJogo)
        return;

    int iFPS = 0, iFov = 70, iLinhas = 10;
    CVARS_GET("fps_limit", iFPS);
    CVARS_GET("fov", iFov);
    CVARS_GET("chat_lines", iLinhas);

    bool bSombras = false, bVertical = false, bInverter = false, bContorno = false;
    CVARS_GET("dynamic_ped_shadows", bSombras);
    CVARS_GET("use_mouse_sensitivity_for_aiming", bVertical);
    CVARS_GET("invert_mouse", bInverter);
    CVARS_GET("chat_text_outline", bContorno);

    float fGeral = 1.0f, fEfeitos = 1.0f, fRadio = 0.0f, fServidor = 1.0f, fVoz = 1.0f;
    CVARS_GET("mastervolume", fGeral);
    CVARS_GET("sfxvolume", fEfeitos);
    CVARS_GET("radiovolume", fRadio);
    CVARS_GET("mtavolume", fServidor);
    CVARS_GET("voicevolume", fVoz);

    CVector2D vecChat(1.0f, 1.0f);
    CVARS_GET("chat_scale", vecChat);

    std::string strApelido;
    CVARS_GET("nick", strApelido);

    // Modo de tela e resolucoes (valem na proxima abertura do jogo)
    int  iModo = 0, iEstilo = 0;
    bool bJanela = false, bMinimizar = false;
    GetVideoModeManager()->GetNextVideoMode(iModo, bJanela, bMinimizar, iEstilo);
    const char* szTela = bJanela ? "janela" : (iEstilo == FULLSCREEN_STANDARD ? "cheia" : "borda");

    m_resolucoes.clear();
    SString strLista, strAtual;
    VideoMode atual{};
    const bool bTemAtual = pJogo->GetVideoModeInfo(&atual, iModo) != nullptr;
    const unsigned int uiModos = pJogo->GetNumVideoModes();
    for (unsigned int i = 0; i < uiModos; i++)
    {
        VideoMode info{};
        if (!pJogo->GetVideoModeInfo(&info, i))
            continue;
        if (info.width < 800 || info.height < 600 || info.depth != 32 || !(info.flags & rwVIDEOMODEEXCLUSIVE))
            continue;
        if (pJogo->IsUnsafeResolution(info.width, info.height))
            continue;

        const std::string strNome = SString("%d x %d", info.width, info.height);
        bool              bRepetida = false;
        for (const auto& item : m_resolucoes)
            if (item.first == strNome)
                bRepetida = true;
        if (bRepetida)
            continue;

        m_resolucoes.emplace_back(strNome, static_cast<int>(i));
        if (bTemAtual && atual.width == info.width && atual.height == info.height)
            strAtual = strNome;
    }
    for (auto it = m_resolucoes.rbegin(); it != m_resolucoes.rend(); ++it)
    {
        if (!strLista.empty())
            strLista += ", ";
        strLista += SString("\"%s\"", it->first.c_str());
    }

    m_pView->ExecuteJavascript(
        SString("if (window.riverConfig) riverConfig({ fps: %d, fov: %d, distancia: %d, grama: %s, sombras: %s, mastervolume: %d, sfxvolume: %d, "
                "radiovolume: %d, mtavolume: %d, voicevolume: %d, sensibilidade: %d, sens_vertical: %s, inverter: %s, chat_lines: %d, chat_scale: %d, "
                "chat_text_outline: %s, nick: \"%s\", tela: \"%s\", resolucao: \"%s\", resolucoes: [%s] });",
                iFPS, iFov, RiverPorcento((pJogo->GetDrawDistance() - 0.925f) / 0.875f), pJogo->IsGrassEnabled() ? "true" : "false",
                bSombras ? "true" : "false", RiverPorcento(fGeral), RiverPorcento(fEfeitos), RiverPorcento(fRadio), RiverPorcento(fServidor),
                RiverPorcento(fVoz), RiverPorcento(pJogo->GetMouseSensitivity()), bVertical ? "true" : "false", bInverter ? "true" : "false", iLinhas,
                static_cast<int>(vecChat.fX * 100.0f + 0.5f), bContorno ? "true" : "false", *RiverTextoJS(strApelido), szTela, strAtual.c_str(),
                strLista.c_str()));
}

void CRiverEsc::EnviarTeclas()
{
    if (!m_pView)
        return;

    CKeyBindsInterface* pTeclas = g_pCore->GetKeyBinds();
    if (!pTeclas)
        return;

    SString strControles;
    for (const char* szControle : RIVER_CONTROLES)
    {
        SBindableGTAControl* pControle = pTeclas->GetBindableFromControl(szControle);
        if (!pControle)
            continue;

        std::list<CGTAControlBind*> lista;
        pTeclas->GetBoundControls(pControle, lista);

        SString strNomes;
        for (CGTAControlBind* pBind : lista)
        {
            if (!pBind || !pBind->boundKey)
                continue;
            if (!strNomes.empty())
                strNomes += ", ";
            strNomes += SString("\"%s\"", *RiverTextoJS(pBind->boundKey->szKey));
        }

        if (!strControles.empty())
            strControles += ", ";
        strControles += SString("\"%s\": [%s]", szControle, strNomes.c_str());
    }

    // Comandos: os do proprio jogo (chat, voz, foto) e os que os scripts do servidor criaram
    std::vector<std::string> ids;
    std::vector<SString>     linhas;
    for (auto it = pTeclas->begin(); it != pTeclas->end(); ++it)
    {
        CKeyBind* pBase = it->get();
        if (!pBase || pBase->type != KeyBindType::COMMAND)
            continue;

        const CCommandBind* pBind = static_cast<const CCommandBind*>(pBase);
        if (!RiverComandoListado(pBind))
            continue;

        const std::string strId = RiverIdComando(pBind);
        const SString     strTecla("\"%s\"", *RiverTextoJS(pBind->boundKey->szKey));

        bool bAchou = false;
        for (size_t i = 0; i < ids.size(); i++)
        {
            if (ids[i] == strId)
            {
                linhas[i] += ", " + strTecla;
                bAchou = true;
                break;
            }
        }
        if (bAchou || ids.size() >= 60)
            continue;

        ids.push_back(strId);
        linhas.push_back(SString("{ id: \"%s\", comando: \"%s\", argumentos: \"%s\", recurso: \"%s\", teclas: [%s", *RiverTextoJS(strId),
                                 *RiverTextoJS(pBind->command), *RiverTextoJS(pBind->arguments), *RiverTextoJS(pBind->resource), strTecla.c_str()));
    }

    SString strComandos;
    for (const SString& strLinha : linhas)
    {
        if (!strComandos.empty())
            strComandos += ", ";
        strComandos += strLinha + "] }";
    }

    m_pView->ExecuteJavascript(SString("if (window.riverTeclas) riverTeclas({ controles: { %s }, comandos: [%s] });", strControles.c_str(), strComandos.c_str()));
}

void CRiverEsc::AplicarConfig(const std::string& strChave, const std::string& strValor)
{
    if (!g_pCore->GetGame())
        return;

    CGameSettings*            pJogo = g_pCore->GetGame()->GetSettings();
    CControllerConfigManager* pControle = g_pCore->GetGame()->GetControllerConfigManager();
    CSettings*                pJanela = CLocalGUI::GetSingleton().GetMainMenu() ? CLocalGUI::GetSingleton().GetMainMenu()->GetSettingsWindow() : nullptr;
    if (!pJogo || !pControle || !pJanela)
        return;

    const int   iValor = atoi(strValor.c_str());
    const bool  bValor = (strValor == "1" || strValor == "true");
    const float fParte = std::max(0, std::min(100, iValor)) / 100.0f;

    if (strChave == "fps")
    {
        CVARS_SET("fps_limit", std::max(0, std::min(1000, iValor)));
        CClientVariables::GetSingleton().ValidateValues();
        int iFPS = 0;
        CVARS_GET("fps_limit", iFPS);
        g_pCore->GetFPSLimiter()->SetUserDefinedFPS(static_cast<std::uint16_t>(iFPS));
    }
    else if (strChave == "fov")
    {
        CVARS_SET("fov", std::max(70, std::min(100, iValor)));
        pJogo->UpdateFieldOfViewFromSettings();
    }
    else if (strChave == "distancia")
        pJogo->SetDrawDistance(fParte * 0.875f + 0.925f);
    else if (strChave == "grama")
    {
        CVARS_SET("grass", bValor);
        pJogo->SetGrassEnabled(bValor);
    }
    else if (strChave == "sombras")
    {
        CVARS_SET("dynamic_ped_shadows", bValor);
        pJogo->SetDynamicPedShadowsEnabled(bValor);
    }
    else if (strChave == "mastervolume")
    {
        CVARS_SET("mastervolume", fParte);
        float fRadio = 0.0f, fEfeitos = 1.0f;
        CVARS_GET("radiovolume", fRadio);
        CVARS_GET("sfxvolume", fEfeitos);
        pJanela->SetRadioVolume(fRadio);
        pJanela->SetSFXVolume(fEfeitos);
    }
    else if (strChave == "sfxvolume")
        pJanela->SetSFXVolume(fParte);
    else if (strChave == "radiovolume")
        pJanela->SetRadioVolume(fParte);
    else if (strChave == "mtavolume")
        CVARS_SET("mtavolume", fParte);
    else if (strChave == "voicevolume")
        CVARS_SET("voicevolume", fParte);
    else if (strChave == "sensibilidade")
        pJogo->SetMouseSensitivity(fParte);
    else if (strChave == "sens_vertical")
    {
        CVARS_SET("use_mouse_sensitivity_for_aiming", bValor);
        pControle->SetVerticalAimSensitivitySameAsHorizontal(bValor);
    }
    else if (strChave == "inverter")
    {
        CVARS_SET("invert_mouse", bValor);
        pControle->SetMouseInverted(bValor);
    }
    else if (strChave == "chat_lines")
        CVARS_SET("chat_lines", std::max(3, std::min(30, iValor)));
    else if (strChave == "chat_scale")
    {
        const float fEscala = std::max(50, std::min(300, iValor)) / 100.0f;
        CVARS_SET("chat_scale", CVector2D(fEscala, fEscala));
    }
    else if (strChave == "chat_text_outline")
        CVARS_SET("chat_text_outline", bValor);
    else if (strChave == "nick")
    {
        if (!g_pCore->IsValidNick(strValor.c_str()))
            return;
        if (CModManager::GetSingleton().IsLoaded())
            CCommands::GetSingleton().Execute("nick", strValor.c_str());
        else
            CVARS_SET("nick", strValor);
    }
    else if (strChave == "tela" || strChave == "resolucao")
    {
        int  iModo = 0, iEstilo = 0;
        bool bJanela = false, bMinimizar = false;
        GetVideoModeManager()->GetNextVideoMode(iModo, bJanela, bMinimizar, iEstilo);

        if (strChave == "tela")
        {
            bJanela = (strValor == "janela");
            if (!bJanela)
                iEstilo = (strValor == "cheia") ? FULLSCREEN_STANDARD : FULLSCREEN_BORDERLESS;
        }
        else
        {
            for (const auto& item : m_resolucoes)
                if (item.first == strValor)
                    iModo = item.second;
        }
        GetVideoModeManager()->SetVideoMode(iModo, bJanela, bMinimizar, iEstilo);
    }
    else
        return;

    CCore::GetSingleton().SaveConfig();
    pJogo->Save();
}

void CRiverEsc::AplicarTecla(const std::string& strId, int iPosicao, const SBindableKey* pTecla)
{
    CKeyBindsInterface* pTeclas = g_pCore->GetKeyBinds();
    if (!pTeclas || iPosicao < 0 || iPosicao > 1)
        return;

    if (strId.compare(0, 4, "cmd:") == 0)
    {
        // Comando: troca a tecla do comando escolhido, e a do par de soltar quando existe
        if (!pTecla)
            return;

        int iAtual = 0;
        for (auto it = pTeclas->begin(); it != pTeclas->end(); ++it)
        {
            CKeyBind* pBase = it->get();
            if (!pBase || pBase->type != KeyBindType::COMMAND)
                continue;

            CCommandBind* pBind = static_cast<CCommandBind*>(pBase);
            if (!RiverComandoListado(pBind) || RiverIdComando(pBind) != strId)
                continue;

            if (iAtual++ != iPosicao)
                continue;

            CCommandBind* pSoltar = pTeclas->FindMatchingUpBind(pBind);
            pTeclas->UserChangeCommandBoundKey(pBind, pTecla);
            if (pSoltar && pSoltar != pBind)
                pTeclas->UserChangeCommandBoundKey(pSoltar, pTecla);
            break;
        }
    }
    else
    {
        SBindableGTAControl* pControle = pTeclas->GetBindableFromControl(strId.c_str());
        if (!pControle)
            return;

        std::list<CGTAControlBind*> lista;
        pTeclas->GetBoundControls(pControle, lista);

        CGTAControlBind* pBind = nullptr;
        int              iAtual = 0;
        for (CGTAControlBind* pItem : lista)
        {
            if (iAtual++ == iPosicao)
                pBind = pItem;
        }

        if (pBind)
        {
            if (!pTecla)
                pTeclas->Remove(pBind);
            else if (pBind->boundKey != pTecla && !pTeclas->GTAControlExists(pTecla, pControle))
                pBind->boundKey = pTecla;
        }
        else if (pTecla && !pTeclas->GTAControlExists(pTecla, pControle))
            pTeclas->AddGTAControl(pTecla, pControle);
    }

    CCore::GetSingleton().SaveConfig();
}

bool CRiverEsc::Capturar(UINT uMsg, WPARAM wParam, LPARAM lParam)
{
    if (!m_bCapturando)
        return false;

    if (!RecebeTeclado())
    {
        m_bCapturando = false;
        return false;
    }

    if (uMsg != WM_KEYDOWN && uMsg != WM_SYSKEYDOWN && uMsg != WM_LBUTTONDOWN && uMsg != WM_RBUTTONDOWN && uMsg != WM_MBUTTONDOWN && uMsg != WM_XBUTTONDOWN &&
        uMsg != WM_MOUSEWHEEL)
        return false;

    // O clique que abriu a captura nao conta
    if (GetTickCount32() - m_ulCaptura < 200)
        return true;

    const SBindableKey* pTecla = nullptr;
    bool                bLimpar = false;
    if (uMsg == WM_KEYDOWN && wParam == VK_ESCAPE)
    {
        m_bCapturando = false;
        EnviarTeclas();
        return true;
    }
    else if (uMsg == WM_KEYDOWN && wParam == VK_BACK)
        bLimpar = true;
    else
    {
        bool bEstado = false;
        pTecla = g_pCore->GetKeyBinds()->GetBindableFromMessage(uMsg, wParam, lParam, bEstado);
        if (!pTecla)
            return true;
    }

    m_bCapturando = false;
    AplicarTecla(m_strCapturaId, m_iCapturaPosicao, bLimpar ? nullptr : pTecla);
    EnviarTeclas();
    return true;
}

void CRiverEsc::Executar(const std::vector<std::string>& args)
{
    if (args.empty())
        return;

    const std::string& strAcao = args[0];
    if (strAcao == "continuar")
        CLocalGUI::GetSingleton().SetMainMenuVisible(false);
    else if (strAcao == "desconectar")
        CCommands::GetSingleton().Execute("disconnect", "");
    else if (strAcao == "sair")
        CCommands::GetSingleton().Execute("exit", "");
    else if (strAcao == "jogar")
    {
        if (!g_pCore->IsConnected())
        {
            std::string strServidor;
            CVARS_GET("host", strServidor);
            if (!strServidor.empty())
                CCommands::GetSingleton().Execute("reconnect", "");
            else
            {
                const SString strComando = CCore::GetSingleton().GetConnectCommandFromURI(RIVER_ENDERECO_PADRAO);
                if (!strComando.empty())
                    CCommands::GetSingleton().Execute(strComando);
            }
        }
    }
    else if (strAcao == "cfg" && args.size() >= 3)
        AplicarConfig(args[1], args[2]);
    else if (strAcao == "capturar" && args.size() >= 3)
    {
        m_bCapturando = true;
        m_ulCaptura = GetTickCount32();
        m_strCapturaId = args[1];
        m_iCapturaPosicao = atoi(args[2].c_str());
    }
    else if (strAcao == "cancelar-captura")
        m_bCapturando = false;
    else if (strAcao == "teclas-padrao")
    {
        g_pCore->GetKeyBinds()->LoadDefaultBinds();
        CCore::GetSingleton().SaveConfig();
        EnviarTeclas();
    }
    else if (strAcao == "pedir")
    {
        EnviarEstado();
        EnviarConfig();
        EnviarTeclas();
        m_uiConsolePendentes = m_console.size();
    }
    else if (strAcao == "console" && args.size() >= 2)
    {
        const std::string& strLinha = args[1];
        if (strLinha.empty() || strLinha.length() > 1000)
            return;

        g_pCore->GetConsole()->Echo(SString("> %s", strLinha.c_str()));

        const size_t      uiEspaco = strLinha.find(' ');
        const std::string strComando = strLinha.substr(0, uiEspaco);
        const std::string strResto = (uiEspaco == std::string::npos) ? "" : strLinha.substr(uiEspaco + 1);
        CCommands::GetSingleton().Execute(strComando.c_str(), strResto.c_str());
    }
    else if (strAcao == "log" && args.size() >= 2)
        ConsoleLinha(SString("[tela] %s", args[1].substr(0, 400).c_str()));
    else if (strAcao == "console-fechar")
        CLocalGUI::GetSingleton().SetConsoleVisible(false);
    else if (strAcao == "aviso" && args.size() >= 2)
    {
        if (m_pAvisoDono && m_avisoClique)
        {
            m_strAvisoCampo = args.size() >= 3 ? args[2].substr(0, 128) : std::string();
            const auto aoClicar = m_avisoClique;
            aoClicar(static_cast<unsigned int>(std::max(0, atoi(args[1].c_str()))));
        }
    }
}

void CRiverEsc::Pulso()
{
    // As acoes pedidas pela pagina rodam aqui, fora da fila de eventos do navegador
    if (!m_fila.empty())
    {
        std::list<std::vector<std::string>> fila;
        fila.swap(m_fila);
        for (const auto& args : fila)
            Executar(args);
    }

    // Linhas novas do console
    if (m_uiConsolePendentes > 0 && Disponivel())
    {
        const size_t uiEnviar = std::min<size_t>(m_uiConsolePendentes, 120);
        SString      strLinhas;
        for (size_t i = m_console.size() - m_uiConsolePendentes; i < m_console.size() - m_uiConsolePendentes + uiEnviar; i++)
        {
            if (!strLinhas.empty())
                strLinhas += ", ";
            strLinhas += SString("\"%s\"", *RiverTextoJS(m_console[i]));
        }
        m_uiConsolePendentes -= uiEnviar;
        m_pView->ExecuteJavascript(SString("if (window.riverConsole) riverConsole([%s]);", strLinhas.c_str()));
    }

    if (m_strModo.empty())
        return;

    m_iQuadros++;
    const unsigned long ulAgora = GetTickCount32();
    const unsigned long ulPassou = ulAgora - m_ulUltimoEnvio;
    if (ulPassou >= 300)
    {
        m_iFPS = static_cast<int>(m_iQuadros * 1000 / ulPassou);
        m_iQuadros = 0;
        m_ulUltimoEnvio = ulAgora;
        EnviarEstado();
    }
}

bool CRiverEsc::Aguardando() const
{
    return m_pView && m_pGUI && !m_bPronto && !m_bFalhou && GetTickCount32() - m_ulPreparou < 12000;
}

// O que a pagina escreve no console dela aparece no console do jogo (F8), para diagnostico
void CRiverEsc::Events_OnConsoleMessage(const std::string& message, const std::string& source, int line, std::int16_t level)
{
    ConsoleLinha(SString("[tela] %s", message.substr(0, 400).c_str()));
}

void CRiverEsc::Events_OnDocumentReady(const SString& strURL)
{
    if (strURL.BeginsWith(RIVER_ESC_URL))
        m_bPronto = true;
}

void CRiverEsc::Events_OnLoadingFailed(const SString& strURL, int errorCode, const SString& errorDescription)
{
    if (strURL.BeginsWith(RIVER_ESC_URL))
        m_bFalhou = true;
}

void CRiverEsc::Events_OnTriggerEvent(const SString& strEventName, const std::vector<std::string>& arguments)
{
    if (strEventName != "river" || arguments.empty() || m_fila.size() > 64)
        return;

    m_fila.push_back(arguments);
}

bool CRiverEsc::Events_OnResourcePathCheck(SString& strURL)
{
    if (strURL.empty() || strURL.Contains("..") || strURL.Contains(":") || strURL.BeginsWith("/") || strURL.BeginsWith("\\"))
        return false;

    if (!m_bSoltas)
    {
        const std::string strNome = strURL.Replace("\\", "/");
        if (m_pacote.find(strNome) == m_pacote.end())
            return false;
        strURL = SString("%s%s", RIVER_ESC_PREFIXO, strNome.c_str());
        return true;
    }

    strURL = CalcMTASAPath(PathJoin(RIVER_ESC_PASTA, strURL));
    return true;
}

bool CRiverEsc::Events_OnResourceFileCheck(const SString& strURL, CBuffer& outFileData)
{
    if (!m_bSoltas)
    {
        if (!strURL.BeginsWith(RIVER_ESC_PREFIXO))
            return false;
        const auto it = m_pacote.find(strURL.substr(strlen(RIVER_ESC_PREFIXO)));
        if (it == m_pacote.end())
            return false;
        outFileData = CBuffer(it->second.data(), static_cast<uint>(it->second.size()));
        return true;
    }

    if (!FileExists(strURL))
        return false;

    return outFileData.LoadFromFile(strURL);
}
