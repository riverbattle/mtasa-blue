# River Battle

Este repositório é um fork do [Multi Theft Auto: San Andreas](https://github.com/multitheftauto/mtasa-blue), mantido pelo River Battle (https://jogueriver.pro) e distribuído sob a mesma licença, a GPLv3 (arquivo `LICENSE`).

O River Battle não é afiliado à equipe do Multi Theft Auto, à Rockstar Games nem à Take-Two Interactive.

## O que muda em relação ao MTA original

- `Shared/sdk/version.h`: tipo de build `VERSION_TYPE_UNSTABLE`, como a documentação de forks do MTA pede para clientes públicos.
- `utils/buildactions/install_data.lua`: usa o `netc.dll` comum de desenvolvimento (o de suporte a forks não é compatível com o código atual).
- `Shared/sdk/river.h`: endereço do servidor e ajustes do cliente.
- `Client/core/CCore.cpp`: sem endereço na linha de comando, o cliente entra direto no servidor do River Battle.
- `Client/core/CMainMenu.cpp`: o menu fica sem conexão rápida, lista de servidores, hospedar jogo e editor de mapa.
- `Client/loader/Main.cpp`: o cliente só abre quando iniciado pelo River Launcher.
- `Client/loader/resource/` e `Shared/data/MTA San Andreas/MTA/cgui/images/`: tela de abertura, barra de carregamento, fundo e logo do menu com a marca do River Battle.
- `.github/workflows/river.yml`: gera o pacote do cliente e o do servidor.

## Servidor

O servidor precisa ser o deste fork (clientes do MTA oficial não entram nele, e este cliente não entra em servidores oficiais). No `mtaserver.conf`, use `<disableac>5,6,21</disableac>`, como indicado em `Shared/sdk/version.h`.

## Tela do ESC (dezembro de 2026)

- `Client/core/CRiverEsc.h` e `CRiverEsc.cpp`: tela própria do ESC dentro do jogo, uma página em `MTA/river/esc` desenhada pelo navegador embutido. Se a página faltar ou o navegador falhar, o menu antigo continua aparecendo
- `Client/core/CMainMenu.cpp`: dentro do jogo o menu antigo dá lugar à tela nova
- `Client/core/CKeyBinds.cpp`: teclado encaminhado para a tela nova enquanto ela está aberta
- `Client/sdk/core/CCoreInterface.h`, `Client/core/CCore.*` e `Client/mods/deathmatch/logic/CClientGame.cpp`: o jogo informa ao núcleo a quantidade de jogadores
- `Client/cefweb/CWebView.cpp`: páginas locais podem buscar dados em jogueriver.pro e fotos em cdn.discordapp.com
- Skin River: caixas de texto e listas escuras com texto claro (console do F8)
- `Client/core/CRiverEsc.*` passou a cuidar também da abertura, do menu fora do servidor e do carregamento, e aplica as opções e as trocas de tecla pedidas pela página
- `Client/core/CMessageLoopHook.cpp`: captura da tecla nova na troca de teclas
- `Client/mods/deathmatch/logic/CTransferBox.*`: o andamento do download vai para a tela própria de carregamento
- `Client/mods/deathmatch/logic/CPacketHandler.cpp`: aviso de entrada no chat com a marca do River Battle
- `Client/core/CConsole.cpp`, `CQuestionBox.*`, `CCore.cpp` (ShowMessageBox) e `CGUI.cpp`: console do F8, avisos e perguntas passam a aparecer na tela própria quando ela está disponível
