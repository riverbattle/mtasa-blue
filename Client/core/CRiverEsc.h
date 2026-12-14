/*****************************************************************************
 *
 *  PROJECT:     River Battle (baseado no Multi Theft Auto)
 *  LICENSE:     See LICENSE in the top level directory
 *  FILE:        core/CRiverEsc.h
 *  PURPOSE:     Telas do River Battle desenhadas pelo navegador embutido:
 *               abertura, menu, carregamento e pausa (ESC)
 *
 *****************************************************************************/

#pragma once

#include <core/CWebBrowserEventsInterface.h>
#include <deque>
#include <functional>

class CWebViewInterface;
class CWebBrowserItem;
class CGUIWebBrowser;
struct SBindableKey;

class CRiverEsc : public CWebBrowserEventsInterface
{
public:
    static CRiverEsc& Instancia();

    void Preparar();
    bool Definir(const char* szModo);
    bool RecebeTeclado() const { return m_bConsole || m_strModo == "pausa" || m_strModo == "menu" || (m_pAvisoDono && m_bAvisoCampo); }
    bool Disponivel() const { return m_pView && m_pGUI && m_bPronto && !m_bFalhou; }
    bool PrecisaCursor() const { return m_bConsole || m_pAvisoDono != nullptr; }
    bool Aguardando() const;  // a pagina foi pedida e ainda esta carregando

    // Console (F8)
    void Console(bool bAberto);
    bool ConsoleAberto() const { return m_bConsole; }
    void ConsoleLinha(const char* szTexto);
    void ConsoleLimpar();

    // Avisos e perguntas (um por vez; o dono identifica quem pediu)
    bool Aviso(const void* pDono, const std::string& strTitulo, const std::string& strTexto, const std::vector<std::string>& botoes,
               std::function<void(unsigned int)> aoClicar, const char* szCampo = nullptr);
    const std::string& AvisoCampo() const { return m_strAvisoCampo; }  // texto digitado no campo do aviso (ex.: senha)
    void AvisoFechar(const void* pDono);
    bool AvisoDe(const void* pDono) const { return pDono && m_pAvisoDono == pDono; }
    void Pulso();
    void Jogadores(int iJogadores) { m_iJogadores = iJogadores; }
    bool Carregando(bool bAtivo, float fProgresso, const char* szTexto);
    bool CarregandoAtivo() const { return m_bCarregando; }
    // Primeiro resource do servidor ja comecou (a loadscreen): a abertura com o logo pode sair
    void MarcarRecurso() { m_bRecurso = true; }
    void ZerarRecurso() { m_bRecurso = false; }
    bool RecursoIniciou() const { return m_bRecurso; }
    bool Capturar(UINT uMsg, WPARAM wParam, LPARAM lParam);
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
    void Events_OnConsoleMessage(const std::string& message, const std::string& source, int line, std::int16_t level) override;

private:
    CRiverEsc() = default;
    void Atualizar();
    bool CarregarPacote();
    void EnviarEstado();
    void EnviarConfig();
    void EnviarTeclas();
    void Executar(const std::vector<std::string>& args);
    void AplicarConfig(const std::string& strChave, const std::string& strValor);
    void AplicarTecla(const std::string& strId, int iPosicao, const SBindableKey* pTecla);

    CWebViewInterface* m_pView = nullptr;
    CWebBrowserItem*   m_pItem = nullptr;
    CGUIWebBrowser*    m_pGUI = nullptr;
    bool               m_bTentou = false;
    bool               m_bPronto = false;
    bool               m_bFalhou = false;
    std::string        m_strModo;
    int                m_iJogadores = 0;
    int                m_iQuadros = 0;
    int                m_iFPS = 0;
    unsigned long      m_ulUltimoEnvio = 0;

    bool        m_bCarregando = false;
    float       m_fProgresso = 0.0f;
    std::string m_strCarregando;

    bool          m_bCapturando = false;
    unsigned long m_ulCaptura = 0;
    std::string   m_strCapturaId;
    int           m_iCapturaPosicao = 0;

    std::vector<std::pair<std::string, int>> m_resolucoes;
    std::list<std::vector<std::string>>      m_fila;

    unsigned long m_ulPreparou = 0;
    unsigned long m_ulSaiuDaPausa = 0;  // a tela fica visivel mais um instante para a transicao de fechar
    bool          m_bVisivel = false;

    // Telas: arquivos soltos (modo de desenvolvimento) ou o pacote cifrado telas.riv, aberto na memoria
    bool                               m_bSoltas = false;
    std::map<std::string, std::string> m_pacote;
    bool m_bFoco = false;

    bool                    m_bConsole = false;
    std::deque<std::string> m_console;
    size_t                  m_uiConsolePendentes = 0;

    const void*                       m_pAvisoDono = nullptr;
    std::function<void(unsigned int)> m_avisoClique;
    bool                              m_bAvisoCampo = false;
    bool                              m_bRecurso = false;
    std::string                       m_strAvisoCampo;
};
