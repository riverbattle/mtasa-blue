//
// River Battle: ajustes de compilacao do fork
//

// Numero de build das bibliotecas de rede (net.dll / netc.dll) que o install_data baixa.
// O servidor mostra o numero certo no console se isto ficar desatualizado.
#undef MTASA_VERSION_BUILD
#define MTASA_VERSION_BUILD 27030

// As bibliotecas de rede para forks vem marcadas com outro tipo de build; sem isto o
// servidor recusa carregar o net.dll mesmo com o numero de build certo.
#define MTASA_SKIP_VERSION_CHECKS
