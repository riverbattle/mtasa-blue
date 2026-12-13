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
