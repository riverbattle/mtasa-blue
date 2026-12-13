/*****************************************************************************
 *
 *  PROJECT:     River Battle (baseado no Multi Theft Auto)
 *  LICENSE:     See LICENSE in the top level directory
 *  FILE:        core/CRiverEsc.cpp
 *  PURPOSE:     Tela do ESC do River Battle, desenhada pelo navegador embutido
 *
 *  A pagina fica em MTA/river/esc (esc.html). Ela fala com o jogo por
 *  mta.triggerEvent("river", acao) e recebe os dados por riverEstado({...}).
 *  Se a pagina nao existir ou o navegador falhar, o menu antigo continua valendo.
 *
 *****************************************************************************/

#include "StdInc.h"
#include "CRiverEsc.h"
#include "CGUI.h"
#include "CCommands.h"
#include <core/CWebCoreInterface.h>
#include <core/CWebViewInterface.h>
#include <core/CRenderItemManagerInterface.h>

namespace
{
    const char* const RIVER_ESC_PASTA = "MTA/river/esc";
    const char* const RIVER_ESC_URL = "http://mta/local/esc.html";

    SString RiverTextoJS(const SString& strTexto)
    {
        SString strSaida;
        for (const char c : strTexto)
        {
            if (c == '\\' || c == '"' || c == '\'')
            {
                strSaida += '\\';
                strSaida += c;
            }
            else if (c == '<' || c == '>' || static_cast<unsigned char>(c) < 0x20)
                strSaida += ' ';
            else
                strSaida += c;
        }
        return strSaida;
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

    if (!FileExists(CalcMTASAPath(PathJoin(RIVER_ESC_PASTA, "esc.html"))))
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
    }
}

void CRiverEsc::Destruir()
{
    m_bAberto = false;
    m_bPronto = false;
    m_bFalhou = false;
    m_bTentou = false;
    m_strAcao.clear();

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

bool CRiverEsc::Definir(bool bAberto)
{
    if (!m_pView || !m_pGUI || !m_bPronto || m_bFalhou)
        bAberto = false;

    if (bAberto == m_bAberto)
        return m_bAberto;

    m_bAberto = bAberto;
    if (!m_pView || !m_pGUI)
        return false;

    m_pGUI->SetVisible(bAberto);
    if (bAberto)
    {
        m_iQuadros = 0;
        m_ulUltimoEnvio = GetTickCount32();
        m_pGUI->BringToFront();
        m_pGUI->Activate();
        m_pView->Focus(true);
        m_pView->ExecuteJavascript("if (window.riverAbrir) riverAbrir();");
        EnviarEstado();
    }
    else
        m_pView->Focus(false);

    return m_bAberto;
}

void CRiverEsc::EnviarEstado()
{
    if (!m_pView)
        return;

    SString strApelido;
    CVARS_GET("nick", strApelido);

    int iPing = 0;
    if (g_pCore->IsConnected() && g_pCore->GetNetwork())
        iPing = g_pCore->GetNetwork()->GetPing();

    m_pView->ExecuteJavascript(SString("if (window.riverEstado) riverEstado({ apelido: \"%s\", ping: %d, fps: %d, jogadores: %d });", *RiverTextoJS(strApelido),
                                       iPing, m_iFPS, m_iJogadores));
}

void CRiverEsc::Pulso()
{
    if (!m_strAcao.empty())
    {
        const std::string strAcao = m_strAcao;
        m_strAcao.clear();

        if (strAcao == "continuar")
            CLocalGUI::GetSingleton().SetMainMenuVisible(false);
        else if (strAcao == "desconectar")
            CCommands::GetSingleton().Execute("disconnect", "");
        else if (strAcao == "sair")
            CCommands::GetSingleton().Execute("exit", "");
    }

    if (!m_bAberto)
        return;

    m_iQuadros++;
    const unsigned long ulAgora = GetTickCount32();
    const unsigned long ulPassou = ulAgora - m_ulUltimoEnvio;
    if (ulPassou >= 500)
    {
        m_iFPS = static_cast<int>(m_iQuadros * 1000 / ulPassou);
        m_iQuadros = 0;
        m_ulUltimoEnvio = ulAgora;
        EnviarEstado();
    }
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
    if (strEventName != "river" || arguments.empty())
        return;

    // A acao roda no proximo quadro, fora da fila de eventos do navegador
    m_strAcao = arguments[0];
}

bool CRiverEsc::Events_OnResourcePathCheck(SString& strURL)
{
    if (strURL.empty() || strURL.Contains("..") || strURL.Contains(":") || strURL.BeginsWith("/") || strURL.BeginsWith("\\"))
        return false;

    strURL = CalcMTASAPath(PathJoin(RIVER_ESC_PASTA, strURL));
    return true;
}

bool CRiverEsc::Events_OnResourceFileCheck(const SString& strURL, CBuffer& outFileData)
{
    if (!FileExists(strURL))
        return false;

    return outFileData.LoadFromFile(strURL);
}
