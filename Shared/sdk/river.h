//
// River Battle: ajustes do cliente proprio (fork do MTA:SA)
//
#pragma once

// Servidor em que o cliente entra quando abre sem endereco na linha de comando.
// O River Launcher manda o endereco atual; este valor e a reserva.
#define RIVER_ENDERECO_PADRAO "mtasa://144.225.189.145:22958"

// Arquivo que o River Launcher grava na pasta do cliente logo antes de abrir o jogo
#define RIVER_ARQUIVO_TOKEN L"river.token"

// Validade do arquivo acima, em segundos
#define RIVER_VALIDADE_TOKEN 300

// Titulo da janela do jogo (usado tambem para achar a janela quando o jogo ja esta aberto)
#define RIVER_TITULO_JANELA  "River Battle"
#define RIVER_TITULO_JANELAW L"River Battle"
