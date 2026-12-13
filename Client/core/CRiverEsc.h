/*****************************************************************************
 *
 *  PROJECT:     River Battle (baseado no Multi Theft Auto)
 *  LICENSE:     See LICENSE in the top level directory
 *  FILE:        core/CRiverEsc.h
 *  PURPOSE:     Tela do ESC do River Battle, desenhada pelo navegador embutido
 *
 *****************************************************************************/

#pragma once

#include <core/CWebBrowserEventsInterface.h>

class CWebViewInterface;
class CWebBrowserItem;
class CGUIWebBrowser;

class CRiverEsc : public CWebBrowserEventsInterface
{
public:
    static CRiverEsc& Instancia();

    void Preparar();
    bool Definir(bool bAberto);
    bool Aberto() const { return m_bAberto; }
    void Pulso();
    void Jogadores(int iJogadores) { m_iJogadores = iJogadores; }
    void Destruir();

    void Events_OnCreated() override {}
    void Events_OnLoadingStart(const SString& strURL, bool bMainFrame) override {}
    void Events_OnDocumentReady(const SString& strURL) override;
    void Events_OnLoadingFailed(const SString& strURL, int errorCode, const SString& errorDescription) override;
    void Events_OnNavigate(const SString& strURL, bool bIsBlocked, bool bIsMainFrame) override {}
    void Events_OnPopup(const SString& strTargetURL, const SString& strOpenerURL) override {}
    void Events_OnChangeCursor(unsigned char ucCursor) override {}
    void Events_OnTriggerEvent(const SString& strEventName, const std::vector<std::string>& arguments) override;
    void Events_OnTooltip(const SString& strTooltip) override {}
    void Events_OnInputFocusChanged(bool bGainedFocus) override {}
    bool Events_OnResourcePathCheck(SString& strURL) override;
    bool Events_OnResourceFileCheck(const SString& strURL, CBuffer& outFileData) override;
    void Events_OnResourceBlocked(const SString& strURL, const SString& strDomain, unsigned char reason) override {}
    void Events_OnAjaxRequest(CAjaxResourceHandlerInterface* pHandler, const SString& strURL) override {}
    void Events_OnConsoleMessage(const std::string& message, const std::string& source, int line, std::int16_t level) override {}

private:
    CRiverEsc() = default;
    void EnviarEstado();

    CWebViewInterface* m_pView = nullptr;
    CWebBrowserItem*   m_pItem = nullptr;
    CGUIWebBrowser*    m_pGUI = nullptr;
    bool               m_bTentou = false;
    bool               m_bPronto = false;
    bool               m_bFalhou = false;
    bool               m_bAberto = false;
    int                m_iJogadores = 0;
    int                m_iQuadros = 0;
    int                m_iFPS = 0;
    unsigned long      m_ulUltimoEnvio = 0;
    std::string        m_strAcao;
};
